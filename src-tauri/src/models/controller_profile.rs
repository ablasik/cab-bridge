use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    AxisMapping, ButtonFunction, ButtonGroup, ButtonMapping, DashboardGauge, DrivingStateConfig,
    LedMapping, ScreenControl,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerProfile {
    pub name: String,
    /// Language of the names below.
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_simulator")]
    pub simulator: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub locomotive: String,
    #[serde(default)]
    pub axes: Vec<AxisMapping>,
    #[serde(default)]
    pub buttons: Vec<ButtonMapping>,
    /// Functions of the vehicle that no button has at the moment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub functions: Vec<ButtonFunction>,
    #[serde(default)]
    pub leds: Vec<LedMapping>,
    #[serde(default)]
    pub gauges: Vec<DashboardGauge>,
    /// Rarely used functions, operated from the controller's screen.
    #[serde(default)]
    pub screen_controls: Vec<ScreenControl>,
    #[serde(default)]
    pub button_groups: Vec<ButtonGroup>,
    #[serde(default)]
    pub driving_state: DrivingStateConfig,
    /// Other languages: language -> name in this profile -> translation.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub translations: BTreeMap<String, BTreeMap<String, String>>,
}

impl ControllerProfile {
    /// The functions on the controller's screen, in the order of their slots.
    pub fn visible_controls(&self) -> impl Iterator<Item = &ScreenControl> {
        self.screen_controls.iter().filter(|c| !c.hidden)
    }

    /// The same profile with its names in `language`. The old names become a translation, so
    /// nothing is lost when the result is edited and saved. Untranslated names stay.
    pub fn localized(mut self, language: &str) -> Self {
        if self.language == language {
            return self;
        }
        let Some(names) = self.translations.remove(language) else {
            return self;
        };
        let mut back = BTreeMap::new();
        for label in self.labels_mut() {
            if let Some(translated) = names.get(label) {
                back.insert(
                    translated.clone(),
                    std::mem::replace(label, translated.clone()),
                );
            }
        }
        for other in self.translations.values_mut() {
            let old = std::mem::take(other);
            let renamed = old.into_iter();
            *other = renamed
                .map(|(name, text)| (names.get(&name).cloned().unwrap_or(name), text))
                .collect();
        }
        let old = std::mem::replace(&mut self.language, language.to_string());
        self.translations.insert(old, back);
        self
    }

    /// Everything a person reads.
    fn labels_mut(&mut self) -> Vec<&mut String> {
        let mut labels = vec![&mut self.description];
        for axis in &mut self.axes {
            labels.push(&mut axis.name);
            labels.extend(&mut axis.step_labels);
        }
        labels.extend(self.buttons.iter_mut().map(|b| &mut b.name));
        labels.extend(self.functions.iter_mut().map(|f| &mut f.name));
        labels.extend(self.leds.iter_mut().map(|l| &mut l.name));
        labels.extend(self.gauges.iter_mut().map(|g| &mut g.name));
        labels.extend(self.button_groups.iter_mut().map(|g| &mut g.label));
        let flow = &mut self.driving_state.energy_flow;
        labels.extend(flow.iter_mut().map(|n| &mut n.label));
        for control in &mut self.screen_controls {
            labels.push(&mut control.label);
            labels.extend(control.options.iter_mut().map(|o| &mut o.label));
        }
        labels
    }
}

fn default_language() -> String {
    "en".to_string()
}

fn default_version() -> String {
    "1.0".to_string()
}
fn default_simulator() -> String {
    "SimRail".to_string()
}

/// Lightweight summary for profile list commands.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSummary {
    pub name: String,
    pub locomotive: String,
    pub simulator: String,
    pub description: String,
    /// Display types of each axis (e.g. ["kombihebel", "stepped", "linear"]).
    pub axis_display_types: Vec<String>,
    /// Manipulator types of each axis (e.g. ["universal", "kombihebel", "stepped"]).
    #[serde(default)]
    pub axis_manipulator_types: Vec<String>,
    /// The user's copy of a bundled profile. Updates of the app do not reach it.
    #[serde(default)]
    pub changed: bool,
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const BUNDLED: [&str; 14] = [
        include_str!("../../../profiles/impuls2.json"),
        include_str!("../../../profiles/impuls2-desk.json"),
        include_str!("../../../profiles/eu07-basic.json"),
        include_str!("../../../profiles/_template.json"),
        include_str!("../../../profiles/br285-desk.json"),
        include_str!("../../../profiles/cd163-desk.json"),
        include_str!("../../../profiles/dragon2-desk.json"),
        include_str!("../../../profiles/ed250-desk.json"),
        include_str!("../../../profiles/elf-desk.json"),
        include_str!("../../../profiles/en57-desk.json"),
        include_str!("../../../profiles/ep08-desk.json"),
        include_str!("../../../profiles/et22-desk.json"),
        include_str!("../../../profiles/eu07-desk.json"),
        include_str!("../../../profiles/traxx-e186-desk.json"),
    ];

    fn names(profile: &ControllerProfile) -> Vec<String> {
        let mut copy = profile.clone();
        copy.labels_mut().into_iter().map(|l| l.clone()).collect()
    }

    #[test]
    fn bundled_profiles_are_fully_translated_and_fit_the_screen() {
        for json in BUNDLED {
            let english: ControllerProfile = serde_json::from_str(json).unwrap();
            let polish = &english.translations["pl"];
            for name in names(&english).iter().filter(|n| !n.is_empty()) {
                assert!(polish.contains_key(name), "{}: {name}", english.name);
            }
            for p in [english.clone(), english.clone().localized("pl")] {
                let fits = |text: &String, limit| {
                    assert!(text.chars().count() <= limit, "{}: {text}", p.name);
                };
                p.gauges.iter().take(3).for_each(|g| fits(&g.name, 14));
                p.leds.iter().take(8).for_each(|l| fits(&l.name, 12));
                for control in &p.screen_controls {
                    fits(&control.label, 16);
                    control.options.iter().for_each(|o| fits(&o.label, 8));
                }
            }
        }
    }

    #[test]
    fn switching_the_language_back_restores_every_name() {
        for json in BUNDLED {
            let english: ControllerProfile = serde_json::from_str(json).unwrap();
            let polish = english.clone().localized("pl");
            assert_eq!(polish.language, "pl");
            assert_ne!(names(&polish), names(&english));
            assert_eq!(names(&polish.localized("en")), names(&english));
        }
    }

    #[test]
    fn a_name_edited_in_one_language_is_kept() {
        let english: ControllerProfile = serde_json::from_str(BUNDLED[0]).unwrap();
        let mut polish = english.clone().localized("pl");
        polish.buttons[0].name = "Mój przycisk".into();
        let back = polish.localized("en");
        assert_eq!(back.buttons[0].name, "Mój przycisk");
        assert_eq!(back.buttons[1].name, english.buttons[1].name);
        assert_eq!(back.clone().localized("de").language, "en");
    }
}
