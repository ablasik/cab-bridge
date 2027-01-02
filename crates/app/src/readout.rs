//! What a lever says in the game, and which lever does what.

use crate::i18n::Language;
use cab_bridge::models::{AXIS_CENTER, AxisMapping, ControllerProfile, place_on_axis};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Readout {
    /// A name or a number, as it is shown.
    pub value: Option<String>,
    /// A word of the app, not translated yet. So is `detail`.
    pub word: Option<&'static str>,
    pub detail: Option<&'static str>,
    /// For a lever that stops at each of its positions.
    pub step: Option<Step>,
}

/// One of the positions of a lever.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    /// Counted from 0.
    pub at: usize,
    pub count: usize,
}

/// `raw` is 0 to [`cab_bridge::models::AXIS_MAX`], or -1 without a calibrated lever.
pub fn read_lever(
    axis: Option<&AxisMapping>,
    raw: i32,
    emergency: bool,
    lang: Language,
) -> Readout {
    let only = Readout::default;
    if raw < 0 {
        return Readout {
            detail: Some(/* tr */ "Not calibrated"),
            ..only()
        };
    }
    if emergency {
        return Readout {
            word: Some(/* tr */ "Emergency"),
            detail: Some(/* tr */ "Emergency braking"),
            ..only()
        };
    }
    let part = place_on_axis(raw);
    if let Some(a) = axis.filter(|a| a.is_labelled()) {
        let at = a.step(part);
        return Readout {
            value: a.step_labels.get(at).cloned(),
            step: Some(Step {
                at,
                count: a.step_labels.len(),
            }),
            ..only()
        };
    }
    // Only a lever that also brakes has a middle.
    let from_its_end =
        |a: &&AxisMapping| a.output_min >= 0.0 && a.neutral.is_none_or(|n| n <= a.output_min);
    let Some(a) = axis.filter(|a| from_its_end(a) || a.off_below.is_some()) else {
        let off = (raw - AXIS_CENTER).abs();
        let percent = round(f64::from(off) / f64::from(AXIS_CENTER) * 100.0);
        let detail = if off <= 1 {
            /* tr */
            "Neutral"
        } else if raw > AXIS_CENTER {
            /* tr */
            "Driving"
        } else {
            /* tr */
            "Braking"
        };
        return Readout {
            value: Some(format!("{percent} %")),
            detail: Some(detail),
            ..only()
        };
    };
    Readout {
        value: Some(decimal(a.compute_display_output(part), lang)),
        ..only()
    }
}

/// Rounds half up.
fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// A number written the way the language writes it.
pub fn decimal(number: String, lang: Language) -> String {
    if lang == Language::Polish {
        number.replace('.', ",")
    } else {
        number
    }
}

/// A number with its decimals, in the language of the window.
pub fn fixed(value: f64, decimals: usize) -> String {
    decimal(format!("{value:.decimals$}"), crate::i18n::language())
}

/// Two levers swap what they do, so no function gets lost and none exists twice.
pub fn assign_lever(profile: &mut ControllerProfile, lever: u8, from: u8) {
    for a in &mut profile.axes {
        if a.index == from {
            a.index = lever;
        } else if a.index == lever {
            a.index = from;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn impuls() -> ControllerProfile {
        serde_json::from_str(include_str!("../../../profiles/impuls2-desk.json")).unwrap()
    }

    #[test]
    fn a_lever_without_a_profile_brakes_and_drives_from_the_middle() {
        let said = |raw| {
            let r = read_lever(None, raw, false, Language::English);
            (r.value.unwrap_or_default(), r.detail.unwrap_or_default())
        };
        assert_eq!(said(8192), ("0 %".into(), "Neutral"));
        assert_eq!(said(16383), ("100 %".into(), "Driving"));
        assert_eq!(said(0), ("100 %".into(), "Braking"));
        assert_eq!(said(-1), (String::new(), "Not calibrated"));
    }

    /// Also where it rests, half a step beside the middle.
    #[test]
    fn a_lever_shows_what_the_game_gets() {
        let mut profile = impuls();
        let a = &mut profile.axes[0];
        for (neutral, max, steps) in [(None, 43.0, 43), (Some(2.6), 10.0, 10), (None, 1.0, 4)] {
            // One with its neutral higher up also brakes, and shows how far it is from there.
            a.output_min = neutral.unwrap_or(0.0);
            (a.output_max, a.steps, a.neutral) = (max, steps, neutral);
            for raw in [0, 4096, 8191, 8192, 12_287, 16_383] {
                let shown = read_lever(Some(a), raw, false, Language::English).value;
                let sent = a.output_value(place_on_axis(raw));
                assert_eq!(shown.unwrap(), sent.to_string(), "{max} at {raw}");
            }
        }
    }

    #[test]
    fn a_position_has_the_name_that_the_desk_shows() {
        let mut profile = impuls();
        let brake = &mut profile.axes[1];
        for raw in [0, 4096, 8191, 8192, 16_383] {
            let shown = read_lever(Some(brake), raw, false, Language::English).value;
            let desk = brake.compute_display_output(place_on_axis(raw));
            assert_eq!(shown, Some(desk), "{raw}");
        }
        // One name is not a name for each position.
        brake.step_labels.truncate(1);
        (brake.output_min, brake.output_max, brake.steps) = (0.0, 8.0, 8);
        let shown = read_lever(Some(brake), 16_383, false, Language::English).value;
        assert_eq!(shown.as_deref(), Some("8"));
    }

    #[test]
    fn a_brake_lever_shows_where_its_emergency_brake_begins() {
        let unit = include_str!("../../../profiles/maszyna-unit-desk.json");
        let mut unit: ControllerProfile = serde_json::from_str(unit).unwrap();
        let brake = &mut unit.axes[1];
        (brake.output_min, brake.service_end) = (0.2, Some(0.8));
        for (place, shown) in [(0.2, "0.2"), (0.89, "0.8"), (0.9, "1.0")] {
            let raw = cab_bridge::models::axis_at(place);
            let r = read_lever(Some(brake), raw, false, Language::English);
            assert_eq!(r.value.as_deref(), Some(shown), "{place}");
        }
    }

    #[test]
    fn assigning_swaps_two_levers() {
        let mut profile = impuls();
        let before: Vec<u8> = profile.axes.iter().map(|a| a.index).collect();
        assign_lever(&mut profile, 0, 1);
        let after: Vec<u8> = profile.axes.iter().map(|a| a.index).collect();
        let swapped: Vec<u8> = before
            .iter()
            .map(|i| match i {
                0 => 1,
                1 => 0,
                i => *i,
            })
            .collect();
        assert_eq!(after, swapped);
    }
}
