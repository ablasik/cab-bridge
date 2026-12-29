//! Writes the website: `cargo run --release -p dragon-bridge-site [folder]`, else into build/site.
//!
//! The pages and the documentation are plain HTML. Only the build guide and the configurator run in the browser, from
//! crates/web.

mod documents;
mod pages;

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

type Error = Box<dyn std::error::Error>;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// Files of the site that no code writes: name on the site and place in the repository.
const FILES: [(&str, &str); 4] = [
    ("favicon.svg", "crates/site/assets/favicon.svg"),
    ("guide.glb.gz", "crates/site/assets/guide.glb.gz"),
    ("hero.webp", "crates/app/assets/hero.webp"),
    ("style.css", "crates/site/assets/style.css"),
];

/// The part that runs in the browser, as name and content.
fn web() -> Result<BTreeMap<String, Vec<u8>>, Error> {
    // A folder of its own: this program can itself be started by a cargo that holds the other one.
    let target = Path::new(ROOT).join("target/web");
    let done = Command::new(env::var_os("CARGO").unwrap_or("cargo".into()))
        .current_dir(ROOT)
        .args(["build", "--locked", "--package", "dragon-bridge-web"])
        .args(["--target", "wasm32-unknown-unknown", "--profile", "web"])
        .arg("--target-dir")
        .arg(&target)
        .status()?;
    if !done.success() {
        return Err("the part for the browser did not build, see above".into());
    }
    let made = target.join("wasm32-unknown-unknown/web/dragon_bridge_web.wasm");
    let folder = target.join("site");
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    wasm_bindgen_cli_support::Bindgen::new()
        .input_path(made)
        .out_name("web")
        .web(true)?
        .typescript(false)
        .remove_name_section(true)
        .remove_producers_section(true)
        .generate(&folder)?;
    let mut files = BTreeMap::new();
    let mut folders = vec![folder.clone()];
    while let Some(inner) = folders.pop() {
        for entry in fs::read_dir(inner)? {
            let path = entry?.path();
            if path.is_dir() {
                folders.push(path);
            } else {
                // With slashes on every system: these are addresses.
                let parts = path.strip_prefix(&folder)?.iter();
                let name: Vec<_> = parts.map(|p| p.to_string_lossy()).collect();
                files.insert(name.join("/"), fs::read(&path)?);
            }
        }
    }
    Ok(files)
}

/// Changes with the content, so that a browser never mixes files of two versions.
fn version<'a>(files: impl Iterator<Item = &'a Vec<u8>>) -> String {
    let mut hash = DefaultHasher::new();
    files.for_each(|f| f.hash(&mut hash));
    format!("{:x}", hash.finish())
}

fn main() -> Result<(), Error> {
    let out = env::args_os()
        .nth(1)
        .map_or_else(|| Path::new(ROOT).join("build/site"), PathBuf::from);
    let mut files = web()?;
    for (name, place) in FILES {
        files.insert(name.into(), fs::read(Path::new(ROOT).join(place))?);
    }
    let version = version(files.values());
    for (name, html) in pages::all(&version) {
        files.insert(name, html.into_bytes());
    }
    // Pages of an older version must not stay. Only a folder that is a site of ours is emptied.
    if out.join("web_bg.wasm").exists() {
        fs::remove_dir_all(&out)?;
    }
    for (name, content) in &files {
        let file = out.join(name);
        fs::create_dir_all(file.parent().ok_or("a file without a folder")?)?;
        fs::write(file, content)?;
    }
    println!("{} files in {}", files.len(), out.display());
    Ok(())
}
