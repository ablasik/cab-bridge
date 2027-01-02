//! The outside of the public desk for the app, crates/scene/assets/desk.glb.gz: one mesh for everything that moves or
//! shines by itself, see docs/7-software.mdx.

use std::collections::BTreeMap;
use std::fs::File;

use regex_lite::Regex;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::frame::{V3, add, each, times};
use super::input::{Desk, Inputs};
use super::mesh::{self, Body, Data, Entries, Number, Shape, Split, Use};
use super::solidcraft::{SolidCraft, field, list, platform};
use crate::{Done, Error};

/// twin.json
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    /// Slope of the display, degrees.
    lean: f64,
    /// How far a facet may lie off the surface, mm.
    chord: f64,
    /// Finishes of materials that have none in the design.
    finish: Vec<Finish>,
    buttons: Buttons,
    /// Meshes that turn about their own axis on the display.
    knobs: Vec<String>,
    /// The scale plates by the start of their meshes, `drivePlate_N2` and `drivePlate_N2_white`. The first of each lies in its panel in the
    /// design, and the others are put into its place.
    plates: BTreeMap<String, Vec<String>>,
    /// How many bodies some meshes have.
    parts: BTreeMap<String, usize>,
    /// The first that fits a body. Without a mesh, or when none fits, it is not seen from outside.
    meshes: Vec<Group>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Finish {
    material: String,
    roughness: f64,
    metallic: f64,
}

/// Buttons with a lamp: every one gets the meshes `lamp_N`, `button_N` and `cap_N`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Buttons {
    /// Beginnings of the names of their bodies.
    ring: String,
    body: String,
    /// Numbers on the controller, in the order of the copies in the design.
    numbers: Vec<u8>,
    cap: Cap,
}

/// The round centre: within the radius and not deeper below the middle of the ring.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Cap {
    radius: f64,
    depth: f64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Group {
    #[serde(deserialize_with = "pattern")]
    #[schemars(with = "String")]
    body: Regex,
    mesh: Option<String>,
}

fn pattern<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Regex, D::Error> {
    Regex::new(&String::deserialize(from)?).map_err(serde::de::Error::custom)
}

impl Rules {
    /// The mesh of a scale plate, or of its letters: "Plate N2 Dragon drive", "Plate N2 legend white (3)", "Panel N1 legend red".
    fn plate(&self, name: &str) -> Option<String> {
        let mut words = name.split(' ');
        let (what, number) = (words.next()?, words.next()?);
        let (side, _) = self
            .plates
            .iter()
            .find(|(_, all)| all.iter().any(|n| n == number))?;
        match (what, words.next()?, words.next()) {
            ("Plate" | "Panel", "legend", Some(color)) => Some(format!("{side}_{number}_{color}")),
            ("Plate", ..) => Some(format!("{side}_{number}")),
            _ => None,
        }
    }

    /// Which mesh a body belongs to.
    fn group(&self, name: &str) -> Option<String> {
        for (kind, start) in [("lamp", &self.buttons.ring), ("button", &self.buttons.body)] {
            if name.starts_with(start) {
                let copy = name
                    .split_once('(')
                    .and_then(|c| c.1.strip_suffix(')')?.parse::<usize>().ok());
                let number = self
                    .buttons
                    .numbers
                    .get(copy.unwrap_or(1).checked_sub(1)?)?;
                return Some(format!("{kind}_{number}"));
            }
        }
        if let Some(plate) = self.plate(name) {
            return Some(plate);
        }
        let found = self.meshes.iter().find(|g| g.body.is_match(name));
        found.and_then(|g| g.mesh.clone())
    }
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn minus(a: V3, b: V3) -> V3 {
    add(a, times(b, -1.0))
}

/// The direction in which a flat ring is thinnest, upwards.
fn axis(ring: &Shape) -> V3 {
    let count = ring.points.len() as f64;
    let middle = times(
        ring.points.iter().fold([0.0; 3], |a, p| add(a, *p)),
        1.0 / count,
    );
    let mut spread = [[0.0; 3]; 3];
    for p in &ring.points {
        let d = minus(*p, middle);
        for (row, along) in spread.iter_mut().zip(d) {
            *row = add(*row, times(d, along));
        }
    }
    // Repeating the step turns `out` towards the thinnest direction.
    let all = spread[0][0] + spread[1][1] + spread[2][2];
    let mut out = [0.3, 0.5, 0.8];
    for _ in 0..200 {
        let thick = spread.map(|row| dot(row, out));
        let next = each(times(out, all), thick, |all, thick| all - thick);
        out = times(next, 1.0 / dot(next, next).sqrt());
    }
    if out[2] < 0.0 { times(out, -1.0) } else { out }
}

/// About x, to the left seen from its end.
fn turned([x, y, z]: V3, degrees: f64) -> V3 {
    let (s, c) = degrees.to_radians().sin_cos();
    [x, c * y - s * z, s * y + c * z]
}

/// The meshes by name: every body as a shape of its own, and the material of all of them.
#[derive(Default)]
struct Meshes {
    shapes: BTreeMap<String, Vec<Shape>>,
    materials: BTreeMap<String, String>,
}

struct Taken {
    shape: Shape,
    material: String,
}

impl Meshes {
    fn add(&mut self, key: &str, material: &str, shape: Shape) -> Done {
        let own = self
            .materials
            .entry(key.into())
            .or_insert_with(|| material.into());
        if own != material {
            return Err(format!("{key} is of {own} and of {material}").into());
        }
        self.shapes.entry(key.into()).or_default().push(shape);
        Ok(())
    }

