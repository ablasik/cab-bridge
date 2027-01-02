//! The installer of the app, and what goes with every download and every sold module: the firmware and the notices.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use crate::licenses::{self, APP, List, hash};
use crate::{Done, Error, command, root, run};

const PACKAGER: &str = "0.11.8";
const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn package() -> Done {
    licenses::check()?;
    // Not in `target`: rust-cache deletes from there what is not a dependency.
    let tools = root().join("build/tools");
    let program = tools
        .join("bin/cargo-packager")
        .with_extension(std::env::consts::EXE_EXTENSION);
    // Does nothing when this version is there.
    run(command("cargo")
        .args(["install", "cargo-packager", "--version", PACKAGER])
        .args(["--locked", "--root"])
        .arg(&tools))?;
    if std::env::consts::OS == "macos" {
        // One Mac builds for both kinds of processor.
        for (target, processor) in [
            ("aarch64-apple-darwin", "arm64"),
            ("x86_64-apple-darwin", "x86_64"),
        ] {
            run(command("rustup").args(["target", "add", target]))?;
            installer(&program, "app,dmg", Some(target))?;
            // The packager takes whatever program it finds.
            run(command("lipo")
                .arg("build/package/CabBridge.app/Contents/MacOS/cab-bridge")
                .args(["-verify_arch", processor]))?;
        }
        return Ok(());
    }
    if std::env::consts::OS == "windows" {
        return installer(&program, "nsis", None);
    }
    app_run()?;
    installer(&program, "deb,appimage", None)
}

/// Builds the app and packs it, for this computer or for another `target`.
fn installer(program: &Path, formats: &str, target: Option<&str>) -> Done {
    let mut build = command("cargo");
    build
        .args(["build", "--profile", "installer", "--locked"])
        .args(["-p", "cab-bridge-app"]);
    let mut pack = command(&program.to_string_lossy());
    pack.args(["--profile", "installer", "--packages", "cab-bridge-app"])
        .args(["--formats", formats]);
    if let Some(target) = target {
        build.args(["--target", target]);
        pack.args(["--target", target]);
    }
    run(&mut build)?;
    run(&mut pack)
}

/// Fetches the start program of an `AppImage` before cargo-packager does: that one gives it a mode with which only its owner may
/// run it, and appimagetool refuses such a file.
fn app_run() -> Done {
    let cache = std::env::var_os("XDG_CACHE_HOME").map_or_else(
        || PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache"),
        PathBuf::from,
    );
    let sum = match std::env::consts::ARCH {
        "x86_64" => "f30140a43a0a59e46db21bdefdf749b9e9f2c6946e92afabbacf98b8ae73fb4f",
        "aarch64" => "072f17c0895a85c490282fe5395c5007e5fc75da727e553b3b8fb680feb11578",
        other => return Err(format!("no AppImage for {other}").into()),
    };
    let name = format!("AppRun-{}", std::env::consts::ARCH);
    let file = cache.join(".cargo-packager/AppImage").join(&name);
    run(command("curl")
        .args(["--fail", "--silent", "--show-error", "--location"])
        .args(["--create-dirs", "--output"])
        .arg(&file)
        .arg(format!(
            "https://github.com/tauri-apps/binary-releases/releases/download/apprun-old/{name}"
        )))?;
    // It goes into the AppImage and runs on every computer that starts it.
    if hash(&fs::read(&file)?) != sum {
        fs::remove_file(&file)?;
        return Err(format!("{name} is not the file that we know").into());
    }
    run(command("chmod").arg("755").arg(&file))
}

/// What a release passes on, in alphabetical order.
const IMAGES: [&str; 2] = ["cabbridge-pico2.uf2", "cabbridge-pico2w.uf2"];

fn said(program: &str, args: &[&str]) -> Result<Vec<u8>, Error> {
    let out = command(program).args(args).output()?;
    if !out.status.success() {
        return Err(format!("{program}: {}", String::from_utf8_lossy(&out.stderr)).into());
    }
    Ok(out.stdout)
}

fn name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// The images to pass on.
fn images() -> Result<Vec<PathBuf>, Error> {
    let mut images: Vec<PathBuf> = fs::read_dir(root().join("build/firmware"))?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "uf2"))
        .collect();
    images.sort();
    if !images.iter().map(|i| name(i)).eq(IMAGES) {
        let text = "build/firmware must hold these images and no other";
        return Err(format!("{text}: {IMAGES:?}. Run cargo tool firmware.").into());
    }
    Ok(images)
}

