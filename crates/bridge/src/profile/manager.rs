use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{BridgeError, Result};
use crate::models::{ControllerProfile, ProfileSummary};

/// Resolves the profiles directory relative to the executable (dev fallback).
/// An installed app has them in its own folder.
pub fn profiles_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    // In dev: exe is in target/debug, profiles is at repo root
    // Walk up until we find a `profiles` directory
    let mut dir = exe.parent().map_or_default(Path::to_path_buf);
    for _ in 0..6 {
        // Beside the program on Windows, then the places in an app of macOS and in a package of Linux.
        for place in [
            "profiles",
            "Resources/profiles",
            "lib/dragon-bridge/profiles",
        ] {
            let candidate = dir.join(place);
            if candidate.is_dir() {
                return candidate;
            }
        }
        dir = match dir.parent() {
            Some(p) => p.to_path_buf(),
            None => break,
        };
    }
    // Fallback: CWD/profiles
    std::env::current_dir().unwrap_or_default().join("profiles")
}

/// Where profiles live. An edited copy of a bundled profile hides the original, so an update of the
/// app never overwrites what a user changed.
#[derive(Debug, Clone, Default)]
pub struct ProfileDirs {
    pub user: PathBuf,
    pub bundled: PathBuf,
}

/// A profile and the file it was read from.
struct Stored {
    path: PathBuf,
    profile: ControllerProfile,
}

/// Every readable profile in one directory with its file. A leading underscore marks a template.
fn profiles_in(dir: &Path) -> Vec<Stored> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let template = path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with('_'));
        if path.extension().is_none_or(|ext| ext != "json") || template {
            continue;
        }
        match load_profile_from_path(&path) {
            Ok(profile) => found.push(Stored { path, profile }),
            Err(e) => tracing::warn!(cause = %e.full(), "An unreadable profile is left out"),
        }
    }
    found.sort_by(|a, b| a.profile.name.cmp(&b.profile.name));
    found
}

pub fn list_profiles(dirs: &ProfileDirs, language: &str) -> Vec<ProfileSummary> {
    let mut summaries: Vec<ProfileSummary> = Vec::new();
    let own = profiles_in(&dirs.user);
    let bundled = profiles_in(&dirs.bundled);
    let has = |list: &[Stored], name: &str| list.iter().any(|s| s.profile.name == name);
    for Stored { profile, .. } in own.iter().chain(&bundled) {
        if summaries.iter().any(|s| s.name == profile.name) {
            continue;
        }
        let p = profile.clone().localized(language);
        summaries.push(ProfileSummary {
            changed: has(&own, &p.name) && has(&bundled, &p.name),
            name: p.name,
            locomotive: p.locomotive,
            description: p.description,
        });
    }
    summaries
}

fn find(dir: &Path, name: &str) -> Option<Stored> {
    profiles_in(dir)
        .into_iter()
        .find(|s| s.profile.name == name)
}

/// # Errors
///
/// Fails when there is no readable profile of this name.
pub fn load_profile_by_name(dirs: &ProfileDirs, name: &str) -> Result<ControllerProfile> {
    find(&dirs.user, name)
        .or_else(|| find(&dirs.bundled, name))
        .map(|stored| stored.profile)
        .ok_or_else(|| BridgeError::NoProfile(name.into()))
}

/// # Errors
///
/// Fails when the file cannot be read or is no profile.
pub fn load_profile_from_path(path: &Path) -> Result<ControllerProfile> {
    let content = fs::read_to_string(path).map_err(|source| BridgeError::Read {
        path: path.into(),
        source,
    })?;
    // Notepad on Windows may add a byte order mark.
    serde_json::from_str(content.trim_start_matches('\u{feff}')).map_err(|source| {
        BridgeError::Parse {
            path: path.into(),
            source,
        }
    })
}

fn exists(dirs: &ProfileDirs, name: &str) -> bool {
    load_profile_by_name(dirs, name).is_ok()
}

/// The name, or the name with a number when it is taken.
pub fn free_name(dirs: &ProfileDirs, name: &str) -> String {
    let numbered = (2..).map(|n| format!("{name}-{n}"));
    let mut names = std::iter::once(name.to_owned()).chain(numbered);
    names.find(|n| !exists(dirs, n)).unwrap_or_default()
}

