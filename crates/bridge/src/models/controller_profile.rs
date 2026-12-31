use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    AxisMapping, ButtonFunction, ButtonMapping, ControlRole, DashboardGauge, LedMapping, SIMRAIL,
    ScreenControl, to_game,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerProfile {
    pub name: String,
    /// The id of its game.
    #[serde(default = "simrail", skip_serializing_if = "is_simrail")]
    pub game: String,
    /// Language of the names below.
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_version")]
    pub version: String,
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
    /// Other languages: language -> name in this profile -> translation.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub translations: BTreeMap<String, BTreeMap<String, String>>,
}

impl ControllerProfile {
    /// What a person calls the vehicle.
    pub fn title(&self) -> &str {
        title(&self.locomotive, &self.name)
    }

    /// The functions on the controller's screen, in the order of their slots.
    pub fn visible_controls(&self) -> impl Iterator<Item = &ScreenControl> {
        self.screen_controls.iter().filter(|c| !c.hidden)
    }

    /// What to send on this topic to take the power away. None where nothing gives power. A lever decides for its topic, without
    /// one the values of the cruise control do.
    pub fn power_off(&self, topic: &str) -> Option<f64> {
        if let Some(lever) = self.axes.iter().find(|a| a.mqtt_topic == topic) {
            return lever.power_off();
        }
        let cruise = Some(ControlRole::Cruise);
        let buttons = self
            .buttons
            .iter()
            .filter(|b| b.topics().any(|t| t == topic) && b.role_on(topic) == cruise);
        let controls = self.screen_controls.iter();
        let controls = controls.filter(|c| c.mqtt_topic == topic && c.role() == cruise);
        let options = controls.flat_map(|c| &c.options).map(|o| o.value);
        let values = buttons.flat_map(|b| [b.value_off, b.value_on]);
        values.chain(options).reduce(f64::min)
    }

    /// Whether a value sent on this topic asks for power, or holds the power there is.
    pub fn has_power(&self, topic: &str, sent: f32) -> bool {
        if let Some(lever) = self.axes.iter().find(|a| a.mqtt_topic == topic) {
            return lever.has_power(sent);
        }
        self.power_off(topic).is_some_and(|off| sent > to_game(off))
    }

    /// Whether a command on this topic changes the cab, wherever it comes from.
    pub fn is_cab(&self, topic: &str) -> bool {
        let cab = Some(ControlRole::Cab);
        let used = |b: &&ButtonMapping| {
            b.extra.role == cab && (b.extra.off_topic == topic || b.topics().any(|t| t == topic))
        };
        let on_screen = |c: &ScreenControl| c.role == cab && c.mqtt_topic == topic;
        ControlRole::named(topic) == cab
            || self.buttons.iter().any(|b| used(&b))
            || self.screen_controls.iter().any(on_screen)
    }

    /// The same profile with its names in `language`. The old names become a translation, so
    /// nothing is lost when the result is edited and saved. Untranslated names stay.
    #[must_use]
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
        let old = std::mem::replace(&mut self.language, language.to_owned());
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
        for control in &mut self.screen_controls {
            labels.push(&mut control.label);
            labels.extend(control.options.iter_mut().map(|o| &mut o.label));
        }
        labels
    }
}

fn title<'a>(locomotive: &'a str, name: &'a str) -> &'a str {
    if locomotive.is_empty() {
        name
    } else {
        locomotive
    }
}

fn simrail() -> String {
    SIMRAIL.to_owned()
}

fn is_simrail(game: &String) -> bool {
    game == SIMRAIL
}

fn default_language() -> String {
    "en".to_owned()
}

fn default_version() -> String {
    "1.0".to_owned()
}

/// Lightweight summary for profile list commands.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSummary {
    pub name: String,
    pub locomotive: String,
    pub description: String,
    /// The user's copy of a bundled profile. Updates of the app do not reach it.
    #[serde(default)]
    pub changed: bool,
    /// In the folder of the user, so it can be deleted.
    #[serde(default)]
    pub own: bool,
}

impl ProfileSummary {
    /// What a person calls the vehicle.
    pub fn title(&self) -> &str {
        title(&self.locomotive, &self.name)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::collections::HashMap;

    pub const BUNDLED: [&str; 16] = [
        include_str!("../../../../profiles/impuls2.json"),
        include_str!("../../../../profiles/impuls2-desk.json"),
        include_str!("../../../../profiles/eu07-basic.json"),
        include_str!("../../../../profiles/_template.json"),
        include_str!("../../../../profiles/br285-desk.json"),
        include_str!("../../../../profiles/cd163-desk.json"),
        include_str!("../../../../profiles/dragon2-desk.json"),
        include_str!("../../../../profiles/ed250-desk.json"),
        include_str!("../../../../profiles/elf-desk.json"),
        include_str!("../../../../profiles/en57-desk.json"),
        include_str!("../../../../profiles/ep08-desk.json"),
        include_str!("../../../../profiles/et22-desk.json"),
        include_str!("../../../../profiles/eu07-desk.json"),
        include_str!("../../../../profiles/traxx-e186-desk.json"),
        include_str!("../../../../profiles/maszyna-eu07-desk.json"),
        include_str!("../../../../profiles/maszyna-unit-desk.json"),
    ];

    /// What a game reports about the levers when they are as the profile says.
    pub fn reported_levers(profile: &ControllerProfile) -> HashMap<String, f64> {
        let mut values = HashMap::new();
        for axis in &profile.axes {
            let Some(reported) = axis.reported.clone() else {
                continue;
            };
            values.extend(reported.present.map(|t| (t, 0.0)));
            values.extend(reported.output_max.map(|t| (t, axis.output_max)));
            // Positions as on the Impuls, where the lowest is the emergency brake.
            if let Some(end) = reported.emergency {
                values.extend([(end.position, -10.0), (end.low, -10.0), (end.high, 10.0)]);
            }
            // The valve of the Impuls: 0 is running, 3 full service and 4 the emergency brake.
            if let Some(valve) = reported.valve {
                values.extend([(valve.low, -1.0), (valve.high, 4.0)]);
                values.extend([(valve.running, 0.0), (valve.full, 3.0)]);
            }
            values.extend(
                reported
                    .neutral
                    .map(|t| (t, axis.neutral.unwrap_or_default())),
            );
        }
        for control in &profile.screen_controls {
            let last = control.options.last().map(|o| o.value);
            values.extend(control.highest.clone().zip(last));
        }
        values
    }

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
        assert_eq!(back.localized("de").language, "en");
    }
}
