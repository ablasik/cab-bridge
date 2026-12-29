//! The print files, print/*.step: one exact solid for each printed part, turned as it lies on the bed. Nobody gets a
//! mesh: the slicer reads real cylinders and roundings.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::bodies::{bounds, lines};
use super::frame::{Bounds, V3};
use super::input::{Desk, Inputs};
use super::slicer::{self, Mesh, Profile, Settings};
use super::solidcraft::{SolidCraft, field, platform, set};
use crate::boards::parallel;
use crate::{Done, Error};

/// How many sessions of SolidCraft work side by side.
const SHARES: usize = 3;

/// print.json
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    slicer: Profile,
    /// Print settings that differ from the profile.
    settings: Settings,
    /// More of them for a part with supports.
    support: Settings,
    parts: Vec<Part>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Part {
    /// Of the print file: small letters, digits and hyphens.
    name: String,
    design: Option<Design>,
    desk: Option<Bodies>,
    /// Degrees on the bed.
    #[serde(default)]
    turn: f64,
    /// Width in mm.
    #[serde(default)]
    brim: u32,
    #[serde(default)]
    support: bool,
    /// Per cent.
    infill: Option<u8>,
    #[serde(default)]
    settings: Settings,
}

/// A body of a design, maybe in one of its variants. `side` lies on the bed.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Design {
    file: String,
    variant: Option<String>,
    body: String,
    side: Side,
    #[serde(default)]
    mirrored: bool,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
enum Side {
    #[serde(rename = "-x")]
    Left,
    #[serde(rename = "x")]
    Right,
    #[serde(rename = "-z")]
    Below,
}

/// Bodies of the desk: the part, then its letters. The direction `down` lies on the bed.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Bodies {
    bodies: Vec<String>,
    down: [f64; 3],
}

enum Source<'a> {
    Design(&'a Design),
    Desk(&'a Bodies),
}

impl Part {
    fn source(&self) -> Result<Source<'_>, Error> {
        match (&self.design, &self.desk) {
            (Some(d), None) => Ok(Source::Design(d)),
            (None, Some(d)) if !d.bodies.is_empty() => Ok(Source::Desk(d)),
            _ => Err(format!("{}: either a design or bodies of the desk", self.name).into()),
        }
    }
}

impl File {
    fn read(inputs: &Inputs) -> Result<Self, Error> {
        let file: Self = inputs.read("print")?;
        for part in &file.parts {
            // It becomes the name of files and stands in the project for the slicer.
            let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
            if part.name.is_empty() || !part.name.bytes().all(plain) {
                return Err(
                    format!("{:?}: small letters, digits and hyphens only", part.name).into(),
                );
            }
            part.source()?;
        }
        Ok(file)
    }

    /// Print settings of a part that differ from the profile.
    fn settings(&self, part: &Part) -> Settings {
        let mut all = self.settings.clone();
        let mut set = |key: &str, value: String| all.insert(key.into(), value);
        if part.brim > 0 {
            set("brim_type", "outer_only".into());
            set("brim_width", part.brim.to_string());
        }
        if let Some(percent) = part.infill {
            set("sparse_infill_density", format!("{percent}%"));
            if percent == 100 {
                // The slicer refuses the grid of the profile at 100 %.
                set("sparse_infill_pattern", "zig-zag".into());
            }
        }
        if part.support {
            all.extend(self.support.clone());
        }
        all.extend(part.settings.clone());
        all
    }
}

fn raw_file(part: &Part) -> PathBuf {
    platform().join(format!("cad/build/print-raw/{}.step", part.name))
}

fn print_file(part: &Part) -> PathBuf {
    platform().join(format!("print/{}.step", part.name))
}

fn check_file(part: &Part, ending: &str) -> PathBuf {
    platform().join(format!("cad/build/print-check/{}.{ending}", part.name))
}