/// Save a profile loaded as `original`, None for a new one. Never replaces another profile.
///
/// # Errors
///
/// Fails when the name belongs to another profile, or a file cannot be written or removed.
pub fn store(dirs: &ProfileDirs, profile: &ControllerProfile, original: Option<&str>) -> Result {
    if original != Some(&profile.name) && exists(dirs, &profile.name) {
        return Err(BridgeError::ProfileExists(profile.name.clone()));
    }
    save_profile(dirs, profile)?;
    match original.and_then(|name| find(&dirs.user, name)) {
        Some(old) if old.profile.name != profile.name => {
            fs::remove_file(old.path).map_err(BridgeError::Delete)
        }
        _ => Ok(()),
    }
}

fn save_profile(dirs: &ProfileDirs, profile: &ControllerProfile) -> Result {
    fs::create_dir_all(&dirs.user).map_err(BridgeError::Save)?;
    let path = find(&dirs.user, &profile.name).map_or_else(
        || free_path(&dirs.user, &profile.name),
        |stored| stored.path,
    );
    let json = serde_json::to_string_pretty(profile).map_err(|e| BridgeError::Save(e.into()))?;
    crate::settings::write_file(&path, &json).map_err(BridgeError::Save)
}

/// Deleting an edited bundled profile brings the original back.
///
/// # Errors
///
/// Fails for a bundled or unknown profile, and when the file cannot be removed.
pub fn delete_profile(dirs: &ProfileDirs, name: &str) -> Result {
    if let Some(stored) = find(&dirs.user, name) {
        return fs::remove_file(&stored.path).map_err(BridgeError::Delete);
    }
    match find(&dirs.bundled, name) {
        Some(_) => Err(BridgeError::Bundled),
        None => Err(BridgeError::NoProfile(name.into())),
    }
}

/// A file name made from the profile name. "A b" and "A-b" are two profiles, so they get two files.
fn free_path(dir: &Path, name: &str) -> PathBuf {
    let collected: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    let slug = collected.trim_matches('-');
    let slug = if slug.is_empty() { "profile" } else { slug };
    let mut path = dir.join(format!("{slug}.json"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{slug}-{n}.json"));
        n += 1;
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edited_copy_hides_the_bundled_profile() {
        let root = std::env::temp_dir().join(format!("dragonbridge-test-{}", std::process::id()));
        let dirs = ProfileDirs {
            user: root.join("user"),
            bundled: root.join("bundled"),
        };
        fs::create_dir_all(&dirs.bundled).unwrap();
        let json = include_str!("../../../../profiles/impuls2.json");
        fs::write(dirs.bundled.join("impuls2.json"), json).unwrap();
        let load = || load_profile_by_name(&dirs, "impuls2").unwrap();
        let original = load().locomotive;

        let mut edited = load();
        edited.locomotive = "Mine".into();
        save_profile(&dirs, &edited).unwrap();
        save_profile(&dirs, &edited).unwrap();
        assert_eq!(load().locomotive, "Mine");
        let list = list_profiles(&dirs, "pl");
        assert!(list.len() == 1 && list[0].changed);

        let named = |name: &str| ControllerProfile {
            name: name.into(),
            ..load()
        };
        save_profile(&dirs, &named("A b")).unwrap();
        save_profile(&dirs, &named("A-b")).unwrap();
        assert_eq!(list_profiles(&dirs, "en").len(), 3);

        // Another profile is never replaced, a rename leaves one file.
        assert!(store(&dirs, &named("A b"), None).is_err());
        assert!(store(&dirs, &named("A b"), Some("A-b")).is_err());
        assert_eq!(free_name(&dirs, "A b"), "A b-2");
        store(&dirs, &named("C"), Some("A-b")).unwrap();
        assert!(exists(&dirs, "C") && !exists(&dirs, "A-b"));
        assert_eq!(list_profiles(&dirs, "en").len(), 3);

        delete_profile(&dirs, "impuls2").unwrap();
        assert_eq!(load().locomotive, original);
        assert!(list_profiles(&dirs, "en").iter().all(|p| !p.changed));
        assert!(delete_profile(&dirs, "impuls2").is_err());
        fs::remove_dir_all(&root).unwrap();
    }
}
