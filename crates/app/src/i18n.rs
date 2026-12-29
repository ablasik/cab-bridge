//! The texts of the window. A message is named by its English text, so English needs no catalogue of its own.
//! `tr` and `format` come from crates/ui and follow the language of the thread.

use std::collections::HashMap;
use std::sync::LazyLock;

pub use dragon_bridge::models::Language;
pub use dragon_bridge_ui::text::{SYSTEM, format, tr};

const POLISH: &str = include_str!("../locales/pl.json");

pub fn install() {
    dragon_bridge_ui::text::install(&[(Language::Polish.id(), POLISH)]);
}

/// The language of this thread.
pub fn language() -> Language {
    Language::from_id(dragon_bridge_ui::text::language()).unwrap_or_default()
}

/// Polish texts of the errors of the bridge, by patterns: "Port {port} not found" fits any port.
static ERRORS: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../locales/pl-messages.json")).expect("a test reads it")
});

/// An error of the bridge in the language of the window. It joins several faults of a profile with "; ".
pub fn error(message: &str) -> String {
    if language() != Language::Polish {
        return message.to_owned();
    }
    let parts: Vec<_> = message.split("; ").map(translated).collect();
    parts.join("; ")
}

fn translated(message: &str) -> String {
    let found = ERRORS.iter().find_map(|(pattern, target)| {
        let values = matches(pattern, message)?;
        Some(
            values
                .into_iter()
                .fold(target.clone(), |text, (name, value)| {
                    text.replace(&format!("{{{name}}}"), value)
                }),
        )
    });
    found.unwrap_or_else(|| message.to_owned())
}

/// The values of the `{names}` of a pattern in a text that fits it.
fn matches<'a>(pattern: &'a str, text: &'a str) -> Option<Vec<(&'a str, &'a str)>> {
    let Some((before, rest)) = pattern.split_once('{') else {
        return (pattern == text).then(Vec::new);
    };
    let (name, after) = rest.split_once('}')?;
    let text = text.strip_prefix(before)?;
    // The longest value first, like a greedy pattern.
    let ends = text
        .char_indices()
        .map(|(i, _)| i)
        .chain([text.len()])
        .rev();
    ends.into_iter().find_map(|end| {
        let mut values = matches(after, &text[end..])?;
        values.insert(0, (name, &text[..end]));
        Some(values)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_follows_the_language_and_an_error_keeps_its_values() {
        install();
        assert_eq!(tr("Vehicles"), "Vehicles");
        let _polish = dragon_bridge_ui::text::scope("pl");
        assert_eq!(tr("Vehicles"), "Pojazdy");
        assert_eq!(
            format("Unsaved changes: {name}", &[("name", "EU07")]),
            "Niezapisane zmiany: EU07"
        );
        let text = error("Port COM3 not found; Port /dev/x not found");
        assert!(
            text.contains("COM3") && text.contains("/dev/x") && !text.contains("not found"),
            "{text}"
        );
        assert_eq!(
            matches("a {x} b {y}", "a 1 b 2 b 3"),
            Some(vec![("x", "1 b 2"), ("y", "3")])
        );
        assert_eq!(error("something else"), "something else");
    }

    #[test]
    fn a_translation_keeps_every_place_for_a_value() {
        let polish: HashMap<String, String> = serde_json::from_str(POLISH).unwrap();
        let places = |text: &str| {
            let mut found: Vec<_> = text
                .split('{')
                .skip(1)
                .filter_map(|t| Some(t.split_once('}')?.0.to_string()))
                .collect();
            found.sort();
            found
        };
        for (english, polish) in &polish {
            assert_eq!(places(english), places(polish), "{english}");
            assert!(!polish.trim().is_empty(), "{english}");
        }
    }

    /// Every text of the window has a Polish one: the texts in `tr("...")` and `format("...")`, and those that a
    /// table passes on, which are marked with `/* tr */`.
    #[test]
    fn nothing_is_left_untranslated() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let polish: HashMap<String, String> = serde_json::from_str(POLISH).unwrap();
        let mut missing = Vec::new();
        let mut paths = vec![source];
        while let Some(path) = paths.pop() {
            if path.is_dir() {
                paths.extend(std::fs::read_dir(path).unwrap().map(|f| f.unwrap().path()));
                continue;
            }
            let name = path.to_string_lossy();
            if !name.ends_with(".rs") || name.ends_with("i18n.rs") || name.ends_with("tests.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let code = text
                .split("#[cfg(test)]\nmod test")
                .next()
                .unwrap_or_default();
            for call in [" tr(", "(tr(", "&tr(", "!tr(", "format(", "/* tr */"] {
                for rest in code.split(call).skip(1) {
                    let Some(literal) = rest
                        .trim_start_matches(|c: char| c.is_whitespace() || c == '{')
                        .strip_prefix('"')
                    else {
                        continue;
                    };
                    let key = literal.split('"').next().unwrap_or_default();
                    // The other `format`, of a date.
                    if !key.starts_with('%') && !polish.contains_key(key) {
                        missing.push(format!("{}: {key}", path.file_name().unwrap().display()));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "{missing:#?}");
    }
}
