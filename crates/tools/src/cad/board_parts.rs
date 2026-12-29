//! The boards as part files of their own, part-files/*-board.sc, which the desk links. The board itself comes from the
//! files the maker gets: outline, holes and print. The parts are the models that KiCad shows, pcb/kicad/3dmodels/.
//! Works without the window. After it: `links`.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use regex_lite::Regex;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::board_print::{self, Print};
use super::bodies::volume;
use super::frame::{Frame, V3, each};
use super::input::{Desk, Inputs};
use super::solidcraft::{SolidCraft, body_name, field, list, platform, word};
use crate::boards::{Board, Name, Part, canon, pcb, projects};
use crate::{Done, Error};

/// boards.json: where the boards sit in the desk and of what they are made.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    /// Of the laminate, mm.
    thickness: f64,
    boards: Vec<Place>,
    /// Footprints that are files of their own in the desk.
    own_files: Vec<String>,
    /// Footprints of whose model only these solids are taken.
    only: BTreeMap<String, Vec<String>>,
    /// Blocks for the plugs in the headers. The first whose footprint fits.
    plugs: Vec<PlugShape>,
    /// Materials of the laminate and the plugs.
    laminate: String,
    plug: String,
    /// The same names in every file of the desk.
    materials: Vec<Look>,
    /// Bodies that look like one material and are of another.
    exceptions: Vec<Exception>,
}

/// How a material looks.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Look {
    name: String,
    /// g/cm³
    density: f64,
    color: String,
    metallic: f64,
    roughness: f64,
    /// The solids of the models are told by their colour, but not these.
    #[serde(default)]
    by_name_only: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Exception {
    /// Regular expression for the name of the body.
    body: String,
    looks: Option<String>,
    is: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct PlugShape {
    /// Regular expression.
    footprint: String,
    name: String,
    /// Half its width: so much for every gap between two contacts, and at the end.
    gap: f64,
    end: f64,
    /// Across the row and up: two corners.
    low: [f64; 2],
    high: [f64; 2],
}

/// Where a board sits in the desk.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Place {
    board: String,
    /// Name of its part file.
    file: String,
    /// Before the names of its parts.
    prefix: String,
    /// Name of the board itself.
    body: String,
    /// Where x 0 and y 0 of the board lie on its front, in its part file.
    origin: V3,
    /// Degrees that its front leans from looking up towards the driver.
    lean: f64,
    /// The same place in the desk, when the part file is linked at another one.
    in_desk: Option<V3>,
}

impl Place {
    fn front(&self) -> Frame {
        Frame::leaning(self.origin, self.lean)
    }
}

impl File {
    fn read(inputs: &Inputs) -> Result<Self, Error> {
        inputs.read("boards")
    }

    fn place(&self, name: Name) -> Result<&Place, Error> {
        let found = self.boards.iter().find(|b| b.board == name.id());
        found.ok_or_else(|| format!("boards.json: no board {name}").into())
    }

    fn material(&self, name: &str) -> Result<&Look, Error> {
        let found = self.materials.iter().find(|l| l.name == name);
        found.ok_or_else(|| format!("boards.json: no material {name}").into())
    }

    /// The material that a colour stands for.
    fn by_color(&self, color: &str) -> Result<&Look, Error> {
        let off = |look: &Look| -> Option<i32> {
            let (a, b) = (hex(color)?, hex(&look.color)?);
            a.iter().zip(b).map(|(a, b)| (a - b).abs()).max()
        };
        let known = self.materials.iter().filter(|l| !l.by_name_only);
        let found = known.filter_map(|l| Some((off(l)?, l))).min_by_key(|l| l.0);
        match found {
            Some((0..=3, look)) => Ok(look),
            _ => Err(format!("no material has the colour {color}").into()),
        }
    }
}

/// The front of a board as it stands in the desk, which looks along z.
pub fn in_desk(inputs: &Inputs, name: Name) -> Result<Frame, Error> {
    let file = File::read(inputs)?;
    let place = file.place(name)?;
    Ok(Frame::leaning(
        place.in_desk.unwrap_or(place.origin),
        place.lean,
    ))
}

pub fn thickness(inputs: &Inputs) -> Result<f64, Error> {
    Ok(File::read(inputs)?.thickness)
}

