//! What a lever says in the game, and which lever does what.

use crate::i18n::Language;
use crate::number::index;
use dragon_bridge::models::{AXIS_CENTER, AxisMapping, ControllerProfile, place_on_axis};

use crate::lever::travel;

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

/// `raw` is 0 to [`dragon_bridge::models::AXIS_MAX`], or -1 without a calibrated lever.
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
        let last = a.step_labels.len() - 1;
        let at = index(round(travel(a.neutral, part, 0.0, last as f64)));
        let at = at.min(last);
        return Readout {
            value: a.step_labels.get(at).cloned(),
            step: Some(Step {
                at,
                count: last + 1,
            }),
            ..only()
        };
    }
    // Only a lever that also brakes has a middle.
    let Some(a) = axis.filter(|a| a.output_min >= 0.0 || a.off_below.is_some()) else {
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
    let output = match a.off_below {
        None => travel(a.neutral, part, a.output_min, a.output_max),
        Some(_) if raw <= AXIS_CENTER => a.output_min,
        Some(zero) => zero + (part - 0.5) * 2.0 * (a.output_max - zero),
    };
    let value = if a.steps > 0 {
        format!("{}", round(output))
    } else {
        decimal(format!("{output:.1}"), lang)
    };
    Readout {
        value: Some(value),
        ..only()
    }
}

/// Half goes up, as it did in the old app.
fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// A number in the way of the language.
pub fn decimal(number: String, lang: Language) -> String {
    if lang == Language::Polish {
        number.replace('.', ",")
    } else {
        number
    }
}

/// The picture that fits a position.
pub fn frame_at(raw: i32, frames: usize) -> usize {
    let raw = if raw < 0 { AXIS_CENTER } else { raw };
    let at = index(round(place_on_axis(raw) * (frames - 1) as f64));
    at.min(frames - 1)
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
        assert_eq!(frame_at(-1, 17), 8);
        assert_eq!(frame_at(16383, 6), 5);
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
