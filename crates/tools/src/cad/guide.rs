//! The 3D model of the assembly guide on the website, crates/site/assets/guide.glb.gz: every part of the public desk as
//! a node of its own. The names of the nodes are the paths in cad/bodies.json, crates/web/src/steps.rs picks parts by
//! them.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;

use regex_lite::Regex;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::bodies::{Names, homes};
use super::frame::{Bounds, V3};
use super::input::{Desk, Inputs};
use super::mesh::{self, Body, Data, Entries, Number, Shape, Use};
use super::solidcraft::{SolidCraft, field, list, platform, set, word};
use crate::boards::{parallel, round};
use crate::{Done, Error};

const SHARES: usize = 3;

/// guide.json. The names are paths of components.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    /// One node for all of it: nobody mounts a single resistor, wire or letter. A regular expression.
    whole: String,
    /// Small things: fewer facets.
    coarse: Vec<String>,
    /// Bodies that are not in the desk, but in the configurator.
    also: String,
    /// How far a facet may lie off the surface, mm.
    chord: f64,
    coarse_chord: f64,
}

/// Without everything in brackets behind it.
fn bare(name: &str) -> &str {
    let mut name = name;
    while let Some((first, _)) = name.rsplit_once(" (").filter(|_| name.ends_with(')')) {
        name = first;
    }
    name
}

fn node(whole: &Regex, name: &str, home: &str, names: &Names) -> String {
    if let Some(found) = whole.find(home) {
        return found.as_str().replace(":1", "");
    }
    let base = names.real(bare(name));
    if base.contains("legend") {
        // The letters go with their plate.
        return format!("{home}/{base}");
    }
    let last = home.rsplit('/').next().unwrap_or(home);
    let copy = last
        .rsplit_once(':')
        .is_some_and(|c| c.1.parse::<u32>().is_ok());
    let number = base
        .strip_prefix("Body")
        .is_some_and(|n| n.parse::<u32>().is_ok());
    if copy || last.starts_with(&base) || number {
        home.to_owned()
    } else {
        format!("{home}/{base}")
    }
}

/// How a surface looks. Whole numbers, so that equal ones are found.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Finish {
    /// Red, green and blue of the screen.
    color: [u8; 3],
    /// In hundredths, as is the metal.
    roughness: u8,
    metal: u8,
}

/// How the bodies look, from the design itself.
struct Looks<'a> {
    desk: &'a Desk,
    document: Value,
    materials: HashMap<String, Value>,
}

impl<'a> Looks<'a> {
    fn read(desk: &'a Desk) -> Result<Self, Error> {
        let mut design = zip::ZipArchive::new(File::open(desk.public())?)?;
        let document: Value = serde_json::from_reader(design.by_name("document.json")?)?;
        let own = list(field(&document, "user_materials")).iter();
        let materials = own
            .map(|m| (word(&m["name"]), m["appearance"].clone()))
            .collect();
        Ok(Self {
            desk,
            document,
            materials,
        })
    }

    fn of(&self, name: &str) -> Finish {
        let base = self.desk.source(name);
        let own = field(&self.document, "appearances/bodies");
        let made = field(&self.document, "materials");
        let of = |list: &Value| list.get(name).or_else(|| list.get(base)).cloned();
        let look = of(own).or_else(|| self.materials.get(&word(&of(made)?)).cloned());
        let look = look.unwrap_or_default();
        let channel = |i: usize, other: u8| {
            let value = field(&look, "color")[i]
                .as_u64()
                .and_then(|v| u8::try_from(v).ok());
            value.unwrap_or(other)
        };
        let share =
            |key: &str, other: f64| hundredths(field(&look, "pbr")[key].as_f64().unwrap_or(other));
        Finish {
            color: [channel(0, 120), channel(1, 124), channel(2, 130)],
            roughness: share("roughness", 0.5),
            metal: share("metallic", 0.0),
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "0 to 100"
)]
fn hundredths(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 100.0).round() as u8
}

/// All of a node that has one finish.
struct Look {
    finish: Finish,
    shape: Shape,
}

#[derive(Default)]
struct Node {
    bodies: Vec<String>,
    /// In the order in which they came.
    looks: Vec<Look>,
}

impl Node {
    fn add(&mut self, body: &str, finish: Finish, shape: Shape) -> Done {
        self.bodies.push(bare(body).to_owned());
        if let Some(look) = self.looks.iter_mut().find(|l| l.finish == finish) {
            return look.shape.add(&shape);
        }
        self.looks.push(Look { finish, shape });
        Ok(())
    }

