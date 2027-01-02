//! What the game reports, sent to the controller's screen: the gauges and lamps of the profile.
//! Format: docs/7-software.mdx.
use std::time::{Duration, Instant};

use super::protocol::with_checksum;
use crate::models::{
    ControllerProfile, ControllerState, Game, KNOB_AXIS, LampRole, Language, Severity,
    SimulatorState, place_on_axis,
};

/// What fits on the screen (crates/firmware/src/telemetry.rs).
const MAX_GAUGES: usize = 3;
const MAX_LAMPS: usize = 8;
/// The letters of a text about the game.
const MOST_WAITING: usize = 32;
const PERIOD: Duration = Duration::from_millis(100);
/// Unchanged items are repeated: the screen drops what it has not heard for three seconds.
const REFRESH: Duration = Duration::from_secs(1);
/// Pause after a failed write, so a controller that does not read cannot slow down the levers. Together with `REFRESH`
/// less than the three seconds, so that one failure takes nothing off the screen.
const BACKOFF: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub struct TelemetrySender {
    sent: Vec<String>,
    next: Option<Instant>,
    refreshed: Option<Instant>,
}

impl TelemetrySender {
    pub fn due(&self, now: Instant) -> bool {
        self.next.is_none_or(|t| now >= t)
    }

    /// Bytes to send now: changed lines, or all of them once a second.
    pub fn next(&mut self, lines: Vec<String>, now: Instant) -> String {
        self.next = Some(now + PERIOD);
        let all = self.refreshed.is_none_or(|t| now - t >= REFRESH);
        if all {
            self.refreshed = Some(now);
        }
        let out = lines
            .iter()
            .filter(|line| all || !self.sent.contains(line))
            .map(|line| with_checksum(line))
            .collect();
        self.sent = lines;
        out
    }

    pub fn failed(&mut self, now: Instant) {
        self.next = Some(now + BACKOFF);
        self.sent.clear();
    }
}

/// The title of the first page of the desk.
pub fn vehicle(profile: &ControllerProfile) -> String {
    format!("$V,{}", plain(profile.title()))
}

/// What the desk waits for while the game does not run. Nothing when the file of the game does not say it.
pub fn waiting(game: &Game, language: Language) -> Option<String> {
    let texts = game.texts(language.id())?;
    let [title, help] = [&texts.waiting, &texts.help].map(|text| cut(text, MOST_WAITING));
    (!title.is_empty()).then(|| format!("$H,{title},{help}"))
}

/// One line per gauge and lamp the game has reported a value for.
/// `own`: lit buttons the desk knows by itself (`mqtt::own_lamps`).
pub fn lines(profile: &ControllerProfile, state: &SimulatorState, own: Option<u64>) -> Vec<String> {
    let gauges = profile.gauges.iter().take(MAX_GAUGES).enumerate();
    let gauges = gauges.filter_map(|(i, g)| {
        let value = state.gauges.get(&g.mqtt_topic).copied();
        let value = value.filter(|v| v.is_finite())?;
        let part = ((value - g.min) / (g.max - g.min)).clamp(0.0, 1.0);
        let severity = match g.severity(value) {
            Severity::Critical => 2,
            Severity::Warning => 1,
            Severity::Normal => 0,
        };
        let text = format!("{value:.*} {}", usize::from(g.decimals), g.unit);
        Some(format!(
            "$G,{i},{:.0},{severity},{},{}",
            part * 1000.0,
            plain(&text),
            plain(&g.name)
        ))
    });
    // The screen warns about the first two lamps on every page. They belong to SHP and CA, so they
    // stay free on a vehicle that does not report them.
    let warnings = [LampRole::Shp, LampRole::Alerter].map(|role| {
        let mut all = profile.leds.iter().enumerate();
        all.find(|(_, l)| l.is(role)).map(|(at, _)| at)
    });
    let others = profile.leds.iter().enumerate();
    let others = others.filter(|(at, _)| !warnings.contains(&Some(*at)));
    let lamps = (2..MAX_LAMPS).zip(others.map(|(_, l)| l));
    let first = warnings.iter().enumerate();
    let first = first.filter_map(|(i, at)| Some((i, profile.leds.get((*at)?)?)));
    let lamps = first.chain(lamps);
    let lamps = lamps.filter_map(|(i, l)| {
        let on = *state.lamps.get(&l.mqtt_topic)?;
        let color = l.color.letter();
        Some(format!(
            "$L,{i},{},{color},{}",
            u8::from(on),
            plain(&l.name)
        ))
    });
    gauges
        .chain(lamps)
        .chain(lit_buttons(profile, state, own))
        .collect()
}

