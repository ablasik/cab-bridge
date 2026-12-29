//! The installer of the app, and what the LGPL parts of the firmware ask for beside every download and every sold module:
//! notices, the text of the licence, the exact arduino-pico core, our source, the build steps and the written offer.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::firmware::arduino_data;
use crate::licenses::{
    self, APP, Library, List, SKETCH, built_core, core_version, hash, libraries, library_folder,
};
use crate::{Done, Error, command, root, run};

const PACKAGER: &str = "0.11.8";
const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn package() -> Done {
    licenses::check()?;
    let tools = root().join("target/tools");
    let program = tools
        .join("bin/cargo-packager")
        .with_extension(std::env::consts::EXE_EXTENSION);
    if !program.exists() {
        run(command("cargo")
            .args(["install", "cargo-packager", "--version", PACKAGER])
            .args(["--locked", "--root"])
            .arg(&tools))?;
    }
    run(command("cargo").args(["build", "--release", "--locked", "-p", "dragon-bridge-app"]))?;
    let formats = match std::env::consts::OS {
        "windows" => "nsis",
        "macos" => "app,dmg",
        _ => "deb,appimage",
    };
    run(command(&program.to_string_lossy())
        .args(["--release", "--packages", "dragon-bridge-app"])
        .args(["--formats", formats]))
}

/// What a release passes on, in alphabetical order.
const IMAGES: [&str; 2] = ["dragonbridge-pico2.uf2", "dragonbridge-pico2w.uf2"];

fn said(program: &str, args: &[&str]) -> Result<Vec<u8>, Error> {
    let out = command(program).args(args).output()?;
    if !out.status.success() {
        return Err(format!("{program}: {}", String::from_utf8_lossy(&out.stderr)).into());
    }
    Ok(out.stdout)
}

