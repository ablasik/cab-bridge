//! Which function a button has and which button a lamp is in.

use std::collections::HashSet;

use cab_bridge::models::{
    ButtonExtra, ButtonFunction, ButtonMapping, ButtonType, ControllerProfile,
};

/// What a function does, whatever its name is. Two can send the same value when pressed: one that raises the pantographs, and
/// one that raises and lowers them by turns.
pub fn function_key(f: &ButtonFunction) -> String {
    let ButtonFunction {
        name: _,
        button_type,
        mqtt_topic,
        value_off,
        value_on,
        extra,
    } = f;
    format!("{mqtt_topic}={value_on} {value_off} {button_type:?} {extra:?}")
}

pub fn function_of(b: &ButtonMapping) -> ButtonFunction {
    ButtonFunction {
        name: b.name.clone(),
        button_type: b.button_type,
        mqtt_topic: b.mqtt_topic.clone(),
        value_off: b.value_off,
        value_on: b.value_on,
        extra: b.extra.clone(),
    }
}

/// What the screen can press, a button can press too. A switch on the screen has no button to match.
fn from_screen(profile: &ControllerProfile) -> impl Iterator<Item = ButtonFunction> + '_ {
    let momentary = profile
        .screen_controls
        .iter()
        .filter(|c| c.control_type == cab_bridge::models::ControlType::Momentary);
    momentary.filter_map(|c| {
        let [off, on, ..] = &c.options[..] else {
            return None;
        };
        Some(ButtonFunction {
            name: c.label.clone(),
            button_type: ButtonType::Momentary,
            mqtt_topic: c.mqtt_topic.clone(),
            value_off: off.value,
            value_on: on.value,
            extra: ButtonExtra {
                role: c.role,
                ..Default::default()
            },
        })
    })
}

/// Everything a button can do on this vehicle.
pub fn all_functions(profile: &ControllerProfile) -> Vec<ButtonFunction> {
    let used = profile.buttons.iter().filter(|b| !b.mqtt_topic.is_empty());
    let mut seen = HashSet::new();
    used.map(function_of)
        .chain(profile.functions.iter().cloned())
        .chain(from_screen(profile))
        .filter(|f| seen.insert(function_key(f)))
        .collect()
}

/// Give a button another function, or none. A function that loses its last button stays in the profile.
pub fn assign_button(profile: &mut ControllerProfile, index: u8, next: Option<&ButtonFunction>) {
    let all = all_functions(profile);
    profile.buttons.retain(|b| b.index != index);
    if let Some(f) = next.cloned() {
        profile.buttons.push(ButtonMapping {
            index,
            name: f.name,
            button_type: f.button_type,
            mqtt_topic: f.mqtt_topic,
            value_off: f.value_off,
            value_on: f.value_on,
            extra: f.extra,
        });
    }
    profile.buttons.sort_by_key(|b| b.index);
    let kept: HashSet<String> = profile
        .buttons
        .iter()
        .map(function_of)
        .chain(from_screen(profile))
        .map(|f| function_key(&f))
        .collect();
    profile.functions = all
        .into_iter()
        .filter(|f| !kept.contains(&function_key(f)))
        .collect();
}

