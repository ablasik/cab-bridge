//! The bundled profiles against the SimRail wiki (docs/simrail-mqtt-fields.json is a copy of its tables).

use fancy_regex::Regex;
use serde_json::Value;

const NUM: &str = r"-?\d+(?:\.\d+)?";

/// Values a profile sends that the wiki does not give. Each one needs a try in the game
/// and is listed in docs/8-simrail.mdx. A new one fails the test.
const UNDOCUMENTED: [Undocumented; 3] = [
    // The wiki gives only -1 and 1 for sanding and 1, 2, 3 for the horn; a released lever sends 0.
    Undocumented {
        vehicle: "br285",
        value: 0.0,
        topic: "physics_input_general/sanding_button",
    },
    Undocumented {
        vehicle: "br285",
        value: 0.0,
        topic: "physics_input_general/horn_signal",
    },
    Undocumented {
        vehicle: "ed250",
        value: 0.0,
        topic: "physics_input_general/horn_signal",
    },
];

struct Undocumented {
    vehicle: &'static str,
    value: f64,
    topic: &'static str,
}

/// The captured numbers of every match.
fn numbers(pattern: &str, text: &str) -> Vec<Vec<f64>> {
    let regex = Regex::new(&pattern.replace("NUM", NUM)).unwrap();
    let found = regex.captures_iter(text).map(|m| {
        let groups = m.unwrap();
        let groups = groups.iter().skip(1).flatten();
        groups
            .flat_map(|g| g.as_str().split(','))
            .map(|v| v.trim().parse().unwrap())
            .collect()
    });
    found.collect()
}

/// Whether the wiki text allows a value. None when it gives no values.
fn ok(text: &str, v: f64) -> Option<bool> {
    let t = text.replace(['–', '—'], "-");
    // "-1 = off", "1, 2, 3 = speed", "0 - released"
    let list = r"(?i)(?<![\d.])((?:NUM\s*,\s*)*NUM)\s*(?:=|-\s+(?=[a-z]))";
    let mut values: Vec<f64> = numbers(list, &t).concat();
    // "0-43", "4...6", "10-120", "0 - 1 = 0%"
    let mut ranges = numbers(r"(?<![\d.])(NUM)\s*(?:\.\.\.|-)\s*(NUM)", &t);
    // "Range between 0 and 1", "From -1.001 (brake) to 1.0"
    ranges.extend(numbers(
        r"(?i)(?:between|from)\s+(NUM)[^.;]*?\s(?:and|to)\s+(NUM)",
        &t,
    ));
    // "0 when buttons are released", "should be set to 0 after the button returns"
    values.extend(numbers(r"(?i)(?:set to\s+(NUM)|(NUM)\s+when\b)", &t).concat());
    // "Any higher value sets limit in km/h"
    if t.to_lowercase().contains("any higher value") {
        let max = values.iter().copied().fold(f64::MIN, f64::max);
        ranges.push(vec![max + 1.0, f64::INFINITY]);
    }
    if values.is_empty() && ranges.is_empty() {
        return None;
    }
    // A range the wiki calls integers, such as 0-43, takes whole numbers only.
    let whole = Regex::new(r"(?i)\bint(eger)?s?\b")
        .unwrap()
        .is_match(text)
        .unwrap();
    let fits =
        |r: &Vec<f64>| v >= r[0].min(r[1]) && v <= r[0].max(r[1]) && (v.fract() == 0.0 || !whole);
    Some(values.contains(&v) || ranges.iter().any(fits))
}

#[test]
fn the_allowed_value_reader_understands_the_wiki_wording() {
    let horn = "Horn; 1 = low tone; 2 = high tone; 0 = default";
    let int = "0-43, integers values (as float)";
    assert_eq!(ok(horn, 2.0), Some(true));
    assert_eq!(ok(horn, 3.0), Some(false));
    assert_eq!(ok(int, 43.0), Some(true));
    assert_eq!(ok(int, 43.5), Some(false));
    assert_eq!(ok("0 - 1 = 0% - 100% of brightness", 0.4), Some(true));
    assert_eq!(ok("4...6 = full service", 5.0), Some(true));
    assert_eq!(ok("1, 2, 3 = selected speed", 3.0), Some(true));
    assert_eq!(ok("Range between -1 and 1.", -0.5), Some(true));
    assert_eq!(ok("0 - released; 1 - engaged", 1.0), Some(true));
    assert_eq!(ok("Drive handle being pressed", 1.0), None);
    // the dash of a range is not a minus sign
    assert_eq!(ok("1–12 = 12 positions", -12.0), Some(false));
    assert_eq!(ok(int, -43.0), Some(false));
}

