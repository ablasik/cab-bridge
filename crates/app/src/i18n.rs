//! The texts of the window. A message is named by its English text, so English needs no catalogue of its own.
//! `tr` and `format` come from crates/ui and follow the language of the thread.

pub use cab_bridge::models::Language;
use cab_bridge_ui::text::Catalogue;
pub use cab_bridge_ui::text::{SYSTEM, Value, format, tr};

const POLISH: &str = include_str!("../locales/pl.json");

pub fn install() {
    cab_bridge_ui::text::install(&[Catalogue {
        language: Language::Polish.id(),
        json: POLISH,
    }]);
}

/// The language of this thread.
pub fn language() -> Language {
    Language::from_id(cab_bridge_ui::text::language()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn a_text_follows_the_language() {
        install();
        assert_eq!(tr("Vehicles"), "Vehicles");
        let _polish = cab_bridge_ui::text::scope("pl");
        assert_eq!(tr("Vehicles"), "Pojazdy");
        assert_eq!(
            format("Unsaved changes: {name}", &[Value::new("name", "EU07")]),
            "Niezapisane zmiany: EU07"
        );
    }

    #[test]
    fn a_translation_keeps_every_place_for_a_value() {
        let polish: HashMap<String, String> = serde_json::from_str(POLISH).unwrap();
        let places = |text: &str| {
            let mut found: Vec<_> = text
                .split('{')
                .skip(1)
                .filter_map(|t| Some(t.split_once('}')?.0.to_owned()))
                .collect();
            found.sort();
            found
        };
        for (english, polish) in &polish {
            assert_eq!(places(english), places(polish), "{english}");
            assert!(!polish.trim().is_empty(), "{english}");
        }
    }

    /// The diagnostics show what the log says. Its first text in quotes is the message.
    #[test]
    fn every_event_of_the_log_is_translated() {
        let polish: HashMap<String, String> = serde_json::from_str(POLISH).unwrap();
        let event = fancy_regex::Regex::new(r#"tracing::(?:error|warn|info)!\(([^"]*)"([^"]+)""#);
        let event = event.unwrap();
        let mut found = 0;
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut paths = ["app", "bridge", "diagnostics", "ui"]
            .map(|c| crates.join(c).join("src"))
            .to_vec();
        while let Some(path) = paths.pop() {
            if path.is_dir() {
                paths.extend(std::fs::read_dir(path).unwrap().map(|f| f.unwrap().path()));
                continue;
            }
            if path.ends_with("tests.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let code = text.split("#[cfg(test)]\nmod test").next();
            for call in event.captures_iter(code.unwrap_or_default()) {
                let message = call.unwrap()[2].to_string();
                // An error, which has its words for the driver beside it.
                if message != "{error}" {
                    assert!(
                        polish.contains_key(&message),
                        "{}: {message}",
                        path.display()
                    );
                    found += 1;
                }
            }
        }
        assert!(found > 15, "{found}");
    }

    /// Every text of the window has a Polish one: the texts in `tr("...")` and `format("...")`, and those that a
    /// table passes on, which are marked with `/* tr */`.
    #[test]
    fn nothing_is_left_untranslated() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let polish: HashMap<String, String> = serde_json::from_str(POLISH).unwrap();
        let mut missing = Vec::new();
        let mut paths = vec![source.join("../../ui/src/components"), source];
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
