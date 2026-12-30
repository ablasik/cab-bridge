//! Saved sections, saved views, exploded views and the drawing of the desk, made anew in the model, and
//! the PDF of the drawing. Pictures of the sheets go to cad/build/sheetN.png.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::bodies::bounds;
use super::frame::{V3, add};
use super::input::{Desk, Inputs};
use super::pictures::Camera;
use super::solidcraft::{SolidCraft, body_name, field, list, platform, set, word};
use crate::{Done, Error};

/// drawings.json. Sheets are A3: with letters 5 mm high they are still 3.5 mm on A4 paper.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    /// Saved sections, each with its view.
    sections: Vec<Section>,
    /// Saved views without a section.
    views: Vec<View>,
    exploded: Vec<Exploded>,
    drawing: Sheets,
    /// Height of the letters, mm.
    letters: f64,
    /// Beginnings of the names of components.
    cables: Vec<String>,
    fasteners: Vec<String>,
    sheets: Vec<Sheet>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Section {
    name: String,
    /// XY, XZ or YZ, and its place.
    plane: String,
    at: f64,
    /// The other half stays.
    #[serde(default)]
    flip: bool,
    camera: Camera,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct View {
    name: String,
    camera: Camera,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Exploded {
    name: String,
    moves: Vec<Move>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Move {
    what: String,
    #[serde(default)]
    copy: usize,
    #[serde(default)]
    group: bool,
    #[serde(rename = "move")]
    way: V3,
}

/// A component or a body.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct What {
    #[serde(rename = "what")]
    name: String,
    /// Which one of several, from 0 on.
    #[serde(default)]
    copy: usize,
    /// The component with all that is in it, when a body has the same name.
    #[serde(default)]
    group: bool,
}

/// The drawing as a whole.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Sheets {
    name: String,
    title: String,
    material: String,
    template: String,
    file: String,
}

/// Places are mm on the sheet.
#[derive(Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Sheet {
    Overview(Overview),
    Section(Cut),
    Exploded(Apart),
}

/// The desk from three sides and once isometric.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Overview {
    name: String,
    scale: String,
    front: [f64; 2],
    /// x of the side view and y of the view from above.
    right: f64,
    below: f64,
    iso: Small,
    /// Between their outer corners the width is measured.
    left_end: Tip,
    right_end: Tip,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Small {
    scale: String,
    at: [f64; 2],
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Tip {
    body: String,
    component: String,
}

/// A section across the desk. The small front view shows where it is cut.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Cut {
    name: String,
    x: f64,
    /// Components of the desk itself. The others would stand behind them.
    shows: Vec<What>,
    scale: String,
    at: [f64; 2],
    /// Lower and upper end of the line, z.
    line: [f64; 2],
    front: Small,
}

/// An exploded view with labels.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Apart {
    name: String,
    /// Name of the exploded view.
    view: String,
    #[serde(default)]
    orientation: Orientation,
    scale: String,
    at: [f64; 2],
    /// Without it the whole desk.
    of: Option<Vec<What>>,
    /// All of them, or with `of` those of its first component.
    #[serde(default)]
    hide_cables: bool,
    /// Screws between the modules.
    #[serde(default)]
    hide_fasteners: bool,
    /// From the view to the labels.
    lead: f64,
    /// The label that goes to the right side in any case.
    always_right: Option<String>,
    labels: Vec<Label>,
}

#[derive(Deserialize, JsonSchema, Serialize, Default)]
#[serde(rename_all = "lowercase")]
enum Orientation {
    #[default]
    Landscape,
    Portrait,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Label {
    text: String,
    body: String,
    /// When it has another name than the body.
    component: Option<String>,
    /// How far the exploded view moves it.
    #[serde(default, rename = "move")]
    way: V3,
}

impl Sheet {
    fn name(&self) -> &str {
        match self {
            Self::Overview(s) => &s.name,
            Self::Section(s) => &s.name,
            Self::Exploded(s) => &s.name,
        }
    }