/// The images with the list of their checksums.
fn pass_images(images: &[PathBuf], out: &Path) -> Done {
    fs::create_dir_all(out.join("firmware"))?;
    let mut sums = String::new();
    for image in images {
        let file = name(image);
        fs::copy(image, out.join("firmware").join(&file))?;
        writeln!(sums, "{}  firmware/{file}", hash(&fs::read(image)?))?;
    }
    Ok(fs::write(out.join("SHA256SUMS.txt"), sums)?)
}

/// What the firmware is made of.
const SOURCES: [&str; 3] = ["crates/pico", "crates/firmware", "crates/brand"];

/// The images, once it is sure that they, the source and the tag belong together.
fn matching() -> Result<Vec<PathBuf>, Error> {
    if !said("git", &["status", "--porcelain", "--untracked-files=no"])?.is_empty() {
        return Err("Uncommitted changes: the source would not match the firmware.".into());
    }
    let new = ["ls-files", "--others", "--exclude-standard"];
    if !said("git", &[&new[..], &SOURCES].concat())?.is_empty() {
        return Err(format!("New files in {SOURCES:?}: the source would miss them.").into());
    }
    // On GitHub the name of the release is the tag.
    if std::env::var("GITHUB_REF_TYPE").is_ok_and(|t| t == "tag")
        && std::env::var("GITHUB_REF_NAME").ok() != Some(format!("v{VERSION}"))
    {
        return Err(format!("the tag must be v{VERSION}, the version in Cargo.toml").into());
    }
    let images = images()?;
    let last = ["log", "-1", "--format=%ct", "--"];
    let last = said("git", &[&last[..], &SOURCES].concat())?;
    let last = Duration::from_secs(String::from_utf8(last)?.trim().parse()?);
    for image in &images {
        if fs::metadata(image)?
            .modified()?
            .duration_since(UNIX_EPOCH)?
            < last
        {
            return Err(format!(
                "{} is older than the firmware: run cargo tool firmware",
                image.display()
            )
            .into());
        }
    }
    Ok(images)
}

pub fn bundle() -> Done {
    licenses::check()?;
    let images = matching()?;
    let name = format!("cabbridge-{VERSION}-firmware");
    let out = root().join("build/release").join(name);
    if out.exists() {
        fs::remove_dir_all(&out)?;
    }
    fs::create_dir_all(&out)?;
    pass_images(&images, &out)?;
    fs::copy(root().join("LICENSE"), out.join("LICENSE.txt"))?;
    fs::write(out.join("NOTICES.txt"), notices()?)?;
    let commit = String::from_utf8(said("git", &["rev-parse", "--short=12", "HEAD"])?)?;
    let readme = include_str!("../release/README.txt")
        .replace("{version}", VERSION)
        .replace("{commit}", commit.trim());
    fs::write(out.join("README.txt"), readme)?;
    println!("{}", out.display());
    Ok(())
}

/// Every entry of the list, each different text once.
fn notices() -> Result<String, Error> {
    let list: List = serde_json::from_slice(&fs::read(root().join(APP))?)?;
    let mut out = format!("CabBridge {VERSION}: notices of the software it contains\n");
    // The entry that first showed each text, by the number of the text.
    let mut shown: HashMap<&str, String> = HashMap::new();
    for e in &list.entries {
        let title = format!("{} {}", e.name, e.version);
        let line = "=".repeat(72);
        writeln!(out, "\n{line}\n{}: {title}\nLicence: {}", e.kind, e.license)?;
        for url in &e.sources {
            writeln!(out, "Text from: {url}")?;
        }
        if let Some(note) = &e.note {
            writeln!(out, "Note: {note}")?;
        }
        for id in &e.texts {
            if let Some(before) = shown.get(id.as_str()) {
                writeln!(out, "\n(text of {before} above)")?;
            } else {
                let text = list.texts.get(id).ok_or_else(|| format!("no text {id}"))?;
                writeln!(out, "\n{text}")?;
                shown.insert(id, title.clone());
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_images_get_their_checksums() {
        let folder = tempfile::tempdir().unwrap();
        let image = folder.path().join("a.uf2");
        fs::write(&image, "image").unwrap();
        pass_images(&[image], folder.path()).unwrap();
        let sums = fs::read_to_string(folder.path().join("SHA256SUMS.txt")).unwrap();
        assert_eq!(sums, format!("{}  firmware/a.uf2\n", hash(b"image")));
        assert!(folder.path().join("firmware/a.uf2").exists());
    }

    #[test]
    fn the_notices_name_what_is_in_the_firmware() {
        let notices = notices().unwrap();
        for part in [
            "Raspberry Pi Pico SDK",
            "TinyUSB",
            "smoltcp",
            "newlib",
            "htmx",
        ] {
            assert!(notices.contains(part), "{part}");
        }
    }
}
