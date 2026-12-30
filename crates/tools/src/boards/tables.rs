//! The numbers of the documents: writes docs/tables.json from the boards, the cables, the model and the firmware.
//! The chapters in docs/ show them with <Table name="..." />, nothing is copied into a text.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;

use cab_bridge_firmware::motor::MotorFault;
use fancy_regex::Regex;
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::kicad::{self, Board, Cable, Name, Pad, Part, Plug};
use super::list::{Bought, List, Stocked};
use crate::{Done, Error, root};

/// The words of a row.
macro_rules! row {
    ($($cell:expr),* $(,)?) => { vec![$($cell.to_string()),*] };
}

type Row = Vec<String>;

fn table(head: Row, rows: Vec<Row>) -> Value {
    let head = ("head".to_owned(), Value::from(head));
    Value::Object(Map::from_iter([head, ("rows".to_owned(), rows.into())]))
}

/// The two kinds of modules of a desk.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Module {
    Control,
    Lever,
}

impl Module {
    fn of(board: Name) -> Self {
        match board {
            Name::Lever | Name::Lid => Self::Lever,
            Name::Main | Name::Panel | Name::Knobs => Self::Control,
        }
    }
}

impl std::fmt::Display for Module {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.pad(match self {
            Self::Control => "control",
            Self::Lever => "lever",
        })
    }
}

/// `5.2`, or `open` when the price is not known yet.
fn money(price: Option<f64>) -> String {
    price.map_or_else(|| "open".into(), |p| format!("{p:.2}"))
}

/// Nothing instead of 0.
fn some(n: usize) -> String {
    if n == 0 { String::new() } else { n.to_string() }
}

fn hours(minutes: u64) -> String {
    format!("{} h {:02}", minutes / 60, minutes % 60)
}

fn net(p: &Pad) -> String {
    let net = p.net.clone();
    net.unwrap_or_else(|| format!("({}, open)", p.name))
        .replace("+5V_PICO", "+5 V")
        .replace("+3V3", "+3.3 V")
        .replace("+12V", "+12 V")
}

/// The two ends of a cable carry the same signal, whatever the net is called on each board.
fn same(a: &Pad, b: &Pad) -> bool {
    let (Some(x), Some(y)) = (&a.net, &b.net) else {
        return a.net.is_none() && b.net.is_none();
    };
    let key = |net: &str| {
        let cut = ["_S", "0", "1"]
            .iter()
            .find_map(|end| net.strip_suffix(end));
        cut.unwrap_or(net)
            .replace("+5V_PICO", "5V")
            .replace('+', "")
    };
    let button = ["IN1", "IN2", "IN3", "LED1", "LED2", "LED3"].contains(&a.name.as_str());
    // The buttons of a lid are numbered from the other side, but a button never meets a lamp or a supply.
    let kind = |net: &str| {
        net.trim_end_matches(|c: char| c.is_ascii_digit())
            .to_owned()
    };
    key(x) == key(y) || (button && a.name == b.name && kind(x) == kind(y))
}

fn text<'a>(v: &'a Value, what: &str) -> Result<&'a str, Error> {
    v.as_str()
        .ok_or_else(|| format!("{what}: a text expected, not {v}").into())
}

fn object<'a>(v: &'a Value, what: &str) -> Result<&'a Map<String, Value>, Error> {
    v.as_object()
        .ok_or_else(|| format!("{what}: an object expected, not {v}").into())
}

fn load(file: &str) -> Result<Value, Error> {
    let path = root().join("hardware/platform").join(file);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{file}: {e}"))?;
    Ok(serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?)
}

/// A pattern of parts.json that must fit from the start of a name.
fn from_start(pattern: &str) -> Result<Regex, Error> {
    Ok(Regex::new(&format!("^(?:{pattern})"))?)
}

/// A pin of the Pico and the net on it.
#[derive(Default)]
struct Gpio {
    pin: String,
    net: String,
}

/// A button of the panel and the pin of the chip that reads it.
struct Contact {
    button: String,
    pin: String,
}

/// Parts that are mounted the same way: they share a row.
struct Alike<'a> {
    cells: [String; 4],
    references: Vec<&'a str>,
}

/// How JLCPCB calls a part.
struct Fitted {
    code: String,
    mpn: String,
}

/// How many of each order number each module takes.
#[derive(Default)]
struct Tally(BTreeMap<String, BTreeMap<Module, usize>>);

impl Tally {
    fn add(&mut self, number: &str, module: Module, n: usize) {
        let of = self.0.entry(number.to_owned()).or_default();
        *of.entry(module).or_default() += n;
    }

    fn of(&self, number: &str, module: Module) -> usize {
        let of = self.0.get(number).and_then(|of| of.get(&module));
        of.copied().unwrap_or(0)
    }
}

/// What stands on the boards, by order number.
#[derive(Default)]
struct Mounted {
    count: Tally,
    /// None: by hand.
    fitted: BTreeMap<String, Option<Fitted>>,
    /// Resistors and capacitors.
    passive: BTreeSet<String>,
}