    /// The scale for the title block.
    fn scale(&self) -> Option<&str> {
        match self {
            Self::Overview(s) => Some(&s.scale),
            Self::Section(s) => Some(&s.scale),
            Self::Exploded(_) => None,
        }
    }
}

/// Occurrences from the outermost to the one that is meant.
type Path = Vec<u64>;

struct Occurrence {
    id: u64,
    /// The component that holds it.
    parent: Option<u64>,
}

struct Component {
    name: String,
    parent: Option<u64>,
    occurrences: Vec<Occurrence>,
    bodies: Vec<String>,
}

/// What the desk is made of.
struct Tree {
    order: Vec<u64>,
    by_id: HashMap<u64, Component>,
    /// The component of a body.
    owner: HashMap<String, u64>,
}

impl Tree {
    fn read(sc: &mut SolidCraft) -> Result<Self, Error> {
        // 0 is the design itself.
        let id = |v: &Value| v.as_u64().filter(|id| *id != 0);
        let all = sc.run("component.list", json!({"bodies": true}))?;
        let mut tree = Self {
            order: vec![],
            by_id: HashMap::new(),
            owner: HashMap::new(),
        };
        for c in list(field(&all, "components")) {
            let key = c["id"].as_u64().ok_or("a component without an id")?;
            let occurrences = list(&c["occurrences"]).iter().filter_map(|o| {
                Some(Occurrence {
                    id: o["id"].as_u64()?,
                    parent: id(&o["parent"]),
                })
            });
            let component = Component {
                name: word(&c["name"]),
                parent: id(&c["parent"]),
                occurrences: occurrences.collect(),
                bodies: list(&c["bodies"]).iter().map(body_name).collect(),
            };
            for body in &component.bodies {
                tree.owner.insert(body.clone(), key);
            }
            tree.order.push(key);
            tree.by_id.insert(key, component);
        }
        Ok(tree)
    }

    fn components(&self) -> impl Iterator<Item = &Component> {
        self.order.iter().filter_map(|id| self.by_id.get(id))
    }

    fn up(&self, occurrence: &Occurrence) -> Path {
        let mut path = vec![occurrence.id];
        let mut next = occurrence.parent;
        while let Some(c) = next.and_then(|p| self.by_id.get(&p)) {
            let Some(outer) = c.occurrences.first() else {
                break;
            };
            path.insert(0, outer.id);
            next = outer.parent;
        }
        path
    }

    /// The `copy`th occurrence of all components with this name.
    fn component(&self, name: &str, copy: usize) -> Result<Path, Error> {
        let named = self.components().filter(|c| c.name == name);
        let found = named.flat_map(|c| &c.occurrences).nth(copy);
        let found = found.ok_or_else(|| format!("no component {name}, copy {copy}"))?;
        Ok(self.up(found))
    }

    /// By the body when one has this name, since every single part is a component of its own, else by the component.
    fn path(&self, name: &str) -> Result<Path, Error> {
        let own = self.owner.get(name).and_then(|id| self.by_id.get(id));
        match own.and_then(|c| c.occurrences.first()) {
            Some(first) => Ok(self.up(first)),
            None => self.component(name, 0),
        }
    }

    fn what(&self, what: &str, copy: usize, group: bool) -> Result<Path, Error> {
        if group || copy > 0 {
            self.component(what, copy)
        } else {
            self.path(what)
        }
    }
}

/// A place in the isometric view from the front right.
#[derive(Clone, Copy)]
struct Seen {
    across: f64,
    up: f64,
}

fn seen([x, y, z]: V3) -> Seen {
    Seen {
        across: (x + y) / 2f64.sqrt(),
        up: (-x + y + 2.0 * z) / 6f64.sqrt(),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    Right,
}

impl Side {
    /// Where x grows.
    fn sign(self) -> f64 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}

/// A label with the part it points to.
struct Pointing<'a> {
    at: Seen,
    text: &'a str,
    body: &'a str,
    path: Path,
}

/// Parts between the modules.
struct Loose {
    cables: Vec<Path>,
    fasteners: Vec<Path>,
}

fn point(v: &Value) -> Option<V3> {
    Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?])
}

struct Drawing<'a> {
    sc: &'a mut SolidCraft,
    tree: Tree,
    bodies: Map<String, Value>,
    letters: f64,
    /// The levers that are not in this desk.
    other: Path,
    loose: Loose,
    /// What found no edge. The rest goes on, but there is no PDF without it.
    missing: Vec<String>,
}

