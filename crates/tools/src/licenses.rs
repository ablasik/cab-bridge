//! Collects the licence notices of everything that an installer, a firmware image or the website contains. Fails on a
//! licence that is unknown or copyleft and has no decision in license-decisions.json.
//!
//! Needs the crates (cargo fetch) and the Arduino libraries (cargo tool firmware, once).

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use regex_lite::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::firmware::arduino_data;
use crate::policy::{Verdict, judge, normalize};
use crate::{Done, Error, command, root};

/// What the app shows, and the notices of a release are made from: the app and the firmware.
pub const APP: &str = "crates/app/assets/licenses.json";
const SITE: &str = "crates/site/assets/licenses.json";
const NOTICES: &str = "crates/tools/notices";
pub const SKETCH: &str = "src-firmware/firmware/sketch.yaml";
const HTMX: &str = "src-firmware/firmware/htmx.js.h";

/// Everything the lists are made from. A change in one of them makes the lists stale.
const INPUTS: [&str; 7] = [
    "Cargo.lock",
    SKETCH,
    HTMX,
    "crates/tools/license-decisions.json",
    "crates/tools/notices/roboto.txt",
    "crates/tools/notices/solidcraft.txt",
    "crates/tools/notices/sources.json",
];

#[derive(Deserialize, Serialize)]
pub struct List {
    inputs: String,
    pub entries: Vec<Entry>,
    /// Every text once, by its number.
    pub texts: BTreeMap<String, String>,
}

#[derive(Deserialize, Serialize)]
pub struct Entry {
    pub kind: String,
    pub name: String,
    pub version: String,
    pub license: String,
    pub texts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    decision: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Deserialize)]
struct Decision {
    reason: String,
    /// There is no text to be had.
    #[serde(default, rename = "noText")]
    no_text: bool,
}

/// Texts the packages do not ship, fetched from the official repositories.
#[derive(Deserialize)]
struct Fetched {
    files: Vec<String>,
    urls: Vec<String>,
    note: Option<String>,
}

pub fn hash(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn read(path: impl AsRef<Path>) -> Result<String, Error> {
    let path = root().join(path);
    let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    Ok(text.trim().into())
}

fn inputs() -> Result<String, Error> {
    let mut all = String::new();
    for file in INPUTS {
        all += &format!("{file}\0{}\0", read(file)?);
    }
    Ok(hash(all.as_bytes()))
}

/// Stops a release when a dependency changed and the lists were not made again.
pub fn check() -> Done {
    let now = inputs()?;
    for file in [APP, SITE] {
        let list: List = serde_json::from_str(&read(file)?)?;
        if list.inputs != now {
            return Err(format!(
                "{file} is out of date: a lock file, the firmware libraries or the decisions changed. Run cargo tool licenses."
            )
            .into());
        }
    }
    Ok(())
}

/// Licence files at the top of a package folder.
fn texts_in(folder: &Path) -> Result<Vec<String>, Error> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let starts = ["license", "licence", "copying", "notice", "unlicense"];
        if entry.file_type()?.is_file() && starts.iter().any(|s| name.starts_with(s)) {
            files.push(entry.path());
        }
    }
    files.sort();
    files.iter().map(read).collect()
}

/// The licence comment at the top of a source file, without the comment marks.
fn header_comment(file: &Path) -> Result<String, Error> {
    let source = read(file)?;
    let comment = source
        .split_once("/*")
        .and_then(|(_, rest)| rest.split_once("*/"));
    let (comment, _) = comment.ok_or("no comment at the top")?;
    let lines = comment.lines().map(|l| {
        let l = l.trim_start();
        l.strip_prefix("* ")
            .or(l.strip_prefix('*'))
            .unwrap_or(l)
            .trim_end()
    });
    Ok(lines.collect::<Vec<_>>().join("\n").trim().into())
}

struct Collector {
    decisions: HashMap<String, Decision>,
    sources: HashMap<String, Fetched>,
    entries: Vec<Entry>,
    texts: BTreeMap<String, String>,
    problems: Vec<String>,
}