/// The body itself or "NAME (2)", a further copy.
fn is_copy(body: &str, name: &str) -> bool {
    let Some(rest) = body.strip_prefix(name) else {
        return false;
    };
    let number = rest.strip_prefix(" (").and_then(|r| r.strip_suffix(')'));
    rest.is_empty()
        || number.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The parts of the desk as they stand, both levers at zero, every linked part as its file is now. The desk is only read.
fn raw(desk: &Desk, parts: &[Part]) -> Done {
    std::fs::create_dir_all(platform().join("cad/build/print-raw"))?;
    let mut sc = SolidCraft::open(&desk.model())?;
    // In memory only: the saved desk may still hold an older copy of a part.
    let links = sc.run("component.update_links", json!({}))?;
    if *field(&links, "failed") != json!([]) {
        return Err(format!("links: {}", field(&links, "failed")).into());
    }
    sc.levers_to_zero(&desk.levers)?;
    let have: Vec<String> = sc.bodies()?.into_iter().map(|b| b.0).collect();
    let mut count = 0;
    for part in parts {
        let Source::Desk(Bodies { bodies, .. }) = part.source()? else {
            continue;
        };
        let ours: Vec<_> = have
            .iter()
            .filter(|b| bodies.iter().any(|n| is_copy(b, n)))
            .collect();
        sc.run(
            "file.export",
            json!({"path": raw_file(part), "bodies": ours}),
        )?;
        count += 1;
    }
    println!("{count} parts read from the desk");
    Ok(())
}

/// About an axis through the origin.
#[derive(Debug, PartialEq)]
struct Turn {
    axis: V3,
    degrees: f64,
}

/// Turns a direction straight down.
fn lay(d: V3) -> Option<Turn> {
    let length = d[1].hypot(d[0]);
    if length < 1e-12 && d[2] < 0.0 {
        return None;
    }
    let axis = if length < 1e-12 {
        [1.0, 0.0, 0.0]
    } else {
        [-d[1] / length, d[0] / length, 0.0]
    };
    Some(Turn {
        axis,
        degrees: (-d[2]).clamp(-1.0, 1.0).acos().to_degrees(),
    })
}

struct Laid {
    sc: SolidCraft,
    bodies: Vec<String>,
    size: [f64; 3],
}

fn around(bodies: &Map<String, Value>, names: &[String]) -> Result<Bounds, Error> {
    names.iter().try_fold(Bounds::EMPTY, |all, name| {
        Ok(all.with(bounds(&bodies[name])?))
    })
}

/// The part as it lies on the bed. `from`: the file of a part of the desk, else its raw file.
fn laid(part: &Part, bed: [f64; 2], from: Option<&PathBuf>) -> Result<Laid, Error> {
    let (mut sc, bodies, down) = match part.source()? {
        Source::Desk(Bodies { bodies, down }) => {
            let mut sc = if let Some(file) = from {
                SolidCraft::open(file)?
            } else {
                let mut sc = SolidCraft::empty()?;
                sc.insert(&raw_file(part))?;
                sc
            };
            // A file read back carries the group in front of the name.
            let plain = |b: &String| b.rsplit(": ").next().unwrap_or(b).to_owned();
            let ours = |b: &String| bodies.iter().any(|n| is_copy(&plain(b), n));
            let (found, other): (Vec<_>, Vec<_>) =
                sc.bodies()?.into_iter().map(|b| b.0).partition(ours);
            // Every letter is a solid of its own.
            if found.is_empty() || from.is_none() && !other.is_empty() {
                return Err(format!("{}: unexpected bodies {found:?} {other:?}", part.name).into());
            }
            (sc, found, lay(*down))
        }
        Source::Design(Design {
            file,
            variant,
            body,
            side,
            mirrored,
        }) => {
            let mut sc = SolidCraft::open(&platform().join(file))?;
            if let Some(row) = variant {
                sc.run("config.activate", json!({"row": row, "reply": "short"}))?;
            }
            let (mut name, mut side) = (body.clone(), *side);
            if *mirrored {
                let have = sc.bodies()?;
                sc.run("solid.mirror", json!({"bodies": [body], "plane": "YZ"}))?;
                let new = sc
                    .bodies()?
                    .into_iter()
                    .map(|b| b.0)
                    .find(|b| !have.contains_key(b));
                name = new.ok_or("the mirror made no body")?;
                side = match side {
                    Side::Left => Side::Right,
                    Side::Right => Side::Left,
                    Side::Below => Side::Below,
                };
            }
            let about_y = |degrees| Turn {
                axis: [0.0, 1.0, 0.0],
                degrees,
            };
            let turn = match side {
                Side::Left => Some(about_y(-90.0)),
                Side::Right => Some(about_y(90.0)),
                Side::Below => None,
            };
            (sc, vec![name], turn)
        }
    };
    let on_the_bed = (part.turn != 0.0).then_some(Turn {
        axis: [0.0, 0.0, 1.0],
        degrees: part.turn,
    });
    for Turn { axis, degrees } in down.into_iter().chain(on_the_bed) {
        let angle = format!("{degrees} deg");
        sc.run(
            "solid.move",
            json!({"bodies": bodies, "axis": axis, "angle": angle, "origin": [0, 0, 0]}),
        )?;
    }
    let around = around(&sc.bodies()?, &bodies)?;
    let [x, y, _] = around.middle();
    // The middle of the bed.
    let to = [bed[0] - x, bed[1] - y, -around.low[2]];
    sc.run("solid.move", json!({"bodies": bodies, "translate": to}))?;
    let size = around.size();
    Ok(Laid { sc, bodies, size })
}

/// Does something with every part, some at the same time, and says what came out in their order.
fn each(parts: &[Part], one: impl Fn(&Part) -> Result<String, Error> + Sync) -> Done {
    let mut faults = vec![];
    for group in parts.chunks(SHARES) {
        for (part, result) in group.iter().zip(parallel(group, &one)) {
            match result {
                Ok(text) => println!("{} {text}", part.name),
                Err(e) => faults.push(format!("{}: {e}", part.name)),
            }
        }
    }
    if faults.is_empty() {
        return Ok(());
    }
    Err(faults.join("\n").into())
}

/// Writes the STEP files, and one fine mesh of each part for `check`. The designs are never saved.
fn export(bed: [f64; 2], parts: &[Part]) -> Done {
    std::fs::create_dir_all(platform().join("cad/build/print-check"))?;
    each(parts, |part| {
        let Laid {
            mut sc,
            bodies,
            size,
        } = laid(part, bed, None)?;
        let file = print_file(part);
        sc.run("file.export", json!({"path": file, "bodies": bodies}))?;
        let chord = if part.desk.is_some() { 0.01 } else { 0.005 };
        sc.run(
            "file.export",
            json!({"path": check_file(part, "stl"), "bodies": bodies, "chord": chord}),
        )?;
        // What was sliced from the mesh before must not get into the table.
        for old in ["json", "3mf"] {
            let old = check_file(part, old);
            if old.exists() {
                std::fs::remove_file(old)?;
            }
        }
        let text = std::fs::read_to_string(&file)?;
        if text.contains("TRIANGULATED") || text.contains("TESSELLATED") {
            return Err("the print file holds a mesh".into());
        }
        Ok(format!(
            "{size:.1?} mm, {} kB, {} solids",
            text.len() / 1024,
            text.matches("MANIFOLD_SOLID_BREP(").count()
        ))
    })
}

/// Which file holds a body of the desk.
fn part_files() -> Result<Map<String, Value>, Error> {
    let mut files = vec![];
    for entry in std::fs::read_dir(platform().join("part-files"))? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "sc") {
            files.push(path);
        }
    }
    files.sort();
    let mut home = Map::new();
    for group in files.chunks(2 * SHARES) {
        let found = parallel(group, |f| SolidCraft::open(f)?.bodies());
        for (file, bodies) in group.iter().zip(found) {
            for body in bodies?.keys() {
                home.entry(body.as_str()).or_insert(json!(file));
            }
        }
    }
    Ok(home)
}

