use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{BridgeError, Result};
use crate::models::{AxisMapping, ControllerProfile, Game, ProfileSummary};

/// Resolves the profiles directory relative to the executable (dev fallback).
/// An installed app has them in its own folder.
pub fn profiles_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    // In dev: exe is in target/debug, profiles is at repo root
    // Walk up until we find a `profiles` directory
    let mut dir = exe.parent().map_or_default(Path::to_path_buf);
    for _ in 0..6 {
        // Beside the program on Windows, then the places in an app of macOS and in a package of Linux.
        for place in ["profiles", "Resources/profiles", "lib/cab-bridge/profiles"] {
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

/// The files of the profiles in one directory. A leading underscore marks a template, and macOS puts a hidden file beside each
/// one on a foreign disk.
fn files_in(dir: &Path) -> impl Iterator<Item = PathBuf> {
    let files = fs::read_dir(dir).into_iter().flatten().flatten();
    files.map(|entry| entry.path()).filter(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        path.extension().is_some_and(|ext| ext == "json") && !name.starts_with(['_', '.'])
    })
}

/// Why profiles of the user are missing. The original of a damaged copy takes its place.
pub fn unreadable_profiles(dirs: &ProfileDirs) -> Vec<BridgeError> {
    let damaged = files_in(&dirs.user).filter_map(|path| {
        let cause = Box::new(load_profile_from_path(&path).err()?);
        Some(BridgeError::DamagedVehicle { path, cause })
    });
    damaged.collect()
}

/// Every readable profile in one directory with its file.
fn profiles_in(dir: &Path) -> Vec<Stored> {
    let mut found = Vec::new();
    for path in files_in(dir) {
        match load_profile_from_path(&path) {
            Ok(profile) => found.push(Stored { path, profile }),
            Err(e) => tracing::warn!(cause = %e.full(), "An unreadable profile is left out"),
        }
    }
    found.sort_by(|a, b| a.profile.name.cmp(&b.profile.name));
    found
}

/// The games with a file, by name. One of the user hides a bundled one with the same id.
pub fn list_games(dirs: &ProfileDirs) -> Vec<Game> {
    let folders = [&dirs.user, &dirs.bundled].map(|dir| fs::read_dir(dir.join("games")));
    let files = folders.into_iter().flatten().flatten().flatten();
    let mut games: Vec<Game> = Vec::new();
    // At the end, for an installation that lost its file.
    for game in files
        .filter_map(|f| read_game(&f.path()))
        .chain([Game::default()])
    {
        if games.iter().all(|g| g.id != game.id) {
            games.push(game);
        }
    }
    games.sort_by(|a, b| a.name.cmp(&b.name));
    games
}

/// None for another file, and for a game that the app cannot use.
fn read_game(path: &Path) -> Option<Game> {
    if path.extension().is_none_or(|ext| ext != "json") {
        return None;
    }
    let read = read_json::<Game>(path);
    let read = read.inspect_err(|e| {
        tracing::warn!(cause = %e.full(), "An unreadable game is left out");
    });
    let game = read.ok()?;
    let Some(fault) = game.fault() else {
        return Some(game);
    };
    tracing::warn!(cause = %fault, game = %game.id, "A game is left out");
    None
}

pub fn list_profiles(dirs: &ProfileDirs, game: &str, language: &str) -> Vec<ProfileSummary> {
    let mut summaries: Vec<ProfileSummary> = Vec::new();
    let of_game = |dir| {
        let mut all = profiles_in(dir);
        all.retain(|s| s.profile.game == game);
        all
    };
    let mut own = of_game(&dirs.user);
    let bundled = of_game(&dirs.bundled);
    for stored in &mut own {
        complete(&mut stored.profile, &bundled);
    }
    let has = |list: &[Stored], name: &str| list.iter().any(|s| s.profile.name == name);
    for Stored { profile, .. } in own.iter().chain(&bundled) {
        if summaries.iter().any(|s| s.name == profile.name) {
            continue;
        }
        let p = profile.clone().localized(language);
        summaries.push(ProfileSummary {
            changed: has(&own, &p.name) && has(&bundled, &p.name),
            own: has(&own, &p.name),
            name: p.name,
            locomotive: p.locomotive,
            picture: p.picture,
            description: p.description,
        });
    }
    summaries
}

/// An edited copy may be older than the sketches and the scale plates. It takes those of the original, or of the same vehicle
/// when it was renamed. A lever that was given another function gets no plate.
fn complete(profile: &mut ControllerProfile, bundled: &[Stored]) {
    let mut all = bundled.iter().map(|s| &s.profile);
    let Some(original) = all
        .clone()
        .find(|p| p.name == profile.name)
        .or_else(|| all.find(|p| p.locomotive == profile.locomotive))
    else {
        return;
    };
    if profile.picture.is_none() {
        profile.picture.clone_from(&original.picture);
    }
    for axis in profile.axes.iter_mut().filter(|a| a.plate.is_none()) {
        let same = |a: &&AxisMapping| a.index == axis.index && a.mqtt_topic == axis.mqtt_topic;
        axis.plate = original
            .axes
            .iter()
            .find(same)
            .and_then(|a| a.plate.clone());
    }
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
    if let Some(Stored { mut profile, .. }) = find(&dirs.user, name) {
        complete(&mut profile, &profiles_in(&dirs.bundled));
        return Ok(profile);
    }
    find(&dirs.bundled, name)
        .map(|stored| stored.profile)
        .ok_or_else(|| BridgeError::NoProfile(name.into()))
}

/// # Errors
///
/// Fails when the file cannot be read or is no profile.
pub fn load_profile_from_path(path: &Path) -> Result<ControllerProfile> {
    read_json(path)
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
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
    use crate::models::SIMRAIL;

    #[test]
    fn games_come_from_files_and_simrail_is_always_there() {
        let root = std::env::temp_dir().join(format!("cabbridge-games-{}", std::process::id()));
        let dirs = ProfileDirs {
            user: root.join("user"),
            bundled: root.join("bundled"),
        };
        let ids = || -> Vec<String> { list_games(&dirs).into_iter().map(|g| g.id).collect() };
        assert_eq!(ids(), [SIMRAIL]);
        let write = |dir: &Path, file: &str, json: &str| {
            fs::create_dir_all(dir.join("games")).unwrap();
            fs::write(dir.join("games").join(file), json).unwrap();
        };
        let simrail = include_str!("../../../../profiles/games/simrail.json");
        write(&dirs.bundled, "simrail.json", simrail);
        write(
            &dirs.bundled,
            "a.json",
            r#"{"id": "a", "name": "A", "port": 1}"#,
        );
        write(
            &dirs.user,
            "a.json",
            r#"{"id": "a", "name": "A", "port": 2}"#,
        );
        for (file, json) in [
            ("damaged.json", "{"),
            ("port.json", r#"{"id": "b", "name": "B", "port": 0}"#),
            (
                "all.json",
                r##"{"id": "c", "name": "C", "port": 1, "cabTopic": "#"}"##,
            ),
        ] {
            write(&dirs.user, file, json);
        }
        assert_eq!(ids(), ["a", SIMRAIL]);
        assert_eq!(list_games(&dirs)[0].port, 2);
        // What stands in for a lost file is the same game.
        let bundled = list_games(&dirs).remove(1);
        assert!(bundled.texts("de").is_some_and(|t| !t.start.is_empty()));
        let texts = std::collections::BTreeMap::default();
        assert_eq!(Game { texts, ..bundled }, Game::default());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn an_old_copy_takes_the_sketch_and_the_plates_of_its_original() {
        let root = std::env::temp_dir().join(format!("cabbridge-old-{}", std::process::id()));
        let dirs = ProfileDirs {
            user: root.join("user"),
            bundled: root.join("bundled"),
        };
        fs::create_dir_all(&dirs.bundled).unwrap();
        let json = include_str!("../../../../profiles/dragon2-desk.json");
        fs::write(dirs.bundled.join("dragon2-desk.json"), json).unwrap();
        let mut old = load_profile_by_name(&dirs, "dragon2-desk").unwrap();
        old.picture = None;
        for axis in &mut old.axes {
            axis.plate = None;
        }
        old.axes[1].mqtt_topic = "other".into();
        for name in ["dragon2-desk", "Renamed"] {
            old.name = name.into();
            save_profile(&dirs, &old).unwrap();
            let loaded = load_profile_by_name(&dirs, name).unwrap();
            assert_eq!(loaded.picture.as_deref(), Some("dragon"), "{name}");
            let plates = loaded.axes.iter().map(|a| a.plate.as_deref());
            let wanted = [Some("N2"), None, Some("N9"), None];
            assert_eq!(plates.collect::<Vec<_>>(), wanted, "{name}");
        }
        let listed = list_profiles(&dirs, SIMRAIL, "en");
        assert!(listed.len() == 2 && listed.iter().all(|s| s.picture.is_some()));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn an_edited_copy_hides_the_bundled_profile() {
        let root = std::env::temp_dir().join(format!("cabbridge-test-{}", std::process::id()));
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
        let list = list_profiles(&dirs, SIMRAIL, "pl");
        assert!(list.len() == 1 && list[0].changed);

        let named = |name: &str| ControllerProfile {
            name: name.into(),
            ..load()
        };
        save_profile(&dirs, &named("A b")).unwrap();
        save_profile(&dirs, &named("A-b")).unwrap();
        assert_eq!(list_profiles(&dirs, SIMRAIL, "en").len(), 3);

        // Another profile is never replaced, a rename leaves one file.
        assert!(store(&dirs, &named("A b"), None).is_err());
        assert!(store(&dirs, &named("A b"), Some("A-b")).is_err());
        assert_eq!(free_name(&dirs, "A b"), "A b-2");
        store(&dirs, &named("C"), Some("A-b")).unwrap();
        assert!(exists(&dirs, "C") && !exists(&dirs, "A-b"));
        assert_eq!(list_profiles(&dirs, SIMRAIL, "en").len(), 3);

        delete_profile(&dirs, "impuls2").unwrap();
        assert_eq!(load().locomotive, original);
        assert!(
            list_profiles(&dirs, SIMRAIL, "en")
                .iter()
                .all(|p| !p.changed)
        );
        assert!(delete_profile(&dirs, "impuls2").is_err());
        fs::remove_dir_all(&root).unwrap();
    }
}
