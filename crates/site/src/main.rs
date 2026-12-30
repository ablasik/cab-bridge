//! Writes the website: `cargo run --release -p cab-bridge-site [folder]`, else into build/site.
//! Plain HTML, nothing runs in the browser.

mod documents;
mod pages;
mod text;

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::path::{Component, Path, PathBuf};
use std::{env, fs};

use cab_bridge_brand::{CAB, DARK, LIGHT, MARK};

type Error = Box<dyn std::error::Error>;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// A file of the site that no code writes.
struct Asset {
    /// Its name on the site.
    name: &'static str,
    /// Its folder in the repository.
    folder: &'static str,
}

const ASSETS: [Asset; 2] = [
    Asset {
        name: "IBMPlexSans-Variable.ttf",
        folder: "crates/ui/fonts",
    },
    Asset {
        name: "night.webp",
        folder: "crates/site/assets",
    },
];

/// The style sheet, with the colours of the brand before it.
fn style() -> String {
    let (light, dark) = (LIGHT.css(""), DARK.css(""));
    let (day, night) = (LIGHT.css("day-"), DARK.css("night-"));
    let own = include_str!("../assets/style.css");
    format!(
        ":root{{--cab:#{CAB:06x};{light}{day}{night}}}\n@media (prefers-color-scheme:dark){{:root{{{dark}}}}}\n{own}"
    )
}

/// The files that every page can use, as name and content.
fn assets() -> Result<BTreeMap<String, Vec<u8>>, Error> {
    let mut files = BTreeMap::new();
    for Asset { name, folder } in ASSETS {
        let content = fs::read(Path::new(ROOT).join(folder).join(name))?;
        files.insert(name.into(), content);
    }
    files.insert("favicon.svg".into(), MARK.into());
    files.insert("style.css".into(), style().into_bytes());
    Ok(files)
}

/// The names of the files this program wrote into the folder of the site.
const LIST: &str = ".generated";

/// Changes with the content, so that a browser never mixes files of two versions.
fn version<'a>(files: impl Iterator<Item = &'a Vec<u8>>) -> String {
    let mut hash = DefaultHasher::new();
    files.for_each(|f| f.hash(&mut hash));
    format!("{:x}", hash.finish())
}

/// Puts the site into its folder. Pages of an older version must not stay, and a file that this program did not write is
/// neither removed nor replaced.
fn publish(out: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<(), Error> {
    let list = out.join(LIST);
    let old = if list.exists() {
        fs::read_to_string(&list)?
    } else {
        String::new()
    };
    let old: BTreeSet<&str> = old.lines().collect();
    let inside = |name: &&str| {
        let mut parts = Path::new(name).components();
        parts.all(|p| matches!(p, Component::Normal(_)))
    };
    if !old.iter().all(inside) {
        return Err(format!("{} names files of another folder", list.display()).into());
    }
    let foreign = |name: &&String| !old.contains(name.as_str()) && out.join(name).exists();
    if let Some(name) = files.keys().find(foreign) {
        let file = out.join(name);
        return Err(format!("{} is not from this program, move it away", file.display()).into());
    }
    for name in old.iter().filter(|n| !files.contains_key(**n)) {
        let file = out.join(name);
        if file.exists() {
            fs::remove_file(&file)?;
        }
        // Folders that are now empty go too. The first one with something in it stops this.
        let folders = file.ancestors().skip(1).take_while(|f| *f != out);
        for folder in folders {
            if fs::remove_dir(folder).is_err() {
                break;
            }
        }
    }
    fs::create_dir_all(out)?;
    // Before the files: when writing them breaks off, the next run still knows them.
    let names: Vec<_> = files.keys().map(String::as_str).collect();
    fs::write(&list, names.join("\n"))?;
    for (name, content) in files {
        let file = out.join(name);
        fs::create_dir_all(file.parent().ok_or("a file without a folder")?)?;
        fs::write(file, content)?;
    }
    Ok(())
}

fn main() -> Result<(), Error> {
    text::check()?;
    let out = env::args_os()
        .nth(1)
        .map_or_else(|| Path::new(ROOT).join("build/site"), PathBuf::from);
    let mut files = assets()?;
    let version = version(files.values());
    for (name, html) in pages::all(&version)? {
        files.insert(name, html.into_bytes());
    }
    publish(&out, &files)?;
    println!("{} files in {}", files.len(), out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(names: &[&str]) -> BTreeMap<String, Vec<u8>> {
        let file = |name: &&str| ((*name).to_owned(), b"site".to_vec());
        names.iter().map(file).collect()
    }

    #[test]
    fn the_style_sheet_has_no_colours_of_its_own() {
        let own = include_str!("../assets/style.css");
        let used = own.split("var(--").skip(1);
        let sheet = style();
        for name in used.filter_map(|rest| rest.split(')').next()) {
            assert!(
                sheet.contains(&format!("--{name}:")),
                "nobody sets --{name}"
            );
        }
        // Black and white with an alpha are shadows and masks.
        let hex = own.split('#').skip(1).map(|rest| {
            let digits = rest.chars().take_while(char::is_ascii_hexdigit);
            digits.collect::<String>()
        });
        let strange = |c: &String| {
            matches!(c.len(), 3 | 4 | 6 | 8) && c.chars().any(|d| !matches!(d, '0' | 'f'))
        };
        let colours: Vec<_> = hex
            .filter(|c| strange(&c.chars().take(if c.len() > 4 { 6 } else { 3 }).collect()))
            .collect();
        assert!(
            colours.is_empty(),
            "take these from crates/brand: {colours:?}"
        );
    }

    #[test]
    fn a_new_version_replaces_only_the_files_of_the_last_one() {
        let out = env::temp_dir().join(format!("cabbridge-site-{}", std::process::id()));
        publish(
            &out,
            &site(&["style.css", "index.html", "documents/old.html"]),
        )
        .unwrap();
        fs::write(out.join("notes.txt"), "mine").unwrap();
        publish(&out, &site(&["style.css", "index.html"])).unwrap();
        assert!(!out.join("documents").exists(), "a page of the old version");
        assert_eq!(fs::read_to_string(out.join("notes.txt")).unwrap(), "mine");

        // A file of someone else with a name of ours stays, and nothing else is touched.
        assert!(publish(&out, &site(&["index.html", "notes.txt"])).is_err());
        assert_eq!(fs::read_to_string(out.join("notes.txt")).unwrap(), "mine");
        assert!(out.join("style.css").exists());

        // A list that points out of the folder removes nothing there.
        let outside = out.with_extension("txt");
        fs::write(&outside, "mine").unwrap();
        let name = outside.file_name().unwrap().to_str().unwrap();
        fs::write(out.join(LIST), format!("../{name}\n")).unwrap();
        assert!(publish(&out, &site(&["index.html"])).is_err());
        assert!(outside.exists());
        fs::remove_file(outside).unwrap();
        fs::remove_dir_all(out).unwrap();
    }
}
