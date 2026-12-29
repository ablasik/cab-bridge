//! Takes changed part files into the desk and saves it: in the window when it is open there, else in its file.

use std::collections::HashSet;
use std::fs::File;
use std::path::Path;

use serde_json::json;
use zip::ZipArchive;

use super::input::{Desk, Inputs};
use super::solidcraft::{SolidCraft, field, list, platform, word};
use crate::{Done, Error};

fn entries(file: &Path) -> Result<HashSet<String>, Error> {
    let design = ZipArchive::new(File::open(file)?)?;
    let names = design.file_names().map(|n| Ok(n?.into_owned()));
    names.collect()
}

/// `parts`: names of files in part-files/, without their ending.
pub fn update(inputs: &Inputs, parts: &[String]) -> Done {
    let desk: Desk = inputs.read("desk")?;
    let model = desk.model();
    let mut sc = SolidCraft::desk(&model)?;
    let unsaved = sc.shown_unsaved(&model)?;
    let paths: Vec<_> = parts.iter().map(|p| format!("part-files/{p}.sc")).collect();
    let links = sc.run("component.links", json!({}))?;
    let ours = list(field(&links, "links"))
        .iter()
        .filter(|l| paths.contains(&word(&l["path"])));
    let components: Vec<_> = ours.map(|l| l["component"].clone()).collect();
    if components.is_empty() {
        return Err(format!("3D: the desk has no link to {}", paths.join(", ")).into());
    }
    let done = sc.run("component.update_links", json!({"components": components}))?;
    println!(
        "3D: updated {} unchanged {} {}",
        field(&done, "updated"),
        field(&done, "unchanged"),
        field(&done, "warnings")
    );
    if !list(field(&done, "failed")).is_empty() {
        return Err(format!("3D: {}", field(&done, "failed")).into());
    }
    if unsaved {
        return Err("3D: the desk had unsaved changes before, so it is shown but not saved".into());
    }
    sc.run("file.save", json!({}))?;
    // The print is a picture beside the bodies.
    let have = entries(&model)?;
    for path in &paths {
        let part = entries(&platform().join(path))?;
        let print = |f: &&String| {
            f.starts_with("blobs/") && Path::new(f).extension().is_some_and(|e| e == "png")
        };
        if let Some(old) = part.iter().filter(print).find(|f| !have.contains(*f)) {
            return Err(format!("3D: {path}: the desk still shows an old print: {old}").into());
        }
    }
    println!("3D: saved in the desk");
    Ok(())
}