/// A bought part and the names of its bodies in the model.
struct Known<'a> {
    body: Regex,
    part: &'a str,
}

/// What the bodies of the model are.
struct Census<'a> {
    bought: Vec<Known<'a>>,
    count: BTreeMap<&'a str, Count>,
    /// Neither bought, printed nor part of a board.
    left: Vec<String>,
}

/// A cable that is cut to length.
struct Cut {
    cable: String,
    row: Row,
}

struct Project {
    boards: Vec<Board>,
    parts: List,
    bodies: Map<String, Value>,
    lengths: Value,
    cables: Rc<[Cable]>,
    faults: Vec<String>,
}

/// How often each part of the model stands in each group.
type Count = BTreeMap<String, usize>;

impl Project {
    fn read() -> Result<Self, Error> {
        let mut project = Self {
            boards: Board::all()?,
            parts: List::read()?,
            bodies: object(&load("cad/bodies.json")?, "bodies.json")?.clone(),
            lengths: load("cad/lengths.json")?,
            cables: crate::cad::wiring()?.into(),
            faults: vec![],
        };
        let cables = Rc::clone(&project.cables);
        for c in cables.iter() {
            let count = c.count();
            if !project.parts.plugs.ph.housings.contains_key(&count) {
                let text = "no housing with that many contacts in parts.json";
                return Err(format!("cable {}, {count}: {text}", c.name).into());
            }
            for Plug {
                board,
                reference: plug,
            } in [Some(&c.from), c.to.plug()].into_iter().flatten()
            {
                let has = project.pads(*board, plug)?.len();
                if has != count {
                    let text = format!("cable {}: {board} {plug} has {has} contacts", c.name);
                    project.faults.push(text);
                }
            }
        }
        Ok(project)
    }

    fn board(&self, name: Name) -> Result<&Board, Error> {
        let board = self.boards.iter().find(|b| b.name == name);
        board.ok_or_else(|| format!("no board {name}").into())
    }

    fn pads(&self, board: Name, plug: &str) -> Result<Vec<Pad>, Error> {
        Ok(self.board(board)?.part(plug)?.pads.clone())
    }

    /// How many of a cable between boards the desk has.
    fn times(&self, cable: &str) -> usize {
        let desk = &self.parts.desk;
        let each = desk.one_for_each_lever.iter().any(|c| c == cable);
        if each { desk.levers } else { 1 }
    }

    fn length(&self, cable: &str) -> Result<i64, Error> {
        let length = self.lengths.get(cable).and_then(Value::as_i64);
        length.ok_or_else(|| format!("lengths.json: no whole length of {cable}").into())
    }

    fn pins(&self) -> Result<Value, Error> {
        let mut pins: BTreeMap<u32, Gpio> = BTreeMap::new();
        for p in self.pads(Name::Main, "A1")? {
            if let Some(number) = p.name.strip_prefix("GP").and_then(|n| n.parse().ok()) {
                let net = p.net.unwrap_or_else(|| "free".into());
                pins.insert(number, Gpio { pin: p.name, net });
            }
        }
        let pins: Vec<_> = pins.into_values().collect();
        let (left, right) = pins.split_at(pins.len().div_ceil(2));
        let none = Gpio::default();
        let rows = left.iter().enumerate().map(|(i, a)| {
            let b = right.get(i).unwrap_or(&none);
            row![a.pin, a.net, b.pin, b.net]
        });
        Ok(table(row!["Pin", "Net", "Pin", "Net"], rows.collect()))
    }

    fn ribbon(&mut self) -> Result<Value, Error> {
        let (l, r) = (self.pads(Name::Main, "J2")?, self.pads(Name::Main, "J7")?);
        let (a, b) = (self.pads(Name::Lever, "J1")?, self.pads(Name::Lever, "J2")?);
        let mut rows = vec![];
        for (((l, r), a), b) in l.iter().zip(&r).zip(&a).zip(&b) {
            if [r, a, b].iter().any(|p| p.name != l.name) {
                self.faults.push(format!("ribbon pin {} differs", l.number));
            }
            rows.push(row![l.number, l.name, net(l), net(r)]);
        }
        let head = row!["Pin", "Signal", "Left, main J2", "Right, main J7"];
        Ok(table(head, rows))
    }

    fn wide(&mut self) -> Result<Value, Error> {
        let (m, k) = (self.pads(Name::Main, "J6")?, self.pads(Name::Knobs, "J1")?);
        for (a, b) in m.iter().zip(&k) {
            if (&a.name, &a.net) != (&b.name, &b.net) {
                let text = format!("ribbon to the knobs, pin {} differs", a.number);
                self.faults.push(text);
            }
        }
        let signal = |p: &Pad| p.net.clone().unwrap_or_else(|| "None".into());
        let rows = m.iter().zip(m.iter().skip(8));
        let rows = rows.map(|(a, b)| row![a.number, signal(a), b.number, signal(b)]);
        Ok(table(
            row!["Pin", "Signal", "Pin", "Signal"],
            rows.collect(),
        ))
    }

