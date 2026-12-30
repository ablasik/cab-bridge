//! cabbridge-desk-public.sc, the model that may be passed on: simple shapes of our own instead of the maker's
//! encoders, no log with names and addresses.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write as _};

use regex_lite::Regex;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use zip::write::SimpleFileOptions;

use super::bodies::bounds;
use super::frame::{V3, add, times};
use super::input::{Desk, Inputs};
use super::solidcraft::{SolidCraft, body_name, field, list, word};
use crate::{Done, Error};

/// publish.json
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    replace: Replace,
    /// Links whose path holds this go, their bodies stay.
    break_links: String,
    /// What must not leave this computer. Three letters and more: shorter ones turn up by chance in packed pictures.
    private: String,
    /// The ending of the one address that may stay.
    allowed: String,
}

/// Parts of makers and the simple shape for them, on the axis of the part that stands on them.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Replace {
    bodies: Vec<String>,
    /// "BODY nut": the axis goes through its middle.
    axis_of: String,
    /// Of the axis, degrees.
    lean: f64,
    material: String,
    #[serde(rename = "box")]
    block: Block,
    rounds: Vec<Round>,
}

/// `at`, `from`: places on the axis from there.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Block {
    size: V3,
    at: f64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Round {
    radius: f64,
    from: f64,
    height: f64,
}

fn simple(sc: &mut SolidCraft, with: &Replace, bodies: &Map<String, Value>, name: &str) -> Done {
    let lean = with.lean.to_radians();
    let up = [0.0, -lean.sin(), lean.cos()];
    let axis = format!("{name} {}", with.axis_of);
    let nut = bodies.get(&axis).ok_or_else(|| format!("no {axis}"))?;
    let middle = bounds(nut)?.middle();
    // So far from its middle along the axis.
    let on = |d: f64| add(middle, times(up, d));
    let simple = format!("{name} simple");
    let [x, y, z] = with.block.size;
    sc.run(
        "solid.box",
        json!({"corner": [-x / 2.0, -y / 2.0, -z / 2.0], "length": x, "width": y, "height": z, "operation": "new_body", "body_name": simple, "name": simple}),
    )?;
    sc.run(
        "solid.move",
        json!({"bodies": [simple], "translate": on(with.block.at), "axis": [1, 0, 0], "angle": format!("{lean} rad"), "name": format!("{simple} place")}),
    )?;
    sc.run(
        "material.assign",
        json!({"bodies": [simple], "material": with.material}),
    )?;
    for round in &with.rounds {
        sc.run(
            "solid.cylinder",
            json!({"base": on(round.from), "axis": up, "radius": round.radius, "height": round.height, "operation": "join", "participants": [simple], "name": format!("{simple} round")}),
        )?;
    }
    Ok(())
}

fn faulty(sc: &mut SolidCraft) -> Result<Vec<Value>, Error> {
    let design = sc.read(
        "inspect_design",
        json!({"measure": false, "sketches": false}),
    )?;
    let steps = list(field(&design, "timeline")).iter();
    let bad =
        |f: &&Value| !matches!(&f["error"], Value::Null | Value::Bool(false)) && f["error"] != "";
    Ok(steps.filter(bad).cloned().collect())
}

/// Deletes every step that only made these parts.
fn remove(sc: &mut SolidCraft, parts: &[String]) -> Done {
    let all = sc.run("model.body_features", json!({}))?;
    let (mut gone, mut kept) = (BTreeSet::new(), BTreeSet::new());
    for body in list(field(&all, "bodies")) {
        let ours = parts.contains(&body_name(&body["body"]));
        let steps = list(&body["features"])
            .iter()
            .filter_map(|f| f["id"].as_u64());
        if ours { &mut gone } else { &mut kept }.extend(steps);
    }
    // A step that also moves a part that stays, such as the slope of the display, stays too.
    let gone: Vec<_> = gone.difference(&kept).collect();
    sc.run("timeline.delete", json!({"features": gone}))?;
    // Such a step now names deleted bodies: drop them from its list, or delete the step when nothing is left.
    for _ in 0..9 {
        let bad = faulty(sc)?;
        if bad.is_empty() {
            return Ok(());
        }
        let have = sc.bodies()?;
        for step in bad {
            let step = field(&step, "id");
            let found = sc.run("timeline.inspect", json!({"feature": step}))?;
            let all = list(field(&found, "definition/bodies"));
            let stay: Vec<_> = all.iter().filter(|b| have.contains_key(&word(b))).collect();
            if stay.is_empty() || stay.len() == all.len() {
                sc.run("timeline.delete", json!({"features": [step]}))?;
            } else {
                sc.run(
                    "timeline.edit",
                    json!({"feature": step, "set": {"bodies": stay}}),
                )?;
            }
        }
    }
    let left = faulty(sc)?;
    if left.is_empty() {
        Ok(())
    } else {
        Err(format!("steps with errors: {left:?}").into())
    }
}

