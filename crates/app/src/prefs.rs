//! What the window remembers itself. The bridge keeps vehicles and connections.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Values {
    /// "en", "pl", or `SYSTEM`. Empty is the system too.
    pub language: String,
    pub theme: Theme,
    pub first_run: FirstRun,
    /// The force curves of the haptics editor.
    pub curves: Vec<serde_json::Value>,
    /// The curve of a lever of a vehicle, by the name of the curve.
    pub curve_links: std::collections::BTreeMap<String, String>,
}

/// Saved by itself after a change. Without a file (in a test) nothing is written.
#[derive(Default)]
pub struct Prefs {
    pub values: Values,
    saved: Values,
    file: Option<PathBuf>,
    /// When the last try failed.
    failed: Option<Instant>,
}

/// How long until a failed save is tried again.
const AGAIN: Duration = Duration::from_secs(10);

impl Prefs {
    pub fn load(file: PathBuf) -> Self {
        let values: Values = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            saved: values.clone(),
            values,
            file: Some(file),
            failed: None,
        }
    }

    /// Returns what the driver should know when that fails, once until it works again.
    pub fn save_changes(&mut self) -> Option<String> {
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
                let said = crate::i18n::format(
                    "The settings of the window could not be saved: {error}",
                    &[("error", &e.to_string())],
                );
                first.then_some(said)
            }
        }
    }

    /// The id of the language to show.
    pub fn language(&self) -> &'static str {
        let chosen = match self.values.language.as_str() {
            "" => crate::i18n::SYSTEM,
            chosen => chosen,
        };
        dragon_bridge_ui::text::chosen(chosen)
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
        std::fs::remove_file(file).unwrap();
    }
}