impl Collector {
    fn new() -> Result<Self, Error> {
        Ok(Self {
            decisions: serde_json::from_str(&read("crates/tools/license-decisions.json")?)?,
            sources: serde_json::from_str(&read(Path::new(NOTICES).join("sources.json"))?)?,
            entries: Vec::new(),
            texts: BTreeMap::new(),
            problems: Vec::new(),
        })
    }

    fn add(
        &mut self,
        kind: &str,
        name: &str,
        version: &str,
        license: &str,
        texts: Vec<String>,
    ) -> Done {
        let id = format!("{kind}:{name}");
        let fetched = self.sources.get(&id);
        let texts = match fetched {
            Some(f) => {
                let read = |file: &String| read(Path::new(NOTICES).join(file));
                f.files.iter().map(read).collect::<Result<_, _>>()?
            }
            None => texts,
        };
        let license = normalize(license);
        let decision = self.decisions.get(&id);
        let verdict = judge(&license);
        if verdict != Verdict::Fine && decision.is_none() {
            let problem = format!("{id}@{version}: {license} ({verdict:?})");
            self.problems.push(problem);
        }
        if texts.is_empty() && !decision.is_some_and(|d| d.no_text) {
            self.problems
                .push(format!("{id}@{version}: no licence text"));
        }
        let numbers = texts.into_iter().map(|text| {
            let number = hash(text.as_bytes())[..10].to_string();
            self.texts.insert(number.clone(), text);
            number
        });
        let texts = numbers.collect();
        self.entries.push(Entry {
            kind: kind.into(),
            name: name.into(),
            version: version.into(),
            license,
            texts,
            decision: decision.map(|d| d.reason.clone()),
            sources: fetched.map_or(Vec::new(), |f| f.urls.clone()),
            note: fetched.and_then(|f| f.note.clone()),
        });
        Ok(())
    }

