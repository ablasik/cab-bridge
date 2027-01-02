use std::collections::{HashMap, HashSet};

use crate::error::{Doubt, Fault, Item};
use crate::models::{
    AxisMapping, ButtonMapping, ControlType, ControllerProfile, DashboardGauge, LedMapping,
    MAX_AXES, MAX_BUTTONS, ManipulatorType, ReportedLever,
};
use crate::models::{same_value, to_game};
use crate::serial::menu::MAX_CONTROLS;

#[derive(Debug, Clone, Default)]
pub struct ValidationResult {
    pub errors: Vec<Fault>,
    pub warnings: Vec<Doubt>,
}

/// A desk has room for this many lamps.
const MAX_LEDS: usize = 24;
/// What the screen of the desk shows (crates/firmware/src/telemetry.rs).
const MAX_LABEL: usize = 16;
const MAX_VALUE: usize = 8;

pub fn validate(profile: &ControllerProfile) -> ValidationResult {
    let mut found = ValidationResult::default();
    found.whole(profile);
    found.axes(&profile.axes);
    found.buttons(&profile.buttons);
    found.leds(&profile.leds);
    found.gauges(&profile.gauges);
    found.screen_controls(profile);
    found.topics(profile);
    found
}

impl ValidationResult {
    fn error(&mut self, fault: Fault) {
        self.errors.push(fault);
    }

    fn warning(&mut self, doubt: Doubt) {
        self.warnings.push(doubt);
    }

    fn whole(&mut self, profile: &ControllerProfile) {
        if profile.name.is_empty() {
            self.error(Fault::NoName);
        }
        if profile.locomotive.is_empty() {
            self.error(Fault::NoLocomotive);
        }
        if profile.axes.is_empty() && profile.buttons.is_empty() {
            self.error(Fault::Empty);
        }
        for (item, found, most) in [
            (Item::Axis, profile.axes.len(), MAX_AXES),
            (Item::Button, profile.buttons.len(), MAX_BUTTONS),
            (Item::Led, profile.leds.len(), MAX_LEDS),
        ] {
            if found > most {
                self.error(Fault::TooMany { item, most, found });
            }
        }
    }

    fn axes(&mut self, axes: &[AxisMapping]) {
        if !axes.is_empty() && axes.iter().all(|a| a.power_off().is_none()) {
            self.warning(Doubt::NoDrive);
        }
        let (mut indexes, mut topics) = (HashSet::new(), HashSet::new());
        for axis in axes {
            let (name, index, topic) = (&axis.name, axis.index, &axis.mqtt_topic);
            if !topic.is_empty() && !topics.insert(topic) {
                self.error(Fault::SameTopic(topic.clone()));
            }
            if !indexes.insert(index) {
                self.error(Fault::SameIndex {
                    item: Item::Axis,
                    index,
                });
            }
            if name.is_empty() {
                self.error(Fault::Unnamed {
                    item: Item::Axis,
                    number: index.into(),
                });
            }
            if usize::from(index) >= MAX_AXES {
                self.error(Fault::HighIndex {
                    item: Item::Axis,
                    name: name.clone(),
                    most: MAX_AXES,
                });
            }
            // A labelled lever counts its positions, another one has a value.
            let (from, to) = if axis.is_labelled() {
                (0.0, axis.step_labels.len() as f64 - 1.0)
            } else {
                (axis.output_min, axis.output_max)
            };
            let travel = from.min(to)..=from.max(to);
            if axis.neutral.is_some_and(|n| !travel.contains(&n)) {
                self.error(Fault::NeutralOutside(name.clone()));
            }
            // Without a neutral of its own, or from the game, the power waits until the lever gives 0.
            let told = axis.reported.as_ref().is_some_and(|r| r.neutral.is_some());
            let zero = axis.neutral.is_some() || axis.off_below.is_some() || told;
            if !zero && axis.power_off().is_some_and(|off| !travel.contains(&off)) {
                self.error(Fault::NeverZero(name.clone()));
            }
            if axis.drives() && axis.power_off().is_none() {
                self.error(Fault::NoZero(name.clone()));
            }
            // A lever that rests in the middle would drive off.
            let middle = to_game(axis.output_value(0.5));
            if !zero && axis.has_power(middle) {
                self.warning(Doubt::PowerInTheMiddle(name.clone()));
            }
            if !axis.step_values.is_empty() && axis.step_values.len() != axis.step_labels.len() {
                self.error(Fault::StepValues(name.clone()));
            }
            // Without values of its own a position counts up from the minimum.
            if axis.is_labelled()
                && axis.step_values.is_empty()
                && axis.output_min > axis.output_max
            {
                self.error(Fault::NoSpan(name.clone()));
            }
            if axis.manipulator_type == ManipulatorType::Stepped && axis.step_labels.is_empty() {
                self.warning(Doubt::NoStepLabels(name.clone()));
            }
        }
    }