    /// The one body of a mesh, taken out.
    fn take(&mut self, key: &str) -> Result<Taken, Error> {
        let mut shapes = self.shapes.remove(key).unwrap_or_default();
        let material = self.materials.remove(key).unwrap_or_default();
        match (shapes.pop(), shapes.is_empty()) {
            (Some(shape), true) => Ok(Taken { shape, material }),
            _ => Err(format!("{key} is not one body").into()),
        }
    }
}

fn export(rules: &Rules, desk: &Desk) -> Result<Meshes, Error> {
    let mut sc = SolidCraft::open(&desk.public())?;
    let bodies = sc.bodies()?;
    sc.levers_to_zero(&desk.levers)?;
    let mut names: Vec<_> = bodies.into_iter().map(|b| b.0).collect();
    names.retain(|n| rules.group(n).is_some() && !n.contains(&desk.left_out));
    names.sort();
    let folder = platform().join("cad/build/twin");
    mesh::empty(&folder)?;
    let files = mesh::export(&mut sc, &folder, "parts", &names, rules.chord)?;
    let document = document(desk)?;
    let mut out = Meshes::default();
    for file in files {
        for Body { name, shape } in mesh::read(&std::fs::read_to_string(file)?)? {
            let Some(key) = rules.group(&name) else {
                continue;
            };
            // A copy is of the material of its source, unless it has its own.
            let source = desk.source(&name);
            let made = field(&document, "materials");
            let material = made
                .get(&name)
                .or_else(|| made.get(source))
                .and_then(Value::as_str);
            out.add(
                &key,
                material.ok_or_else(|| format!("{name} has no material"))?,
                shape,
            )?;
        }
    }
    Ok(out)
}

fn document(desk: &Desk) -> Result<Value, Error> {
    let mut design = zip::ZipArchive::new(File::open(desk.public())?)?;
    Ok(serde_json::from_reader(design.by_name("document.json")?)?)
}

/// Puts every scale plate into the place of the one that lies in the panel.
fn lay_in(rules: &Rules, all: &mut Meshes) -> Done {
    for (side, numbers) in &rules.plates {
        let corner = |number: &String, all: &Meshes| {
            let key = format!("{side}_{number}");
            match all.shapes.get(&key).map(Vec::as_slice) {
                Some([body]) => Ok(body.bounds().low),
                _ => Err(Error::from(format!("{key} is not one body"))),
            }
        };
        let home = corner(numbers.first().ok_or("no plate in the panel")?, all)?;
        for number in numbers {
            let way = minus(home, corner(number, all)?);
            let own = format!("{side}_{number}");
            let meshes = all.shapes.iter_mut();
            for (_, shapes) in meshes.filter(|(key, _)| {
                let rest = key.strip_prefix(&own);
                rest.is_some_and(|r| r.is_empty() || r.starts_with('_'))
            }) {
                for p in shapes.iter_mut().flat_map(|s| &mut s.points) {
                    *p = add(*p, way);
                }
            }
        }
    }
    Ok(())
}

/// Puts the knobs and their dots on their own axis and cuts the round centres out of the buttons. Returns what the app has to know.
fn arrange(rules: &Rules, all: &mut Meshes) -> Result<Value, Error> {
    let mut pivots = Map::new();
    // The axes of the knobs stand on the display. Their places stay in mm of the desk.
    for key in &rules.knobs {
        let Taken {
            shape: mut knob,
            material,
        } = all.take(key)?;
        let pivot = knob.middle();
        let upright = |shape: &mut Shape| {
            for p in &mut shape.points {
                *p = turned(minus(*p, pivot), -rules.lean);
            }
            for n in &mut shape.normals {
                *n = turned(*n, -rules.lean);
            }
        };
        upright(&mut knob);
        pivots.insert(key.clone(), json!(pivot));
        all.add(key, &material, knob)?;
        let key = key.replace("knob", "dot");
        let mut dot = all.take(&key)?;
        upright(&mut dot.shape);
        all.add(&key, &dot.material, dot.shape)?;
    }
    lay_in(rules, all)?;
    for number in &rules.buttons.numbers {
        let lamp = all.take(&format!("lamp_{number}"))?;
        let ring = lamp.shape;
        let Taken {
            shape: button,
            material,
        } = all.take(&format!("button_{number}"))?;
        let (axis, middle) = (axis(&ring), ring.middle());
        let inside = |p: &V3| {
            let from = minus(*p, middle);
            let depth = dot(from, axis);
            let beside = minus(from, times(axis, depth));
            dot(beside, beside).sqrt() < rules.buttons.cap.radius
                && depth > -rules.buttons.cap.depth
        };
        let inside: Vec<bool> = button.points.iter().map(inside).collect();
        let Split {
            wanted: cap,
            rest: bezel,
        } = button.split(&inside)?;
        if cap.corners.is_empty() || bezel.corners.is_empty() {
            return Err(format!("button {number} has no centre of its own").into());
        }
        pivots.insert(format!("cap_{number}"), json!(axis));
        all.add(&format!("lamp_{number}"), &lamp.material, ring)?;
        all.add(&format!("cap_{number}"), &material, cap)?;
        all.add("bezels", &material, bezel)?;
    }
    let display = all.take("image")?.shape;
    let glass = all
        .shapes
        .get("glass")
        .and_then(|g| g.first())
        .ok_or("no glass")?;
    let (s, c) = rules.lean.to_radians().sin_cos();
    let out = [0.0, -s, c];
    let top = glass
        .points
        .iter()
        .map(|p| dot(*p, out))
        .fold(f64::NEG_INFINITY, f64::max);
    // The picture lies just above the glass.
    let middle = display.middle();
    let middle = add(middle, times(out, top - dot(middle, out) + 0.15));
    let size = display.bounds().size();
    Ok(json!({"pivots": pivots, "lcd": middle, "width": size[0], "height": dot(size, [0.0, c, s])}))
}

fn material(finish: &[Finish], name: &str, look: &Value) -> Result<Value, Error> {
    let pbr = &look["pbr"];
    let own = pbr["roughness"].as_f64().zip(pbr["metallic"].as_f64());
    let estimate = || {
        let known = finish.iter().find(|f| f.material == name);
        known.map(|f| (f.roughness, f.metallic))
    };
    let (rough, metal) = own
        .or_else(estimate)
        .ok_or_else(|| format!("no finish for {name}"))?;
    let alpha = look["opacity"]
        .as_f64()
        .ok_or("a material without an opacity")?;
    let mut color = vec![];
    for channel in list(&look["color"]).iter().take(3) {
        color.push(mesh::linear(u8::try_from(
            channel.as_u64().ok_or("a colour without a number")?,
        )?));
    }
    color.push(alpha);
    Ok(json!({
        "name": name, "alphaMode": if alpha < 1.0 { "BLEND" } else { "OPAQUE" },
        "pbrMetallicRoughness": {"baseColorFactor": color, "roughnessFactor": rough, "metallicFactor": metal},
    }))
}

/// Points for the file.
struct Packed {
    bytes: Vec<u8>,
    bounds: Value,
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a hundred nanometres are enough"
)]
fn packed(all: &[V3]) -> Packed {
    let (mut out, mut low, mut high) = (vec![], [f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for v in all
        .iter()
        .map(|v| v.map(|v| ((v * 1e4).round() / 1e4) as f32 + 0.0))
    {
        for ((v, low), high) in v.iter().zip(&mut low).zip(&mut high) {
            *low = low.min(*v);
            *high = high.max(*v);
            out.extend(v.to_le_bytes());
        }
    }
    Packed {
        bytes: out,
        bounds: json!({"min": low, "max": high}),
    }
}

pub fn write(inputs: &Inputs) -> Done {
    let (rules, desk): (Rules, Desk) = (inputs.read("twin")?, inputs.read("desk")?);
    let mut all = export(&rules, &desk)?;
    for (key, count) in &rules.parts {
        let have = all.shapes.get(key).map_or(0, Vec::len);
        if have != *count {
            return Err(format!("{key} is made of {have} bodies, {count} expected").into());
        }
    }
    let extras = arrange(&rules, &mut all)?;
    let document = document(&desk)?;
    let own = list(field(&document, "user_materials"));
    let mut names: Vec<_> = all.materials.values().collect();
    names.sort();
    names.dedup();
    let mut materials = vec![];
    for name in &names {
        let look = own.iter().find(|m| m["name"] == name.as_str());
        materials.push(material(
            &rules.finish,
            name,
            &look.ok_or_else(|| format!("no material {name}"))?["appearance"],
        )?);
    }
    let mut data = Data::default();
    let (mut meshes, mut nodes) = (vec![], vec![]);
    for (key, shapes) in &all.shapes {
        let mut whole = Shape::default();
        for shape in shapes {
            whole.add(shape)?;
        }
        let points = |all: &[V3], data: &mut Data, with_bounds: bool| {
            let Packed { bytes, bounds } = packed(all);
            data.put(Entries {
                bytes: &bytes,
                count: all.len(),
                number: Number::Float,
                used_as: Use::Points,
                more: if with_bounds { bounds } else { json!({}) },
            })
        };
        let position = points(&whole.points, &mut data, true);
        let normal = points(&whole.normals, &mut data, false);
        let corners: Vec<u8> = whole.corners.iter().flat_map(|c| c.to_le_bytes()).collect();
        let indices = data.put(Entries {
            bytes: &corners,
            count: whole.corners.len(),
            number: Number::Unsigned32,
            used_as: Use::Corners,
            more: json!({}),
        });
        let own = all.materials.get(key);
        let material = names.iter().position(|n| Some(*n) == own);
        nodes.push(json!({"name": key, "mesh": meshes.len()}));
        meshes.push(json!({"name": key, "primitives": [{"attributes": {"POSITION": position, "NORMAL": normal}, "indices": indices, "mode": 4, "material": material}]}));
    }
    let said = format!("{} meshes, {} triangles", meshes.len(), data.triangles());
    let children: Vec<_> = (0..nodes.len()).collect();
    let tree = json!({
        "asset": {"version": "2.0", "generator": "cargo tool cad twin"},
        "scene": 0,
        "scenes": [{"nodes": children, "extras": extras}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": materials,
    });
    let file = data.finish(tree.as_object().cloned().unwrap_or_default())?;
    println!("{said}, {} kB", file.len() / 1024);
    std::fs::write(crate::root().join("crates/scene/assets/desk.glb.gz"), file)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_outer_part_has_its_mesh_and_a_spare_has_none() {
        let rules: Rules = Inputs::default().read("twin").unwrap();
        for (name, meant) in [
            ("GQ16 ring", Some("lamp_3")),
            ("Knob upper", Some("knob_lights")),
            ("Knob upper dot", Some("dot_lights")),
            ("GQ16 body (2)", Some("button_4")),
            ("Grip G3 cap", Some("drive_yellow")),
            ("Rotor (Brake kit:1/Rotor:2)", Some("brake_black")),
            ("Panel N1 legend red", Some("drivePlate_N1_red")),
            ("Panel N7 legend white (17)", Some("brakePlate_N7_white")),
            ("Panel N8 legend white (2)", Some("ink")),
            ("Panel N7 train brake", Some("navy")),
            ("Plate N1 Impuls drive", Some("drivePlate_N1")),
            ("Plate N7 Impuls train brake", Some("brakePlate_N7")),
            ("Plate N3 Pendolino drive", Some("drivePlate_N3")),
            ("Plate N13 legend red", Some("brakePlate_N13_red")),
            (
                "Plate N20 EU07 EP08 ET22 train brake",
                Some("brakePlate_N20"),
            ),
            ("Body163 (Kit:1/Screw:2)", Some("steel")),
            ("Body1631", None),
            ("Main U1", None),
        ] {
            assert_eq!(rules.group(name).as_deref(), meant, "{name}");
        }
    }

    #[test]
    fn the_axis_of_a_ring_stands_on_it() {
        let points = (0..36).map(|i| {
            let (s, c) = f64::from(i * 10).to_radians().sin_cos();
            turned([6.0 * c, 6.0 * s, f64::from(i % 2) * 0.4], 57.0)
        });
        let ring = Shape {
            points: points.collect(),
            ..Shape::default()
        };
        let meant = turned([0.0, 0.0, 1.0], 57.0);
        assert!(minus(axis(&ring), meant).iter().all(|d| d.abs() < 1e-6));
    }
}