impl Drawing<'_> {
    fn sheet(&mut self, name: &str, orientation: &Orientation) -> Done {
        self.sc.run(
            "drawing.sheet.add",
            json!({"name": name, "size": {"standard": "a3"}, "orientation": orientation}),
        )?;
        Ok(())
    }

    fn view(&mut self, sheet: &str, mut params: Value) -> Result<Value, Error> {
        set(&mut params, "sheet", json!(sheet));
        self.sc.run("drawing.view.base", params)
    }

    /// Something that finds no edge is kept for the report at the end, the rest goes on.
    fn try_run(&mut self, command: &str, params: Value) {
        if let Err(e) = self.sc.run(command, params) {
            self.missing.push(format!("{command}: {e}"));
        }
    }

    fn edges(&mut self, body: &str) -> Result<Vec<Value>, Error> {
        // A part of the fastener module may have a body named Body168: then the name is that of its component.
        let body = if self.bodies.contains_key(body) {
            body.to_owned()
        } else {
            let named = self.tree.components().find(|c| c.name == body);
            let first = named.and_then(|c| c.bodies.first());
            first.ok_or_else(|| format!("no body {body}"))?.clone()
        };
        let found = self.sc.read("body_topology", json!({"body": body}))?;
        Ok(list(field(&found, "edges")).to_vec())
    }

    fn middle(&self, body: &str) -> Result<V3, Error> {
        let named = || self.tree.components().find(|c| c.name == body);
        let own = self.bodies.get(body);
        let own = own.or_else(|| self.bodies.get(named()?.bodies.first()?));
        let own = own.ok_or_else(|| format!("no body {body}"))?;
        Ok(bounds(own)?.middle())
    }

    /// Every label gets a leader to one edge of its body and stands left or right of the view.
    /// `right`: a text that goes to the right side in any case.
    fn labels(&mut self, view: &Value, labels: &[Label], lead: f64, right: Option<&str>) -> Done {
        const GAP: f64 = 13.0;
        let bounds = &view["boundary_mm"];
        let side_of = |end: &str| {
            let side = field(bounds, end).get(0).and_then(Value::as_f64);
            side.ok_or("a view without a boundary")
        };
        let half = (side_of("max")? - side_of("min")?) / 2.0;
        let scale = field(view, "scale/factor")
            .as_f64()
            .ok_or("a view without a scale")?;
        let mut places = vec![];
        for label in labels {
            let Label {
                text, body, way, ..
            } = label;
            let middle = self.middle(body)?;
            let at = seen(add(middle, *way));
            let path = if self.tree.owner.contains_key(body) {
                self.tree.path(body)?
            } else {
                self.tree.path(label.component.as_ref().unwrap_or(body))?
            };
            places.push(Pointing {
                at,
                text,
                body,
                path,
            });
        }
        let center = |of: fn(Seen) -> f64| {
            let all = places.iter().map(|p| of(p.at));
            let (low, high) = all.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| {
                (l.min(v), h.max(v))
            });
            f64::midpoint(low, high)
        };
        let (mid_x, mid_y) = (center(|p| p.across), center(|p| p.up));
        for side in [Side::Left, Side::Right] {
            let here = |p: &&Pointing| {
                (p.at.across >= mid_x || Some(p.text) == right) == (side == Side::Right)
            };
            let mut column: Vec<_> = places.iter().filter(here).collect();
            column.sort_by(|a, b| b.at.up.total_cmp(&a.at.up));
            let meant: Vec<_> = column.iter().map(|p| (p.at.up - mid_y) * scale).collect();
            let mut y: Vec<f64> = vec![];
            for place in &meant {
                let below = y.last().map_or(*place, |last| place.min(last - GAP));
                y.push(below);
            }
            let (Some(first), Some(last)) = (y.first(), y.last()) else {
                continue;
            };
            let down =
                f64::midpoint(*first, *last) - meant.iter().sum::<f64>() / meant.len() as f64;
            for (label, y) in column.iter().zip(&y) {
                let at = [side.sign() * (half + lead), y - down];
                self.label(view, label, at, side)?;
            }
        }
        Ok(())
    }

    fn label(&mut self, view: &Value, label: &Pointing, at: [f64; 2], side: Side) -> Done {
        let Pointing {
            text, body, path, ..
        } = label;
        let all = self.edges(body)?;
        let long: Vec<_> = all
            .iter()
            .filter(|e| e["length"].as_f64() > Some(1.5))
            .collect();
        let edges = if long.is_empty() {
            all.iter().collect()
        } else {
            long
        };
        // An edge on the near side, towards the label. Two edges in one place cannot be told apart, then the next one
        // is taken.
        let near = |[x, y, z]: V3| seen([x, y, z]).across * side.sign() * 0.8 + (x - y + z) * 0.12;
        let mut middles: Vec<V3> = edges.iter().filter_map(|e| point(&e["mid"])).collect();
        middles.sort_by(|a, b| near(*b).total_cmp(&near(*a)));
        let mut said = "no edge".to_owned();
        for middle in middles.iter().take(25) {
            let edge = json!({"view": view["view"], "edge": {"point": middle, "path": path}});
            let align = match side {
                Side::Left => "right",
                Side::Right => "left",
            };
            let note = json!({"anchor": {"edge": edge}, "at": at, "align": align, "content": text, "cap_mm": self.letters});
            match self.sc.run("drawing.note.add", note) {
                Ok(_) => return Ok(()),
                Err(e) => said = e.to_string(),
            }
        }
        self.missing.push(format!("no label {text}: {said}"));
        Ok(())
    }

    /// A corner of the part on its outer side, as close to the front edge as there is one.
    fn outer_corner(&mut self, body: &str, side: Side) -> Result<V3, Error> {
        let edges = self.edges(body)?;
        let ends = edges.iter().flat_map(|e| [&e["start"], &e["end"]]);
        let ends: Vec<V3> = ends.filter_map(point).collect();
        let side = side.sign();
        let far = ends
            .iter()
            .map(|p| p[0] * side)
            .fold(f64::NEG_INFINITY, f64::max);
        let outer = ends.iter().filter(|p| (p[0] * side - far).abs() < 0.01);
        let first = outer.min_by(|a, b| a[1].total_cmp(&b[1]).then(a[2].total_cmp(&b[2])));
        Ok(*first.ok_or_else(|| format!("{body} has no corner"))?)
    }
}