    fn cables(&mut self) -> Result<Vec<Value>, Error> {
        let mut out = vec![];
        for c in Rc::clone(&self.cables).iter() {
            let Plug {
                board,
                reference: plug,
            } = &c.from;
            let near = self.pads(*board, plug)?;
            let far = match c.to.plug() {
                Some(far) => self.pads(far.board, &far.reference)?,
                None => vec![],
            };
            for (i, (a, b)) in near.iter().zip(&far).enumerate() {
                if !same(a, b) {
                    let text = format!(
                        "cable {} pin {}: {} meets {}",
                        c.name,
                        i + 1,
                        net(a),
                        net(b)
                    );
                    self.faults.push(text);
                }
            }
            let to = c.to.plug().map_or("socket", |p| &p.reference);
            let length = self.length(&c.name)?;
            out.push(json!(format!(
                "**{}**, {board} {plug} → {} {to}, {length} mm along the wires",
                c.name,
                c.to.id()
            )));
            let head = ["Pin".into()].into_iter();
            let head = head.chain((1..=near.len()).map(|i| i.to_string()));
            let wires = ["Wire"]
                .into_iter()
                .chain(c.wires.iter().map(String::as_str));
            let signals = ["Signal".into()].into_iter().chain(near.iter().map(net));
            let rows = vec![wires.map(String::from).collect(), signals.collect()];
            out.push(table(head.collect(), rows));
        }
        Ok(out)
    }

    fn lever(&self) -> Result<Value, Error> {
        let chip = self.pads(Name::Lever, "U1")?;
        let on_chip = |net: &str| {
            let pad = chip.iter().rfind(|p| p.net.as_deref() == Some(net));
            pad.map(|p| p.name.clone())
                .ok_or_else(|| format!("lever: U1 has no {net}"))
        };
        let mut rows = vec![];
        for p in self.pads(Name::Lever, "J3")?.iter().take(6) {
            let (what, letter) = if p.name.starts_with("IN") {
                ("contact", 'N')
            } else {
                ("lamp", 'L')
            };
            let digit = p.net.as_ref().and_then(|n| n.chars().last());
            let digit = digit.ok_or("lever: J3 has an open pin")?;
            rows.push(row![
                "BUTTONS (J3)",
                p.number,
                what,
                on_chip(&format!("{letter}{digit}"))?
            ]);
        }
        for (pins, what, net) in [
            ("3, 4", "channel A", "ENC_A"),
            ("5, 6", "channel B", "ENC_B"),
            ("7, 8", "zero mark", "ENC_N"),
        ] {
            rows.push(row!["ENCODER (J5)", pins, what, on_chip(net)?]);
        }
        Ok(table(row!["Plug", "Pin", "Function", "TMC9660"], rows))
    }

    fn panel(&mut self) -> Result<Value, Error> {
        let mut contacts: Vec<Contact> = vec![];
        for p in self.pads(Name::Panel, "U1")? {
            if let Some(name) = p.net.as_ref().and_then(|n| n.strip_prefix("BTN_")) {
                contacts.push(Contact {
                    button: name.to_owned(),
                    pin: p.name,
                });
            }
        }
        let mut lamps = BTreeMap::new();
        for chip in ["U2", "U3"] {
            for p in self.pads(Name::Panel, chip)? {
                if let Some(name) = p.net.as_ref().and_then(|n| n.strip_prefix("LED_")) {
                    lamps.insert(name.to_owned(), format!("{chip} {}", p.name));
                }
            }
        }
        let named: BTreeSet<_> = contacts.iter().map(|c| c.button.clone()).collect();
        let lit: BTreeSet<_> = lamps.keys().cloned().collect();
        if named != lit {
            let only: Vec<_> = named.symmetric_difference(&lit).collect();
            self.faults
                .push(format!("panel: contacts and lamps differ: {only:?}"));
        }
        let lamp = |name: &str| lamps.get(name).map_or("None", String::as_str);
        let rows = contacts
            .iter()
            .map(|c| row![c.button, c.pin, lamp(&c.button)]);
        let head = row!["Button", "Contact, MCP23017", "Lamp, TLC59108F"];
        Ok(table(head, rows.collect()))
    }

    fn sizes(&self) -> Value {
        let rows = self.boards.iter().map(|b| {
            let name = format!("`{}`", b.name);
            row![name, size(b), Module::of(b.name), b.title]
        });
        table(row!["Board", "Size mm", "Module", "Title"], rows.collect())
    }

    fn order_number(&self, p: &Part) -> String {
        if p.mpn.is_empty() {
            // resistors and capacitors: the part that JLCPCB fits
            return p.field("MPN").to_owned();
        }
        let first = p.mpn.split(", ").next().unwrap_or_default();
        let number = self.parts.same.get(first).map_or(first, String::as_str);
        let colour = self.parts.button_colours.get(&p.value);
        number.replace("/x/", &format!("/{}/", colour.map_or("W", String::as_str)))
    }