pub fn copy_folder(from: &Path, to: &Path) -> Done {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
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

/// The arduino-pico core as arduino-cli downloaded it.
struct Core {
    version: String,
    url: String,
    /// As the index writes it.
    checksum: String,
    /// Name of the packed file, and where it lies.
    zip: String,
    cached: PathBuf,
    bytes: Vec<u8>,
    sha256: String,
}

impl Core {
    fn read(data: &Path, sketch: &str) -> Result<Self, Error> {
        let version = core_version(sketch)?;
        // The index names its checksum.
        let index = fs::read(data.join("package_rp2040_index.json"))?;
        let index: Value = serde_json::from_slice(&index)?;
        let platforms = index
            .pointer("/packages/0/platforms")
            .and_then(Value::as_array);
        let platform = platforms
            .and_then(|all| all.iter().find(|p| p["version"] == version.as_str()))
            .ok_or("the index of arduino-pico does not know this core")?;
        let text = |key: &str| platform[key].as_str().unwrap_or_default().to_owned();
        let (url, checksum) = (text("url"), text("checksum"));
        let zip = format!("rp2040-{version}.zip");
        let cached = data.join("staging/packages").join(&zip);
        if !cached.exists() {
            let file = cached.display();
            return Err(format!("{file} not found. Download {url} ({checksum}) there.").into());
        }
        let bytes = fs::read(&cached)?;
        let sha256 = hash(&bytes);
        if format!("SHA-256:{sha256}") != checksum {
            return Err(format!("{zip} does not match the checksum of the index").into());
        }
        Ok(Self {
            version,
            url,
            checksum,
            zip,
            cached,
            bytes,
            sha256,
        })
    }

    /// The packed core, and its licence on its own.
    fn pass_on(&self, out: &Path) -> Done {
        fs::write(out.join(&self.zip), &self.bytes)?;
        let cached = self.cached.to_string_lossy();
        let license = format!("rp2040-{}/LICENSE", self.version);
        let lgpl = said("unzip", &["-p", &cached, &license])?;
        Ok(fs::write(out.join("LICENSE-LGPL-2.1.txt"), lgpl)?)
    }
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

/// The texts for the buyer. `folder`: that of the core.
fn letters(out: &Path, core: &Core, commit: &str, folder: &str) -> Done {
    let short = commit.get(..12).unwrap_or(commit);
    for (file, template) in [
        ("README.txt", include_str!("../release/README.txt")),
        (
            "NOTICE-ON-PACKAGE.txt",
            include_str!("../release/NOTICE-ON-PACKAGE.txt"),
        ),
        (
            "WRITTEN-OFFER.template.txt",
            include_str!("../release/WRITTEN-OFFER.template.txt"),
        ),
        ("REBUILD.txt", include_str!("../release/REBUILD.txt")),
    ] {
        let filled = template
            .replace("{version}", VERSION)
            .replace("{core}", &core.version)
            .replace("{zip}", &core.zip)
            .replace("{commit}", short)
            .replace("{folder}", folder)
            .replace("{url}", &core.url)
            .replace("{checksum}", &core.checksum);
        fs::write(out.join(file), filled)?;
    }
    Ok(())
}

/// The images, once it is sure that they, the source and the tag belong together.
fn matching() -> Result<Vec<PathBuf>, Error> {
    if !said("git", &["status", "--porcelain", "--untracked-files=no"])?.is_empty() {
        return Err("Uncommitted changes: the source would not match the firmware.".into());
    }
    let new = said(
        "git",
        &["ls-files", "--others", "--exclude-standard", "src-firmware"],
    )?;
    if !new.is_empty() {
        return Err("New files in src-firmware: the source would miss them.".into());
    }
    // On GitHub the name of the release is the tag.
    if std::env::var("GITHUB_REF_TYPE").is_ok_and(|t| t == "tag")
        && std::env::var("GITHUB_REF_NAME").ok() != Some(format!("v{VERSION}"))
    {
        return Err(format!("the tag must be v{VERSION}, the version in Cargo.toml").into());
    }
    let images = images()?;
    let last = said("git", &["log", "-1", "--format=%ct", "--", "src-firmware"])?;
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
    let data = arduino_data().ok_or("no Arduino data: run cargo tool firmware once")?;
    let sketch = fs::read_to_string(root().join(SKETCH))?;
    let core = Core::read(&data, &sketch)?;

    let out = root()
        .join("build/release")
        .join(format!("dragonbridge-{VERSION}-notices"));
    if out.exists() {
        fs::remove_dir_all(&out)?;
    }
    fs::create_dir_all(&out)?;
    core.pass_on(&out)?;
    fs::copy(
        root().join("LICENSE"),
        out.join("LICENSE-DragonBridge-MIT.txt"),
    )?;

    // Our source: what the firmware is built from, and the tool that builds it.
    let commit = String::from_utf8(said("git", &["rev-parse", "HEAD"])?)?;
    let commit = commit.trim();
    run(command("git")
        .args(["archive", "--format=tar.gz", "-o"])
        .arg(out.join("source.tar.gz"))
        .args(["HEAD", "src-firmware", "crates/tools", ".cargo"])
        .args(["Cargo.toml", "Cargo.lock", "LICENSE", "README.md"]))?;

    let mut kept = Vec::new();
    for Library {
        name: library,
        version,
    } in libraries(&sketch)?
    {
        let folder = library_folder(&data, &library, &version)?;
        copy_folder(&folder, &out.join("libraries").join(name(&folder)))?;
        kept.push(name(&folder));
    }
    let folder = built_core(&data, &core.version)?;
    let folder = name(&folder);
    fs::copy(
        data.join("internal").join(&folder).join("installed.json"),
        out.join("core-installed.json"),
    )?;

    pass_images(&images, &out)?;
    let manifest = json!({
        "version": VERSION,
        "commit": commit,
        "core": { "version": core.version, "zip": core.zip, "sha256": core.sha256, "url": core.url, "folder": folder },
        "libraries": kept,
    });
    fs::write(
        out.join("manifest.json"),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    fs::write(out.join("NOTICES.txt"), notices()?)?;

    letters(&out, &core, commit, &folder)?;
    println!("{}", out.display());
    Ok(())
}

/// Every entry of the list, each different text once.
fn notices() -> Result<String, Error> {
    let list: List = serde_json::from_slice(&fs::read(root().join(APP))?)?;
    let mut out = format!("DragonBridge {VERSION}: notices of the software it contains\n");
    // The first that has a text, by the number of the text.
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

/// Both images, as they are passed on and as they were built again, have the checksum of the list.
fn compare(bundle: &Path, rebuilt: &Path) -> Done {
    let list = fs::read_to_string(bundle.join("SHA256SUMS.txt"))?;
    let lines: Vec<_> = list.lines().filter_map(|l| l.split_once("  ")).collect();
    let files = IMAGES.map(|image| format!("firmware/{image}"));
    if lines.len() != list.lines().count() || !lines.iter().map(|l| l.1).eq(files.iter()) {
        return Err(format!("SHA256SUMS.txt must name these files: {files:?}").into());
    }
    let mut same = true;
    for (sum, file) in lines {
        for (folder, what) in [(bundle, "passed on"), (rebuilt, "built again")] {
            let fits = hash(&fs::read(folder.join(file))?) == sum;
            let word = if fits { "same     " } else { "DIFFERENT" };
            println!("{word} {file}, {what}");
            same &= fits;
        }
    }
    if same {
        Ok(())
    } else {
        Err("the images differ".into())
    }
}

/// Proves that the firmware can be built again from the folder of `bundle`: unpacks the source, puts its core and its
/// libraries into a fresh data folder of arduino-cli, builds and compares the checksums.
pub fn verify(bundle: &Path) -> Done {
    let bundle = bundle.canonicalize()?;
    let manifest: Value = serde_json::from_slice(&fs::read(bundle.join("manifest.json"))?)?;
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let work = std::env::temp_dir().join(format!("dragonbridge-relink-{}", std::process::id()));
    let (src, data) = (work.join("src"), work.join("data"));
    let internal = data.join("internal");
    fs::create_dir_all(&src)?;
    fs::create_dir_all(&internal)?;
    fs::create_dir_all(work.join("tmp"))?;
    let built = (|| {
        run(command("tar")
            .arg("-xzf")
            .arg(bundle.join("source.tar.gz"))
            .arg("-C")
            .arg(&src))?;
        // The compilers are those that arduino-cli fetched for the core, to save the download.
        let normal = arduino_data().ok_or("no Arduino data")?.join("internal");
        for entry in fs::read_dir(normal)? {
            let path = entry?.path();
            if name(&path).starts_with("rp2040_pqt-") {
                copy_folder(&path, &internal.join(name(&path)))?;
            }
        }
        let core = manifest.get("core").ok_or("manifest.json: no core")?;
        run(command("unzip")
            .arg("-q")
            .arg(bundle.join(text(&core["zip"])))
            .arg("-d")
            .arg(&work))?;
        let folder = internal.join(text(&core["folder"]));
        fs::rename(
            work.join(format!("rp2040-{}", text(&core["version"]))),
            &folder,
        )?;
        fs::copy(
            bundle.join("core-installed.json"),
            folder.join("installed.json"),
        )?;
        let libraries = manifest.get("libraries").and_then(Value::as_array);
        for library in libraries.into_iter().flatten() {
            let library = text(library);
            copy_folder(
                &bundle.join("libraries").join(&library),
                &internal.join(&library),
            )?;
        }
        run(command("cargo")
            .current_dir(&src)
            .args(["tool", "firmware"])
            .env("ARDUINO_DIRECTORIES_DATA", &data)
            .env("CARGO_TARGET_DIR", work.join("target"))
            .env("TMPDIR", work.join("tmp")))?;
        compare(&bundle, &src.join("build"))
    })();
    fs::remove_dir_all(&work)?;
    built
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_images_with_their_checksums_pass() {
        let folder = tempfile::tempdir().unwrap();
        let (bundle, rebuilt) = (folder.path().join("a"), folder.path().join("b"));
        let list = |files: &[&str]| {
            let line = |f: &&str| format!("{}  firmware/{f}\n", hash(b"image"));
            let lines: Vec<_> = files.iter().map(line).collect();
            fs::write(bundle.join("SHA256SUMS.txt"), lines.concat()).unwrap();
        };
        for folder in [&bundle, &rebuilt] {
            fs::create_dir_all(folder.join("firmware")).unwrap();
            for image in IMAGES {
                fs::write(folder.join("firmware").join(image), "image").unwrap();
            }
        }
        for wrong in [&[][..], &IMAGES[..1], &[IMAGES[0], IMAGES[0]]] {
            list(wrong);
            assert!(compare(&bundle, &rebuilt).is_err(), "{wrong:?}");
        }
        list(&IMAGES);
        compare(&bundle, &rebuilt).unwrap();
        for folder in [&bundle, &rebuilt] {
            let image = folder.join("firmware").join(IMAGES[1]);
            fs::write(&image, "other").unwrap();
            assert!(compare(&bundle, &rebuilt).is_err());
            fs::write(&image, "image").unwrap();
        }
    }
}