fn sections(sc: &mut SolidCraft, file: &File) -> Done {
    for old in list(field(
        &sc.run("inspect.section.list", json!({}))?,
        "sections",
    )) {
        sc.run("inspect.section.delete", json!({"section": old["name"]}))?;
    }
    for old in list(field(&sc.run("view.list", json!({}))?, "views")) {
        sc.run("view.delete", json!({"view": body_name(old)}))?;
    }
    let save = |name: &str, camera: &Camera, sc: &mut SolidCraft| {
        sc.run("view.save", json!({"name": name, "camera": camera}))
    };
    for s in &file.sections {
        sc.run("inspect.section", json!({"clear": true}))?;
        sc.run(
            "inspect.section",
            json!({"plane": s.plane, "at": s.at, "flip": s.flip, "save": s.name}),
        )?;
        save(&s.name, &s.camera, sc)?;
    }
    sc.run("inspect.section", json!({"clear": true}))?;
    for view in &file.views {
        save(&view.name, &view.camera, sc)?;
    }
    Ok(())
}

fn exploded(sc: &mut SolidCraft, tree: &Tree, views: &[Exploded]) -> Done {
    for old in list(field(&sc.run("explode.list", json!({}))?, "views")) {
        sc.run("explode.delete", json!({"view": old["name"]}))?;
    }
    for view in views {
        let mut all = vec![];
        for m in &view.moves {
            let path = tree.what(&m.what, m.copy, m.group)?;
            all.push(json!({"occurrence": path.last(), "translate": m.way}));
        }
        sc.run("explode.create", json!({"name": view.name, "moves": all}))?;
    }
    // The places of dimensions and leaders are those of the assembled desk, even if an exploded view was open.
    sc.run("explode.show", json!({}))?;
    // Print and copper of the boards.
    sc.run(
        "browser.visibility",
        json!({"tree_folders": ["c0/canvases"], "visible": true, "contents": true}),
    )?;
    Ok(())
}

/// First angle: the view from the left stands right of the front view, the view from above stands below it.
fn overview(d: &mut Drawing, s: &Overview) -> Done {
    let hide = json!([d.other]);
    let front = d.view(
        &s.name,
        json!({"view": "front", "scale": s.scale, "position_mm": s.front, "hide": hide}),
    )?;
    let project = |side: &str, at: f64| json!({"parent": field(&front, "view"), "side": side, "place": {"aligned": at}});
    let right = project("right", s.right);
    let side = d.sc.run("drawing.view.projected", right)?;
    let below = project("below", s.below);
    let top = d.sc.run("drawing.view.projected", below)?;
    d.view(
        &s.name,
        json!({"view": "iso_front_right", "scale": s.iso.scale, "position_mm": s.iso.at, "hide": hide}),
    )?;
    let left = d.tree.path(&s.left_end.component)?;
    let right = d.tree.path(&s.right_end.component)?;
    let from = json!({"point": d.outer_corner(&s.left_end.body, Side::Left)?, "path": left});
    let to = json!({"point": d.outer_corner(&s.right_end.body, Side::Right)?, "path": right});
    let overall = |direction: &str| json!({"overall": {"body": s.left_end.body, "path": left, "direction": direction}});
    for (view, kind, offset) in [
        (
            &top,
            json!({"linear": {"a": from, "b": to, "direction": "horizontal"}}),
            12,
        ),
        (&side, overall("horizontal"), -12),
        (&side, overall("vertical"), 16),
    ] {
        let letters = d.letters;
        d.try_run(
            "drawing.dimension.add",
            json!({"view": view["view"], "kind": kind, "offset_mm": offset, "decimals": 1, "text_height": letters}),
        );
    }
    Ok(())
}