    fn placement(&mut self) -> Vec<Value> {
        let mut out = vec![];
        let mut faults = vec![];
        for b in &self.boards {
            let mut rows: Vec<Alike> = vec![];
            for p in &b.parts {
                let way = self.parts.mounting.iter();
                let way = way.clone().find(|w| p.fp.starts_with(&w.footprint));
                let way = way.map_or("", |w| w.how.as_str());
                if way.is_empty() {
                    let part = format!("{} {}: footprint {}", b.name, p.reference, p.fp);
                    faults.push(format!("{part} has no mounting direction"));
                }
                let value = p.value.split(" / ").next().unwrap_or_default();
                let side = if p.front { "front" } else { "back" };
                let key = [value, &self.order_number(p), side, way].map(String::from);
                match rows.iter_mut().find(|r| r.cells == key) {
                    Some(row) => row.references.push(&p.reference),
                    None => rows.push(Alike {
                        cells: key,
                        references: vec![&p.reference],
                    }),
                }
            }
            out.push(json!(format!("**{}**", b.name)));
            let rows = rows.into_iter().map(|Alike { cells, references }| {
                let mut row = vec![references.join(", ")];
                row.extend(cells);
                row
            });
            let head = row!["Ref", "Value", "Order number", "Side", "Which way round"];
            out.push(table(head, rows.collect()));
        }
        self.faults.extend(faults);
        out
    }

    /// How often each module has each part of its boards, and how JLCPCB fits them.
    fn on_boards(&self) -> Mounted {
        let mut out = Mounted::default();
        for b in &self.boards {
            for p in &b.parts {
                let number = self.order_number(p);
                let pieces = if p.fp == "PICO_SOCKET" { 2 } else { 1 };
                out.count.add(&number, Module::of(b.name), pieces);
                let name = || Fitted {
                    code: p.field("LCSC").to_owned(),
                    mpn: p.field("MPN").to_owned(),
                };
                let machine = p.field("Assembly") != "Manual";
                out.fitted.insert(number.clone(), machine.then(name));
                if p.fp.starts_with("R_") || p.fp.starts_with("C_") {
                    out.passive.insert(number);
                }
            }
        }
        out
    }

    /// Adds what the cables and the motor take, and gives back their order numbers.
    fn on_cables(&self, count: &mut Tally) -> Result<BTreeSet<String>, Error> {
        let plugs = &self.parts.plugs;
        let housing = |n: usize| plugs.ph.housings.get(&n).ok_or("no such housing");
        let mut crimped = BTreeSet::new(); // only for cables made at home
        let mut crimp = |part: &Stocked, module: Module, n: usize| {
            crimped.insert(part.order.clone());
            count.add(&part.order, module, n);
        };
        for c in self.cables.iter() {
            let ends = 1 + usize::from(c.to.plug().is_some());
            let of = Module::of(c.from.board);
            crimp(housing(c.count())?, of, ends);
            crimp(&plugs.ph.contact, of, c.count() * ends);
        }
        // Motor and encoder.
        for (contacts, housing) in &plugs.xh.housings {
            crimp(housing, Module::Lever, 1);
            crimp(&plugs.xh.contact, Module::Lever, *contacts);
        }
        // Temperature sensor.
        crimp(housing(2)?, Module::Lever, 1);
        crimp(&plugs.ph.contact, Module::Lever, 2);
        for (pins, control, lever) in [(10, 2, 1), (16, 2, 0)] {
            let socket = plugs.ribbon.get(&pins).ok_or("no such ribbon socket")?;
            crimp(socket, Module::Control, control);
            crimp(socket, Module::Lever, lever);
        }
        Ok(crimped)
    }

    /// What parts.json says about each order number.
    fn known(&self) -> BTreeMap<String, Bought> {
        let plugs = &self.parts.plugs;
        let mut known = self.parts.boards.clone();
        let mut stocked = |v: &Stocked, what: String, usual: &str| {
            let life = v.life.clone().unwrap_or_else(|| usual.to_owned());
            let bought = Bought {
                what,
                shop: v.shop.clone().unwrap_or_else(|| "TME".into()),
                price: v.price,
                life,
            };
            known.insert(v.order.clone(), bought);
        };
        let catalogue = "in the TME catalogue";
        for (name, series) in [("PH", &plugs.ph), ("XH", &plugs.xh)] {
            for v in series.housings.values() {
                stocked(v, format!("{name} housing for a cable"), "");
            }
            let what = format!("Crimp contact for the {name} housings");
            stocked(&series.contact, what, catalogue);
        }
        for (pins, v) in &plugs.ribbon {
            stocked(v, format!("Ribbon socket, {pins} pins"), catalogue);
        }
        known
    }

