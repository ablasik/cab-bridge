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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Values {
    /// None follows the system.
    #[serde(deserialize_with = "language")]
    pub language: Option<Language>,
    pub theme: Theme,
    /// How much larger everything is, in percent. None is the size of the system.
    pub zoom: Option<u16>,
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
            tracing::error!(cause = %e, "The window settings cannot be read and start over");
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
            Language::from_id(cab_bridge_ui::text::chosen(crate::i18n::SYSTEM)).unwrap_or_default()
        })
    }

    /// Command with + and - makes everything larger and smaller, which egui forgets.
    pub fn follow_zoom(&mut self, ctx: &egui::Context) {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "egui keeps it between 0.2 and 5"
        )]
        let percent = (ctx.zoom_factor() * 100.0).round() as u16;
        self.values.zoom = Some(percent).filter(|z| *z != 100);
    }

    /// The zoom of the last time, before the window opens: its size is counted in zoomed points.
    pub fn restore_zoom(&self, ctx: &egui::Context) {
        let percent = self.values.zoom.unwrap_or(100).clamp(50, 300);
        ctx.options_mut(|o| o.zoom_factor = f32::from(percent) / 100.0);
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
    fn the_zoom_of_the_last_time_comes_back() {
        let ctx = egui::Context::default();
        // The zoom takes effect in the next pass.
        let pass = |ctx: &egui::Context| {
            let mut drawn = ctx.run_ui(egui::RawInput::default(), |_| {});
            drawn.textures_delta.clear();
        };
        let mut prefs = Prefs::default();
        prefs.follow_zoom(&ctx);
        assert_eq!(prefs.values, Values::default());
        ctx.set_zoom_factor(1.25);
        pass(&ctx);
        prefs.follow_zoom(&ctx);
        assert_eq!(prefs.values.zoom, Some(125));
        let next = egui::Context::default();
        prefs.restore_zoom(&next);
        assert!((next.zoom_factor() - 1.25).abs() < 0.001);
    }

    #[test]
    fn a_change_survives_and_a_broken_file_does_not_stop_the_app() {
        let file =
            std::env::temp_dir().join(format!("cabbridge-prefs-{}.json", std::process::id()));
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