/// The name of the part file.
pub fn file(inputs: &Inputs, name: Name) -> Result<String, Error> {
    Ok(File::read(inputs)?.place(name)?.file.clone())
}

fn hex(color: &str) -> Option<[i32; 3]> {
    let number = i32::from_str_radix(color.strip_prefix('#')?, 16).ok()?;
    Some([number >> 16, number >> 8 & 255, number & 255])
}

/// A block of plastic in the frame of its part.
struct Plug {
    /// Two corners, pin 1 at x -.
    low: [f64; 3],
    high: [f64; 3],
    name: String,
    /// Degrees from there to the direction of the pins.
    turn: f64,
}

/// The plug in a header of JST, from the maker's drawings ePH.pdf and eXH.pdf.
fn plug(file: &File, part: &Part) -> Result<Option<Plug>, Error> {
    let mut found = None;
    for shape in &file.plugs {
        if found.is_none() && Regex::new(&shape.footprint)?.is_match(&part.fp) {
            found = Some(shape);
        }
    }
    let Some(shape) = found else { return Ok(None) };
    let pads = canon(part)?;
    let (Some(first), Some(last)) = (pads.first(), pads.last()) else {
        return Err(format!("{} without pads", part.reference).into());
    };
    let turn = (last.y - first.y)
        .atan2(last.x - first.x)
        .to_degrees()
        .round();
    let half = shape.gap * (pads.len() - 1) as f64 + shape.end;
    let (low, high) = (shape.low, shape.high);
    Ok(Some(Plug {
        low: [-half, low[0], low[1]],
        high: [half, high[0], high[1]],
        name: shape.name.clone(),
        turn,
    }))
}

/// Takes the number off that a further body of the same name gets.
fn unnumbered(name: &str) -> &str {
    let copy = name.rsplit_once(" (").filter(|(_, n)| {
        let number = n.strip_suffix(')').unwrap_or_default();
        !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
    });
    copy.map_or(name, |c| c.0)
}

/// One solid of a model: its name behind the reference of the part.
struct Shape<'a> {
    body: String,
    name: String,
    look: &'a Look,
}

/// Reads the model of a footprint into the design.
fn model<'a>(sc: &mut SolidCraft, own: &'a File, fp: &str) -> Result<Vec<Shape<'a>>, Error> {
    let file = projects().join(format!("3dmodels/{fp}.step"));
    let made = sc.insert(&file)?;
    let all = sc.run("appearance.list", json!({}))?;
    let mut colors = HashMap::new();
    for look in list(field(&all, "in_design")) {
        for body in list(&look["imported_bodies"]) {
            colors.insert(body_name(body), word(&look["color"]));
        }
    }
    let mut out = vec![];
    for body in list(field(&made, "created_bodies")).iter().map(word) {
        let name = unnumbered(&body).strip_prefix(fp);
        let name = name.ok_or_else(|| format!("{fp}.step: a solid named {body}"))?;
        if own
            .only
            .get(fp)
            .is_some_and(|o| !o.iter().any(|o| o == name))
        {
            continue;
        }
        let color = colors
            .get(&body)
            .ok_or_else(|| format!("{fp}.step: {body} has no colour"))?;
        out.push(Shape {
            name: name.to_owned(),
            look: own.by_color(color)?,
            body,
        });
    }
    Ok(out)
}

/// Names that are taken; a second one gets a number.
#[derive(Default)]
struct Taken(HashSet<String>);

impl Taken {
    fn next(&mut self, name: &str) -> String {
        let numbered = (2..).map(|n| format!("{name} ({n})"));
        let mut names = std::iter::once(name.to_owned()).chain(numbered);
        let free = names.find(|n| !self.0.contains(n)).unwrap_or_default();
        self.0.insert(free.clone());
        free
    }
}