fn profiles() -> Vec<(String, Value)> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../profiles");
    let mut all = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_str().unwrap().to_owned();
        if path.extension().is_some_and(|e| e == "json") && !file.starts_with('_') {
            let text = std::fs::read_to_string(&path).unwrap();
            let profile: Value = serde_json::from_str(&text).unwrap();
            if profile["game"].is_null() {
                all.push((file, profile));
            }
        }
    }
    assert_ne!(all, [] as [(std::string::String, serde_json::Value); 0]);
    all
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

fn str_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}

struct Wiki<'a> {
    docs: &'a Value,
    vehicle: &'a str,
    problems: Vec<String>,
}

impl<'a> Wiki<'a> {
    fn field(&self, topic: &str) -> Option<&'a str> {
        let topic = topic.to_lowercase();
        let of = |v: &str| self.docs[v]["fields"][&topic].as_str();
        of(self.vehicle).or_else(|| of("radio"))
    }

    fn topic(&mut self, what: &str, t: &str, dir: &str) {
        if !t.starts_with(dir) && !t.starts_with("trainset/") {
            self.problems
                .push(format!("{what}: {t} is not a {dir} topic"));
        }
        if self.field(t).is_none() {
            self.problems
                .push(format!("{what}: {t} is not in the wiki"));
        }
    }

    fn input(&mut self, what: &str, t: &str, values: &[f64]) {
        if t.is_empty() {
            return; // an unassigned button
        }
        if !t.starts_with("physics_input_") {
            self.problems
                .push(format!("{what}: {t} is not a physics_input_ topic"));
        }
        let Some(text) = self.field(t) else {
            return self.topic(what, t, "physics_input_");
        };
        for &v in values {
            let r = ok(text, v);
            let known = |u: &Undocumented| {
                u.vehicle == self.vehicle
                    && cab_bridge::models::same_value(u.value, v)
                    && u.topic == t
            };
            if UNDOCUMENTED.iter().any(known) {
                assert_ne!(r, Some(true), "{v} for {t} is documented now");
            } else if r.is_none() {
                self.problems
                    .push(format!("{what}: {t} has no documented values"));
            } else if r == Some(false) {
                self.problems
                    .push(format!("{what}: {v} is not allowed for {t}: {text}"));
            }
        }
    }

    /// Whether the wiki names the value of the button with this word.
    fn names(&self, button: &Value, word: &str) -> bool {
        let text = self.field(str_of(button, "mqttTopic")).unwrap_or("");
        let pattern = format!(r"(?i)(NUM)\s*=\s*{word}");
        let named = numbers(&pattern, &text.replace(['–', '—'], "-")).concat();
        named.contains(&button["valueOn"].as_f64().unwrap())
    }
}

