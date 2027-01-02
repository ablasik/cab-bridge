//! Collects the licence notices of everything that an installer or a firmware image contains. Fails on a
//! licence that is unknown or copyleft and has no decision in license-decisions.json.
//!
//! Needs the crates (cargo fetch) and the Pico SDK.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;
use std::{fmt, fs};

use regex_lite::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::firmware::{COMPILER, SDK, sdk};
use crate::policy::{Verdict, judge, normalize};
use crate::{Done, Error, command, root};

/// The list the app shows and the release notices are made from: the app and the firmware.
pub const APP: &str = "crates/app/assets/licenses.json";

/// A system that something is built for.
#[derive(Clone, Copy)]
enum Target {
    Windows,
    Mac,
    Linux,
    Pico,
}

impl Target {
    fn triple(self) -> &'static str {
        match self {
            Self::Windows => "x86_64-pc-windows-msvc",
            Self::Mac => "aarch64-apple-darwin",
            Self::Linux => "x86_64-unknown-linux-gnu",
            Self::Pico => "thumbv8m.main-none-eabi",
        }
    }
}

/// Something that we pass on.
struct Product {
    manifest: &'static str,
    package: &'static str,
    features: &'static str,
    targets: &'static [Target],
}

const DESKTOP: Product = Product {
    manifest: "Cargo.toml",
    package: "cab-bridge-app",
    features: "",
    targets: &[Target::Windows, Target::Mac, Target::Linux],
};
/// The Pico 2 W has everything of the Pico 2, and the radio.
const FIRMWARE: Product = Product {
    manifest: "crates/pico/Cargo.toml",
    package: "cab-bridge-pico",
    features: "radio",
    targets: &[Target::Pico],
};
const PRODUCTS: &[Product] = &[DESKTOP, FIRMWARE];
const STANDARD: &str = "Rust standard library";
const NOTICES: &str = "crates/tools/notices";
/// Names the version of htmx in its address.
const WEB: &str = "crates/firmware/src/web.rs";

/// Everything the list is made from, with the files that `sources.json` names. A change in one of them makes the list stale.
const INPUTS: [&str; 8] = [
    "Cargo.lock",
    "crates/pico/Cargo.lock",
    "crates/tools/license-decisions.json",
    "crates/ui/fonts/OFL-Plex-Sans.txt",
    "crates/ui/fonts/OFL-Plex-Mono.txt",
    "crates/tools/htmx-license.txt",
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
    Firmware,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Crate => "crate",
            Self::File => "file",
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
    let mut all = format!("{SDK}\0{COMPILER}\0{}\0", htmx()?);
    for file in input_files()? {
        write!(all, "{file}\0{}\0", read(&file)?)?;
    }
    Ok(hash(all.as_bytes()))
}

/// With `/` on every system: the names are in the digest.
fn input_files() -> Result<Vec<String>, Error> {
    let fetched = sources()?.into_values().flat_map(|f| f.files);
    let mut fetched: Vec<_> = fetched.map(|f| format!("{NOTICES}/{f}")).collect();
    fetched.sort();
    Ok(INPUTS
        .map(String::from)
        .into_iter()
        .chain(fetched)
        .collect())
}

fn sources() -> Result<HashMap<String, Fetched>, Error> {
    let file = Path::new(NOTICES).join("sources.json");
    Ok(serde_json::from_str(&read(file)?)?)
}

/// The version of htmx in the firmware.
fn htmx() -> Result<String, Error> {
    let web = read(WEB)?;
    let version = Regex::new(r"/htmx-(\d[\d.]*)\.js")?.captures(&web);
    Ok(version.ok_or("web.rs: no version of htmx")?[1].to_owned())
}

fn decisions() -> Result<HashMap<String, Decision>, Error> {
    Ok(serde_json::from_str(&read(
        "crates/tools/license-decisions.json",
    )?)?)
}

/// Stops a release when a dependency changed and the list was not made again.
pub fn check() -> Done {
    let now = inputs()?;
    let list: List = serde_json::from_str(&read(APP)?)?;
    if list.inputs != now {
        return Err(format!(
            "{APP} is out of date: a lock file, a licence text, htmx, the tools of the firmware or the decisions changed. Run cargo tool licenses."
        )
        .into());
    }
    complete(&list, &decisions()?, &used(PRODUCTS, SHIPPED)?)
        .map_err(|e| format!("{APP}: {e}. Run cargo tool licenses.").into())
}

/// Checks that nothing is missing from a list: a digest of the inputs does not see that.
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

/// Everything in the tree of a product, also macros that only run in the compiler. Those and what they need are built for the
/// computer at hand, so this list differs on Windows.
const ALL: &str = "normal";
/// What ends up in the product, the same on every computer.
const SHIPPED: &str = "normal,no-proc-macro";