    fn bounds(&self) -> Bounds {
        let all = self.looks.iter().map(|l| l.shape.bounds());
        all.fold(Bounds::EMPTY, Bounds::with)
    }

    /// Six feet are one node.
    fn count(&self) -> usize {
        let first = self.bodies.first();
        let same = self.bodies.iter().all(|b| Some(b) == first);
        if same { self.bodies.len() } else { 1 }
    }
}

/// A body and the node it belongs to.
struct Placed {
    node: String,
    body: Body,
}

/// Exports a share of all bodies and says where each belongs.
fn export(rules: &Rules, desk: &Desk, k: usize) -> Result<Vec<Placed>, Error> {
    let mut sc = SolidCraft::open(&desk.public())?;
    sc.levers_to_zero(&desk.levers)?;
    let bodies = sc.bodies()?;
    let names = Names::new(homes(&mut sc)?, bodies.keys())?;
    // Of the levers that are not in this desk only some plates, for the configurator.
    let also = Regex::new(&rules.also)?;
    let wanted = |n: &&String| {
        (also.is_match(n) || !names.home(n).contains(&desk.left_out)) && !n.starts_with(&desk.aids)
    };
    let mut all: Vec<_> = bodies.keys().filter(wanted).cloned().collect();
    all.sort();
    let ours = all.into_iter().skip(k).step_by(SHARES);
    let coarse = |n: &String| {
        rules
            .coarse
            .iter()
            .any(|c| names.home(n).contains(c.as_str()))
    };
    let (small, large): (Vec<_>, Vec<_>) = ours.partition(coarse);
    let folder = platform().join("cad/build/guide");
    let mut files = mesh::export(&mut sc, &folder, &format!("{k}-0"), &large, rules.chord)?;
    files.extend(mesh::export(
        &mut sc,
        &folder,
        &format!("{k}-1"),
        &small,
        rules.coarse_chord,
    )?);
    let whole = Regex::new(&rules.whole)?;
    let mut out = vec![];
    for file in files {
        for body in mesh::read(&std::fs::read_to_string(file)?)? {
            let node = node(&whole, &body.name, &names.home(&body.name), &names);
            out.push(Placed { node, body });
        }
    }
    Ok(out)
}

/// 16-bit positions and 8-bit normals keep the file at a third (`KHR_mesh_quantization`).
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "that is the point of it"
)]
fn put(data: &mut Data, shape: &Shape, low: V3, scale: f64) -> Value {
    let (mut places, mut normals) = (vec![], vec![]);
    let (mut least, mut most) = ([u16::MAX; 3], [0; 3]);
    for (p, n) in shape.points.iter().zip(&shape.normals) {
        let length = n.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-9);
        let ends = least.iter_mut().zip(&mut most);
        for (((p, low), n), (least, most)) in p.iter().zip(low).zip(n).zip(ends) {
            let place = ((p - low) / scale).round().clamp(0.0, 65535.0) as u16;
            *least = place.min(*least);
            *most = place.max(*most);
            places.extend(place.to_le_bytes());
            normals.extend(((n / length * 127.0).round() as i8).to_le_bytes());
        }
        // Every entry starts at a multiple of four bytes.
        places.extend([0; 2]);
        normals.push(0);
    }
    let count = shape.points.len();
    let position = data.put(Entries {
        bytes: &places,
        count,
        number: Number::Unsigned16,
        used_as: Use::Points,
        stride: Some(8),
        more: json!({"min": least, "max": most}),
    });
    let normal = data.put(Entries {
        bytes: &normals,
        count,
        number: Number::Signed8,
        used_as: Use::Points,
        stride: Some(4),
        more: json!({"normalized": true}),
    });
    let short: Result<Vec<_>, _> = shape.corners.iter().map(|c| u16::try_from(*c)).collect();
    let (bytes, number): (Vec<u8>, _) = match short {
        // The last number is not allowed as a corner.
        Ok(short) if count < 65536 => {
            let bytes = short.iter().flat_map(|c| c.to_le_bytes());
            (bytes.collect(), Number::Unsigned16)
        }
        _ => {
            let bytes = shape.corners.iter().flat_map(|c| c.to_le_bytes());
            (bytes.collect(), Number::Unsigned32)
        }
    };
    let indices = data.put(Entries {
        bytes: &bytes,
        count: shape.corners.len(),
        number,
        used_as: Use::Corners,
        stride: None,
        more: json!({}),
    });
    json!({"attributes": {"POSITION": position, "NORMAL": normal}, "indices": indices})
}

