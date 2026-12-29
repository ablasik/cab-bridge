//! From the readings of the desk to the pose of its 3D model.

use dragon_bridge::models::{ControllerProfile, DashboardGauge, SimulatorState};
use dragon_bridge_scene::Pose;

use crate::controller::{Live, OK};
use crate::live::View;

/// Buttons with a lamp, from the top left.
pub const RINGS: [u8; 18] = [
    3, 4, 5, 8, 10, 7, 6, 11, 60, 61, 62, 63, 2, 1, 0, 38, 37, 36,
];
const FULL: f32 = 16383.0;
/// The whole travel of a lever in degrees.
const TRAVEL: f32 = 88.6;
/// The desk sends the levers, then the headlight knob.
const DESK_AXES: usize = 9;
const WHITE: u32 = 0xffffff;
const GREY: u32 = 0x677284;

pub fn color(name: &str) -> u32 {
    match name {
        "red" => 0xff414a,
        "orange" => 0xff9822,
        "yellow" => 0xffda35,
        "green" => 0x50ef91,
        "blue" => 0x49b8ff,
        _ => WHITE,
    }
}

/// Whether to draw the modular desk. Any other controller has three levers and its own buttons.
pub fn is_desk(v: &View) -> bool {
    match &v.profile {
        _ if v.port.is_some() => v.controller.axes.len() == DESK_AXES,
        Some(p) => p.axes.iter().any(|a| usize::from(a.index) == DESK_AXES - 1),
        None => true,
    }
}

/// The desk is open, is the modular one and sends frames.
pub fn connected(v: &View) -> bool {
    v.port.is_some() && is_desk(v) && v.receiving()
}

/// The sensors of a connected desk, read after the last change of its settings.
pub fn live(v: &View) -> Option<&Live> {
    let revision = v.config.as_ref().and_then(|c| c.revision);
    v.live
        .as_ref()
        .filter(|l| connected(v) && v.config.is_some() && l.revision == revision)
}

/// The numbers of the drive lever and the train brake.
pub fn levers(v: &View) -> [Option<usize>; 2] {
    let Some(config) = &v.config else {
        return [Some(0), Some(1)];
    };
    let find = |source| config.levers.iter().position(|l| l.source == source);
    [6, 10].map(|first| find(first).or_else(|| find(first + 1)))
}

/// Where a lever stands from 0 to 1, or None without a usable reading.
pub fn position(v: &View, index: usize) -> Option<f32> {
    let lever = v.config.as_ref().and_then(|c| c.levers.get(index));
    if let (Some(lever), Some(config), Some(live)) = (lever, &v.config, &v.live)
        && live.revision == config.revision
        && let Some(reading) = live.levers.get(index)
    {
        if reading.status != OK {
            return None;
        }
        if lever.high != lever.low {
            let part = (reading.raw - lever.low) as f32 / (lever.high - lever.low) as f32;
            return Some(part.clamp(0.0, 1.0));
        }
    }
    let raw = *v.controller.axes.get(index)? as f32;
    let part = if lever.is_some_and(|l| l.cruise_from_stop()) {
        // 0 to 8192 is OFF, the rest is the travel.
        (raw - 8193.0).max(0.0) / (FULL - 8193.0)
    } else {
        raw / FULL
    };
    (raw >= 0.0).then_some(part.clamp(0.0, 1.0))
}

pub fn pose(v: &View) -> Pose {
    let angle = |slot: usize, way: f32| {
        let part = levers(v)[slot].and_then(|i| position(v, i));
        part.map_or(0.0, |p| way * (p - 0.5) * TRAVEL)
    };
    let live = v.live.as_ref();
    let push = live.map_or(0, |l| l.knob_push);
    Pose {
        levers: [angle(0, -1.0), angle(1, 1.0)],
        turns: live.map_or([0; 2], |l| [l.light_turn, l.menu_turn]),
        knobs_pressed: [push & 1 != 0, push & 2 != 0],
        pressed: RINGS
            .into_iter()
            .filter(|b| v.controller.is_button_pressed(*b))
            .collect(),
        lights: dashboard_of(v).lights,
    }
}