/// Puts all parts into one STEP file, in their place in the desk, and says of what each is made.
fn parts<'a>(
    own: &'a File,
    board: &Board,
    place: &Place,
    to: &Path,
) -> Result<BTreeMap<String, &'a Look>, Error> {
    let mut sc = SolidCraft::empty()?;
    let (mut models, mut taken) = (HashMap::new(), Taken::default());
    let mut looks = BTreeMap::new();
    for part in board
        .parts
        .iter()
        .filter(|p| !own.own_files.contains(&p.fp))
    {
        let shapes = match models.entry(part.fp.clone()) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(new) => new.insert(model(&mut sc, own, &part.fp)?),
        };
        let front = place.front();
        let at = if part.front {
            Frame::new(front.point([part.x, part.y, 0.0]), front.x, front.z)
        } else {
            let away = |v: [f64; 3]| v.map(|v| -v);
            Frame::new(
                front.point([part.x, part.y, -own.thickness]),
                away(front.x),
                away(front.z),
            )
        };
        let at = at.turned(f64::from(part.angle));
        let mut name = |shape: &str, look: &'a Look| {
            let name = taken.next(&format!("{} {}{shape}", place.prefix, part.reference));
            looks.insert(name.clone(), look);
            name
        };
        let bodies: Vec<_> = shapes.iter().map(|s| &s.body).collect();
        let names: Vec<_> = shapes.iter().map(|s| name(&s.name, s.look)).collect();
        sc.run(
            "solid.move",
            json!({"bodies": bodies, "copy": true, "matrix": at.matrix(), "body_names": names}),
        )?;
        if let Some(plug) = plug(own, part)? {
            let name = name(&plug.name, own.material(&own.plug)?);
            let [length, width, height] = each(plug.high, plug.low, |high, low| high - low);
            sc.run(
                "solid.box",
                json!({"corner": plug.low, "length": length, "width": width, "height": height, "operation": "new_body", "body_name": name}),
            )?;
            sc.run(
                "solid.move",
                json!({"bodies": [name], "matrix": at.turned(plug.turn).matrix()}),
            )?;
        }
    }
    let names: Vec<_> = looks.keys().collect();
    sc.run("file.export", json!({"path": to, "bodies": names}))?;
    Ok(looks)
}

fn canvas(sc: &mut SolidCraft, name: &str, png: &Path, at: &Frame, width: f64) -> Done {
    sc.run(
        "canvas.insert",
        json!({"path": png, "plane": {"origin": at.origin, "x_dir": at.x, "y_dir": at.y}, "center": [0, 0], "width": width, "opacity": 1, "name": name}),
    )?;
    Ok(())
}

/// The laminate with its holes, from the archive for the maker. Returns the body.
fn laminate(
    sc: &mut SolidCraft,
    thick: f64,
    name: Name,
    place: &Place,
    print: &Print,
) -> Result<(), Error> {
    let work = tempfile::Builder::new()
        .prefix("gerber.")
        .tempdir_in(platform().join("cad/build"))?;
    let archive = std::fs::File::open(pcb().join(format!("gerber/desk-{name}.zip")))?;
    zip::ZipArchive::new(archive)?.extract(work.path())?;
    let file = |ending: &str| work.path().join(format!("desk-{name}{ending}"));
    let made = sc.run(
        "file.insert_gerber",
        json!({"outline": file(".GKO"), "drills": [file("-PTH.drl"), file("-NPTH.drl")], "thickness": thick, "name": place.body}),
    )?;
    if !list(field(&made, "skipped")).is_empty() {
        return Err(format!("{name}: {}", field(&made, "warnings")).into());
    }
    let body = field(&made, "body");
    // The import paints the faces of the board green and its holes copper: that would win over the material.
    let faces = sc.run("appearance.list", json!({}))?;
    let painted = list(field(&faces, "faces"))
        .iter()
        .filter(|f| f["body"] == *body);
    let points: Vec<_> = painted.map(|f| &f["point"]).collect();
    sc.run("appearance.assign", json!({"faces": points, "body": body}))?;
    // Small holes come as a sketch, still closed: they join the profile that is cut.
    let vias = field(&made, "vias").as_u64().unwrap_or(0);
    if vias > 0 {
        if vias != print.small.len() as u64 {
            return Err(
                format!("{name}: {vias} small holes, {} expected", print.small.len()).into(),
            );
        }
        sc.run("sketch.edit", json!({"sketch": field(&made, "sketch")}))?;
        for [x, y, d] in &print.small {
            sc.run(
                "sketch.circle.center",
                json!({"center": [x, y], "diameter": d}),
            )?;
        }
        let cut = sc.run("sketch.finish", json!({}))?;
        if !list(field(&cut, "failing")).is_empty() {
            return Err(format!("{name}: {}", field(&cut, "failing")).into());
        }
    }
    let volume = volume(&sc.bodies()?, &word(body)).unwrap_or(0.0);
    let meant = print.area * thick;
    if (volume - meant).abs() > 0.001 {
        return Err(format!("{name}: the board has {volume} mm3 instead of {meant}").into());
    }
    let all = sc.run("component.list", json!({"compact": true}))?;
    let own = list(field(&all, "components"))
        .iter()
        .find(|c| c["id"] == *field(&made, "component"));
    let own = own.ok_or("the board has no component")?;
    let own = field(own, "occurrences/0/id").clone();
    let bounds = &Board::read(name)?.bounds;
    // The upper left corner of the board lies at x 100, y -100 of the files.
    let front = place.front();
    let corner = front.point([bounds.left - 100.0, bounds.upper + 100.0, -thick]);
    let to = Frame {
        origin: corner,
        ..front
    };
    sc.run(
        "occurrence.move",
        json!({"occurrence": own, "to_matrix": to.matrix(), "move_grounded": true}),
    )?;
    sc.run("body.rename", json!({"body": body, "name": place.body}))?;
    Ok(())
}

