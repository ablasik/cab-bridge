//! What the window remembers itself. The bridge keeps vehicles and connections.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::i18n::Language;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// What the first start has seen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FirstRun {
    pub hidden: bool,
    pub buttons: bool,
    pub done: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Values {
    /// None follows the system.
    #[serde(deserialize_with = "language")]
    pub language: Option<Language>,
    pub theme: Theme,
    pub first_run: FirstRun,
    /// The force curves of the haptics editor.
    pub curves: Vec<serde_json::Value>,
    /// The curve of a lever of a vehicle, by the name of the curve.
    pub curve_links: std::collections::BTreeMap<String, String>,
}

/// Older versions wrote "system" or nothing for the language of the system.
fn language<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Language>, D::Error> {
    let id = Option::<String>::deserialize(from)?;
    Ok(id.and_then(|id| Language::from_id(&id)))
}

/// Saved by itself after a change. Without a file (in a test) nothing is written.
#[derive(Default)]
pub struct Prefs {
    pub values: Values,
    pub saved: Values,
    pub file: Option<PathBuf>,
    /// When the last try failed.
    pub failed: Option<Instant>,
}

/// How long until a failed save is tried again.
const AGAIN: Duration = Duration::from_secs(10);

impl Prefs {
    pub fn load(file: PathBuf) -> Self {
        let read = match std::fs::read(&file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Values::default()),
            read => read.and_then(|bytes| Ok(serde_json::from_slice(&bytes)?)),
        };
        let values = read.unwrap_or_else(|e| {
            tracing::error!(cause = %e, "The settings of the window are not readable and start over");
            // The next change would write over it, with all the curves in it.
            if let Err(e) = std::fs::rename(&file, file.with_extension("json.bak")) {
                tracing::warn!(cause = %e, "The unreadable settings were not kept");
            }
            Values::default()
        });
        Self {
            saved: values.clone(),
            values,
            file: Some(file),
            failed: None,
        }
    }

    /// Returns why that failed, once until it works again.
    pub fn save_changes(&mut self) -> Option<std::io::Error> {
        let waits = self.failed.is_some_and(|at| at.elapsed() < AGAIN);
        if self.values == self.saved || waits {
            return None;
        }
        let file = self.file.as_ref()?;
        let written = serde_json::to_vec_pretty(&self.values)
            .map_err(std::io::Error::from)
            .and_then(|json| {
                // Never half a file: a crash while writing would lose the curves.
                let new = file.with_extension("new");
                std::fs::write(&new, json)?;
                std::fs::rename(new, file)
            });
        let first = self.failed.is_none();
        match written {
            Ok(()) => {
                self.saved = self.values.clone();
                self.failed = None;
                None
            }
            Err(e) => {
                self.failed = Some(Instant::now());
                first.then_some(e)
            }
        }
    }

    /// The language to show.
    pub fn language(&self) -> Language {
        self.values.language.unwrap_or_else(|| {
            Language::from_id(dragon_bridge_ui::text::chosen(crate::i18n::SYSTEM))
                .unwrap_or_default()
        })
    }

    pub fn dark(&self, ctx: &egui::Context) -> bool {
        match self.values.theme {
            Theme::System => ctx.system_theme() == Some(egui::Theme::Dark),
            Theme::Light => false,
            Theme::Dark => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_of_an_older_file_is_read() {
        let read = |json: &str| serde_json::from_str::<Values>(json).unwrap().language;
        assert_eq!(read(r#"{"language": "pl"}"#), Some(Language::Polish));
        for system in [r#"{"language": "system"}"#, r#"{"language": ""}"#, "{}"] {
            assert_eq!(read(system), None);
        }
    }

    #[test]
    fn a_change_survives_and_a_broken_file_does_not_stop_the_app() {
        let file = std::env::temp_dir().join(format!("dragon-prefs-{}.json", std::process::id()));
        let mut prefs = Prefs::load(file.clone());
        prefs.values.theme = Theme::Dark;
        prefs.save_changes();
        assert_eq!(Prefs::load(file.clone()).values.theme, Theme::Dark);
        // A folder that is not there: the change stays unsaved, and one message says so.
        let mut lost = Prefs::load(file.join("missing/prefs.json"));
        lost.values.theme = Theme::Dark;
        assert!(lost.save_changes().is_some() && lost.save_changes().is_none());
        assert_ne!(lost.values, lost.saved);
        std::fs::write(&file, "{").unwrap();
        assert_eq!(Prefs::load(file.clone()).values, Values::default());
        // It may still hold the curves, so it is kept beside the new one.
        let kept = file.with_extension("json.bak");
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "{");
        std::fs::remove_file(kept).unwrap();
    }
}