    fn electronics(&mut self) -> Result<Vec<Value>, Error> {
        let Mounted {
            mut count,
            fitted,
            passive,
        } = self.on_boards();
        let crimped = self.on_cables(&mut count)?;
        let known = self.known();

        let mut numbers: Vec<&String> = count.0.keys().collect();
        numbers.sort_by_key(|n| !known.contains_key(*n));
        let (mut solder, mut cable) = (0.0, 0.0);
        let (mut rows, mut faults) = (vec![], vec![]);
        for number in numbers {
            if !known.contains_key(number) && !passive.contains(number) {
                faults.push(format!(
                    "Missing BOM description in parts.json for {number}"
                ));
            }
            let other = || Bought {
                what: "resistor or capacitor".into(),
                shop: "TME".into(),
                price: None,
                life: String::new(),
            };
            let Bought {
                what,
                mut shop,
                price,
                mut life,
            } = known.get(number).cloned().unwrap_or_else(other);
            let (control, lever) = (
                count.of(number, Module::Control),
                count.of(number, Module::Lever),
            );
            let desk = control + self.parts.desk.levers * lever;
            let fit = fitted.get(number);
            let machine = matches!(fit, Some(Some(Fitted { code, .. })) if code.starts_with('C'));
            let mut cost = String::new();
            if machine {
                // its price is in the offer of JLCPCB
                (shop, life) = ("JLCPCB".into(), String::new());
            } else {
                cost = money(price);
                let sum = if crimped.contains(number) {
                    &mut cable
                } else {
                    &mut solder
                };
                *sum += desk as f64 * price.unwrap_or(0.0);
            }
            let fit = match fit {
                None => String::new(),
                Some(None) => "by hand".into(),
                Some(Some(Fitted { code, mpn })) => supplier_name(number, code, mpn),
            };
            let (control, lever) = (some(control), some(lever));
            rows.push(row![
                what,
                number,
                control,
                lever,
                desk,
                2 * desk,
                fit,
                shop,
                cost,
                life
            ]);
        }
        self.faults.extend(faults);
        Ok(bom_table(rows, solder, cable))
    }

    /// The bought parts of the model with their places, and the bodies that no list knows.
    fn bodies_by_part(&self) -> Result<Census<'_>, Error> {
        let parts = &self.parts;
        let helpers = from_start(&parts.helpers)?;
        let elsewhere = from_start(&parts.elsewhere)?;
        let print: Vec<Regex> = parts
            .printed
            .iter()
            .map(|p| Regex::new(&format!("^(?:{})$", p.body)))
            .collect::<Result<_, _>>()?;
        let mut bought = vec![];
        for body in &parts.bodies {
            bought.push(Known {
                body: from_start(&body.start)?,
                part: &body.part,
            });
        }
        let kit = Regex::new("^(Brake|Drive) kit")?;