impl Finish {
    fn material(self) -> Value {
        let Self {
            color: [r, g, b],
            roughness,
            metal,
        } = self;
        let share = |v: u8| f64::from(v) / 100.0;
        let color = [mesh::linear(r), mesh::linear(g), mesh::linear(b), 1.0];
        json!({"name": format!("{r}-{g}-{b}-{roughness}-{metal}"), "pbrMetallicRoughness": {"baseColorFactor": color, "roughnessFactor": share(roughness), "metallicFactor": share(metal)}})
    }
}

/// The finished file.
struct Built {
    file: Vec<u8>,
    /// What is in it, for the console.
    summary: String,
}

fn build(nodes: &BTreeMap<String, Node>) -> Result<Built, Error> {
    let mut data = Data::default();
    let (mut meshes, mut list, mut finishes) = (vec![], vec![], Vec::<Finish>::new());
    for (name, node) in nodes {
        let around = node.bounds();
        let (low, size) = (around.low, around.size().into_iter().fold(0.0, f64::max));
        let scale = if size > 0.0 { size / 65535.0 } else { 1.0 };
        let mut primitives = vec![];
        for Look { finish, shape } in &node.looks {
            let known = finishes.iter().position(|f| f == finish);
            let material = known.unwrap_or_else(|| {
                finishes.push(*finish);
                finishes.len() - 1
            });
            let mut primitive = put(&mut data, shape, low, scale);
            set(&mut primitive, "material", json!(material));
            primitives.push(primitive);
        }
        let (at, scales) = (low.map(|v| round(v, 4)), [scale; 3]);
        list.push(json!({"name": name, "extras": {"n": node.count()}, "mesh": meshes.len(), "translation": at, "scale": scales}));
        meshes.push(json!({"primitives": primitives}));
    }
    // The model is z up, glTF y up: the root node turns it.
    let half = 0.5f64.sqrt();
    let children: Vec<_> = (0..list.len()).collect();
    list.push(json!({"name": "desk", "rotation": [-half, 0, 0, half], "children": children}));
    let materials: Vec<_> = finishes.into_iter().map(Finish::material).collect();
    let summary = format!(
        "{} parts, {} triangles, {} materials",
        nodes.len(),
        data.triangles(),
        materials.len()
    );
    let tree = json!({
        "asset": {"version": "2.0", "generator": "cargo tool cad guide", "copyright": "Andrzej Błasik, CC BY-NC-SA 4.0"},
        "extensionsUsed": ["KHR_mesh_quantization"],
        "extensionsRequired": ["KHR_mesh_quantization"],
        "scene": 0,
        "scenes": [{"nodes": [list.len() - 1]}],
        "nodes": list,
        "meshes": meshes,
        "materials": materials,
    });
    let tree = tree.as_object().cloned().unwrap_or_default();
    Ok(Built {
        file: data.finish(tree)?,
        summary,
    })
}

pub fn write(inputs: &Inputs) -> Done {
    let (rules, desk): (Rules, Desk) = (inputs.read("guide")?, inputs.read("desk")?);
    mesh::empty(&platform().join("cad/build/guide"))?;
    let looks = Looks::read(&desk)?;
    let mut nodes: BTreeMap<String, Node> = BTreeMap::new();
    for share in parallel(&[0, 1, 2], |k| export(&rules, &desk, *k)) {
        for Placed { node, body } in share? {
            let Body { name, shape } = body;
            let node = nodes.entry(node).or_default();
            node.add(&name, looks.of(&name), shape)?;
        }
    }
    let Built { file, summary } = build(&nodes)?;
    println!("{summary}, {} kB", file.len() / 1024);
    std::fs::write(crate::root().join("crates/site/assets/guide.glb.gz"), file)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_is_one_node_and_a_letter_goes_with_its_plate() {
        let names = Names::new(HashMap::new(), std::iter::empty()).unwrap();
        let whole = {
            let rules: Rules = Inputs::default().read("guide").unwrap();
            Regex::new(&rules.whole).unwrap()
        };
        let node = |name: &str, home: &str| node(&whole, name, home, &names);
        assert_eq!(
            node(
                "Main U1 lead (2)",
                "Control module/Main electronics/Main board:1/x"
            ),
            "Control module/Main electronics/Main board"
        );
        assert_eq!(
            node("Panel N1 legend red (3)", "Drive kit/Panel N1"),
            "Drive kit/Panel N1/Panel N1 legend red"
        );
        assert_eq!(node("Frame", "Lever/Frame"), "Lever/Frame");
        assert_eq!(
            node("Housing", "Lever/Lever housing"),
            "Lever/Lever housing/Housing"
        );
        assert_eq!(node("Body12", "Lever/Screw:2"), "Lever/Screw:2");
    }
}