/// Buttons whose lamp is lit, as the bits of the button frame. Several lamps can share a button.
fn lit_buttons(
    profile: &ControllerProfile,
    state: &SimulatorState,
    own: Option<u64>,
) -> Option<String> {
    let mut lamps = profile
        .leds
        .iter()
        .filter(|l| l.button.is_some())
        .peekable();
    if lamps.peek().is_none() && own.is_none() {
        return None;
    }
    let lit = lamps.filter(|l| state.lamps.get(&l.mqtt_topic) == Some(&true));
    let mask = lit.filter_map(|l| 1u64.checked_shl(l.button?.into()));
    Some(format!(
        "$B,{:08X}",
        mask.fold(own.unwrap_or(0), |all, bit| all | bit)
    ))
}

/// How many settings the headlight knob of the desk has in this vehicle.
pub fn knob_positions(profile: &ControllerProfile) -> Option<String> {
    let axis = profile.axes.iter().find(|a| a.index == KNOB_AXIS)?;
    (axis.step_labels.len() > 1).then(|| format!("$K,{}", axis.step_labels.len()))
}

/// The chosen position of every labelled lever or switch, such as the light signal.
pub fn positions(profile: &ControllerProfile, controls: &ControllerState) -> Vec<String> {
    let labelled = profile.axes.iter().filter(|a| a.step_labels.len() > 1);
    labelled
        .filter_map(|a| {
            let place = place_on_axis(controls.axis(a.index)?);
            let label = a.compute_display_output(place);
            Some(format!("{}: {}", plain(&a.name), plain(&label)))
        })
        .collect()
}

/// Up to 24 letters for the screen, which shows 16 at most in most places.
pub fn plain(text: &str) -> String {
    cut(text, 24)
}