/// The crates of others in these products.
fn used(products: &[Product], edges: &str) -> Result<BTreeSet<CrateId>, Error> {
    let mut found = BTreeSet::new();
    for (product, target) in products
        .iter()
        .flat_map(|product| product.targets.iter().map(move |target| (product, target)))
    {
        // The tree knows better than the metadata which features are on without the tests.
        let tree = cargo(&[
            "tree",
            "--locked",
            "--manifest-path",
            product.manifest,
            "-p",
            product.package,
            "--features",
            product.features,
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
                && !name.starts_with("cab-bridge")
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
            sources: sources()?,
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

    /// Normal dependencies of these products.
    fn crates(&mut self, products: &[Product]) -> Done {
        let mut packages = Vec::new();
        for Product { manifest, .. } in products {
            let format = ["--format-version", "1", "--manifest-path", manifest];
            let meta = cargo(&[&["metadata", "--locked"], &format[..]].concat())?;
            let mut meta: Value = serde_json::from_str(&meta)?;
            if let Some(Value::Array(all)) = meta.get_mut("packages").map(Value::take) {
                packages.extend(all);
            }
        }
        // By their whole text, so that egui-wgpu stands before egui as it always did.
        let mut all: Vec<_> = used(products, ALL)?.into_iter().collect();
        all.sort_by_cached_key(CrateId::to_string);
        for id in all {
            let mut packages = packages.iter();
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

    /// A font of crates/ui.
    fn font(&mut self, name: &str, file: &str) -> Done {
        let text = read(Path::new("crates/ui/fonts").join(file))?;
        self.add(Found {
            kind: Kind::File,
            name,
            version: "",
            license: "OFL-1.1",
            texts: vec![text],
        })
    }

    /// Fonts and code that we carry in the repository.
    fn own_copies(&mut self) -> Done {
        self.font("IBM Plex Sans", "OFL-Plex-Sans.txt")?;
        self.font("IBM Plex Mono", "OFL-Plex-Mono.txt")?;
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

    /// What the .uf2 images contain beside the crates, checked in the linker map of the build.
    fn firmware(&mut self) -> Done {
        let folder = sdk()?;
        let version = format!("Pico SDK {SDK}");
        for (name, license, file) in [
            ("Raspberry Pi Pico SDK", "BSD-3-Clause", "LICENSE.TXT"),
            ("TinyUSB", "MIT", "lib/tinyusb/LICENSE"),
            (
                "cyw43-driver (Pico 2 W only)",
                "LicenseRef-RaspberryPi-chips-only",
                "lib/cyw43-driver/LICENSE.RP",
            ),
        ] {
            let text = read(folder.join(file))?;
            self.add(Found {
                kind: Kind::Firmware,
                name,
                version: &version,
                license,
                texts: vec![text],
            })?;
        }
        self.add(Found {
            kind: Kind::Firmware,
            name: "CYW43439 Wi-Fi radio firmware (Pico 2 W only)",
            version: &version,
            license: "LicenseRef-unknown-radio-blob",
            texts: vec![],
        })?;
        self.compiler(&format!("Arm GNU Toolchain {COMPILER}"))?;
        self.carried()
    }

    /// What the compiler links into the images. The Rust toolchain carries the same GCC exception and GPL texts.
    fn compiler(&mut self, version: &str) -> Done {
        self.add(Found {
            kind: Kind::Firmware,
            name: "libgcc (GCC runtime of the toolchain)",
            version,
            license: "GPL-3.0-or-later WITH GCC-exception-3.1",
            texts: vec![
                rust_text("GCC-exception-3.1.txt")?,
                rust_text("GPL-3.0-or-later.txt")?,
            ],
        })?;
        self.add(Found {
            kind: Kind::Firmware,
            name: "newlib (C library of the toolchain)",
            version,
            license: "LicenseRef-newlib",
            texts: vec![],
        })
    }

    /// What our own sources hold.
    fn carried(&mut self) -> Done {
        // Drawn into crates/firmware/assets/coverage.bin, and a part of it in page.css.
        let plex = read(Path::new("crates/ui/fonts/OFL-Plex-Sans.txt"))?;
        self.add(Found {
            kind: Kind::Firmware,
            name: "IBM Plex Sans (letters of the display and the settings page)",
            version: "",
            license: "OFL-1.1",
            texts: vec![plex],
        })?;
        let text = read("crates/tools/htmx-license.txt")?;
        self.add(Found {
            kind: Kind::Firmware,
            name: "htmx",
            version: &htmx()?,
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
    let mut all = Collector::new()?;
    all.own_copies()?;
    all.crates(PRODUCTS)?;
    all.firmware()?;
    all.write(APP)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A licence text that nobody counts could change without a new list.
    #[test]
    fn every_text_in_the_repository_is_an_input() {
        let known = input_files().unwrap();
        for folder in [NOTICES, "crates/tools/notices/crates", "crates/ui/fonts"] {
            for entry in fs::read_dir(root().join(folder)).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() || path.extension().is_some_and(|e| e == "ttf") {
                    continue;
                }
                let path = path.strip_prefix(root()).unwrap();
                assert!(
                    known.iter().any(|k| Path::new(k) == path),
                    "{}",
                    path.display()
                );
            }
        }
    }

    #[test]
    fn a_list_without_entries_or_texts_is_refused() {
        let decisions = decisions().unwrap();
        let used = used(PRODUCTS, SHIPPED).unwrap();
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