/// A gauge as it is drawn: its value as text and how full its bar is.
#[derive(Clone, Debug, PartialEq)]
pub struct Gauge {
    pub name: String,
    pub value: String,
    pub part: f32,
    pub color: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lamp {
    pub name: String,
    pub on: bool,
    pub color: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dashboard {
    /// Glowing buttons with their colours.
    pub lights: Vec<(u8, u32)>,
    pub lamps: Vec<Lamp>,
    pub gauges: Vec<Gauge>,
}

/// The dashboard of the active vehicle. The game counts only while it sends.
pub fn dashboard_of(v: &View) -> Dashboard {
    let sim = Some(&v.simulator).filter(|s| v.game && s.timestamp > 0);
    let mask = v
        .live
        .as_ref()
        .and_then(|l| u64::from_str_radix(l.lights.as_deref()?, 16).ok());
    dashboard(v.profile.as_ref(), sim, mask)
}

/// `mask` holds the lamps the desk really lights, by button number.
pub fn dashboard(
    profile: Option<&ControllerProfile>,
    sim: Option<&SimulatorState>,
    mask: Option<u64>,
) -> Dashboard {
    let leds = profile.map_or(&[][..], |p| &p.leds);
    let on = |topic: &str| sim.is_some_and(|s| s.lamps.get(topic) == Some(&true));
    let lights = RINGS
        .into_iter()
        .filter_map(|button| {
            let lit = leds
                .iter()
                .rev()
                .find(|l| l.button == Some(button) && on(&l.mqtt_topic))
                .map(|l| color(&l.color));
            match mask {
                Some(mask) if mask >> button & 1 == 0 => None,
                Some(_) => Some((button, lit.unwrap_or(WHITE))),
                None => Some((button, lit?)),
            }
        })
        .collect();
    // SHP and CA take a row of their own.
    let big_first = leds.first().is_some_and(|l| l.mqtt_topic.contains("shp"));
    let lamps = leds
        .iter()
        .take(if big_first { 8 } else { 6 })
        .map(|l| Lamp {
            name: l.name.clone(),
            on: on(&l.mqtt_topic),
            color: color(&l.color),
        })
        .collect();
    let gauges = profile
        .map_or(&[][..], |p| &p.gauges)
        .iter()
        .take(3)
        .map(|g| gauge(g, sim.and_then(|s| s.gauges.get(&g.mqtt_topic).copied())))
        .collect();
    Dashboard {
        lights,
        lamps,
        gauges,
    }
}

fn gauge(g: &DashboardGauge, value: Option<f64>) -> Gauge {
    let name = g.name.clone();
    let Some(v) = value.filter(|v| v.is_finite()) else {
        return Gauge {
            name,
            value: "—".into(),
            part: 0.0,
            color: GREY,
        };
    };
    let zone = g.zones.iter().find(|z| v <= z.hi).or(g.zones.last());
    let part = if g.max > g.min {
        ((v - g.min) / (g.max - g.min)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Gauge {
        name,
        value: format!("{v:.*} {}", usize::from(g.decimals), g.unit),
        part: crate::number::narrow(part),
        color: color(match zone.map(|z| z.severity.as_str()) {
            Some("critical") => "red",
            Some("warning") => "yellow",
            _ => "green",
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_levers_lean_by_their_raw_values_without_a_calibration() {
        let mut v = View::default();
        v.controller.axes = vec![16383, 0, -1];
        assert_eq!(pose(&v).levers, [-44.3, -44.3]);
        assert_eq!(position(&v, 2), None);
    }

    #[test]
    fn the_desk_decides_which_lamps_glow() {
        let mut v = View::default();
        v.profile = serde_json::from_str(include_str!("../../../profiles/impuls2-desk.json")).ok();
        let leds = &v.profile.as_ref().unwrap().leds;
        let led = leds
            .iter()
            .find(|l| l.button.is_some_and(|b| RINGS.contains(&b)))
            .unwrap()
            .clone();
        v.simulator.lamps.insert(led.mqtt_topic, true);
        (v.simulator.timestamp, v.game) = (1, true);
        let button = led.button.unwrap();
        assert_eq!(pose(&v).lights, [(button, color(&led.color))]);
        v.live =
            serde_json::from_str(r#"{"levers":[],"lampSupply":true,"lights":"8000000000000000"}"#)
                .ok();
        assert_eq!(pose(&v).lights, [(63, WHITE)]);
    }

    #[test]
    fn real_encoder_endpoints_come_before_a_processed_axis() {
        let mut v = View::default();
        v.config = serde_json::from_str(
            r#"{"revision":2,"version":"3.3.0","layout":1,"levers":[
            {"source":10,"low":0,"high":0,"brake":1},{"source":6,"low":4500,"high":500,"brake":0}]}"#,
        )
        .ok();
        v.live = serde_json::from_str(
            r#"{"revision":2,"lampSupply":true,"levers":[{"raw":0,"status":0},{"raw":3500,"status":1}]}"#,
        )
        .ok();
        v.controller.axes = vec![0, 0];
        assert_eq!(levers(&v), [Some(1), Some(0)]);
        assert_eq!(position(&v, 1), Some(0.25));
        assert_eq!(position(&v, 0), None);
    }

    #[test]
    fn lamp_commands_override_the_game_and_a_gauge_keeps_its_value() {
        let p: ControllerProfile =
            serde_json::from_str(include_str!("../../../profiles/impuls2-desk.json")).unwrap();
        let mut s = SimulatorState {
            gauges: Default::default(),
            lamps: Default::default(),
            timestamp: 1,
        };
        s.gauges.insert(p.gauges[0].mqtt_topic.clone(), 3.8);
        s.lamps.insert(p.leds[0].mqtt_topic.clone(), true);
        assert!(
            dashboard(Some(&p), Some(&s), None)
                .lights
                .iter()
                .any(|l| l.0 == 6)
        );
        let d = dashboard(Some(&p), Some(&s), Some(1 << 63));
        assert_eq!(d.lights.iter().map(|l| l.0).collect::<Vec<_>>(), [63]);
        assert!(d.lamps[0].on);
        let g = &d.gauges[0];
        assert_eq!(
            (g.value.as_str(), g.part, g.color),
            ("3.8 bar", crate::number::narrow(3.8 / 6.0), color("red"))
        );
        assert!(dashboard(Some(&p), None, None).lights.is_empty());
        assert_eq!(dashboard(Some(&p), None, None).gauges[0].value, "—");
    }
}
