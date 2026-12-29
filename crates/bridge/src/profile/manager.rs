use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{ControllerProfile, ProfileSummary};

/// Resolves the profiles directory relative to the executable (dev fallback).
/// An installed app has them in its own folder.
pub fn profiles_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    // In dev: exe is in target/debug, profiles is at repo root
    // Walk up until we find a `profiles` directory
    let mut dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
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

/// Every readable profile in one directory with its file. A leading underscore marks a template.
fn profiles_in(dir: &Path) -> Vec<(PathBuf, ControllerProfile)> {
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
            Ok(p) => found.push((path, p)),
            Err(e) => log::warn!("Skipping invalid profile {path:?}: {e}"),
        }
    }
    found.sort_by(|a, b| a.1.name.cmp(&b.1.name));
    found
}

pub fn list_profiles(dirs: &ProfileDirs, language: &str) -> Vec<ProfileSummary> {
    let mut summaries: Vec<ProfileSummary> = Vec::new();
    let own = profiles_in(&dirs.user);
    let bundled = profiles_in(&dirs.bundled);
    let has = |list: &[(PathBuf, ControllerProfile)], name: &str| {
        list.iter().any(|(_, p)| p.name == name)
    };
    for (_, profile) in own.iter().chain(&bundled) {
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

fn find(dir: &Path, name: &str) -> Option<(PathBuf, ControllerProfile)> {
    profiles_in(dir).into_iter().find(|(_, p)| p.name == name)
}

pub fn load_profile_by_name(dirs: &ProfileDirs, name: &str) -> Result<ControllerProfile, String> {
    find(&dirs.user, name)
        .or_else(|| find(&dirs.bundled, name))
        .map(|(_, p)| p)
        .ok_or_else(|| format!("Profile '{name}' not found"))
}

pub fn load_profile_from_path(path: &Path) -> Result<ControllerProfile, String> {
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    // Notepad on Windows may add a byte order mark.
    serde_json::from_str(content.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("Parse error in {path:?}: {e}"))
}

fn exists(dirs: &ProfileDirs, name: &str) -> bool {
    load_profile_by_name(dirs, name).is_ok()
}

/// The name, or the name with a number when it is taken.
pub fn free_name(dirs: &ProfileDirs, name: &str) -> String {
    let numbered = (2..).map(|n| format!("{name}-{n}"));
    let mut names = std::iter::once(name.to_string()).chain(numbered);
    names.find(|n| !exists(dirs, n)).unwrap_or_default()
}

/// Save a profile loaded as `original`, None for a new one. Never replaces another profile.
pub fn store(
    dirs: &ProfileDirs,
    profile: &ControllerProfile,
    original: Option<&str>,
) -> Result<(), String> {
    if original != Some(&profile.name) && exists(dirs, &profile.name) {
        return Err(format!("A profile named '{}' already exists", profile.name));
    }
    save_profile(dirs, profile)?;
    match original.and_then(|name| find(&dirs.user, name)) {
        Some((path, old)) if old.name != profile.name => {
            fs::remove_file(path).map_err(|e| format!("Failed to delete: {e}"))
        }
        _ => Ok(()),
    }
}

fn save_profile(dirs: &ProfileDirs, profile: &ControllerProfile) -> Result<(), String> {
    fs::create_dir_all(&dirs.user).map_err(|e| e.to_string())?;
    let path = find(&dirs.user, &profile.name)
        .map_or_else(|| free_path(&dirs.user, &profile.name), |(path, _)| path);
    let json = serde_json::to_string_pretty(profile).map_err(|e| e.to_string())?;
    crate::settings::write_file(&path, &json).map_err(|e| format!("Failed to save: {e}"))
}

/// Deleting an edited bundled profile brings the original back.
pub fn delete_profile(dirs: &ProfileDirs, name: &str) -> Result<(), String> {
    if let Some((path, _)) = find(&dirs.user, name) {
        return fs::remove_file(&path).map_err(|e| format!("Failed to delete: {e}"));
    }
    match find(&dirs.bundled, name) {
        Some(_) => Err("A bundled profile cannot be deleted".to_string()),
        None => Err(format!("Profile '{name}' not found")),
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