/// Measures every print file against the file of its part.
// shortcut: a hole that only moves keeps volume and size and is not seen, compare the centre of mass when that happens
fn verify(bed: [f64; 2], parts: &[Part]) -> Done {
    let home = part_files()?;
    each(parts, |part| {
        let from = match part.source()? {
            Source::Desk(Bodies { bodies, .. }) => {
                let body = bodies.first().ok_or("a part without a body")?;
                let file = home.get(body).and_then(Value::as_str);
                Some(PathBuf::from(file.ok_or("no part file")?))
            }
            Source::Design(_) => None,
        };
        let Laid {
            mut sc,
            bodies,
            size,
        } = laid(part, bed, from.as_ref())?;
        let volume = |all: &Map<String, Value>, names: &[String]| -> f64 {
            names
                .iter()
                .filter_map(|n| super::bodies::volume(all, n))
                .sum()
        };
        let meant = volume(&sc.bodies()?, &bodies);
        let mut sc = SolidCraft::empty()?;
        sc.insert(&print_file(part))?;
        let print = sc.bodies()?;
        let names: Vec<_> = print.keys().cloned().collect();
        let have = around(&print, &names)?.size();
        let got = volume(&print, &names);
        let text = format!("part {meant:.1} mm3 {size:.2?}, print file {got:.1} mm3 {have:.2?}");
        // Not a number is a fault as well.
        let same = (meant - got).abs() <= f64::max(0.5, 2e-5 * meant)
            && size.iter().zip(have).all(|(a, b)| (a - b).abs() <= 0.02);
        if same {
            Ok(text)
        } else {
            Err(format!("OLD, run raw and export again: {text}").into())
        }
    })
}

