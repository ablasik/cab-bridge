use serde_json::Value;

use crate::error::{BridgeError, Result};
use crate::serial::settings_page;
use crate::state::Bridge;

/// Asks the settings page of the desk. A form changes something there. It may take a moment, so it must not block
/// the window thread.
fn ask(app: &Bridge, path: &str, form: Option<&str>) -> Result<String> {
    let (port, key) = {
        let s = app.lock();
        (s.serial_port.clone(), s.user_settings.desk_key.clone())
    };
    let port = port.ok_or(BridgeError::NotConnected)?;
    settings_page::request(&port, path, form, key.as_deref())
}

fn read(app: &Bridge, path: &str) -> Result<Value> {
    serde_json::from_str(&ask(app, path, None)?).map_err(BridgeError::Answer)
}

fn change(app: &Bridge, path: &str, form: &str) -> Result {
    ask(app, path, Some(form)).map(drop)
}

/// # Errors
///
/// Fails when the desk is not connected, not reachable or answers with something else than JSON.
pub fn controller_config(app: &Bridge) -> Result<Value> {
    read(app, "/api/config")
}

/// # Errors
///
/// Fails when the desk is not connected, not reachable or answers with something else than JSON.
pub fn controller_state(app: &Bridge) -> Result<Value> {
    read(app, "/api/state")
}

/// The factory feel of a lever and how strongly it acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tuning {
    /// The number of the feel, 0 for no force.
    pub feel: u8,
    /// In percent, as is the damping.
    pub strength: u8,
    pub damping: u8,
}

/// The desk refuses a lever that was read before its last change, its `revision`.
///
/// # Errors
///
/// Fails when the desk is not connected, not reachable or refuses the tuning.
pub fn set_haptics(lever: u8, tuning: Tuning, revision: u32, app: &Bridge) -> Result {
    let Tuning {
        feel,
        strength,
        damping,
    } = tuning;
    let form = format!(
        "lever={lever}&feel={feel}&strength={strength}&damping={damping}&revision={revision}"
    );
    change(app, "/api/haptics", &form)
}

/// # Errors
///
/// Fails when the desk is not connected, not reachable or refuses the test.
pub fn test_lamps(enabled: bool, app: &Bridge) -> Result {
    let form = format!("enabled={}", u8::from(enabled));
    change(app, "/api/test-lamps", &form)
}

/// The force at an angle, on the way from the driver and back. In 0.01 degrees and 0.01 N.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurvePoint {
    pub x: i16,
    pub away: i16,
    pub back: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Curve {
    /// Of the settings it was made on: the desk refuses a curve for older ones.
    pub revision: u32,
    /// The number of the factory feel it was made from.
    pub base: u8,
    pub strength: u8,
    pub damping: u8,
    pub points: Vec<CurvePoint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CurveCommand {
    /// Some seconds with little force.
    Trial(Curve),
    /// Until the desk is disconnected or its settings change.
    Apply(Curve),
    /// Back to the factory feel.
    Stop,
}

/// What one lever should do with a force curve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurveRequest {
    pub lever: u8,
    pub command: CurveCommand,
}

impl CurveRequest {
    pub fn stop(lever: u8) -> Self {
        let command = CurveCommand::Stop;
        Self { lever, command }
    }

    fn form(&self) -> Result<String> {
        let lever = self.lever;
        let (mode, curve) = match &self.command {
            CurveCommand::Trial(curve) => ("trial", curve),
            CurveCommand::Apply(curve) => ("apply", curve),
            CurveCommand::Stop => return Ok(format!("lever={lever}&mode=stop")),
        };
        if !(2..=80).contains(&curve.points.len()) {
            return Err(BridgeError::InvalidCurve);
        }
        let points: Vec<_> = curve
            .points
            .iter()
            .map(|p| format!("{}:{}:{}", p.x, p.away, p.back))
            .collect();
        Ok(format!(
            "lever={lever}&mode={mode}&revision={}&base={}&strength={}&damping={}&points={}",
            curve.revision,
            curve.base,
            curve.strength,
            curve.damping,
            points.join(",")
        ))
    }
}

/// # Errors
///
/// Fails when the curve cannot be put into a form, or the desk is not connected, not reachable or refuses it.
pub fn set_curve(request: &CurveRequest, app: &Bridge) -> Result {
    change(app, "/api/curve", &request.form()?)
}

/// What the desk keeps of a lever beside its range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeverSettings {
    /// Neutral and emergency zone in percent of the travel.
    pub zone: f64,
    pub emergency: f64,
    /// A lever with two ends and no neutral position.
    pub brake: bool,
}

/// The desk refuses a lever that was read before its last change, its `revision`.
///
/// # Errors
///
/// Fails when the desk is not connected, not reachable or refuses the change.
pub fn set_lever(
    lever: u8,
    settings: LeverSettings,
    revision: Option<u32>,
    app: &Bridge,
) -> Result {
    let LeverSettings {
        zone,
        emergency,
        brake,
    } = settings;
    let brake = u8::from(brake);
    let mut form = format!("lever={lever}&zone={zone}&emergency={emergency}&brake={brake}");
    if let Some(revision) = revision {
        form = format!("{form}&revision={revision}");
    }
    change(app, "/api/lever", &form)
}

/// A position of a lever that the desk stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeverPoint {
    Low,
    Neutral,
    High,
}

impl LeverPoint {
    /// Its bit in the stored points of a lever (crates/firmware/src/lever.rs).
    pub fn bit(self) -> u8 {
        match self {
            Self::Low => 1,
            Self::Neutral => 2,
            Self::High => 4,
        }
    }
}

/// Store the current position.
///
/// # Errors
///
/// Fails when the desk is not connected, not reachable or refuses to store the position.
pub fn calibrate_lever(lever: u8, point: LeverPoint, app: &Bridge) -> Result {
    let point = match point {
        LeverPoint::Low => "low",
        LeverPoint::Neutral => "neutral",
        LeverPoint::High => "high",
    };
    change(
        app,
        "/api/calibrate",
        &format!("lever={lever}&point={point}"),
    )
}

/// Writes a force curve where the owner chose to keep it.
///
/// # Errors
///
/// Fails when `json` is no object or longer than 32 KiB, the file is not named `.json`, or it cannot be written.
pub fn export_curve(path: &std::path::Path, json: &str) -> Result {
    if json.len() > 32768 || !serde_json::from_str::<Value>(json).is_ok_and(|v| v.is_object()) {
        return Err(BridgeError::InvalidCurve);
    }
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
    {
        return Err(BridgeError::NotJson);
    }
    std::fs::write(path, json).map_err(BridgeError::Export)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_has_a_bounded_number_of_points_and_a_stop_needs_none() {
        let point = |x, away, back| CurvePoint { x, away, back };
        let curve = |points| Curve {
            revision: 13,
            base: 10,
            strength: 60,
            damping: 35,
            points,
        };
        let form = |command| CurveRequest { lever: 1, command }.form();
        let good = curve(vec![point(-4444, 10, 20), point(4444, -30, -20)]);
        assert_eq!(
            form(CurveCommand::Trial(good)).unwrap(),
            "lever=1&mode=trial&revision=13&base=10&strength=60&damping=35&points=-4444:10:20,4444:-30:-20"
        );
        assert!(form(CurveCommand::Apply(curve(vec![point(0, 0, 0); 81]))).is_err());
        assert_eq!(form(CurveCommand::Stop).unwrap(), "lever=1&mode=stop");
    }
}