/// A lamp lights up in one button at a time.
pub fn assign_lamp(profile: &mut ControllerProfile, lamp: u8, button: Option<u8>) {
    for led in profile.leds.iter_mut().filter(|l| l.index == lamp) {
        led.button = button;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cab_bridge::models::ControlRole;

    fn desk() -> ControllerProfile {
        serde_json::from_str(include_str!("../../../profiles/impuls2-desk.json")).unwrap()
    }

    fn keys(p: &ControllerProfile) -> Vec<String> {
        let mut keys: Vec<_> = all_functions(p).iter().map(function_key).collect();
        keys.sort();
        keys
    }

    fn named(p: &ControllerProfile, name: &str) -> ButtonFunction {
        all_functions(p)
            .into_iter()
            .find(|f| f.name == name)
            .unwrap()
    }

    fn json(value: &impl serde::Serialize) -> serde_json::Value {
        serde_json::to_value(value).unwrap()
    }

    fn button(p: &ControllerProfile, index: u8) -> &ButtonMapping {
        p.buttons.iter().find(|b| b.index == index).unwrap()
    }

    #[test]
    fn a_function_that_loses_its_button_can_be_chosen_again() {
        let profile = desk();
        let all = keys(&profile);
        let mut unique = all.clone();
        unique.dedup();
        assert_eq!(unique, all);

        let mut changed = profile.clone();
        assign_button(&mut changed, 8, Some(&named(&profile, "Whistle")));
        assert_eq!(button(&changed, 8).name, "Whistle");
        let free: Vec<_> = changed.functions.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(free, ["Horn Low"]);
        assert_eq!(keys(&changed), all);

        let mut back = changed.clone();
        assign_button(&mut back, 8, Some(&changed.functions[0]));
        assert_eq!(json(&back.buttons), json(&profile.buttons));
        assert!(back.functions.is_empty());
        assert_eq!(button(&profile, 8).name, "Horn Low");

        let mut none = profile.clone();
        assign_button(&mut none, 8, None);
        assert_eq!(none.buttons.len(), profile.buttons.len() - 1);
    }

    /// Also one whose value the screen sends too, as "Pantographs" and "Raise panto" do.
    #[test]
    fn no_function_is_lost_when_it_is_taken_off_its_button() {
        for file in std::fs::read_dir("../../profiles").unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let profile: ControllerProfile = serde_json::from_str(&text).unwrap();
            for b in profile.buttons.iter().filter(|b| !b.mqtt_topic.is_empty()) {
                let wanted = function_key(&function_of(b));
                let mut changed = profile.clone();
                assign_button(&mut changed, b.index, None);
                let mut free = all_functions(&changed).into_iter();
                let free = free.find(|f| function_key(f) == wanted).unwrap();
                // The screen may have another name for the same.
                let unnamed = |f: ButtonFunction| {
                    json(&ButtonFunction {
                        name: String::new(),
                        ..f
                    })
                };
                assert_eq!(
                    unnamed(free),
                    unnamed(function_of(b)),
                    "{} in {path:?}",
                    b.name
                );
            }
        }
    }

    /// A switch and a function of the screen with the same value can both be chosen, also side by side.
    #[test]
    fn functions_that_send_the_same_value_stay_apart() {
        let mut profile = desk();
        let all = keys(&profile);
        let [both, raise] = ["Pantographs", "Raise panto"].map(|name| named(&profile, name));
        assign_button(&mut profile, 62, Some(&raise));
        for (index, next) in [(37, None), (62, Some(&both)), (62, None)] {
            assign_button(&mut profile, index, next);
            assert_eq!(keys(&profile), all);
        }
        assert_eq!(json(&named(&profile, "Pantographs")), json(&both));
    }

    #[test]
    fn a_switch_keeps_its_state_topic_on_another_button() {
        let mut moved = desk();
        let spring = named(&moved, "Spring brake");
        assign_button(&mut moved, 62, Some(&spring));
        let rest = function_of(button(&moved, 62));
        assert_eq!(json(&rest), json(&spring));
        assert!(!rest.extra.state_topic.is_empty() && !rest.extra.off_topic.is_empty());
        assert_eq!(rest.extra.rest, Some(0.0));
    }

    /// Whatever the game calls it, the safety rules have to know it on the button too.
    #[test]
    fn a_function_from_the_screen_keeps_its_role_on_a_button() {
        let mut profile = desk();
        let whistle = |c: &&mut cab_bridge::models::ScreenControl| c.label == "Whistle";
        let control = profile.screen_controls.iter_mut().find(whistle).unwrap();
        control.role = Some(ControlRole::EmergencyBrake);
        let function = named(&profile, "Whistle");
        assign_button(&mut profile, 62, Some(&function));
        let role = button(&profile, 62).extra.role;
        assert_eq!(role, Some(ControlRole::EmergencyBrake));
    }

    #[test]
    fn a_lamp_is_in_one_button() {
        let mut profile = desk();
        let lamp = profile.leds[0].index;
        assign_lamp(&mut profile, lamp, Some(62));
        assert_eq!(profile.leds[0].button, Some(62));
        assign_lamp(&mut profile, lamp, None);
        assert_eq!(profile.leds[0].button, None);
    }
}