/// Bodies of one material.
struct Group<'a> {
    look: &'a Look,
    bodies: Vec<&'a String>,
}

impl File {
    /// All bodies by the name of what they are made of. `looks`: those of the parts.
    fn groups<'a>(
        &'a self,
        place: &Place,
        bodies: &'a Map<String, Value>,
        looks: &BTreeMap<String, &'a Look>,
    ) -> Result<BTreeMap<&'a String, Group<'a>>, Error> {
        let exceptions = self
            .exceptions
            .iter()
            .map(|e| Ok((Regex::new(&e.body)?, e)));
        let exceptions = exceptions.collect::<Result<Vec<_>, Error>>()?;
        let mut groups = BTreeMap::new();
        for body in bodies.keys() {
            let look = if *body == place.body {
                self.material(&self.laminate)?
            } else {
                looks
                    .get(body)
                    .ok_or_else(|| format!("a body too many, {body}"))?
            };
            let other = exceptions.iter().find(|(body_is, e)| {
                body_is.is_match(unnumbered(body))
                    && e.looks.as_ref().is_none_or(|l| *l == look.name)
            });
            let look = other.map_or(Ok(look), |(_, e)| self.material(&e.is))?;
            let group = groups.entry(&look.name).or_insert(Group {
                look,
                bodies: vec![],
            });
            group.bodies.push(body);
        }
        let expected = looks.len() + 1;
        if bodies.len() != expected {
            return Err(format!("{} bodies, {expected} expected", bodies.len()).into());
        }
        Ok(groups)
    }
}

fn materials(sc: &mut SolidCraft, groups: &BTreeMap<&String, Group>) -> Done {
    // The app offers the materials of the other open files too.
    let have = sc.run("material.list", json!({}))?;
    let have: Vec<_> = list(field(&have, "materials"))
        .iter()
        .map(|m| word(&m["name"]))
        .collect();
    for (material, Group { look, bodies }) in groups {
        if !have.iter().any(|h| h == *material) {
            let pbr = json!({"metallic": look.metallic, "roughness": look.roughness, "dielectric_ior": 1.5});
            sc.run(
                "material.create",
                json!({"name": material, "density_g_cm3": look.density, "color": look.color, "opacity": 1, "pbr": pbr}),
            )?;
        }
        sc.run(
            "material.assign",
            json!({"bodies": bodies, "material": material}),
        )?;
    }
    Ok(())
}

fn picture(name: Name, side: &str) -> PathBuf {
    platform().join(format!("cad/build/pcb/{name}-{side}.png"))
}

/// The pictures of both sides on the board.
fn canvases(sc: &mut SolidCraft, thickness: f64, name: Name, place: &Place) -> Done {
    let at = place.front();
    let bounds = &Board::read(name)?.bounds;
    let (x, y) = (
        f64::midpoint(bounds.left, bounds.right),
        f64::midpoint(bounds.lower, bounds.upper),
    );
    let front = Frame {
        origin: at.point([x, y, 0.0]),
        ..at
    };
    // Seen from behind.
    let back = Frame {
        origin: at.point([x, y, -thickness]),
        x: front.x.map(|v| -v),
        ..front
    };
    let width = bounds.right - bounds.left;
    canvas(sc, "Front print", &picture(name, "top"), &front, width)?;
    canvas(sc, "Back print", &picture(name, "bottom"), &back, width)
}