    fn buttons(&mut self, buttons: &[ButtonMapping]) {
        let mut indexes = HashSet::new();
        for button in buttons {
            let (name, index) = (&button.name, button.index);
            if !indexes.insert(index) {
                self.error(Fault::SameIndex {
                    item: Item::Button,
                    index,
                });
            }
            if name.is_empty() {
                self.error(Fault::Unnamed {
                    item: Item::Button,
                    number: index.into(),
                });
            }
            if usize::from(index) >= MAX_BUTTONS {
                self.error(Fault::HighIndex {
                    item: Item::Button,
                    name: name.clone(),
                    most: MAX_BUTTONS,
                });
            }
        }
    }

    fn leds(&mut self, leds: &[LedMapping]) {
        // Lamp state is shared by MQTT topic in the simulator and on the desk.
        let mut thresholds = HashMap::new();
        let mut indexes = HashSet::new();
        for led in leds {
            let (name, index, topic) = (&led.name, led.index, &led.mqtt_topic);
            let other = |old: f64| !same_value(old, led.threshold);
            if !topic.is_empty() && thresholds.insert(topic, led.threshold).is_some_and(other) {
                self.error(Fault::Thresholds(topic.clone()));
            }
            if !indexes.insert(index) {
                self.warning(Doubt::SameLamp(index));
            }
            if name.is_empty() {
                self.error(Fault::Unnamed {
                    item: Item::Led,
                    number: index.into(),
                });
            }
            if usize::from(index) >= MAX_LEDS {
                self.error(Fault::HighIndex {
                    item: Item::Led,
                    name: name.clone(),
                    most: MAX_LEDS,
                });
            }
            if !(0.0..=1.0).contains(&led.threshold) {
                self.error(Fault::Threshold(name.clone()));
            }
            if led.button.is_some_and(|b| usize::from(b) >= MAX_BUTTONS) {
                self.error(Fault::NoSuchButton(name.clone()));
            }
        }
    }

    fn gauges(&mut self, gauges: &[DashboardGauge]) {
        for (i, gauge) in gauges.iter().enumerate() {
            let name = &gauge.name;
            if name.is_empty() {
                self.error(Fault::Unnamed {
                    item: Item::Gauge,
                    number: i + 1,
                });
            }
            if same_value(gauge.min, gauge.max) {
                self.error(Fault::NoSpan(name.clone()));
            }
            if gauge.decimals > 4 {
                self.error(Fault::Decimals(name.clone()));
            }
        }
    }

    fn screen_controls(&mut self, profile: &ControllerProfile) {
        let shown = profile.visible_controls().count();
        if shown > MAX_CONTROLS {
            self.error(Fault::TooMany {
                item: Item::ScreenControl,
                most: MAX_CONTROLS,
                found: shown,
            });
        }
        for (i, control) in profile.screen_controls.iter().enumerate() {
            let label = &control.label;
            if label.is_empty() {
                self.error(Fault::Unnamed {
                    item: Item::ScreenControl,
                    number: i + 1,
                });
            }
            self.fits(label, MAX_LABEL);
            for option in &control.options {
                self.fits(&option.label, MAX_VALUE);
            }
            let (kind, options) = (control.control_type, control.options.len());
            let enough = match kind {
                ControlType::Toggle | ControlType::Momentary => options == 2,
                ControlType::Choice => options >= 2,
            };
            if !enough {
                self.error(Fault::Options {
                    name: label.clone(),
                    kind,
                    options,
                });
            }
            // The screen offers them up to the highest one, from the first.
            if kind == ControlType::Choice
                && control.highest.is_some()
                && !control.options.is_sorted_by(|a, b| a.value <= b.value)
            {
                self.error(Fault::Unordered(label.clone()));
            }
        }
    }

    /// A name on the screen of the desk.
    fn fits(&mut self, name: &str, most: usize) {
        if name.chars().count() > most {
            self.error(Fault::LongName {
                name: name.into(),
                most,
            });
        }
    }