fn check(wiki: &mut Wiki<'_>, profile: &Value) {
    check_axes(wiki, profile);
    let buttons = list(profile, "buttons");
    check_buttons(wiki, buttons);
    check_directions(wiki, buttons);
    check_pairs(wiki, buttons);
    check_screen_and_outputs(wiki, profile);
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn check_axes(wiki: &mut Wiki<'_>, profile: &Value) {
    for a in list(profile, "axes") {
        // A labelled lever sends one value per label, as the app counts them.
        let n = list(a, "stepLabels").len();
        let (min, max) = (number(&a["outputMin"]), number(&a["outputMax"]));
        let step = |i: usize| {
            a["stepValues"][i]
                .as_f64()
                .unwrap_or_else(|| (min + i as f64).min(max))
        };
        let sent: Vec<f64> = if n > 1 {
            (0..n).map(step).collect()
        } else {
            vec![min, max]
        };
        wiki.input(
            &format!("axis {}", str_of(a, "name")),
            str_of(a, "mqttTopic"),
            &sent,
        );
    }
}

fn check_buttons(wiki: &mut Wiki<'_>, buttons: &[Value]) {
    for b in buttons {
        let what = format!("button {}", str_of(b, "name"));
        // "Set" sends only its on value; the others send the off value on release.
        let mut sent = vec![number(&b["valueOn"])];
        if str_of(b, "type") != "Set" {
            sent.push(number(&b["valueOff"]));
        }
        sent.extend(b["rest"].as_f64());
        let also = list(b, "also").iter().filter_map(Value::as_str);
        for t in std::iter::once(str_of(b, "mqttTopic")).chain(also) {
            wiki.input(&what, t, &sent);
        }
        if !str_of(b, "offTopic").is_empty() {
            wiki.input(&what, str_of(b, "offTopic"), &[number(&b["valueOff"])]);
        }
        if !str_of(b, "stateTopic").is_empty() {
            wiki.topic(&what, str_of(b, "stateTopic"), "physics_output_");
        }
    }
}

fn check_directions(wiki: &mut Wiki<'_>, buttons: &[Value]) {
    // Direction buttons: the value must be the one the wiki names for that word.
    for b in buttons {
        let word = match str_of(b, "name") {
            "Direction Fwd" => "forward",
            "Direction Neutral" => "neutral",
            "Direction Rev" => r"(?:revers\w*|backward)",
            _ => continue,
        };
        if wiki.field(str_of(b, "mqttTopic")).is_some() && !wiki.names(b, word) {
            wiki.problems.push(format!(
                "button {}: wrong value for {word}",
                str_of(b, "name")
            ));
        }
    }
}

fn check_pairs(wiki: &mut Wiki<'_>, buttons: &[Value]) {
    // A raise/lower (up/down, on/off, open/close) pair must act on the same
    // topics, and each value must be the one the wiki names with that word.
    let topics = |b: &Value| {
        let also = list(b, "also").iter().filter_map(Value::as_str);
        let mut all: Vec<&str> = also.chain([str_of(b, "mqttTopic")]).collect();
        all.sort_unstable();
        all.join(" ")
    };
    for (pos, neg) in [
        ("Raise", "Lower"),
        ("Up", "Down"),
        ("On", "Off"),
        ("Open", "Close"),
    ] {
        let stem = Regex::new(&format!(r"\b{pos}\b")).unwrap();
        for up in buttons {
            let name = str_of(up, "name");
            if !stem.is_match(name).unwrap() {
                continue;
            }
            let other = stem.replace(name, neg);
            let Some(down) = buttons.iter().find(|b| str_of(b, "name") == other) else {
                continue;
            };
            // The wiki's "All pantographs lower" button covers every raise topic.
            let all = wiki.field(str_of(down, "mqttTopic")).unwrap_or("");
            if topics(up) != topics(down) && !all.to_lowercase().contains("all pantographs") {
                wiki.problems.push(format!(
                    "{name} and {other} act on different topics: {} / {}",
                    topics(up),
                    topics(down)
                ));
            }
            for (b, word) in [(up, pos), (down, neg)] {
                let panto = str_of(b, "name").to_lowercase().contains("panto");
                if panto && wiki.field(str_of(b, "mqttTopic")).is_some() && !wiki.names(b, word) {
                    wiki.problems.push(format!(
                        "button {}: wrong value for {word}",
                        str_of(b, "name")
                    ));
                }
            }
        }
    }
}

fn check_screen_and_outputs(wiki: &mut Wiki<'_>, profile: &Value) {
    for c in list(profile, "screenControls") {
        let values: Vec<f64> = list(c, "options")
            .iter()
            .map(|o| number(&o["value"]))
            .collect();
        wiki.input(
            &format!("control {}", str_of(c, "label")),
            str_of(c, "mqttTopic"),
            &values,
        );
    }
    for (key, what) in [("leds", "lamp"), ("gauges", "gauge")] {
        for l in list(profile, key) {
            let what = format!("{what} {}", str_of(l, "name"));
            wiki.topic(&what, str_of(l, "mqttTopic"), "physics_output_");
        }
    }
}

#[test]
fn every_field_and_value_of_a_profile_is_in_the_wiki() {
    let docs = include_str!("../../../docs/simrail-mqtt-fields.json");
    let docs: Value = serde_json::from_str(docs).unwrap();
    for (file, profile) in profiles() {
        let name = file.trim_end_matches(".json");
        let name = name
            .strip_suffix("-desk")
            .or_else(|| name.strip_suffix("-basic"))
            .unwrap_or(name);
        let vehicle = if name == "traxx-e186" { "e186" } else { name };
        assert!(
            docs[vehicle]["fields"].is_object(),
            "no wiki tables for {vehicle}"
        );
        let mut wiki = Wiki {
            docs: &docs,
            vehicle,
            problems: Vec::new(),
        };
        check(&mut wiki, &profile);
        assert!(wiki.problems.is_empty(), "{file}: {:#?}", wiki.problems);
    }
}

#[test]
fn the_polish_text_exists_for_every_english_label() {
    for (file, profile) in profiles() {
        let mut labels = vec![str_of(&profile, "description")];
        for a in list(&profile, "axes") {
            labels.push(str_of(a, "name"));
            labels.extend(list(a, "stepLabels").iter().filter_map(Value::as_str));
        }
        for key in ["buttons", "leds", "gauges"] {
            labels.extend(list(&profile, key).iter().map(|x| str_of(x, "name")));
        }
        for c in list(&profile, "screenControls") {
            labels.push(str_of(c, "label"));
            labels.extend(list(c, "options").iter().map(|o| str_of(o, "label")));
        }
        let polish = &profile["translations"]["pl"];
        labels.retain(|l| !l.is_empty() && polish[*l].is_null());
        assert!(labels.is_empty(), "{file}: {labels:?}");
    }
}

/// Against what the game itself says, docs/maszyna-mqtt-topics.json.
#[test]
fn every_topic_of_maszyna_is_in_the_game() {
    use cab_bridge::models::{ControllerProfile, ReportedLever};
    let docs = include_str!("../../../docs/maszyna-mqtt-topics.json");
    let docs: Value = serde_json::from_str(docs).unwrap();
    let has = |list_name: &str, topic: &str| list(&docs, list_name).iter().any(|t| t == topic);
    for json in [
        include_str!("../../../profiles/maszyna-eu07-desk.json"),
        include_str!("../../../profiles/maszyna-unit-desk.json"),
    ] {
        let p: ControllerProfile = serde_json::from_str(json).unwrap();
        let input = |topic: &str, values: &[f64]| {
            let pressed = values.iter().all(|v| [0.0, 1.0].contains(v));
            let button = has("buttons", topic) && pressed;
            // The game leaves out what is over the range, docs/9-maszyna.mdx.
            let range = match topic {
                "command/mastercontrollerset" | "command/secondcontrollerset" => 0.0..=f64::MAX,
                "command/radiochannelset" => 1.0..=10.0,
                _ => 0.0..=1.0,
            };
            assert!(
                (button || has("values", topic)) && values.iter().all(|v| range.contains(v)),
                "{}: {topic} {values:?}",
                p.name
            );
        };
        for axis in &p.axes {
            input(&axis.mqtt_topic, &[axis.output_min, axis.output_max]);
            input(&axis.mqtt_topic, &axis.step_values);
            assert!(has("values", &axis.mqtt_topic), "{}", axis.mqtt_topic);
            for topic in axis.reported.iter().flat_map(ReportedLever::topics) {
                assert!(has("reported", topic), "{topic}");
            }
        }
        for b in &p.buttons {
            let off = &b.extra.off_topic;
            for topic in b.topics().chain(Some(off).filter(|t| !t.is_empty())) {
                input(topic, &[b.value_off, b.value_on]);
                input(topic, b.extra.rest.as_slice());
            }
            let state = &b.extra.state_topic;
            assert!(state.is_empty() || has("reported", state), "{state}");
        }
        for control in &p.screen_controls {
            let values: Vec<_> = control.options.iter().map(|o| o.value).collect();
            input(&control.mqtt_topic, &values);
            if let Some(topic) = &control.highest {
                assert!(has("reported", topic), "{topic}");
            }
        }
        let leds = p.leds.iter().map(|l| &l.mqtt_topic);
        for topic in leds.chain(p.gauges.iter().map(|g| &g.mqtt_topic)) {
            assert!(has("reported", topic), "{topic}");
        }
    }
}
