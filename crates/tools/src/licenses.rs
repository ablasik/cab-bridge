//! Collects the licence notices of everything that an installer, a firmware image or the website contains. Fails on a
//! licence that is unknown or copyleft and has no decision in license-decisions.json.
//!
//! Needs the crates (cargo fetch) and the Arduino libraries (cargo tool firmware, once).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fmt, fs};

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

/// A system that something is built for.
#[derive(Clone, Copy)]
enum Target {
    Windows,
    Mac,
    Linux,
    Browser,
}

impl Target {
    fn triple(self) -> &'static str {
        match self {
            Self::Windows => "x86_64-pc-windows-msvc",
            Self::Mac => "aarch64-apple-darwin",
            Self::Linux => "x86_64-unknown-linux-gnu",
            Self::Browser => "wasm32-unknown-unknown",
        }
    }
}

/// Something that we pass on and that has a list of licences.
struct Product {
    list: &'static str,
    package: &'static str,
    targets: &'static [Target],
}

const DESKTOP: Product = Product {
    list: APP,
    package: "dragon-bridge-app",
    targets: &[Target::Windows, Target::Mac, Target::Linux],
};
const WEBSITE: Product = Product {
    list: SITE,
    package: "dragon-bridge-web",
    targets: &[Target::Browser],
};
const STANDARD: &str = "Rust standard library";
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
    pub(crate) entries: Vec<Entry>,
    /// Every text once, by its number.
    pub(crate) texts: BTreeMap<String, String>,
}

/// Where a piece of software comes from.
#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Crate,
    /// Carried in the repository.
    File,
    /// A library of the Arduino package manager.
    Arduino,
    Firmware,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Crate => "crate",
            Self::File => "file",
            Self::Arduino => "arduino",
            Self::Firmware => "firmware",
        })
    }
}

/// A published crate.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct CrateId {
    name: String,
    version: String,
}

impl fmt::Display for CrateId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}", self.name, self.version)
    }
}

/// Software to be listed, with the texts that came along.
struct Found<'a> {
    kind: Kind,
    name: &'a str,
    version: &'a str,
    license: &'a str,
    texts: Vec<String>,
}

#[derive(Deserialize, Serialize)]
pub struct Entry {
    pub(crate) kind: Kind,
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) license: String,
    pub(crate) texts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    decision: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) sources: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) note: Option<String>,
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
    let pairs = digest.iter().map(|b| format!("{b:02x}"));
    pairs.collect::<Vec<_>>().concat()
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
        write!(all, "{file}\0{}\0", read(file)?)?;
    }
    Ok(hash(all.as_bytes()))
}

fn decisions() -> Result<HashMap<String, Decision>, Error> {
    Ok(serde_json::from_str(&read(
        "crates/tools/license-decisions.json",
    )?)?)
}

/// Stops a release when a dependency changed and the lists were not made again.
pub fn check() -> Done {
    let now = inputs()?;
    let decisions = decisions()?;
    for product in [DESKTOP, WEBSITE] {
        let file = product.list;
        let list: List = serde_json::from_str(&read(file)?)?;
        if list.inputs != now {
            return Err(format!(
                "{file} is out of date: a lock file, the firmware libraries or the decisions changed. Run cargo tool licenses."
            )
            .into());
        }
        complete(&list, &decisions, &used(&product, SHIPPED)?)
            .map_err(|e| format!("{file}: {e}. Run cargo tool licenses."))?;
    }
    Ok(())
}

/// Nothing is missing in a list: a digest of the inputs does not see that.
fn complete(list: &List, decisions: &HashMap<String, Decision>, used: &BTreeSet<CrateId>) -> Done {
    let crates = list.entries.iter().filter(|e| e.kind == Kind::Crate);
    let listed: BTreeSet<_> = crates
        .filter(|e| e.name != STANDARD)
        .map(|e| CrateId {
            name: e.name.clone(),
            version: e.version.clone(),
        })
        .collect();
    // Another feature changes the crates without changing the lock file.
    if let Some(other) = used.difference(&listed).next() {
        return Err(format!("{other} is used and not listed").into());
    }
    for (number, text) in &list.texts {
        if text.trim().is_empty() || number_of(text) != *number {
            return Err(format!("text {number} is empty or was changed").into());
        }
    }
    for e in &list.entries {
        let id = format!("{}:{}", e.kind, e.name);
        let known = e.texts.iter().all(|t| list.texts.contains_key(t));
        if !known || (e.texts.is_empty() && !decisions.get(&id).is_some_and(|d| d.no_text)) {
            return Err(format!("{id}: no licence text").into());
        }
    }
    Ok(())
}