    /// An empty topic is a control without MQTT; a bare field name reaches nothing.
    fn topics(&mut self, profile: &ControllerProfile) {
        let used_by = |control, topic| Used { control, topic };
        let mut topics: Vec<Used> = Vec::new();
        topics.extend(profile.axes.iter().map(|a| used_by(&a.name, &a.mqtt_topic)));
        for axis in &profile.axes {
            let reported = axis.reported.iter().flat_map(ReportedLever::topics);
            topics.extend(reported.map(|topic| used_by(&axis.name, topic)));
        }
        let buttons = profile.buttons.iter();
        topics.extend(buttons.map(|b| used_by(&b.name, &b.mqtt_topic)));
        for button in &profile.buttons {
            let extra = &button.extra;
            let used = [&extra.state_topic, &extra.off_topic];
            let used = used.into_iter().filter(|t| !t.is_empty());
            let more = extra.also.iter().chain(used);
            topics.extend(more.map(|topic| used_by(&button.name, topic)));
        }
        topics.extend(profile.leds.iter().map(|l| used_by(&l.name, &l.mqtt_topic)));
        let gauges = profile.gauges.iter();
        topics.extend(gauges.map(|g| used_by(&g.name, &g.mqtt_topic)));
        let controls = profile.screen_controls.iter();
        topics.extend(controls.map(|c| used_by(&c.label, &c.mqtt_topic)));
        for control in &profile.screen_controls {
            let highest = control.highest.iter();
            topics.extend(highest.map(|topic| used_by(&control.label, topic)));
        }
        for Used { control, topic } in topics {
            if topic.contains(['+', '#']) {
                self.error(Fault::Wildcard(topic.into()));
            }
            if topic.is_empty() {
                self.warning(Doubt::NoTopic(control.into()));
            } else if !topic.contains('/') {
                self.warning(Doubt::BareTopic {
                    name: control.into(),
                    topic: topic.into(),
                });
            }
        }
    }
}