        let mut count: BTreeMap<&str, Count> = BTreeMap::new();
        let mut left = vec![];
        for (body, v) in &self.bodies {
            let within = text(&v["in"], body)?;
            if within.starts_with("Other levers") || helpers.is_match(body)? {
                continue;
            }
            let hit = |p: &Regex, name: &str| p.is_match(name).unwrap_or(false);
            if let Some(Known { part, .. }) = bought.iter().find(|b| hit(&b.body, body)) {
                let within = kit.replace(within, "Lever module");
                let group = within.split([':', '/']).next().unwrap_or_default();
                // Screws that lie in the desk itself carry their own name.
                let group = match group.starts_with("Screw") || group.starts_with("Washer") {
                    false => group,
                    true if group.contains("board") => "Control module",
                    true => "joints between the modules",
                };
                let of = count.entry(part).or_default();
                *of.entry(group.to_owned()).or_default() += 1;
                continue;
            }
            let plain = body.split(" (").next().unwrap_or_default();
            if !elsewhere.is_match(body)? && !print.iter().any(|p| hit(p, plain)) {
                left.push(body.clone()); // neither bought, printed nor part of a board
            }
        }
        Ok(Census {
            bought,
            count,
            left,
        })
    }

    fn model(&mut self) -> Result<Vec<Value>, Error> {
        let Census {
            bought,
            count,
            mut left,
        } = self.bodies_by_part()?;
        let parts = &self.parts;
        let mut faults = vec![];
        if !left.is_empty() {
            left.truncate(8);
            let text = format!("bodies that no list in parts.json knows: {left:?}");
            faults.push(text);
        }

        let mut cost = [0.0, 0.0]; // one desk, two desks
        let mut rows = vec![];
        for (i, Known { part, .. }) in bought.iter().enumerate() {
            let Some(of) = count.get(part) else { continue };
            if bought.iter().take(i).any(|b| b.part == *part) {
                continue;
            }
            let pieces: usize = of.values().sum();
            let v = parts.mech.get(*part);
            let owned = if part.contains("owned") {
                "at hand"
            } else {
                "open"
            };
            let number = v.map_or("", |v| v.order.as_str());
            let shop = v.map_or(owned, |v| v.shop.as_str());
            let price = v.and_then(|v| v.price);
            let pack = usize::try_from(v.map_or(1, |v| v.pack))?;
            for (desks, sum) in cost.iter_mut().enumerate() {
                *sum += ((desks + 1) * pieces).next_multiple_of(pack.max(1)) as f64
                    * price.unwrap_or(0.0);
            }
            let each = match price {
                None if shop == "at hand" => String::new(),
                price => money(price),
            };
            let pack = if pack > 1 {
                pack.to_string()
            } else {
                String::new()
            };
            let places: Vec<String> = of.iter().map(|(k, n)| format!("{k} {n}")).collect();
            rows.push(row![
                part,
                pieces,
                2 * pieces,
                number,
                shop,
                each,
                pack,
                places.join(", ")
            ]);
        }
        self.faults.extend(faults);
        Ok(model_table(rows, cost))
    }

    fn small(&self) -> Vec<Value> {
        let (mut rows, mut cost) = (vec![], 0.0);
        for v in &self.parts.small {
            let amount = &v.amount;
            let digits = amount.split(|c: char| !c.is_ascii_digit()).next();
            let pieces: f64 = digits.unwrap_or_default().parse().unwrap_or(1.0);
            let price = v.price;
            cost += pieces * price.unwrap_or(0.0);
            let price = match v.shop.as_str() {
                "at hand" => String::new(),
                _ => money(price),
            };
            rows.push(row![v.name, amount, v.shop, price, v.usage]);
        }
        let sums = format!("Together {cost:.2} PLN net. Rows marked open are not in the sum.");
        let head = row!["Part", "Desk", "Shop", "PLN net", "For"];
        vec![table(head, rows), json!(sums)]
    }

    fn cuts(&mut self) -> Result<Value, Error> {
        let mut rows = vec![];
        for c in Rc::clone(&self.cables).iter() {
            let housing = self.parts.plugs.ph.housings.get(&c.count());
            let housing = housing
                .ok_or("no such housing")?
                .order
                .trim_start_matches("JST ");
            let ends = 1 + usize::from(c.to.plug().is_some());
            let from = format!("{} {}", c.from.board, c.from.reference);
            let to = format!("{} {}", c.to.id(), c.to.plug().map_or("", |p| &p.reference));
            let housing = format!("{housing} × {ends}");
            rows.push(Cut {
                cable: c.name.clone(),
                row: row![
                    c.name,
                    from,
                    to.trim_end(),
                    c.count(),
                    housing,
                    self.times(&c.name)
                ],
            });
        }
        if self.length("ribbon")? != self.length("ribbon-right")? {
            self.faults
                .push("the two ribbons to the levers differ".into());
        }
        for c in &self.parts.cables {
            rows.push(Cut {
                cable: c.name.clone(),
                row: row![c.name, c.from, c.to, c.wires, c.housings, c.count],
            });
        }
        let mut done = vec![];
        for Cut {
            cable: name,
            mut row,
        } in rows
        {
            let route = self.length(&name)?;
            let spare = &self.parts.spare;
            let spare = spare.cables.get(&name).unwrap_or(&spare.usual);
            row.push(route.to_string());
            row.push(((route + spare + 9).div_euclid(10) * 10).to_string());
            done.push(row);
        }
        let head = row![
            "Cable",
            "From",
            "To",
            "Wires",
            "Housings",
            "Cables",
            "Route in the model mm",
            "Cut to mm"
        ];
        Ok(table(head, done))
    }

    /// One row per print file, from the test slicing, `cargo tool cad print check`.
    fn printed(&mut self) -> Result<Vec<Value>, Error> {
        let slices = load("cad/slice.json")?;
        let (mut rows, mut optional, mut grams, mut minutes) = (vec![], vec![], 0.0, 0);
        for (name, v) in object(&slices, "slice.json")? {
            let test = name.starts_with("test-"); // a test piece may show a warning, it stands in the table
            let warning = v.pointer("/warn/0").and_then(Value::as_str);
            let (g, solid) = (v["g"].as_f64(), v["solid"].as_bool() == Some(true));
            let g = match g {
                Some(g) if solid && (warning.is_none() || test) => g,
                _ => {
                    let why = warning.unwrap_or("failed");
                    self.faults.push(format!("slicing {name}: {why}"));
                    continue;
                }
            };
            let pieces = name.rsplit_once("-x").and_then(|n| n.1.parse().ok());
            let pieces: usize = pieces.unwrap_or(1);
            let time = v["min"]
                .as_u64()
                .ok_or("slice.json: whole minutes expected")?;
            let weight = if g >= 1.0 {
                format!("{g:.0}")
            } else {
                v["g"].to_string()
            };
            let row = row![
                format!("`{name}.step`"),
                pieces,
                weight,
                hours(time),
                settings(v, warning)
            ];
            if test || name.starts_with("optional-") {
                optional.push(row);
                continue;
            }
            rows.push(row);
            grams += pieces as f64 * g;
            minutes += pieces as u64 * time;

            let part = text(&v["part"], name)?;
            let copy = format!("{part} (");
            let bodies = self.bodies.keys();
            let bodies = bodies
                .filter(|b| *b == part || b.starts_with(&copy))
                .count();
            let own = part == "Spacer left"
                || ["control-housing", "control-side-cover"].contains(&name.as_str())
                || name.starts_with("end-cheek")
                || name.starts_with("display-holder");
            if bodies != pieces && !own {
                let text =
                    format!("{name}: {pieces} pieces in the file name, {bodies} in the model");
                self.faults.push(text);
            }
        }
        let head = row![
            "File in `print/`",
            "Pieces",
            "g each",
            "Time each",
            "Settings"
        ];
        Ok(vec![
            table(head.clone(), rows),
            json!(format!(
                "Together {grams:.0} g and {} for the desk of three modules, without the time for changing plates.",
                hours(minutes)
            )),
            json!("Test pieces and the optional ballast box:"),
            table(head, optional),
        ])
    }

    /// What the desk says about a lever, from the firmware.
    fn messages() -> Value {
        let texts = MotorFault::ALL.into_iter().map(MotorFault::text);
        let texts = texts.filter(|text| !text.fix.is_empty());
        let rows = texts.map(|t| row![format!("{} / {}", t.polish, t.english), t.text, t.fix]);
        let head = row!["On the display", "What it means", "What to do"];
        table(head, rows.collect())
    }

    /// What goes to JLCPCB: placements from the order files, the rest from the projects.
    fn order(&self) -> Result<Value, Error> {
        let mut rows = vec![];
        for b in &self.boards {
            let file = format!("assembly/desk-{}-placement.csv", b.name);
            let mut sides = BTreeSet::new();
            let mut placed = 0;
            for line in csv::Reader::from_path(kicad::pcb().join(file))?.records() {
                sides.insert(match line?.get(3) {
                    Some("Top") => "front",
                    Some("Bottom") => "back",
                    _ => return Err(format!("{}: a placement without a side", b.name).into()),
                });
                placed += 1;
            }
            let sides: Vec<_> = sides.into_iter().collect();
            let layers = 2 + b.inner.len();
            let need = match Module::of(b.name) {
                Module::Lever => self.parts.desk.levers,
                Module::Control => 1,
            };
            let name = format!("`{}`", b.name);
            rows.push(row![
                name,
                placed,
                size(b),
                layers,
                sides.join(" and "),
                need
            ]);
        }
        let head = row![
            "Board",
            "Parts from JLCPCB",
            "Size mm",
            "Layers",
            "Side of the parts",
            "The desk needs"
        ];
        Ok(table(head, rows))
    }

    fn offer(&self) -> Vec<Value> {
        let offer = &self.parts.offer;
        let usd = |x: f64| format!("{x:.2} USD");
        let (mut rows, mut all) = (vec![], [0.0, 0.0]);
        for (name, v) in &offer.boards {
            let (bare, fitting) = (v.bare, v.fitting);
            let board = format!("`{name}` {}", v.revision);
            rows.push(row![
                board,
                v.fitted,
                usd(bare),
                usd(fitting),
                usd(bare + fitting)
            ]);
            all = [all[0] + bare, all[1] + fitting];
        }
        rows.push(row![
            "all",
            "",
            usd(all[0]),
            usd(all[1]),
            usd(all[0] + all[1])
        ]);
        let head = row![
            "Board",
            "Fitted",
            "Five boards",
            "Fitting and parts",
            "Together"
        ];
        let (shop, date) = (&offer.shop, &offer.date);
        vec![
            json!(format!(
                "{shop}, {date}, boards for two desks, five bare boards of each. Without the motor chips, customs and VAT."
            )),
            table(head, rows),
            json!(format!(
                "DHL Express for all of them is {} more.",
                usd(offer.dhl)
            )),
        ]
    }

    fn tables(&mut self) -> Result<Map<String, Value>, Error> {
        let mut out = Map::new();
        let mut add = |name: &str, tables: Vec<Value>| out.insert(name.into(), tables.into());
        add("printed", self.printed()?);
        add("pins", vec![self.pins()?]);
        add("ribbon", vec![self.ribbon()?]);
        add("wide", vec![self.wide()?]);
        add("lever", vec![self.lever()?]);
        add("panel", vec![self.panel()?]);
        add("boards", vec![self.sizes()]);
        add("placement", self.placement());
        add("electronics", self.electronics()?);
        add("model", self.model()?);
        add("small", self.small());
        add("cuts", vec![self.cuts()?]);
        add("cables", self.cables()?);
        add("faults", vec![Self::messages()]);
        add("order", vec![self.order()?]);
        add("offer", self.offer());
        Ok(out)
    }
}