/// The bodies of a STEP file, without a component: so there is no link to the folder build/.
fn insert_plain(sc: &mut SolidCraft, step: &Path) -> Done {
    let made = sc.run(
        "file.insert_step",
        json!({"path": step, "name": "parts", "flatten": true}),
    )?;
    sc.run(
        "component.move_features",
        json!({"features": [field(&made, "feature")], "component": 0}),
    )?;
    sc.run(
        "component.delete",
        json!({"component": field(&made, "component")}),
    )?;
    Ok(())
}

/// Makes the part file of a board again.
pub fn write(inputs: &Inputs, name: Name) -> Result<String, Error> {
    let (own, desk): (_, Desk) = (File::read(inputs)?, inputs.read("desk")?);
    let place = own.place(name)?;
    let board = Board::read(name)?;
    let build = platform().join("cad/build");
    std::fs::create_dir_all(build.join("pcb"))?;
    let print = board_print::draw(name)?;
    std::fs::File::create(picture(name, "top"))?.write_all(&print.top)?;
    std::fs::File::create(picture(name, "bottom"))?.write_all(&print.bottom)?;
    let step = build.join(format!("{}.step", place.file));
    let looks = parts(&own, &board, place, &step)?;

    let mut sc = SolidCraft::empty()?;
    laminate(&mut sc, own.thickness, name, place, &print)?;
    canvases(&mut sc, own.thickness, name, place)?;
    insert_plain(&mut sc, &step)?;
    let bodies = sc.bodies()?;
    let groups = own.groups(place, &bodies, &looks);
    materials(&mut sc, &groups.map_err(|e| format!("{name}: {e}"))?)?;
    sc.run(
        "document.metadata.set",
        json!({"values": {"author": desk.signature(), "license": desk.license, "project": desk.project}}),
    )?;
    if let Some(open) = bodies.iter().find(|b| b.1["closed"] != Value::Bool(true)) {
        return Err(format!("{name}: {} is not closed", open.0).into());
    }
    // Whole before it takes the place of the old one.
    let new = build.join(format!("{}.sc", place.file));
    std::fs::remove_file(&new).or_else(|e| {
        let gone = e.kind() == std::io::ErrorKind::NotFound;
        if gone { Ok(()) } else { Err(e) }
    })?;
    sc.run("file.save_as", json!({"path": new}))?;
    drop(sc);
    std::fs::rename(
        &new,
        platform().join(format!("part-files/{}.sc", place.file)),
    )?;
    Ok(format!(
        "part-files/{}.sc: {} bodies",
        place.file,
        bodies.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_footprint_has_its_model() {
        for name in Name::ALL {
            for part in Board::read(name).unwrap().parts {
                let file = projects().join(format!("3dmodels/{}.step", part.fp));
                assert!(
                    file.is_file(),
                    "{name} {}: {}",
                    part.reference,
                    file.display()
                );
            }
        }
    }

    #[test]
    fn a_colour_stands_for_one_material() {
        let own = File::read(&Inputs::default()).unwrap();
        let by_color = |c: &str| own.by_color(c);
        // Ivory and white are close, a model may be one step off.
        assert_eq!(by_color("#ede8de").unwrap().name, "Nylon ivory");
        assert_eq!(by_color("#edede8").unwrap().name, "Moulded plastic white");
        assert_eq!(by_color("#c9ccd1").unwrap().name, "Plated metal");
        assert!(by_color("#ff0000").is_err() && by_color("red").is_err());
    }

    #[test]
    fn a_second_body_gets_a_number() {
        let mut taken = Taken::default();
        let names = [(); 3].map(|()| taken.next("Main U1 lead"));
        assert_eq!(
            names,
            ["Main U1 lead", "Main U1 lead (2)", "Main U1 lead (3)"]
        );
        assert_eq!(unnumbered(&names[2]), "Main U1 lead");
        assert_eq!(unnumbered("Main U1 (x)"), "Main U1 (x)");
    }
}
