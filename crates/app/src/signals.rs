//! Lamps and gauges that the game never reported: one that SimRail renamed would stay dark without a word.

use crate::i18n::Value;
use std::time::Duration;

use dragon_bridge::models::{ControllerProfile, SimulatorState};
use egui::{Id, Ui};

use crate::i18n::format;
use crate::page::Cx;
use crate::widgets::note;

/// The game repeats what it knows right after the connection, so after a minute a lamp is not late any more.
const REPORTED: f64 = 60.0;

/// Their names, each once.
fn unreported(profile: &ControllerProfile, state: &SimulatorState) -> Vec<String> {
    let leds = profile.leds.iter().map(|l| (&l.mqtt_topic, &l.name));
    let gauges = profile.gauges.iter().map(|g| (&g.mqtt_topic, &g.name));
    let mut names: Vec<String> = Vec::new();
    for (topic, name) in leds.chain(gauges) {
        if !topic.is_empty() && !state.gauges.contains_key(topic) && !names.contains(name) {
            names.push(name.clone());
        }
    }
    names
}

#[derive(Clone)]
struct Waiting {
    vehicle: String,
    since: f64,
    pass: u64,
}

/// The hint on the desk page. The minute starts again with another vehicle, a new connection or a new visit.
pub fn show(ui: &mut Ui, cx: &Cx<'_>) {
    let playing = cx.v.game && cx.v.simulator.timestamp > 0;
    let Some(profile) = cx.v.profile.as_ref().filter(|_| playing) else {
        return;
    };
    let id = Id::unique("unreported signals");
    let (now, pass) = (ui.input(|i| i.time), ui.ctx().cumulative_pass_nr());
    let before = ui.data(|d| d.get_temp::<Waiting>(id));
    let since = before
        .filter(|w| w.vehicle == profile.name && pass <= w.pass + 1)
        .map_or(now, |w| w.since);
    let waiting = Waiting {
        vehicle: profile.name.clone(),
        since,
        pass,
    };
    ui.data_mut(|d| d.insert_temp(id, waiting));
    let left = REPORTED - (now - since);
    if left > 0.0 {
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(left));
        return;
    }
    let names = unreported(profile, &cx.v.simulator);
    if names.is_empty() {
        return;
    }
    ui.add_space(8.0);
    note(
        ui,
        format(
            "Not reported by the game so far: {names}. That is right for a vehicle without them. Otherwise SimRail may have renamed them, and these lamps and gauges stay dark.",
            &[Value::new("names", &names.join(", "))],
        ),
    );
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable as _;

    use super::*;
    use crate::page::Page;
    use crate::testing::{Language, window};

    #[test]
    fn names_the_lamps_the_game_never_reported() {
        let lamp = |name: &str, topic: &str| {
            format!(
                r#"{{"index":0,"name":"{name}","mqttTopic":"{topic}","threshold":0.5,"color":"red"}}"#
            )
        };
        let mut profile: ControllerProfile =
            serde_json::from_str(include_str!("../../../profiles/impuls2-desk.json")).unwrap();
        profile.gauges.clear();
        profile.leds = serde_json::from_str(&std::format!(
            "[{},{},{}]",
            lamp("SHP", "shp"),
            lamp("CA", "ca"),
            lamp("No topic", "")
        ))
        .unwrap();
        let mut state = SimulatorState::default();
        state.gauges.insert("ca".into(), 0.0);
        assert_eq!(unreported(&profile, &state), ["SHP"]);
    }

    #[test]
    fn the_hint_comes_after_a_minute() {
        let mut window = window(Language::English, Page::Desk);
        let hint = "Not reported by the game";
        assert!(window.query_by_label_contains(hint).is_none());
        window.input_mut().time = Some(1000.0);
        window.step();
        window.step();
        window.get_by_label_contains(hint);
    }
}
