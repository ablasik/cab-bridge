//! One text file with all that helps to find a fault. It is only written to the disk, nothing is sent.

use std::path::{Path, PathBuf};

use crate::{Log, PREFIX, SUFFIX};

/// A part of the report that the app knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub title: &'static str,
    pub text: String,
}

impl Log {
    /// `sections` come first, then the log files, the newest at the end.
    ///
    /// # Errors
    ///
    /// Fails when the report cannot be written.
    pub fn write_report(&self, to: &Path, sections: &[Section]) -> std::io::Result<()> {
        std::fs::write(to, self.report(sections, std::env::home_dir().as_deref()))
    }

    fn report(&self, sections: &[Section], home: Option<&Path>) -> String {
        let mut out = String::new();
        let mut add = |title: &str, text: &str| {
            out += "==== ";
            out += title;
            out += " ====\n";
            out += text.trim_end();
            out += "\n\n";
        };
        for Section { title, text } in sections {
            add(title, text);
        }
        for file in self.files() {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            match std::fs::read(&file) {
                Ok(bytes) => add(&name, &String::from_utf8_lossy(&bytes)),
                Err(e) => add(&name, &format!("cannot be read: {e}")),
            }
        }
        // Paths in the home folder carry the user's name: show them as `~` instead.
        match home.and_then(Path::to_str).filter(|h| h.len() > 1) {
            Some(home) => out.replace(home, "~"),
            None => out,
        }
    }

    fn files(&self) -> Vec<PathBuf> {
        let folder = self.folder.iter().flat_map(std::fs::read_dir);
        let mut files: Vec<_> = folder
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                name.starts_with(PREFIX) && path.extension().is_some_and(|e| e == SUFFIX)
            })
            .collect();
        // The day is in the name.
        files.sort();
        files
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_has_the_logs_in_order_and_no_name_of_the_user() {
        let folder = std::env::temp_dir().join(format!("cabbridge-report-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for (name, text) in [
            ("cab-bridge.2026-12-29.log", "second in /Users/anna/x"),
            ("cab-bridge.2026-12-28.log", "first"),
            ("settings.json", "secret"),
        ] {
            std::fs::write(folder.join(name), text).unwrap();
        }
        let log = Log {
            folder: Some(folder.clone()),
            ..Log::default()
        };
        let app = Section {
            title: "App",
            text: "0.1.0\n".into(),
        };
        let report = log.report(&[app], Some(Path::new("/Users/anna")));
        std::fs::remove_dir_all(folder).unwrap();
        assert_eq!(
            report,
            "==== App ====\n0.1.0\n\n==== cab-bridge.2026-12-28.log ====\nfirst\n\n\
             ==== cab-bridge.2026-12-29.log ====\nsecond in ~/x\n\n"
        );
    }
}
