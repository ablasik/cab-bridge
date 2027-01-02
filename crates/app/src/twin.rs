//! From the readings of the desk to the pose of its 3D model.

use cab_bridge::models::{
    AXIS_CENTER, AXIS_MAX, ControllerProfile, DashboardGauge, KNOB_AXIS, LampColor, MAX_AXES,
    Severity, SimulatorState, same_value,
};
use cab_bridge_scene::{Light, Pose, Rgb, Side};
use cab_bridge_ui::rgb;
use egui::Color32;

use cab_bridge_firmware::config::Theme;

use crate::controller::{LeverStatus, Live, Source};
use crate::lever::TRAVEL;
use crate::live::View;

/// Buttons with a lamp, from the top left.
pub const RINGS: [u8; 18] = [
    3, 4, 5, 8, 10, 7, 6, 11, 60, 61, 62, 63, 2, 1, 0, 38, 37, 36,
];

pub fn color(of: LampColor) -> Color32 {
    match of {
        LampColor::Red => rgb(0xff_41_4a),
        LampColor::Orange => rgb(0xff_98_22),
        LampColor::Yellow => rgb(0xff_da_35),
        LampColor::Green => rgb(0x50_ef_91),
        LampColor::Blue => rgb(0x49_b8_ff),
        LampColor::White => Color32::WHITE,
    }
}

/// The 3D picture knows nothing of egui and has a colour of its own.
pub fn scene_color(color: Color32) -> Rgb {
    let [r, g, b, _] = color.to_array();
    Rgb { r, g, b }
}

/// The ring of a button, glowing.
pub fn light(button: u8, color: Color32) -> Light {
    let color = scene_color(color);
    Light { button, color }
}