/// The bought electronics with what you pay for them yourself.
fn bom_table(rows: Vec<Row>, solder: f64, cable: f64) -> Vec<Value> {
    let head = row![
        "Part",
        "Order number",
        "Control module",
        "Lever module, each",
        "Desk",
        "Two desks",
        "Fitted by JLCPCB as",
        "Shop",
        "PLN net",
        "Life cycle"
    ];
    let sums = format!(
        "Together {solder:.2} PLN net for the parts of one desk that you buy and solder or plug in yourself, {:.2} PLN for two. What JLCPCB fits is in its own offer. Making the cables yourself needs the housings, contacts and ribbon sockets as well, {cable:.2} PLN net. Rows marked open are not in the sums.",
        2.0 * solder
    );
    vec![table(head, rows), json!(sums)]
}

/// The bought parts of the model. `cost`: of one desk and of two.
fn model_table(rows: Vec<Row>, cost: [f64; 2]) -> Vec<Value> {
    let head = row![
        "Part",
        "Desk of three modules",
        "Two desks",
        "Order number",
        "Shop",
        "PLN net each",
        "Sold from",
        "Where"
    ];
    let sums = format!(
        "Together {:.2} PLN net for one desk and {:.2} PLN for two, with whole packs, without shipping. Rows marked open are not in the sum.",
        cost[0], cost[1]
    );
    vec![table(head, rows), json!(sums)]
}