/// Every other body is still there and has not moved.
fn unchanged(replaced: &[String], old: &Map<String, Value>, new: &Map<String, Value>) -> Done {
    let mut bad = vec![];
    for (name, before) in old {
        let Some(after) = new.get(name) else {
            bad.push(format!("lost: {name}"));
            continue;
        };
        if replaced.contains(name) {
            continue;
        }
        if bounds(before)?.differs(&bounds(after)?, 0.05) {
            bad.push(format!("moved: {name}"));
        }
    }
    let open = new.iter().filter(|b| b.1["closed"] != true);
    bad.extend(open.map(|b| format!("open: {}", b.0)));
    if bad.is_empty() {
        return Ok(());
    }
    bad.truncate(20);
    Err(format!("nothing written:\n{}", bad.join("\n")).into())
}

/// Packs the file again without the log of who changed what.
fn without_log(file: &std::path::Path) -> Result<BTreeMap<String, Vec<u8>>, Error> {
    let mut old = zip::ZipArchive::new(fs::File::open(file)?)?;
    let mut order = vec![];
    for i in 0..old.len() {
        let mut entry = old.by_index(i)?;
        let name = entry.name()?.into_owned();
        if name.starts_with("provenance/") || entry.is_dir() {
            continue;
        }
        let mut data = vec![];
        entry.read_to_end(&mut data)?;
        order.push((name, data));
    }
    let mut new = zip::ZipWriter::new(fs::File::create(file)?);
    for (name, data) in &order {
        new.start_file(name.as_str(), SimpleFileOptions::default())?;
        new.write_all(data)?;
    }
    new.finish()?;
    Ok(order.into_iter().collect())
}