    /// Normal dependencies of one of our crates on the given systems.
    fn crates(&mut self, of: &str, targets: &[&str]) -> Done {
        let meta = cargo(&["metadata", "--locked", "--format-version", "1"])?;
        let meta: Value = serde_json::from_str(&meta)?;
        let mut found: BTreeMap<String, &Value> = BTreeMap::new();
        for target in targets {
            // The tree knows better than the metadata which features are on without the tests.
            let tree = cargo(&[
                "tree", "--locked", "-p", of, "--target", target, "-e", "normal", "--prefix",
                "none", "--format", "{p}",
            ])?;
            for line in tree.lines() {
                let mut words = line.split(' ');
                let (Some(name), Some(version)) = (words.next(), words.next()) else {
                    continue;
                };
                let version = version.trim_start_matches('v');
                let packages = meta["packages"].as_array().into_iter().flatten();
                let is_it = |p: &&Value| p["name"] == name && p["version"] == version;
                let package = packages.into_iter().find(is_it);
                let package = package.ok_or_else(|| format!("{line}: not in the metadata"))?;
                // Our own crates have no source.
                if !package["source"].is_null() {
                    found.insert(format!("{name}@{version}"), package);
                }
            }
        }
        for package in found.values() {
            let text = |key: &str| package[key].as_str().unwrap_or_default();
            let (name, license) = (text("name"), text("license"));
            let folder = Path::new(text("manifest_path")).parent();
            let mut texts = texts_in(folder.ok_or("a crate without a folder")?)?;
            if texts.is_empty() {
                // Published without its licence file: the notice names the holders and where the text is.
                let authors: Vec<_> = package["authors"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .collect();
                let authors: Vec<_> = authors.iter().filter_map(|a| a.as_str()).collect();
                let authors = match authors.join(", ") {
                    none if none.is_empty() => "see the repository".into(),
                    some => some,
                };
                let place = match text("repository") {
                    "" => format!("https://crates.io/crates/{name}"),
                    place => place.into(),
                };
                texts.push(format!(
                    "{license}\n\nAuthors: {authors}\nThe published crate has no licence file. Text: {place}"
                ));
            }
            self.add("crate", name, text("version"), license, texts)?;
        }
        let version = said("rustc", &["--version"])?;
        let version = version.split(' ').nth(1).unwrap_or("?").to_string();
        self.add(
            "crate",
            "Rust standard library",
            &version,
            "MIT OR Apache-2.0",
            vec![rust_text("MIT.txt")?, rust_text("Apache-2.0.txt")?],
        )
    }

    /// Fonts and code that we carry in the repository.
    fn own_copies(&mut self) -> Done {
        for (name, file) in [
            ("IBM Plex Sans", "OFL-Plex-Sans.txt"),
            ("IBM Plex Mono", "OFL-Plex-Mono.txt"),
        ] {
            let text = read(Path::new("crates/ui/fonts").join(file))?;
            self.add("file", name, "", "OFL-1.1", vec![text])?;
        }
        let text = read(Path::new(NOTICES).join("solidcraft.txt"))?;
        let name = "SolidCraft (fonts and texts of crates/ui are adapted from it)";
        self.add("file", name, "", "MIT", vec![text])
    }

    /// What the .uf2 images contain.
    fn firmware(&mut self) -> Done {
        let data = arduino_data().ok_or("no Arduino data: run cargo tool firmware once")?;
        let sketch = read(SKETCH)?;
        for (name, version) in libraries(&sketch) {
            // Read from the files of the library. A new one fails here.
            let license = match name.as_str() {
                // It has no licence file: its README says "MIT license, all text above must be included".
                "Adafruit ST7735 and ST7789 Library" => "MIT",
                "Adafruit GFX Library" => "BSD-2-Clause",
                "Adafruit BusIO" => "MIT",
                _ => return Err(format!("{name}: its licence is not in licenses.rs").into()),
            };
            let folder = library_folder(&data, &name, &version)?.join(&name);
            let mut texts = texts_in(&folder)?;
            if name.contains("ST7735") {
                texts.push(read(folder.join("README.txt"))?);
            }
            self.add("arduino", &name, &version, license, texts)?;
        }

        // The core and what it links into the image, checked in the linker map of the build.
        let core = core_version(&sketch)?;
        let folder = core_folder(&data, &core)?;
        for (name, license, file) in [
            (
                "arduino-pico core and its libraries",
                "LGPL-2.1-or-later",
                "LICENSE",
            ),
            (
                "ArduinoCore-API",
                "LGPL-2.1-only",
                "ArduinoCore-API/LICENSE",
            ),
            (
                "Raspberry Pi Pico SDK",
                "BSD-3-Clause",
                "pico-sdk/LICENSE.TXT",
            ),
            ("TinyUSB", "MIT", "pico-sdk/lib/tinyusb/LICENSE"),
            ("lwIP", "BSD-3-Clause", "pico-sdk/lib/lwip/COPYING"),
            ("BearSSL", "MIT", "tools/libbearssl/bearssl/LICENSE.txt"),
            (
                "cyw43-driver",
                "LicenseRef-RaspberryPi-chips-only",
                "pico-sdk/lib/cyw43-driver/LICENSE.RP",
            ),
        ] {
            let text = read(folder.join(file))?;
            self.add("firmware", name, &core, license, vec![text])?;
        }
        self.add(
            "firmware",
            "CYW43439 Wi-Fi radio firmware (Pico 2 W only)",
            &core,
            "LicenseRef-unknown-radio-blob",
            vec![],
        )?;
        // Other code in the image, seen in the linker maps of both boards.
        for (name, file) in [
            (
                "TinyUSB dhserver.c (Sergey Fetisov, via dhcp.c)",
                "pico-sdk/lib/tinyusb/lib/networking/dhserver.c",
            ),
            (
                "MicroPython DHCP server (WiFi library, Pico 2 W only)",
                "libraries/WiFi/src/dhcpserver/dhcpserver.c",
            ),
        ] {
            let text = header_comment(&folder.join(file))?;
            self.add("firmware", name, &core, "MIT", vec![text])?;
        }
        // The toolchain ships no licence files. The Rust toolchain carries the same GCC exception and GPL texts.
        self.add(
            "firmware",
            "libgcc and libstdc++ (GCC runtime of the toolchain)",
            "GCC 16.1.0",
            "GPL-3.0-or-later WITH GCC-exception-3.1",
            vec![
                rust_text("GCC-exception-3.1.txt")?,
                rust_text("GPL-3.0-or-later.txt")?,
            ],
        )?;
        self.add(
            "firmware",
            "newlib (libc, libm, libgloss of the toolchain)",
            "toolchain 5.0.0",
            "LicenseRef-newlib",
            vec![],
        )?;
        // Two hinted faces, drawn into ips_assets.h.
        let roboto = read(Path::new(NOTICES).join("roboto.txt"))?;
        self.add("firmware", "Roboto", "2.001047", "Apache-2.0", vec![roboto])?;
        let htmx = read(HTMX)?;
        let version = Regex::new(r"htmx (\d[\w.]*)")?.captures(&htmx);
        let version = version.filter(|_| htmx.contains("Zero-Clause BSD"));
        let version = version.ok_or("htmx.js.h: no version or licence line")?;
        let text = read("crates/tools/htmx-license.txt")?;
        self.add("firmware", "htmx", &version[1], "0BSD", vec![text])
    }

    fn write(self, file: &str) -> Done {
        if !self.problems.is_empty() {
            return Err(format!("{file}:\n{}", self.problems.join("\n")).into());
        }
        println!(
            "{file}: {} entries, {} texts",
            self.entries.len(),
            self.texts.len()
        );
        let list = List {
            inputs: inputs()?,
            entries: self.entries,
            texts: self.texts,
        };
        fs::write(root().join(file), serde_json::to_string(&list)? + "\n")?;
        Ok(())
    }
}

/// Name and version of each Arduino library of the sketch.
pub fn libraries(sketch: &str) -> Vec<(String, String)> {
    let line = Regex::new(r"(?m)- ([^\n(]+?) \((\d[^)]*)\)$").expect("a fixed expression");
    line.captures_iter(sketch)
        .map(|m| (m[1].to_string(), m[2].to_string()))
        .filter(|(name, _)| !name.starts_with("platform:"))
        .collect()
}

pub fn core_version(sketch: &str) -> Result<String, Error> {
    let found = Regex::new(r"rp2040:rp2040 \((\d[^)]*)\)")?.captures(sketch);
    Ok(found.ok_or("sketch.yaml names no core")?[1].into())
}

/// A folder in the data of arduino-cli by the start of its name.
fn internal(data: &Path, start: &str) -> Result<PathBuf, Error> {
    let entries = fs::read_dir(data.join("internal"))?;
    let mut paths = entries.filter_map(|e| Some(e.ok()?.path()));
    let found = paths.find(|p| {
        p.file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with(start))
    });
    found.ok_or_else(|| format!("no {start}: run cargo tool firmware once").into())
}