/// A topic and the control that uses it.
struct Used<'a> {
    control: &'a str,
    topic: &'a str,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::controller_profile::tests::BUNDLED;

    #[test]
    fn every_bundled_profile_can_be_saved() {
        for json in BUNDLED {
            let profile: ControllerProfile = serde_json::from_str(json).unwrap();
            let errors = validate(&profile).errors;
            assert!(errors.is_empty(), "{}: {errors:?}", profile.name);
        }
    }

    #[test]
    fn unassigned_axes_and_lamps_with_the_same_threshold_can_coexist() {
        let mut p: ControllerProfile =
            serde_json::from_str(include_str!("../../../../profiles/impuls2-desk.json")).unwrap();
        p.axes[0].mqtt_topic.clear();
        p.axes[1].mqtt_topic.clear();
        p.leds[1].mqtt_topic = p.leds[0].mqtt_topic.clone();
        p.leds[1].threshold = p.leds[0].threshold;
        assert_eq!(validate(&p).errors, []);
    }

    #[test]
    fn a_drive_lever_with_power_in_the_middle_gets_a_warning() {
        let doubts = |neutral, min| {
            let json = include_str!("../../../../profiles/_template.json");
            let mut p: ControllerProfile = serde_json::from_str(json).unwrap();
            assert_eq!(validate(&p).warnings, [], "as the template has it");
            (p.axes[0].neutral, p.axes[0].output_min) = (neutral, min);
            validate(&p).warnings
        };
        let middle = Doubt::PowerInTheMiddle("Throttle".into());
        assert_eq!(doubts(None, 0.0), [middle]);
        assert_eq!(doubts(None, -43.0), []);
        assert_eq!(doubts(Some(0.0), 0.0), []);
        // The game tells where its neutral is, and holds the lever until then.
        let json = include_str!("../../../../profiles/maszyna-eu07-desk.json");
        let mut p: ControllerProfile = serde_json::from_str(json).unwrap();
        p.axes[0].neutral = None;
        assert_eq!(validate(&p).warnings, []);
    }

    #[test]
    fn a_neutral_that_the_game_tells_is_enough() {
        let json = include_str!("../../../../profiles/maszyna-eu07-desk.json");
        let mut p: ControllerProfile = serde_json::from_str(json).unwrap();
        let drive = &mut p.axes[0];
        (drive.output_min, drive.neutral) = (1.0, None);
        drive.step_labels.clear();
        assert_eq!(validate(&p).errors, []);
        p.axes[0].reported = None;
        assert_eq!(
            validate(&p).errors,
            [Fault::NeverZero(p.axes[0].name.clone())]
        );
    }

    #[test]
    fn two_lamps_with_one_index_get_a_warning() {
        let json = include_str!("../../../../profiles/impuls2-desk.json");
        let mut p: ControllerProfile = serde_json::from_str(json).unwrap();
        let before = validate(&p).warnings;
        assert!(!before.contains(&Doubt::SameLamp(p.leds[0].index)));
        p.leds[1].index = p.leds[0].index;
        assert!(
            validate(&p)
                .warnings
                .contains(&Doubt::SameLamp(p.leds[0].index))
        );
    }

    #[test]
    fn each_fault_is_found() {
        type Break = fn(&mut ControllerProfile);
        let faults: [(&str, Break); 20] = [
            ("Locomotive required", |p| p.locomotive.clear()),
            ("Profile must have", |p| {
                p.axes.clear();
                p.buttons.clear();
            }),
            ("Axis 0 needs", |p| p.axes[0].name.clear()),
            ("Button 0 needs", |p| p.buttons[0].name.clear()),
            ("Duplicate index: Axis", |p| {
                p.axes[1].index = p.axes[0].index;
            }),
            ("Duplicate axis topic", |p| {
                p.axes[1].mqtt_topic = p.axes[0].mqtt_topic.clone();
            }),
            ("neutral position outside", |p| {
                p.axes[0].neutral = Some(1.5);
            }),
            ("never reaches 0", |p| p.axes[0].output_min = 0.5),
            // Names for the positions, and none of them is said to be zero.
            ("gives power, so it needs", |p| {
                p.axes[0].step_labels = vec!["-".into(), "0".into(), "+".into()];
            }),
            ("Conflicting LED thresholds", |p| {
                p.leds[1].mqtt_topic = p.leds[0].mqtt_topic.clone();
                p.leds[1].threshold = 0.8;
                p.leds[0].threshold = 0.2;
            }),
            ("Duplicate index: Button", |p| {
                p.buttons[1].index = p.buttons[0].index;
            }),
            ("LED 0 needs", |p| p.leds[0].name.clear()),
            ("needs an index below 24", |p| p.leds[0].index = 24),
            ("threshold", |p| p.leds[0].threshold = 1.5),
            ("does not exist", |p| p.leds[0].button = Some(64)),
            ("minimum below", |p| p.gauges[0].min = p.gauges[0].max),
            ("+ or #", |p| p.leds[0].mqtt_topic = "physics/#".into()),
            ("4 decimals", |p| p.gauges[0].decimals = 5),
            ("longer than 16", |p| {
                p.screen_controls[0].label = "x".repeat(17);
            }),
            ("longer than 8", |p| {
                p.screen_controls[0].options[0].label = "x".repeat(9);
            }),
        ];
        for (message, fault) in faults {
            let json = include_str!("../../../../profiles/impuls2-desk.json");
            let mut profile: ControllerProfile = serde_json::from_str(json).unwrap();
            fault(&mut profile);
            let errors = validate(&profile).errors;
            assert!(
                errors.iter().any(|e| e.to_string().contains(message)),
                "{message}: {errors:?}"
            );
        }
    }

    /// The screen offers the options from the first up to the highest value of the vehicle.
    #[test]
    fn options_up_to_a_highest_value_have_to_go_up() {
        let json = include_str!("../../../../profiles/maszyna-eu07-desk.json");
        let mut p: ControllerProfile = serde_json::from_str(json).unwrap();
        let shunt = |c: &&mut crate::models::ScreenControl| c.highest.is_some();
        let control = p.screen_controls.iter_mut().find(shunt).unwrap();
        control.options.swap(1, 2);
        let name = control.label.clone();
        assert_eq!(validate(&p).errors, [Fault::Unordered(name)]);
        // Without a highest value any order will do.
        for control in &mut p.screen_controls {
            control.highest = None;
        }
        assert_eq!(validate(&p).errors, []);
    }

    /// The spelling the editor took before. An unknown type does not load.
    #[test]
    fn a_button_type_is_known() {
        use crate::models::ButtonType;
        let read = |text: &str| serde_json::from_value::<ButtonType>(text.into()).ok();
        assert_eq!(read("Momentary"), Some(ButtonType::Momentary));
        assert_eq!(read("momentary"), Some(ButtonType::Momentary));
        assert_eq!(read("Foo"), None);
    }

    /// A lamp of an unknown colour still shows.
    #[test]
    fn an_unknown_colour_is_white() {
        use crate::models::LampColor;
        let read = |text: &str| serde_json::from_value::<LampColor>(text.into()).unwrap();
        assert_eq!(
            [read("red"), read("cyan")],
            [LampColor::Red, LampColor::White]
        );
    }
}