/// Slices the meshes with Bambu Studio, because its command line cannot read STEP.
fn check(file: &File, parts: &[Part]) -> Done {
    verify(file.slicer.middle, parts)?;
    for part in parts {
        let stl = check_file(part, "stl");
        let changed = |file: &std::path::Path| -> Result<_, Error> {
            let read = std::fs::metadata(file).and_then(|m| m.modified());
            Ok(read.map_err(|e| format!("{}: {e}", file.display()))?)
        };
        if changed(&stl)? < changed(&print_file(part))? {
            return Err(format!(
                "{}: the mesh is older than the print file, export again",
                part.name
            )
            .into());
        }
        let mesh = Mesh::read(&stl)?;
        let to = check_file(part, "3mf");
        let sliced = slicer::slice(&file.slicer, &to, &part.name, &mesh, file.settings(part))?;
        let (body, letters) = match part.source()? {
            Source::Desk(Bodies { bodies, .. }) => {
                let body = bodies.first().ok_or("a part without a body")?;
                (body, bodies.len() > 1)
            }
            Source::Design(design) => (&design.body, false),
        };
        let mut result = json!({
            "g": sliced.grams, "min": sliced.minutes, "warn": sliced.warnings, "brim": part.brim,
            "support": part.support,
        });
        if let Some(percent) = part.infill {
            set(&mut result, "infill", json!(percent));
        }
        set(&mut result, "part", json!(body));
        set(&mut result, "solid", json!(mesh.is_closed() || letters));
        println!("{} {result}", part.name);
        std::fs::write(check_file(part, "json"), result.to_string())?;
    }
    Ok(())
}

/// cad/slice.json, the source of the print table in docs/tables.json.
fn table(parts: &[Part]) -> Done {
    let mut all = Map::new();
    for part in parts {
        let file = check_file(part, "json");
        let text = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        all.insert(part.name.clone(), serde_json::from_slice(&text)?);
    }
    std::fs::write(platform().join("cad/slice.json"), lines(&all)?)?;
    println!("{} parts in slice.json", all.len());
    Ok(())
}

pub fn run(inputs: &Inputs, args: &[String]) -> Done {
    let (step, names) = args
        .split_first()
        .ok_or("print raw, export, verify, check or table")?;
    let mut file = File::read(inputs)?;
    let bed = file.slicer.middle;
    let mut chosen = std::mem::take(&mut file.parts);
    if let Some(wrong) = names.iter().find(|n| !chosen.iter().any(|p| p.name == **n)) {
        return Err(format!("no printed part {wrong}").into());
    }
    if !names.is_empty() {
        chosen.retain(|p| names.contains(&p.name));
    }
    match (step.as_str(), names) {
        ("raw", []) => raw(&inputs.read("desk")?, &chosen),
        ("export", _) => export(bed, &chosen),
        ("verify", _) => verify(bed, &chosen),
        ("check", _) => check(&file, &chosen),
        ("table", []) => table(&chosen),
        _ => Err("print raw, export, verify, check or table".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::solidcraft::list;
    use super::*;

    #[test]
    fn a_direction_is_turned_down() {
        assert_eq!(lay([0.0, 0.0, -1.0]), None);
        let turn = Turn {
            axis: [1.0, 0.0, 0.0],
            degrees: 180.0,
        };
        assert_eq!(lay([0.0, 0.0, 1.0]), Some(turn));
        let turn = Turn {
            axis: [0.0, 1.0, 0.0],
            degrees: 90.0,
        };
        assert_eq!(lay([1.0, 0.0, 0.0]), Some(turn));
    }

    #[test]
    fn only_numbered_copies_belong_to_a_part() {
        assert!(is_copy("Frame", "Frame") && is_copy("Frame (12)", "Frame"));
        for other in ["Frame nut", "Frame ()", "Frame (Kit:1)", "Fram"] {
            assert!(!is_copy(other, "Frame"), "{other}");
        }
    }

    #[test]
    fn the_saved_table_has_every_printed_part() {
        let text = std::fs::read(platform().join("cad/slice.json")).unwrap();
        let saved: Map<String, Value> = serde_json::from_slice(&text).unwrap();
        let file = File::read(&Inputs::default()).unwrap();
        assert!(saved.keys().eq(file.parts.iter().map(|p| &p.name)));
        assert!(
            saved
                .values()
                .all(|p| list(&p["warn"]).iter().all(Value::is_string))
        );
    }
}