/// Commas and bars separate fields, and the screen knows ASCII and the Polish letters
/// (crates/firmware/src/text.rs). It drops a line of more than 127 bytes.
fn cut(text: &str, most: usize) -> String {
    text.chars()
        .take(most)
        .map(|c| match c {
            ',' | '|' => ' ',
            ' '..='~' => c,
            _ if "ąćęłńóśźżĄĆĘŁŃÓŚŹŻ".contains(c) => c,
            _ => '?',
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn impuls() -> ControllerProfile {
        serde_json::from_str(include_str!("../../../../profiles/impuls2.json")).unwrap()
    }

    fn state(pipe: f64) -> SimulatorState {
        let mut s = SimulatorState::default();
        let topic = |f: &str| format!("physics_output_impuls/{f}");
        s.gauges.insert(topic("pipe_pressure"), pipe);
        s.lamps.insert(topic("shp"), true);
        s
    }

    #[test]
    fn the_desk_hears_the_name_of_the_vehicle() {
        let mut profile = impuls();
        profile.locomotive = "E186, \"Traxx\" długi, długi, długi".into();
        assert_eq!(vehicle(&profile), "$V,E186  \"Traxx\" długi  dłu");
        profile.locomotive.clear();
        assert_eq!(vehicle(&profile), format!("$V,{}", profile.name));
    }

    #[test]
    fn the_desk_hears_what_it_waits_for() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../profiles/games");
        for file in std::fs::read_dir(folder).unwrap() {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            let game: Game = serde_json::from_str(&text).unwrap();
            for language in [Language::English, Language::Polish] {
                let texts = game.texts(language.id()).unwrap();
                // Nothing is cut off, and the desk takes the line.
                let line = waiting(&game, language).unwrap();
                assert_eq!(line, format!("$H,{},{}", texts.waiting, texts.help));
                assert!(with_checksum(&line).len() <= 128, "{line}");
            }
        }
        assert_eq!(waiting(&Game::default(), Language::English), None);
    }

    #[test]
    fn a_lamp_never_takes_the_place_of_a_warning() {
        let mut profile = impuls();
        profile.leds.drain(..2);
        let mut s = SimulatorState::default();
        s.lamps.insert(profile.leds[0].mqtt_topic.clone(), true);
        assert!(lines(&profile, &s, None)[0].starts_with("$L,2,1,"));

        // Only one of the two is there, or they stand in another order: the buzzer knows them by their number.
        for (order, numbers) in [
            (vec![0, 2], "02"),
            (vec![1, 2], "12"),
            (vec![2, 1, 0], "012"),
        ] {
            let mut own = impuls();
            own.leds = order.iter().map(|i| impuls().leds[*i].clone()).collect();
            let lamps = own.leds.iter().map(|l| (l.mqtt_topic.clone(), true));
            let s = SimulatorState {
                lamps: lamps.collect(),
                ..Default::default()
            };
            let sent = lines(&own, &s, None);
            let sent: String = sent.iter().filter_map(|l| l.chars().nth(3)).collect();
            assert_eq!(sent, numbers);
        }
    }

    #[test]
    fn sends_only_what_the_game_reported() {
        let out = lines(&impuls(), &state(5.0), None);
        assert_eq!(out, ["$G,0,833,0,5.0 bar,Brake Pipe", "$L,0,1,r,SHP"]);
        assert_eq!(lines(&impuls(), &SimulatorState::default(), None).len(), 0);
        assert!(lines(&impuls(), &state(1.0), None)[0].contains(",2,1.0 bar,"));
        for broken in [f64::NAN, f64::INFINITY] {
            assert_eq!(lines(&impuls(), &state(broken), None), ["$L,0,1,r,SHP"]);
        }
    }

    /// The bits and lines the firmware test expects.
    #[test]
    fn desk_buttons_light_up() {
        let json = include_str!("../../../../profiles/impuls2-desk.json");
        let desk: ControllerProfile = serde_json::from_str(json).unwrap();
        let mut s = SimulatorState::default();
        assert_eq!(lines(&desk, &s, None), ["$B,00000000"]);
        for field in [
            "impuls/door_left_allowed",
            "impuls/shp",
            "impuls/alerter_lit",
        ] {
            s.lamps.insert(format!("physics_output_{field}"), true);
        }
        s.lamps
            .insert("physics_output_general/etcs_ack_light".into(), true);
        assert_eq!(lines(&desk, &s, None).last().unwrap(), "$B,00000848");
        let own = lines(&desk, &s, Some(1 << 38));
        assert_eq!(own.last().unwrap(), "$B,4000000848");
        assert_eq!(knob_positions(&desk).unwrap(), "$K,8");
        assert_eq!(knob_positions(&impuls()), None);
    }

    #[test]
    fn repeats_all_once_a_second_and_changes_at_once() {
        let mut sender = TelemetrySender::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        assert_eq!(
            sender
                .next(lines(&impuls(), &state(5.0), None), start)
                .lines()
                .count(),
            2
        );
        assert!(!sender.due(at(50)) && sender.due(at(100)));
        assert_eq!(
            sender.next(lines(&impuls(), &state(5.0), None), at(100)),
            ""
        );
        let changed = sender.next(lines(&impuls(), &state(4.0), None), at(200));
        assert!(changed.starts_with("$G,0,") && changed.lines().count() == 1);
        assert_eq!(
            sender
                .next(lines(&impuls(), &state(4.0), None), at(1000))
                .lines()
                .count(),
            2
        );
        sender.failed(at(1100));
        assert!(!sender.due(at(2500)) && sender.due(at(2600)));
        // It was the refresh that failed: the values are from before it, and the screen keeps them for three seconds.
        let longest = REFRESH + PERIOD + BACKOFF + PERIOD;
        assert!(longest < Duration::from_secs(3), "{longest:?}");
    }

    #[test]
    fn names_cannot_break_the_format() {
        assert_eq!(plain("Światła, łuk|č"), "Światła  łuk ?");
        assert_eq!(plain(&"ł".repeat(200)).chars().count(), 24);
    }
}