/// The number of a text in a list.
fn number_of(text: &str) -> String {
    hash(text.as_bytes()).chars().take(10).collect()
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
            .or_else(|| l.strip_prefix('*'))
            .unwrap_or(l)
            .trim_end()
    });
    Ok(lines.collect::<Vec<_>>().join("\n").trim().into())
}

/// Everything in the tree of a product, also macros that only run in the compiler. Those and what they need are built for the
/// computer at hand, so this list is another one on Windows.
const ALL: &str = "normal";
/// What ends up in the product, the same on every computer.
const SHIPPED: &str = "normal,no-proc-macro";

/// The crates of others in a product.
fn used(product: &Product, edges: &str) -> Result<BTreeSet<CrateId>, Error> {
    let mut found = BTreeSet::new();
    for target in product.targets {
        // The tree knows better than the metadata which features are on without the tests.
        let tree = cargo(&[
            "tree",
            "--locked",
            "-p",
            product.package,
            "--target",
            target.triple(),
            "-e",
            edges,
            "--prefix",
            "none",
            "--format",
            "{p}",
        ])?;
        for line in tree.lines() {
            let mut words = line.split(' ');
            if let (Some(name), Some(version)) = (words.next(), words.next())
                && !name.starts_with("dragon-bridge")
            {
                found.insert(CrateId {
                    name: name.into(),
                    version: version.trim_start_matches('v').into(),
                });
            }
        }
    }
    Ok(found)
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
            decisions: decisions()?,
            sources: serde_json::from_str(&read(Path::new(NOTICES).join("sources.json"))?)?,
            entries: Vec::new(),
            texts: BTreeMap::new(),
            problems: Vec::new(),
        })
    }

    fn add(&mut self, found: Found) -> Done {
        let Found {
            kind,
            name,
            version,
            license,
            texts,
        } = found;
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
            let number = number_of(&text);
            self.texts.insert(number.clone(), text);
            number
        });
        let texts = numbers.collect();
        self.entries.push(Entry {
            kind,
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

    /// Normal dependencies of a product.
    fn crates(&mut self, product: &Product) -> Done {
        let meta = cargo(&["metadata", "--locked", "--format-version", "1"])?;
        let meta: Value = serde_json::from_str(&meta)?;
        // By their whole text, so that egui-wgpu stands before egui as it always did.
        let mut all: Vec<_> = used(product, ALL)?.into_iter().collect();
        all.sort_by_cached_key(CrateId::to_string);
        for id in all {
            let mut packages = meta
                .get("packages")
                .and_then(Value::as_array)
                .into_iter()
                .flatten();
            let package = packages.find(|p| p["name"] == id.name && p["version"] == id.version);
            let package = package.ok_or_else(|| format!("{id}: not in the metadata"))?;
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
            self.add(Found {
                kind: Kind::Crate,
                name,
                version: text("version"),
                license,
                texts,
            })?;
        }
        let version = said("rustc", &["--version"])?;
        let version = version.split(' ').nth(1).unwrap_or("?").to_owned();
        self.add(Found {
            kind: Kind::Crate,
            name: STANDARD,
            version: &version,
            license: "MIT OR Apache-2.0",
            texts: vec![rust_text("MIT.txt")?, rust_text("Apache-2.0.txt")?],
        })
    }

    /// Fonts and code that we carry in the repository.
    fn own_copies(&mut self) -> Done {
        for (name, file) in [
            ("IBM Plex Sans", "OFL-Plex-Sans.txt"),
            ("IBM Plex Mono", "OFL-Plex-Mono.txt"),
        ] {
            let text = read(Path::new("crates/ui/fonts").join(file))?;
            self.add(Found {
                kind: Kind::File,
                name,
                version: "",
                license: "OFL-1.1",
                texts: vec![text],
            })?;
        }
        let text = read(Path::new(NOTICES).join("solidcraft.txt"))?;
        let name = "SolidCraft (fonts and texts of crates/ui are adapted from it)";
        self.add(Found {
            kind: Kind::File,
            name,
            version: "",
            license: "MIT",
            texts: vec![text],
        })
    }

    /// What the .uf2 images contain.
    fn firmware(&mut self) -> Done {
        let data = arduino_data().ok_or("no Arduino data: run cargo tool firmware once")?;
        let sketch = read(SKETCH)?;
        self.arduino(&data, &sketch)?;
        let core = core_version(&sketch)?;
        let folder = core_folder(&data, &core)?;
        self.core(&folder, &core)?;
        self.linked(&folder, &core)?;
        self.toolchain()?;
        self.carried()
    }

    fn arduino(&mut self, data: &Path, sketch: &str) -> Done {
        for Library { name, version } in libraries(sketch)? {
            // Read from the files of the library. A new one fails here.
            let license = match name.as_str() {
                // The first has no licence file: its README says "MIT license, all text above must be included".
                "Adafruit ST7735 and ST7789 Library" | "Adafruit BusIO" => "MIT",
                "Adafruit GFX Library" => "BSD-2-Clause",
                _ => return Err(format!("{name}: its licence is not in licenses.rs").into()),
            };
            let folder = library_folder(data, &name, &version)?.join(&name);
            let mut texts = texts_in(&folder)?;
            if name.contains("ST7735") {
                texts.push(read(folder.join("README.txt"))?);
            }
            self.add(Found {
                kind: Kind::Arduino,
                name: &name,
                version: &version,
                license,
                texts,
            })?;
        }
        Ok(())
    }

    /// The core and what it links into the image, checked in the linker map of the build.
    fn core(&mut self, folder: &Path, core: &str) -> Done {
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
            self.add(Found {
                kind: Kind::Firmware,
                name,
                version: core,
                license,
                texts: vec![text],
            })?;
        }
        self.add(Found {
            kind: Kind::Firmware,
            name: "CYW43439 Wi-Fi radio firmware (Pico 2 W only)",
            version: core,
            license: "LicenseRef-unknown-radio-blob",
            texts: vec![],
        })
    }

    /// Other code in the image, seen in the linker maps of both boards.
    fn linked(&mut self, folder: &Path, core: &str) -> Done {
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
            self.add(Found {
                kind: Kind::Firmware,
                name,
                version: core,
                license: "MIT",
                texts: vec![text],
            })?;
        }
        Ok(())
    }

    /// The toolchain ships no licence files. The Rust toolchain carries the same GCC exception and GPL texts.
    fn toolchain(&mut self) -> Done {
        self.add(Found {
            kind: Kind::Firmware,
            name: "libgcc and libstdc++ (GCC runtime of the toolchain)",
            version: "GCC 16.1.0",
            license: "GPL-3.0-or-later WITH GCC-exception-3.1",
            texts: vec![
                rust_text("GCC-exception-3.1.txt")?,
                rust_text("GPL-3.0-or-later.txt")?,
            ],
        })?;
        self.add(Found {
            kind: Kind::Firmware,
            name: "newlib (libc, libm, libgloss of the toolchain)",
            version: "toolchain 5.0.0",
            license: "LicenseRef-newlib",
            texts: vec![],
        })
    }

    /// What our own sources hold.
    fn carried(&mut self) -> Done {
        // Two hinted faces, drawn into ips_assets.h.
        let roboto = read(Path::new(NOTICES).join("roboto.txt"))?;
        self.add(Found {
            kind: Kind::Firmware,
            name: "Roboto",
            version: "2.001047",
            license: "Apache-2.0",
            texts: vec![roboto],
        })?;
        let htmx = read(HTMX)?;
        let version = Regex::new(r"htmx (\d[\w.]*)")?.captures(&htmx);
        let version = version.filter(|_| htmx.contains("Zero-Clause BSD"));
        let version = version.ok_or("htmx.js.h: no version or licence line")?;
        let text = read("crates/tools/htmx-license.txt")?;
        self.add(Found {
            kind: Kind::Firmware,
            name: "htmx",
            version: &version[1],
            license: "0BSD",
            texts: vec![text],
        })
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

/// An Arduino library of the sketch.
pub struct Library {
    pub name: String,
    pub version: String,
}

pub fn libraries(sketch: &str) -> Result<Vec<Library>, Error> {
    let line = Regex::new(r"(?m)- ([^\n(]+?) \((\d[^)]*)\)$")?;
    let found = line
        .captures_iter(sketch)
        .map(|m| Library {
            name: m[1].to_string(),
            version: m[2].to_string(),
        })
        .filter(|l| !l.name.starts_with("platform:"));
    Ok(found.collect())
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
    app.crates(&DESKTOP)?;
    app.firmware()?;
    app.write(DESKTOP.list)?;
    let mut site = Collector::new()?;
    site.crates(&WEBSITE)?;
    site.write(WEBSITE.list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_without_entries_or_texts_is_refused() {
        let decisions = decisions().unwrap();
        let used = used(&DESKTOP, SHIPPED).unwrap();
        let refused = |change: fn(&mut List)| {
            let mut list: List = serde_json::from_str(&read(APP).unwrap()).unwrap();
            change(&mut list);
            complete(&list, &decisions, &used).is_err()
        };
        assert!(!refused(|_| {}));
        assert!(refused(|l| l.entries.clear()));
        assert!(refused(|l| l.entries.retain(|e| e.name != "egui")));
        assert!(refused(|l| l.texts.clear()));
        assert!(refused(|l| drop(l.texts.pop_first())), "one is missing");
        assert!(refused(|l| l.entries[0].texts.clear()), "none is named");
        assert!(refused(|l| l.texts.values_mut().for_each(String::clear)));
    }
}
