//! Texts in the language of the thread. A text is named by its English words, so English needs no catalogue and a missing
//! translation shows in English. A catalogue is a JSON object from English to the other language.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The preference that follows the system.
pub const SYSTEM: &str = "system";
const ENGLISH: &str = "en";

type Catalogues = HashMap<&'static str, HashMap<String, String>>;

static CATALOGUES: OnceLock<Catalogues> = OnceLock::new();

thread_local! {
    static LANGUAGE: Cell<&'static str> = const { Cell::new(ENGLISH) };
}

/// The texts of one language besides English.
pub struct Catalogue<'a> {
    pub language: &'static str,
    pub json: &'a str,
}

/// What stands for `{name}` in a text.
pub struct Value<'a> {
    pub name: &'a str,
    pub text: &'a str,
}

impl<'a> Value<'a> {
    pub const fn new(name: &'a str, text: &'a str) -> Self {
        Self { name, text }
    }
}

/// Once at the start: the languages besides English, each with its JSON.
pub fn install(sources: &[Catalogue]) {
    CATALOGUES.get_or_init(|| {
        let parse = |&Catalogue { language, json }: &Catalogue| {
            let texts = serde_json::from_str(json).unwrap_or_else(|e| {
                tracing::error!(cause = %e, language, "The texts of a language are broken");
                HashMap::new()
            });
            (language, texts)
        };
        sources.iter().map(parse).collect()
    });
}

fn known(tag: &str) -> Option<&'static str> {
    let base = tag.split(['-', '_']).next().unwrap_or(tag);
    if base.eq_ignore_ascii_case(ENGLISH) {
        return Some(ENGLISH);
    }
    let mut ids = CATALOGUES.get()?.keys();
    ids.find(|id| id.eq_ignore_ascii_case(base)).copied()
}

/// The language that a preference means: itself, or for `SYSTEM` the first one of the system that there is.
pub fn chosen(preference: &str) -> &'static str {
    static OF_THE_SYSTEM: OnceLock<&str> = OnceLock::new();
    if preference != SYSTEM {
        return known(preference).unwrap_or(ENGLISH);
    }
    OF_THE_SYSTEM.get_or_init(|| {
        let found = sys_locale::get_locales().find_map(|tag| known(&tag));
        found.unwrap_or(ENGLISH)
    })
}

/// The language of this thread until the guard drops.
#[must_use]
pub struct Scope(&'static str);

pub fn scope(language: &str) -> Scope {
    let language = known(language).unwrap_or(ENGLISH);
    Scope(LANGUAGE.replace(language))
}

impl Drop for Scope {
    fn drop(&mut self) {
        LANGUAGE.set(self.0);
    }
}

pub fn language() -> &'static str {
    LANGUAGE.get()
}

pub fn tr(english: &str) -> &str {
    let texts = CATALOGUES.get().and_then(|all| all.get(language()));
    texts
        .and_then(|t| t.get(english))
        .map_or(english, String::as_str)
}

/// A text with values: "Hello {name}".
pub fn format(english: &str, values: &[Value]) -> String {
    let mut rest = tr(english);
    let mut out = String::new();
    // In one pass, so a value with braces in it stays as it is.
    while let Some((before, after)) = rest.split_once('{') {
        out += before;
        let found = after.split_once('}').and_then(|(name, tail)| {
            let value = values.iter().find(|v| v.name == name)?.text;
            Some(Filled { value, tail })
        });
        (out, rest) = match found {
            Some(Filled { value, tail }) => (out + value, tail),
            None => (out + "{", after),
        };
    }
    out + rest
}

/// A value that was put in, and the text after its braces.
struct Filled<'a, 'b> {
    value: &'a str,
    tail: &'b str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_follows_the_language_of_the_thread() {
        install(&[Catalogue {
            language: "pl",
            json: r#"{"Hello {name}": "Cześć {name}", "Lever": "Dźwignia"}"#,
        }]);
        assert_eq!(tr("Lever"), "Lever");
        {
            let _polish = scope("pl");
            assert_eq!((tr("Lever"), tr("Unknown")), ("Dźwignia", "Unknown"));
            assert_eq!(
                format("Hello {name}", &[Value::new("name", "{x} EU07")]),
                "Cześć {x} EU07"
            );
        }
        assert_eq!(language(), "en");
        assert_eq!(format("{a} {b}", &[Value::new("b", "2")]), "{a} 2");
        assert_eq!((chosen("pl-PL"), chosen("de")), ("pl", "en"));
    }
}