/// What differs from the usual settings of the slicer for one print file.
fn settings(v: &Value, warning: Option<&str>) -> String {
    let mut settings = vec![];
    if v["brim"].as_f64().unwrap_or(0.0) != 0.0 {
        settings.push(format!("brim {} mm", v["brim"]));
    }
    if v["support"].as_bool() == Some(true) {
        settings.push("supports everywhere, 20°".into());
    }
    if !v["infill"].is_null() {
        settings.push(format!("infill {} %", v["infill"]));
    }
    if let Some(w) = warning {
        let first = w.split('.').next().unwrap_or_default();
        settings.push(format!("slicer warns: {first}"));
    }
    if settings.is_empty() {
        settings.push("-".into());
    }
    settings.join(", ")
}

fn size(b: &Board) -> String {
    let size = b.size();
    format!("{:.1} × {:.1}", size.width, size.height)
}

/// The number of JLCPCB, with the name of the part there when it is not the one we order.
fn supplier_name(number: &str, code: &str, mpn: &str) -> String {
    let plain = |s: &str| -> String {
        let s = s.to_uppercase();
        s.chars().filter(char::is_ascii_alphanumeric).collect()
    };
    let start = |s: String| s.chars().take(8).collect::<String>();
    let last = number.split_whitespace().last().unwrap_or_default();
    let ours = plain(number).contains(&start(plain(mpn)));
    if !code.starts_with('C') || ours || plain(mpn).contains(&start(plain(last))) {
        code.to_owned()
    } else {
        format!("{code}, {mpn}")
    }
}

/// Writes the file, or fails when it no longer matches the project. A cable that is not 1:1 fails too.
pub fn run(check: bool) -> Done {
    let mut project = Project::read()?;
    let new = project.tables()?;
    let path = root().join("docs/tables.json");
    let old: Map<String, Value> = match std::fs::read(&path) {
        Ok(text) => serde_json::from_slice(&text)?,
        Err(_) => Map::new(),
    };
    let keys: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    let stale: Vec<_> = keys
        .into_iter()
        .filter(|k| old.get(*k) != new.get(*k))
        .collect();
    if !check && !stale.is_empty() {
        write(&path, &new)?;
        println!("updated: {stale:?}");
    }
    if !project.faults.is_empty() {
        return Err(project.faults.join("\n").into());
    }
    if check && !stale.is_empty() {
        return Err(
            format!("docs/tables.json is out of date, run cargo tool tables: {stale:?}").into(),
        );
    }
    if stale.is_empty() {
        println!("the tables of the documents are up to date");
    }
    Ok(())
}

fn write(path: &Path, tables: &Map<String, Value>) -> Done {
    let mut out = vec![];
    let style = serde_json::ser::PrettyFormatter::with_indent(b" ");
    tables.serialize(&mut serde_json::Serializer::with_formatter(&mut out, style))?;
    out.push(b'\n');
    Ok(std::fs::write(path, out)?)
}

#[cfg(test)]
mod tests {
    use super::super::kicad::Kind;
    use super::*;

    /// The lid counts its buttons from the other side, but a button on a lamp would be a wrong cable.
    #[test]
    fn a_button_meets_a_button() {
        let pad = |name: &str, net: &str| Pad {
            number: "1".into(),
            name: name.into(),
            net: Some(net.into()),
            x: 0.0,
            y: 0.0,
            kind: Kind::Round {
                drill: 1.0,
                diameter: 1.5,
            },
        };
        assert!(same(&pad("IN1", "IN1"), &pad("IN1", "IN3")));
        assert!(!same(&pad("IN1", "IN1"), &pad("IN1", "OUT1")));
        assert!(!same(&pad("LED1", "OUT1"), &pad("LED1", "+12V")));
    }

    #[test]
    fn the_tables_of_the_documents_match_the_project() {
        run(true).unwrap();
    }
}
