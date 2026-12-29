//! hardware/platform/cad/bodies.json: every body of the desk, from which the documents are made.

use std::collections::{BTreeMap, HashMap};

use regex_lite::Regex;
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::frame::{Bounds, V3};
use super::input::{Desk, Inputs};
use super::solidcraft::{SolidCraft, body_name, field, list, platform};
use crate::{Done, Error};

/// The name of a copy inside a linked part, "Body171 (Screws:1/Screw M2x6:2)".
struct Copied<'a> {
    name: &'a str,
    /// What stands in the brackets.
    path: &'a str,
}

fn copied(name: &str) -> Option<Copied<'_>> {
    let (name, path) = name.strip_suffix(')')?.rsplit_once('(')?;
    let name = name.trim_end();
    (path.contains(':') && !path.contains(')')).then_some(Copied { name, path })
}

pub fn copy_path(name: &str) -> Option<&str> {
    copied(name).map(|c| c.path)
}

/// Without the place of its copy.
pub fn plain(name: &str) -> &str {
    copied(name).map_or(name, |c| c.name)
}

/// Without the number of its copy.
fn uncounted(name: &str) -> &str {
    match name.rsplit_once(':') {
        Some((plain, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => plain,
        _ => name,
    }
}

/// The component of every body, as a path.
pub fn homes(sc: &mut SolidCraft) -> Result<HashMap<String, String>, Error> {
    let all = sc.run("component.list", json!({"compact": true, "bodies": true}))?;
    let by_id: HashMap<u64, &Value> = list(field(&all, "components"))
        .iter()
        .filter_map(|c| Some((c["id"].as_u64()?, c)))
        // The design itself is no component.
        .filter(|c| c.0 != 0)
        .collect();
    let mut homes = HashMap::new();
    for component in by_id.values() {
        let mut path = vec![];
        let mut next = Some(*component);
        while let Some(c) = next {
            path.push(c["name"].as_str().unwrap_or_default());
            next = c["parent"].as_u64().and_then(|id| by_id.get(&id)).copied();
        }
        path.reverse();
        for body in list(&component["bodies"]) {
            homes.insert(body_name(body), path.join("/"));
        }
    }
    Ok(homes)
}

pub struct Names {
    homes: HashMap<String, String>,
    /// What the copies say about a body without a name of its own.
    kin: HashMap<String, String>,
    number: Regex,
}

impl Names {
    pub fn new<'a>(
        homes: HashMap<String, String>,
        bodies: impl Iterator<Item = &'a String>,
    ) -> Result<Self, Error> {
        let number = Regex::new(r"^(Body\d+)( \(.*\))?$")?;
        let mut kin = HashMap::new();
        for name in bodies {
            if let (Some(found), Some(path)) = (number.captures(name), copy_path(name)) {
                let last = path.rsplit('/').next().unwrap_or(path);
                kin.insert(found[1].to_owned(), uncounted(last).to_owned());
            }
        }
        Ok(Self { homes, kin, number })
    }

    pub fn home(&self, body: &str) -> String {
        if let Some(home) = self.homes.get(body).filter(|h| !h.is_empty()) {
            return home.clone();
        }
        let Some(path) = copy_path(body) else {
            return "no component".into();
        };
        let parts = path.split('/').map(|p| p.strip_suffix(":1").unwrap_or(p));
        parts.collect::<Vec<_>>().join("/")
    }

    /// What a body is: a part of the library is called Body168, its component says more.
    pub fn real(&self, body: &str) -> String {
        if self.number.is_match(plain(body)) {
            plain(&self.name(plain(body))).to_owned()
        } else {
            body.to_owned()
        }
    }

    /// A part of the fastener module without a name of its own ("Body168") goes by the name of its component.
    fn name(&self, body: &str) -> String {
        let Some(found) = self.number.captures(body) else {
            return body.to_owned();
        };
        let home = self.home(body);
        let name = self.kin.get(&found[1]).map(String::as_str);
        let name = name.unwrap_or_else(|| home.rsplit('/').next().unwrap_or(&home));
        format!("{name}{}", found.get(2).map_or("", |m| m.as_str()))
    }
}

/// mm³
pub fn volume(bodies: &Map<String, Value>, name: &str) -> Option<f64> {
    field(bodies.get(name)?, "volume_mm3").as_f64()
}

pub fn bounds_of(bodies: &Map<String, Value>, name: &str) -> Result<Bounds, Error> {
    bounds(bodies.get(name).ok_or_else(|| format!("no body {name}"))?)
}

/// The box around a body.
pub fn bounds(body: &Value) -> Result<Bounds, Error> {
    let corner = |end: &Value| {
        let at = |i: usize| end[i].as_f64().ok_or("a body without a box");
        Ok::<_, Error>([at(0)?, at(1)?, at(2)?])
    };
    let ends = &body["bbox"];
    Ok(Bounds {
        low: corner(&ends["min"])?,
        high: corner(&ends["max"])?,
    })
}

pub fn write(inputs: &Inputs) -> Done {
    let desk: Desk = inputs.read("desk")?;
    let mut sc = SolidCraft::open(&desk.model())?;
    let bodies: BTreeMap<String, Value> = sc.bodies()?.into_iter().collect();
    let names = Names::new(homes(&mut sc)?, bodies.keys())?;
    let mut out = Map::new();
    for (body, v) in &bodies {
        let around = bounds(v)?;
        // Through its text: exact at the half. Never -0.0.
        let tenth = |v: f64| format!("{v:.1}").parse::<f64>().map(|v| v + 0.0);
        let three = |[x, y, z]: V3| Ok::<_, Error>([tenth(x)?, tenth(y)?, tenth(z)?]);
        let (size, at) = (three(around.size())?, three(around.middle())?);
        let volume = tenth(v["volume_mm3"].as_f64().unwrap_or(0.0))?;
        out.insert(
            names.name(body),
            json!({"in": names.home(body), "size": size, "at": at, "mm3": volume}),
        );
    }
    std::fs::write(platform().join("cad/bodies.json"), lines(&out)?)?;
    let open: Vec<_> = bodies.iter().filter(|b| b.1["closed"] != true).collect();
    println!(
        "{} bodies, open: {:?}",
        bodies.len(),
        open.iter().map(|b| b.0).collect::<Vec<_>>()
    );
    Ok(())
}

/// One value on each line, so that git shows what changed.
pub fn lines(value: &impl Serialize) -> Result<Vec<u8>, Error> {
    let mut out = vec![];
    let format = serde_json::ser::PrettyFormatter::with_indent(b"");
    value.serialize(&mut serde_json::Serializer::with_formatter(
        &mut out, format,
    ))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screw_goes_by_the_name_of_its_component() {
        let homes = [("Body7", "Lever/Screw M3"), ("Frame", "Lever")];
        let homes = homes.map(|(a, b)| (a.to_owned(), b.to_owned())).into();
        let bodies = ["Body7", "Body9 (Kit:1/Nut M6:2)", "Frame (Kit:2/Frame:1)"].map(String::from);
        let names = Names::new(homes, bodies.iter()).unwrap();
        assert_eq!(names.name("Body7"), "Screw M3");
        assert_eq!(
            names.name("Body9 (Kit:1/Nut M6:2)"),
            "Nut M6 (Kit:1/Nut M6:2)"
        );
        assert_eq!(names.name("Body9"), "Nut M6");
        assert_eq!(names.name("Frame"), "Frame");
        assert_eq!(names.home("Body9 (Kit:1/Nut M6:2)"), "Kit/Nut M6:2");
        assert_eq!(names.home("Frame (2)"), "no component");
    }
}