fn section(d: &mut Drawing, s: &Cut) -> Done {
    d.sheet(&s.name, &Orientation::Landscape)?;
    let front = d.view(
        &s.name,
        json!({"view": "front", "scale": s.front.scale, "position_mm": s.front.at, "hide": [d.other]}),
    )?;
    let [low, high] = s.line;
    let line = json!({"kind": "full", "points": [[s.x, low], [s.x, high]], "arrows": "left"});
    let cut = d.sc.run(
        "drawing.view.section",
        json!({"parent": field(&front, "view"), "line": line, "place": {"at": s.at}}),
    )?;
    let mut hide = vec![d.other.clone()];
    let mut known = 0;
    for c in d.tree.components() {
        for (copy, o) in c.occurrences.iter().enumerate() {
            if o.parent.is_none() && Some(&o.id) != d.other.first() {
                if s.shows.iter().any(|w| w.name == c.name && w.copy == copy) {
                    known += 1;
                } else {
                    hide.push(vec![o.id]);
                }
            }
        }
    }
    if known != s.shows.len() {
        let text = "a component to show is not one of the desk itself";
        return Err(format!("{}: {text}", s.name).into());
    }
    d.sc.run(
        "drawing.view.edit",
        json!({"view": field(&cut, "view"), "set": {"scale": s.scale, "hide": hide}}),
    )?;
    Ok(())
}

fn apart(d: &mut Drawing, s: &Apart) -> Done {
    let mut params = json!({"view": "iso_front_right", "scale": s.scale, "position_mm": s.at, "exploded": s.view});
    let mut hide = vec![];
    let mut root = None;
    if let Some(of) = &s.of {
        let all = of.iter().map(|w| d.tree.what(&w.name, w.copy, w.group));
        let all = all.collect::<Result<Vec<_>, _>>()?;
        root = all.first().and_then(|p| p.first().copied());
        set(&mut params, "source", json!({"occurrences": all}));
    } else {
        hide.push(d.other.clone());
    }
    if s.hide_cables {
        let ours = |p: &&Path| root.is_none_or(|r| p.first() == Some(&r));
        hide.extend(d.loose.cables.iter().filter(ours).cloned());
    }
    if s.hide_fasteners {
        hide.extend(d.loose.fasteners.iter().cloned());
    }
    if !hide.is_empty() {
        set(&mut params, "hide", json!(hide));
    }
    d.sheet(&s.name, &s.orientation)?;
    let view = d.view(&s.name, params)?;
    d.labels(&view, &s.labels, s.lead, s.always_right.as_deref())
}

/// Cables, and the fasteners that no module holds.
fn loose(tree: &Tree, file: &File) -> Loose {
    let (mut cables, mut fasteners) = (vec![], vec![]);
    let of = |all: &[String], c: &Component| all.iter().any(|a| c.name.starts_with(a.as_str()));
    for c in tree.components() {
        if of(&file.cables, c) {
            cables.extend(c.occurrences.iter().map(|o| tree.up(o)));
        }
        let outer = c.parent.and_then(|p| tree.by_id.get(&p));
        if of(&file.fasteners, c) && outer.is_none_or(|p| p.parent.is_none()) {
            let free = c.occurrences.iter().filter(|o| o.parent.is_none());
            fasteners.extend(free.map(|o| vec![o.id]));
        }
    }
    Loose { cables, fasteners }
}

