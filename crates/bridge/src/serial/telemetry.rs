//! What the game reports, sent to the controller's screen: the gauges and lamps of the profile.
//! Format: docs/7-software.mdx.
use std::time::{Duration, Instant};

use super::protocol::with_checksum;
use crate::models::{ControllerProfile, MAX_AXES, SimulatorState};

/// What fits on the screen (src-firmware/firmware/telemetry.h).
const MAX_GAUGES: usize = 3;
const MAX_LAMPS: usize = 8;
/// The headlight knob comes after the eight levers.
const KNOB_AXIS: usize = MAX_AXES - 1;
const PERIOD: Duration = Duration::from_millis(100);
/// Unchanged items are repeated: the screen drops what it has not heard for three seconds.
const REFRESH: Duration = Duration::from_secs(1);
/// Pause after a failed write, so a controller that does not read cannot slow down the levers.
const BACKOFF: Duration = Duration::from_secs(5);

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

/// One line per gauge and lamp the game has reported a value for.
/// `own`: lit buttons the desk knows by itself (mqtt::own_lamps).
pub fn lines(profile: &ControllerProfile, state: &SimulatorState, own: Option<u64>) -> Vec<String> {
    let gauges = profile.gauges.iter().take(MAX_GAUGES).enumerate();
    let gauges = gauges.filter_map(|(i, g)| {
        let value = *state.gauges.get(&g.mqtt_topic)?;
        let part = ((value - g.min) / (g.max - g.min)).clamp(0.0, 1.0);
        let zone = g.zones.iter().find(|z| value <= z.hi).or(g.zones.last());
        let severity = match zone.map(|z| z.severity.as_str()) {
            Some("critical") => 2,
            Some("warning") => 1,
            _ => 0,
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
    let first = profile.leds.first();
    let free = if first.is_some_and(|l| l.mqtt_topic.contains("shp")) {
        0
    } else {
        2
    };
    let lamps = (free..MAX_LAMPS).zip(&profile.leds);
    let lamps = lamps.filter_map(|(i, l)| {
        let on = *state.lamps.get(&l.mqtt_topic)?;
        let color = l.color.chars().next().unwrap_or('w');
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
    let axis = profile
        .axes
        .iter()
        .find(|a| usize::from(a.index) == KNOB_AXIS)?;
    (axis.step_labels.len() > 1).then(|| format!("$K,{}", axis.step_labels.len()))
}

/// The chosen position of every labelled lever or switch, such as the light signal.
pub fn positions(profile: &ControllerProfile, axes: &[i32]) -> Vec<String> {
    let labelled = profile.axes.iter().filter(|a| a.step_labels.len() > 1);
    labelled
        .filter_map(|a| {
            let raw = *axes.get(usize::from(a.index))?;
            let position = f64::from(raw) / 16383.0;
            let label = a.compute_display_output(position);
            (raw >= 0).then(|| format!("{}: {}", plain(&a.name), plain(&label)))
        })
        .collect()
}

/// Commas and bars separate fields, and the screen knows ASCII and the Polish letters
/// (src-firmware/firmware/polish.h).
pub fn plain(text: &str) -> String {
    text.chars()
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
    fn a_lamp_never_takes_the_place_of_a_warning() {
        let mut profile = impuls();
        profile.leds.drain(..2);
        let mut s = SimulatorState::default();
        s.lamps.insert(profile.leds[0].mqtt_topic.clone(), true);
        assert!(lines(&profile, &s, None)[0].starts_with("$L,2,1,"));
    }

    #[test]
    fn sends_only_what_the_game_reported() {
        let out = lines(&impuls(), &state(5.0), None);
        assert_eq!(out, ["$G,0,833,0,5.0 bar,Brake Pipe", "$L,0,1,r,SHP"]);
        assert!(lines(&impuls(), &SimulatorState::default(), None).is_empty());
        assert!(lines(&impuls(), &state(1.0), None)[0].contains(",2,1.0 bar,"));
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
        assert!(!sender.due(at(6000)));
    }

    #[test]
    fn names_cannot_break_the_format() {
        assert_eq!(plain("Światła, łuk|č"), "Światła  łuk ?");
    }
}