pub fn library_folder(data: &Path, name: &str, version: &str) -> Result<PathBuf, Error> {
    internal(data, &format!("{}_{version}_", name.replace(' ', "_")))
}

/// The folder where a build by profile keeps the core.
pub fn built_core(data: &Path, version: &str) -> Result<PathBuf, Error> {
    internal(data, &format!("rp2040_rp2040_{version}_"))
}

/// The core as a build by profile keeps it, or as the board manager installs it.
pub fn core_folder(data: &Path, version: &str) -> Result<PathBuf, Error> {
    let managed = data.join("packages/rp2040/hardware/rp2040").join(version);
    if managed.exists() {
        return Ok(managed);
    }
    built_core(data, version)
}

fn cargo(args: &[&str]) -> Result<String, Error> {
    let out = command("cargo").args(args).output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into());
    }
    Ok(String::from_utf8(out.stdout)?)
}

fn said(program: &str, args: &[&str]) -> Result<String, Error> {
    let out = Command::new(program).args(args).output()?;
    Ok(String::from_utf8(out.stdout)?.trim().into())
}

fn rust_text(file: &str) -> Result<String, Error> {
    let sysroot = said("rustc", &["--print", "sysroot"])?;
    read(
        Path::new(&sysroot)
            .join("share/doc/rust/licenses")
            .join(file),
    )
}

pub fn write() -> Done {
    let mut app = Collector::new()?;
    app.own_copies()?;
    app.crates(
        "dragon-bridge-app",
        &[
            "x86_64-pc-windows-msvc",
            "aarch64-apple-darwin",
            "x86_64-unknown-linux-gnu",
        ],
    )?;
    app.firmware()?;
    app.write(APP)?;
    let mut site = Collector::new()?;
    site.crates("dragon-bridge-web", &["wasm32-unknown-unknown"])?;
    site.write(SITE)
}