fn title_blocks(d: &mut Drawing, file: &File, desk: &Desk, mass: f64) {
    for (i, sheet) in file.sheets.iter().enumerate() {
        let name = sheet.name();
        let plain = name.split_once(' ').map_or(name, |n| n.1);
        let mut block = json!({
            "title": format!("{}, {}", file.drawing.title, plain.to_lowercase()),
            "legal_owner": format!("{}, {}", desk.author, desk.license),
            "created_by": desk.author,
            "material": file.drawing.material,
            "mass": if i == 0 { format!("{mass:.1} kg") } else { String::new() },
        });
        if let Some(scale) = sheet.scale() {
            set(&mut block, "scale", json!(scale));
        }
        d.try_run(
            "drawing.sheet.set",
            json!({"sheet": name, "title_block_overrides": block}),
        );
    }
}

/// The file with a number in front of every sheet, which is the name of its picture too.
fn read(inputs: &Inputs) -> Result<File, Error> {
    let mut file: File = inputs.read("drawings")?;
    if file.sheets.len() > 9 || !matches!(file.sheets.first(), Some(Sheet::Overview(_))) {
        return Err("drawings.json: one to nine sheets, the first one is the overview".into());
    }
    for (i, sheet) in file.sheets.iter_mut().enumerate() {
        let name = match sheet {
            Sheet::Overview(s) => &mut s.name,
            Sheet::Section(s) => &mut s.name,
            Sheet::Exploded(s) => &mut s.name,
        };
        *name = format!("{} {name}", i + 1);
    }
    Ok(file)
}

pub fn run(inputs: &Inputs) -> Done {
    let (file, desk): (_, Desk) = (read(inputs)?, inputs.read("desk")?);
    let mass = super::stability::kilograms(inputs)?;
    let model = desk.model();
    let mut sc = SolidCraft::desk(&model)?;
    if sc.shown_unsaved(&model)? {
        return Err(
            "the desk has unsaved changes, and this would save them: save or undo them first"
                .into(),
        );
    }
    sc.levers_to_zero(&desk.levers)?;
    sections(&mut sc, &file)?;
    let tree = Tree::read(&mut sc)?;
    exploded(&mut sc, &tree, &file.exploded)?;
    println!("sections and exploded views");
    sc.run(
        "document.metadata.set",
        json!({"values": {"author": desk.signature(), "license": desk.license, "project": desk.project, "part_number": desk.project, "description": desk.description}}),
    )?;
    for old in list(field(&sc.run("drawing.list", json!({}))?, "drawings")) {
        sc.run("drawing.delete", json!({"drawing": old["id"]}))?;
    }
    let first = file.sheets.first().ok_or("no sheets")?;
    sc.run(
        "drawing.create",
        json!({"name": file.drawing.name, "template": file.drawing.template, "first_sheet_name": first.name(), "projection": "first", "language": "en", "units": "mm", "reply": "short"}),
    )?;
    let bodies = sc.bodies()?;
    let other = tree
        .components()
        .find(|c| c.name.starts_with(&desk.left_out));
    let other = other.and_then(|c| c.occurrences.first());
    let other = other.ok_or_else(|| format!("no component {}", desk.left_out))?;
    let other = tree.up(other);
    let loose = loose(&tree, &file);
    let mut d = Drawing {
        sc: &mut sc,
        tree,
        bodies,
        letters: file.letters,
        other,
        loose,
        missing: vec![],
    };
    for sheet in &file.sheets {
        match sheet {
            Sheet::Overview(s) => overview(&mut d, s)?,
            Sheet::Section(s) => section(&mut d, s)?,
            Sheet::Exploded(s) => apart(&mut d, s)?,
        }
    }
    title_blocks(&mut d, &file, &desk, mass);
    let mut bad = d.missing;
    let check = sc.run("drawing.check", json!({}))?;
    for f in list(field(&check, "findings")) {
        if f["kind"] != "overridden" && f["kind"] != "empty_field" {
            bad.push(f["why"].to_string());
        }
    }
    let sheets: Vec<_> = file.sheets.iter().map(Sheet::name).collect();
    for (i, sheet) in sheets.iter().enumerate() {
        let picture = platform().join(format!("cad/build/sheet{}.png", i + 1));
        sc.run(
            "drawing.export",
            json!({"sheet": sheet, "format": "png", "dpi": 100, "path": picture}),
        )?;
    }
    if bad.is_empty() {
        let to = platform().join(&file.drawing.file);
        sc.run(
            "drawing.export",
            json!({"sheets": sheets, "format": "pdf", "stamp": false, "path": to}),
        )?;
    }
    sc.run("file.save", json!({}))?;
    if bad.is_empty() {
        println!("{}", file.drawing.file);
        return Ok(());
    }
    Err(format!("no PDF written:\n{}", bad.join("\n")).into())
}