/// What must not leave this computer, by the file inside.
fn private(rule: &File, files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<String>, Error> {
    let private = Regex::new(&rule.private)?;
    let mut out = vec![];
    for (name, data) in files {
        // Each byte becomes one character, so that packed pictures can be searched too.
        let text: String = data
            .iter()
            .map(|b| if b.is_ascii() { char::from(*b) } else { ' ' })
            .collect();
        // The address of the author stands in the licence.
        let found = private.find_iter(&text).map(|f| f.as_str());
        let foreign = found.filter(|f| !f.to_lowercase().ends_with(&rule.allowed));
        out.extend(foreign.map(|f| format!("{name}: {f}")));
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// Where a replaced body belongs.
struct Home<'a> {
    body: &'a str,
    component: String,
    outer: Option<String>,
}

impl<'a> Home<'a> {
    fn find(components: &[Value], body: &'a str) -> Result<Self, Error> {
        let holds = |c: &&Value| list(&c["bodies"]).iter().any(|b| body_name(b) == body);
        let home = components.iter().find(holds);
        let home = home.ok_or_else(|| format!("no {body}"))?;
        let outer = components.iter().find(|c| c["id"] == home["parent"]);
        Ok(Self {
            body,
            component: word(&home["name"]),
            outer: outer.map(|c| word(&c["name"])),
        })
    }

    fn fill(&self, sc: &mut SolidCraft) -> Done {
        let have = sc.run("component.list", json!({}))?;
        let ours = |c: &Value| c["name"] == self.component.as_str();
        if !list(field(&have, "components")).iter().any(ours) {
            // It went with the maker's part.
            sc.run(
                "component.create",
                json!({"name": self.component, "parent": self.outer, "activate": false}),
            )?;
        }
        sc.run(
            "component.move_bodies",
            json!({"bodies": [self.body], "component": self.component}),
        )?;
        Ok(())
    }
}

/// Links that would not be found on another computer.
fn astray(links: &[Value]) -> Vec<String> {
    let mut bad = vec![];
    for link in links {
        let path = word(&link["path"]);
        let outside = ["/", "..", "cad/build/"];
        if link["found"] != true || outside.iter().any(|p| path.starts_with(p)) {
            bad.push(format!("link not found from this folder: {path}"));
        }
    }
    bad
}

pub fn run(inputs: &Inputs) -> Done {
    let (file, desk): (File, Desk) = (inputs.read("publish")?, inputs.read("desk")?);
    let parts = &file.replace.bodies;
    let mut sc = SolidCraft::open(&desk.model())?;
    let before = sc.bodies()?;
    let all = sc.run("component.list", json!({"bodies": true}))?;
    let components = list(field(&all, "components"));
    let mut homes = vec![];
    for name in parts {
        homes.push(Home::find(components, name)?);
        simple(&mut sc, &file.replace, &before, name)?;
    }
    remove(&mut sc, parts)?;
    for name in parts {
        sc.run(
            "body.rename",
            json!({"body": format!("{name} simple"), "name": name}),
        )?;
    }
    // Last: the steps above delete moves that they share with the makers' parts.
    for home in homes {
        home.fill(&mut sc)?;
    }
    // The cables come from build/, which is not in git: their bodies stay, the link goes.
    for link in list(field(&sc.run("component.links", json!({}))?, "links")) {
        if word(&link["path"]).contains(&file.break_links) {
            sc.run(
                "component.break_link",
                json!({"component": link["component"]}),
            )?;
        }
    }
    let after = sc.bodies()?;
    unchanged(parts, &before, &after)?;
    // Beside the model, because SolidCraft writes the links to the part files from the folder it saves in. The old file
    // stays until the new one has passed.
    let public = desk.public();
    let new = public.with_extension("new.sc");
    if new.exists() {
        fs::remove_file(&new)?;
    }
    sc.run("file.save", json!({"path": new}))?;
    drop(sc);
    let looked = (|| {
        let bad = private(&file, &without_log(&new)?)?;
        let links = SolidCraft::open(&new)?.run("component.links", json!({}))?;
        Ok::<_, Error>((bad, links))
    })();
    // It may still hold what is private: gone on every way out but the good one.
    let (mut bad, links) = looked.inspect_err(|_| drop(fs::remove_file(&new)))?;
    let links = list(field(&links, "links"));
    bad.extend(astray(links));
    if !bad.is_empty() {
        fs::remove_file(&new)?;
        return Err(format!("nothing written, it would hold:\n{}", bad.join("\n")).into());
    }
    fs::rename(&new, &public)?;
    println!(
        "{}: {} bodies, {} links",
        public.display(),
        after.len(),
        links.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_things_are_found_and_our_own_address_is_not() {
        let rule: File = Inputs::default().read("publish").unwrap();
        let file = |text: &str| [("document.json".to_owned(), text.as_bytes().to_vec())].into();
        for bad in [
            "/Users/me/x",
            "../other/part.sc",
            "someone@example.com",
            "PEC11R-4x25F",
        ] {
            assert_eq!(private(&rule, &file(bad)).unwrap().len(), 1, "{bad}");
        }
        assert_eq!(
            private(
                &rule,
                &file("andrzej.blasik@icloud.com part-files/rotor.sc")
            )
            .unwrap(),
            [] as [std::string::String; 0]
        );
    }

    #[test]
    fn the_saved_public_desk_holds_nothing_private() {
        let inputs = Inputs::default();
        let (rule, desk): (File, Desk) = (
            inputs.read("publish").unwrap(),
            inputs.read("desk").unwrap(),
        );
        let mut design = zip::ZipArchive::new(fs::File::open(desk.public()).unwrap()).unwrap();
        let mut document = vec![];
        design
            .by_name("document.json")
            .unwrap()
            .read_to_end(&mut document)
            .unwrap();
        let files = [("document.json".to_owned(), document)].into();
        assert_eq!(private(&rule, &files).unwrap(), Vec::<String>::new());
        assert!(
            design
                .file_names()
                .all(|n| !n.unwrap().starts_with("provenance/"))
        );
    }
}