/// Whether to draw the modular desk. Any other controller has three levers and its own buttons.
pub fn is_desk(v: &View) -> bool {
    match &v.profile {
        _ if v.port.is_some() => v.controller.axes.len() == MAX_AXES,
        // Old vehicles leave the headlight knob free, but only this desk has a screen with functions.
        Some(p) => !p.screen_controls.is_empty() || p.axes.iter().any(|a| a.index == KNOB_AXIS),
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

/// The numbers of the levers on the controller, by [`Side`].
pub fn levers(v: &View) -> [Option<usize>; 2] {
    let Some(config) = &v.config else {
        return [Some(0), Some(1)];
    };
    let find = |source| config.levers.iter().position(|l| l.source == source);
    // Each side has room for two modules.
    [0, 4].map(|first| find(Source::Module(first)).or_else(|| find(Source::Module(first + 1))))
}

pub fn lever(v: &View, side: Side) -> Option<usize> {
    side.of(levers(v))
}

/// The colours of the screen of the desk.
pub fn theme(v: &View) -> Theme {
    match v.config.as_ref().map(|c| c.theme) {
        Some(1) => Theme::Light,
        _ => Theme::Dark,
    }
}

/// Where a lever stands from 0 to 1, or None without a usable reading.
pub fn position(v: &View, index: usize) -> Option<f32> {
    let lever = v.config.as_ref().and_then(|c| c.levers.get(index));
    if let (Some(lever), Some(config), Some(live)) = (lever, &v.config, &v.live)
        && live.revision == config.revision
        && let Some(reading) = live.levers.get(index)
    {
        if reading.status != LeverStatus::Ready {
            return None;
        }
        if lever.high != lever.low {
            let part = (reading.raw - lever.low) as f32 / (lever.high - lever.low) as f32;
            return Some(part.clamp(0.0, 1.0));
        }
    }
    let raw = *v.controller.axes.get(index)? as f32;
    let part = if lever.is_some_and(super::controller::Lever::cruise_from_stop) {
        // Up to the middle is OFF, the rest is the travel.
        let first = (AXIS_CENTER + 1) as f32;
        (raw - first).max(0.0) / (AXIS_MAX as f32 - first)
    } else {
        raw / AXIS_MAX as f32
    };
    (raw >= 0.0).then_some(part.clamp(0.0, 1.0))
}

/// The scale plates of the vehicle beside the levers, by [`Side`].
fn plates(v: &View) -> [Option<String>; 2] {
    levers(v).map(|lever| {
        let axes = &v.profile.as_ref()?.axes;
        let axis = axes.iter().find(|a| Some(usize::from(a.index)) == lever)?;
        axis.plate.clone()
    })
}

/// The desk as it stands. Nobody knows where the levers and buttons of a silent one are.
pub fn pose(v: &View) -> Pose {
    let heard = v.port.is_none() || v.receiving();
    let angle = |side, way: f32| {
        let part = lever(v, side).filter(|_| heard);
        let part = part.and_then(|i| position(v, i));
        part.map_or(0.0, |p| way * (p - 0.5) * TRAVEL)
    };
    let live = v.live.as_ref();
    let push = live.filter(|_| heard).map_or(0, |l| l.knob_push);
    Pose {
        levers: [angle(Side::Drive, -1.0), angle(Side::Brake, 1.0)],
        turns: live.map_or([0; 2], |l| [l.light_turn, l.menu_turn]),
        knobs_pressed: [push & 1 != 0, push & 2 != 0],
        pressed: if heard { pressed(v) } else { Vec::new() },
        lights: dashboard_of(v).lights,
        plates: plates(v),
    }
}

/// The pressed buttons with a lamp.
pub fn pressed(v: &View) -> Vec<u8> {
    let mut all = RINGS.to_vec();
    all.retain(|b| v.controller.is_button_pressed(*b));
    all
}

/// A gauge as it is drawn: its value as text and how full its bar is.
#[derive(Clone, Debug, PartialEq)]
pub struct Gauge {
    pub name: String,
    pub value: String,
    pub part: f32,
    pub severity: Severity,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dashboard {
    pub lights: Vec<Light>,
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
                .map(|l| color(l.color));
            let color = match mask {
                Some(mask) if mask >> button & 1 == 0 => return None,
                Some(_) => lit.unwrap_or(Color32::WHITE),
                None => lit?,
            };
            Some(light(button, color))
        })
        .collect();
    let gauges = profile
        .map_or(&[][..], |p| &p.gauges)
        .iter()
        .take(3)
        .map(|g| gauge(g, sim.and_then(|s| s.gauges.get(&g.mqtt_topic).copied())))
        .collect();
    Dashboard { lights, gauges }
}

fn gauge(g: &DashboardGauge, value: Option<f64>) -> Gauge {
    let name = g.name.clone();
    let Some(v) = value.filter(|v| v.is_finite()) else {
        return Gauge {
            name,
            value: "—".into(),
            part: 0.0,
            severity: Severity::Normal,
        };
    };
    // From max to min it runs the other way, as in the line for the desk.
    let part = if same_value(g.min, g.max) {
        0.0
    } else {
        ((v - g.min) / (g.max - g.min)).clamp(0.0, 1.0)
    };
    Gauge {
        name,
        value: format!("{v:.*} {}", usize::from(g.decimals), g.unit),
        part: crate::number::narrow(part),
        severity: g.severity(v),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_vehicle_of_the_modular_desk_shows_it() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../profiles");
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            // The games are in a folder among them.
            if path.is_dir() {
                continue;
            }
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            let v = View {
                profile: Some(serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap()),
                ..View::default()
            };
            assert_eq!(is_desk(&v), name.ends_with("-desk"), "{name}");
        }
    }

    #[test]
    fn the_plates_follow_the_vehicle_and_the_place_of_the_levers() {
        let mut v = View::default();
        assert_eq!(pose(&v).plates, [None, None]);
        let dragon = include_str!("../../../profiles/dragon2-desk.json");
        v.profile = serde_json::from_str(dragon).ok();
        assert_eq!(pose(&v).plates, [Some("N2".into()), Some("N10".into())]);
    }

    #[test]
    fn the_levers_lean_by_their_raw_values_without_a_calibration() {
        let mut v = View::default();
        v.controller.axes = vec![16383, 0, -1];
        assert_eq!(pose(&v).levers, [-44.3, -44.3]);
        assert_eq!(position(&v, 2), None);
    }

    #[test]
    fn the_desk_decides_which_lamps_glow() {
        let mut v = View {
            profile: serde_json::from_str(include_str!("../../../profiles/impuls2-desk.json")).ok(),
            ..View::default()
        };
        let leds = &v.profile.as_ref().unwrap().leds;
        let led = leds
            .iter()
            .find(|l| l.button.is_some_and(|b| RINGS.contains(&b)))
            .unwrap()
            .clone();
        v.simulator.lamps.insert(led.mqtt_topic, true);
        (v.simulator.timestamp, v.game) = (1, true);
        let button = led.button.unwrap();
        assert_eq!(pose(&v).lights, [light(button, color(led.color))]);
        v.live =
            serde_json::from_str(r#"{"levers":[],"lampSupply":true,"lights":"8000000000000000"}"#)
                .ok();
        assert_eq!(pose(&v).lights, [light(63, Color32::WHITE)]);
    }

    #[test]
    fn real_encoder_endpoints_come_before_a_processed_axis() {
        let mut v = View {
            config: serde_json::from_str(
            r#"{"revision":2,"version":"3.3.0","layout":1,"levers":[
            {"source":10,"low":0,"high":0,"brake":1},{"source":6,"low":4500,"high":500,"brake":0}]}"#,
        )
        .ok(),
            ..View::default()
        };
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
            gauges: std::collections::HashMap::default(),
            lamps: std::collections::HashMap::default(),
            timestamp: 1,
        };
        s.gauges.insert(p.gauges[0].mqtt_topic.clone(), 3.8);
        s.lamps.insert(p.leds[0].mqtt_topic.clone(), true);
        assert!(
            dashboard(Some(&p), Some(&s), None)
                .lights
                .iter()
                .any(|l| l.button == 6)
        );
        let d = dashboard(Some(&p), Some(&s), Some(1 << 63));
        assert_eq!(d.lights.iter().map(|l| l.button).collect::<Vec<_>>(), [63]);
        let g = &d.gauges[0];
        assert_eq!(
            (g.value.as_str(), g.part, g.severity),
            (
                "3.8 bar",
                crate::number::narrow(3.8 / 6.0),
                Severity::Critical
            )
        );
        assert_eq!(
            dashboard(Some(&p), None, None).lights,
            [] as [cab_bridge_scene::Light; 0]
        );
        assert_eq!(dashboard(Some(&p), None, None).gauges[0].value, "—");
    }

    #[test]
    fn a_gauge_from_high_to_low_runs_the_other_way() {
        let json = include_str!("../../../profiles/impuls2-desk.json");
        let mut g = serde_json::from_str::<ControllerProfile>(json)
            .unwrap()
            .gauges
            .remove(0);
        for (min, max, part) in [(0.0, 4.0, 0.25), (4.0, 0.0, 0.75), (4.0, 4.0, 0.0)] {
            (g.min, g.max) = (min, max);
            assert_eq!(gauge(&g, Some(1.0)).part, part);
        }
    }
}
