//! The numbers of the documents: writes docs/tables.json from the boards, the cables, the model and the firmware.
//! The chapters in docs/ show them with <Table name="..." />, nothing is copied into a text.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use fancy_regex::Regex;
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::kicad::{self, Board, CABLES, Name, Pad, Part, Plug};
use crate::{Done, Error, root};

/// Lever modules of a desk, each with one cable of these kinds.
const LEVERS: usize = 2;
const TWICE: [&str; 3] = ["lid", "motor", "encoder"];

/// How the name of a footprint starts, and which way round the part goes.
const WAY: [(&str, &str); 37] = [
    (
        "XTAL",
        "long side as printed, turned by 180° it is the same",
    ),
    ("SOD123", "bar at the printed bar"),
    ("QFN", "pin 1 mark of the chip at the printed dot"),
    ("VSON", "pin 1 mark of the chip at the printed dot"),
    ("TSSOP", "pin 1 mark of the chip at the printed dot"),
    ("SOT223", "fits one way only"),
    ("SRN", "either way"),
    ("POGO", "either way, the spring side up"),
    ("LED", "bar of the diode at the printed bar"),
    (
        "CP_",
        "black half of the can on the side away from the printed +",
    ),
    ("TANT", "bar of the part at the printed +"),
    ("HTSSOP", "pin 1 mark of the chip at the printed dot"),
    ("HVSSOP", "pin 1 mark of the chip at the printed dot"),
    ("SRP", "either way"),
    ("SMC", "bar of the diode at the printed bar"),
    ("C_1210", "either way"),
    ("R_", "either way"),
    ("C_", "either way"),
    ("PTC", "either way"),
    (
        "SOIC",
        "pin 1 mark of the chip (dot or notch) at the printed dot",
    ),
    ("SOT23-6", "pin 1 mark of the chip at the printed dot"),
    ("SOT23", "fits one way only"),
    ("TSOP5", "fits one way only"),
    ("SMB", "bar of the diode at the printed bar"),
    (
        "JST_B",
        "pin 1 at the printed dot, the deeper side of the plug at the double line",
    ),
    (
        "JST_S",
        "pin 1 at the printed dot, the opening at the double line",
    ),
    ("IDC", "slot of the box at the gap in the printed outline"),
    ("ONPOW", "lamp pin + of the button at the printed +"),
    ("BOURNS", "fits one way only"),
    ("GCT", "fits one way only"),
    ("TPSM33615", "pin 1 mark of the module at the printed dot"),
    (
        "MLT_8530",
        "the leg + at the printed dot, the opening for the sound on the side away from it",
    ),
    (
        "MICROSD",
        "the opening for the card at the edge of the board",
    ),
    ("SMA", "bar of the diode at the printed bar"),
    ("XP_", "fits one way only, pin 1 at the printed dot"),
    (
        "OMRON",
        "the word ON on the switch on the side away from the dot",
    ),
    (
        "PICO",
        "two strips of 20; the USB socket of the Pico at the printed USB",
    ),
];

/// The words of a row.
macro_rules! row {
    ($($cell:expr),* $(,)?) => { vec![$($cell.to_string()),*] };
}

type Row = Vec<String>;

fn table(head: Row, rows: Vec<Row>) -> Value {
    json!({"head": head, "rows": rows})
}

fn module(board: Name) -> &'static str {
    match board {
        Name::Lever | Name::Lid => "lever",
        Name::Main | Name::Panel | Name::Knobs => "control",
    }
}

/// `5.2`, or `open` when the price is not known yet.
fn money(price: Option<f64>) -> String {
    price.map_or("open".into(), |p| format!("{p:.2}"))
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
        return true;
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
    key(x) == key(y) || (button && a.name == b.name)
}

fn text<'a>(v: &'a Value, what: &str) -> Result<&'a str, Error> {
    v.as_str()
        .ok_or_else(|| format!("{what}: a text expected, not {v}").into())
}

fn list<'a>(v: &'a Value, what: &str) -> Result<&'a [Value], Error> {
    v.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("{what}: a list expected, not {v}").into())
}

fn object<'a>(v: &'a Value, what: &str) -> Result<&'a Map<String, Value>, Error> {
    v.as_object()
        .ok_or_else(|| format!("{what}: an object expected, not {v}").into())
}

/// Order number and price of a contact, a housing or a socket.
fn priced<'a>(v: &'a Value, what: &str) -> Result<(&'a str, Option<f64>), Error> {
    Ok((text(&v[0], what)?, v[1].as_f64()))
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

struct Project {
    boards: Vec<Board>,
    parts: Value,
    bodies: Map<String, Value>,
    lengths: Value,
    faults: Vec<String>,
}

/// Of each part of the boards how often each module has it.
type Count = BTreeMap<String, usize>;

impl Project {
    fn read() -> Result<Project, Error> {
        let mut project = Project {
            boards: Board::all()?,
            parts: load("parts.json")?,
            bodies: object(&load("cad/bodies.json")?, "bodies.json")?.clone(),
            lengths: load("cad/lengths.json")?,
            faults: vec![],
        };
        for c in &CABLES {
            let count = c.count();
            if project.parts["housings"][count.to_string()].is_null() {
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

    fn length(&self, cable: &str) -> Result<i64, Error> {
        let length = self.lengths[cable].as_i64();
        length.ok_or_else(|| format!("lengths.json: no whole length of {cable}").into())
    }

    fn pins(&self) -> Result<Value, Error> {
        let mut pins: BTreeMap<u32, (String, String)> = BTreeMap::new();
        for p in self.pads(Name::Main, "A1")? {
            if let Some(number) = p.name.strip_prefix("GP").and_then(|n| n.parse().ok()) {
                pins.insert(number, (p.name, p.net.unwrap_or("free".into())));
            }
        }
        let pins: Vec<_> = pins.into_values().collect();
        let (left, right) = pins.split_at(pins.len().div_ceil(2));
        let none = (String::new(), String::new());
        let rows = left.iter().enumerate().map(|(i, a)| {
            let b = right.get(i).unwrap_or(&none);
            row![a.0, a.1, b.0, b.1]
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
        let signal = |p: &Pad| p.net.clone().unwrap_or("None".into());
        let rows = m.iter().zip(m.iter().skip(8));
        let rows = rows.map(|(a, b)| row![a.number, signal(a), b.number, signal(b)]);
        Ok(table(
            row!["Pin", "Signal", "Pin", "Signal"],
            rows.collect(),
        ))
    }

    fn cables(&mut self) -> Result<Vec<Value>, Error> {
        let mut out = vec![];
        for c in &CABLES {
            let Plug {
                board,
                reference: plug,
            } = &c.from;
            let near = self.pads(*board, plug)?;
            let far = match c.to.plug() {
                Some(far) => self.pads(far.board, far.reference)?,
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
            let to = c.to.plug().map_or("socket", |p| p.reference);
            let length = self.length(c.name)?;
            out.push(json!(format!(
                "**{}**, {board} {plug} → {} {to}, {length} mm along the wires",
                c.name,
                c.to.id()
            )));
            let head = ["Pin".into()].into_iter();
            let head = head.chain((1..=near.len()).map(|i| i.to_string()));
            let wires = ["Wire"].into_iter().chain(c.wires.split(' '));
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
            let (what, letter) = match p.name.starts_with("IN") {
                true => ("contact", 'N'),
                false => ("lamp", 'L'),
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
        let mut contacts: Vec<(String, String)> = vec![];
        for p in self.pads(Name::Panel, "U1")? {
            if let Some(name) = p.net.as_ref().and_then(|n| n.strip_prefix("BTN_")) {
                contacts.push((name.to_owned(), p.name));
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
        let named: BTreeSet<_> = contacts.iter().map(|c| c.0.clone()).collect();
        let lit: BTreeSet<_> = lamps.keys().cloned().collect();
        if named != lit {
            let only: Vec<_> = named.symmetric_difference(&lit).collect();
            self.faults
                .push(format!("panel: contacts and lamps differ: {only:?}"));
        }
        let lamp = |name: &str| lamps.get(name).map_or("None", String::as_str);
        let rows = contacts.iter().map(|(n, c)| row![n, c, lamp(n)]);
        let head = row!["Button", "Contact, MCP23017", "Lamp, TLC59108F"];
        Ok(table(head, rows.collect()))
    }

    fn sizes(&self) -> Value {
        let rows = self.boards.iter().map(|b| {
            let name = format!("`{}`", b.name);
            row![name, size(b), module(b.name), b.title]
        });
        table(row!["Board", "Size mm", "Module", "Title"], rows.collect())
    }

    fn order_number(&self, p: &Part) -> String {
        if p.mpn.is_empty() {
            // resistors and capacitors: the part that JLCPCB fits
            return p.field("MPN").to_owned();
        }
        let first = p.mpn.split(", ").next().unwrap_or_default();
        let number = self.parts["values"][first].as_str().unwrap_or(first);
        let colour = self.parts["button colours"][&p.value].as_str();
        number.replace("/x/", &format!("/{}/", colour.unwrap_or("W")))
    }

    fn placement(&mut self) -> Vec<Value> {
        let mut out = vec![];
        let mut faults = vec![];
        for b in &self.boards {
            let mut rows: Vec<([String; 4], Vec<&str>)> = vec![];
            for p in &b.parts {
                let way = WAY.iter().find(|w| p.fp.starts_with(w.0));
                let way = way.map_or("", |w| w.1);
                if way.is_empty() {
                    let part = format!("{} {}: footprint {}", b.name, p.reference, p.fp);
                    faults.push(format!("{part} has no mounting direction"));
                }
                let value = p.value.split(" / ").next().unwrap_or_default();
                let side = if p.front { "front" } else { "back" };
                let key = [value, &self.order_number(p), side, way].map(String::from);
                match rows.iter_mut().find(|r| r.0 == key) {
                    Some(row) => row.1.push(&p.reference),
                    None => rows.push((key, vec![&p.reference])),
                }
            }
            out.push(json!(format!("**{}**", b.name)));
            let rows = rows.into_iter().map(|(key, references)| {
                let mut row = vec![references.join(", ")];
                row.extend(key);
                row
            });
            let head = row!["Ref", "Value", "Order number", "Side", "Which way round"];
            out.push(table(head, rows.collect()));
        }
        self.faults.extend(faults);
        out
    }

    fn electronics(&mut self) -> Result<Vec<Value>, Error> {
        let mut count: BTreeMap<String, Count> = BTreeMap::new();
        let mut add = |number: &str, module: &str, n: usize| {
            let of = count.entry(number.to_owned()).or_default();
            *of.entry(module.to_owned()).or_default() += n;
        };
        /// How JLCPCB calls a part.
        struct Fitted {
            code: String,
            mpn: String,
        }
        // None: by hand.
        let mut fitted: BTreeMap<String, Option<Fitted>> = BTreeMap::new();
        let mut passive = BTreeSet::new();
        for b in &self.boards {
            for p in &b.parts {
                let number = self.order_number(p);
                let pieces = if p.fp == "PICO_SOCKET" { 2 } else { 1 };
                add(&number, module(b.name), pieces);
                let name = || Fitted {
                    code: p.field("LCSC").to_owned(),
                    mpn: p.field("MPN").to_owned(),
                };
                let machine = p.field("Assembly") != "Manual";
                fitted.insert(number.clone(), machine.then(name));
                if p.fp.starts_with("R_") || p.fp.starts_with("C_") {
                    passive.insert(number);
                }
            }
        }

        let parts = &self.parts;
        let (housings, xh) = (&parts["housings"], &parts["xh"]);
        let sockets = object(&parts["ribbon sockets"], "ribbon sockets")?;
        let mut crimped = BTreeSet::new(); // only for cables made at home
        let mut crimp = |part: &Value, module: &str, n: usize| -> Done {
            let number = priced(part, "a part of a cable")?.0;
            crimped.insert(number.to_owned());
            add(number, module, n);
            Ok(())
        };
        for c in &CABLES {
            let ends = 1 + usize::from(c.to.plug().is_some());
            let of = module(c.from.board);
            crimp(&housings[c.count().to_string()], of, ends)?;
            crimp(&parts["contact"], of, c.count() * ends)?;
        }
        for (contacts, key) in [(4, "4"), (8, "8")] {
            // motor and encoder
            crimp(&xh[key], "lever", 1)?;
            crimp(&xh["contact"], "lever", contacts)?;
        }
        crimp(&housings["2"], "lever", 1)?; // temperature sensor
        crimp(&parts["contact"], "lever", 2)?;
        for (pins, control, lever) in [("10", 2, 1), ("16", 2, 0)] {
            let socket = sockets.get(pins).ok_or("no such ribbon socket")?;
            crimp(socket, "control", control)?;
            crimp(socket, "lever", lever)?;
        }

        #[derive(Clone)]
        struct Bought {
            what: String,
            shop: String,
            price: Option<f64>,
            /// Where it stands in its life cycle.
            life: String,
        }
        let mut known: BTreeMap<String, Bought> = BTreeMap::new();
        for (number, v) in object(&parts["boards"], "boards")? {
            let word = |i: usize| text(&v[i], number).map(String::from);
            known.insert(
                number.clone(),
                Bought {
                    what: word(0)?,
                    shop: word(1)?,
                    price: v[2].as_f64(),
                    life: word(3)?,
                },
            );
        }
        let plugs = object(housings, "housings")?.values();
        for v in plugs.chain([&xh["4"], &xh["8"]]) {
            let (number, price) = priced(v, "a housing")?;
            let series = if number.contains("XHP") { "XH" } else { "PH" };
            let shop = v[2].as_str().unwrap_or("TME").to_owned();
            let life = v[3].as_str().unwrap_or_default().to_owned();
            let what = format!("{series} housing for a cable");
            let bought = Bought {
                what,
                shop,
                price,
                life,
            };
            known.insert(number.to_owned(), bought);
        }
        let mut stocked = |v: &Value, what: String| -> Done {
            let (number, price) = priced(v, &what)?;
            let bought = Bought {
                what,
                shop: "TME".into(),
                price,
                life: "in the TME catalogue".into(),
            };
            known.insert(number.to_owned(), bought);
            Ok(())
        };
        stocked(
            &parts["contact"],
            "Crimp contact for the PH housings".into(),
        )?;
        stocked(&xh["contact"], "Crimp contact for the XH housings".into())?;
        for (pins, v) in sockets {
            stocked(v, format!("Ribbon socket, {pins} pins"))?;
        }

        let mut numbers: Vec<&String> = count.keys().collect();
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
            let of = |module: &str| count[number].get(module).copied().unwrap_or(0);
            let (control, lever) = (of("control"), of("lever"));
            let desk = control + LEVERS * lever;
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
        Ok(vec![table(head, rows), json!(sums)])
    }

    fn model(&mut self) -> Result<Vec<Value>, Error> {
        let parts = &self.parts;
        let helpers = from_start(text(&parts["helpers"], "helpers")?)?;
        let elsewhere = from_start(text(&parts["elsewhere"], "elsewhere")?)?;
        let print: Vec<Regex> = object(&parts["print"], "print")?
            .keys()
            .map(|k| Regex::new(&format!("^(?:{k})$")))
            .collect::<Result<_, _>>()?;
        let mut bought = vec![];
        for pair in list(&parts["bodies"], "bodies")? {
            bought.push((
                from_start(text(&pair[0], "bodies")?)?,
                text(&pair[1], "bodies")?,
            ));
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
            if let Some((_, part)) = bought.iter().find(|b| hit(&b.0, body)) {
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
        if !left.is_empty() {
            left.truncate(8);
            let text = format!("bodies that no list in parts.json knows: {left:?}");
            self.faults.push(text);
        }

        let mut cost = [0.0, 0.0]; // one desk, two desks
        let mut rows = vec![];
        for (i, (_, part)) in bought.iter().enumerate() {
            let Some(of) = count.get(part) else { continue };
            if bought[..i].iter().any(|b| b.1 == *part) {
                continue;
            }
            let pieces: usize = of.values().sum();
            let v = &self.parts["mech"][part];
            let owned = if part.contains("owned") {
                "at hand"
            } else {
                "open"
            };
            let number = v[0].as_str().unwrap_or_default();
            let shop = v[1].as_str().unwrap_or(owned);
            let price = v[2].as_f64();
            let pack = usize::try_from(v[3].as_u64().unwrap_or(1))?;
            for (desks, sum) in cost.iter_mut().enumerate() {
                *sum += ((desks + 1) * pieces).max(pack) as f64 * price.unwrap_or(0.0);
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
        Ok(vec![table(head, rows), json!(sums)])
    }

    fn small(&self) -> Result<Vec<Value>, Error> {
        let wires: usize = CABLES.iter().map(|c| c.count() * times(c.name)).sum();
        let (mut rows, mut cost) = (vec![], 0.0);
        for v in list(&self.parts["small"], "small")? {
            let amount = match &v[1] {
                Value::String(s) if s == "wires" => wires.to_string(),
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            let end = amount.find(|c: char| !c.is_ascii_digit());
            let pieces: f64 = amount[..end.unwrap_or(amount.len())].parse().unwrap_or(1.0);
            let price = v[3].as_f64();
            cost += pieces * price.unwrap_or(0.0);
            let shop = text(&v[2], "small")?;
            let price = match shop {
                "at hand" => String::new(),
                _ => money(price),
            };
            rows.push(row![
                text(&v[0], "small")?,
                amount,
                shop,
                price,
                text(&v[4], "small")?
            ]);
        }
        let sums = format!("Together {cost:.2} PLN net. Rows marked open are not in the sum.");
        let head = row!["Part", "Desk", "Shop", "PLN net", "For"];
        Ok(vec![table(head, rows), json!(sums)])
    }

    fn cuts(&mut self) -> Result<Value, Error> {
        let mut rows = vec![];
        for c in &CABLES {
            let housing = &self.parts["housings"][c.count().to_string()];
            let housing = priced(housing, "a housing")?.0.trim_start_matches("JST ");
            let ends = 1 + usize::from(c.to.plug().is_some());
            let from = format!("{} {}", c.from.board, c.from.reference);
            let to = format!("{} {}", c.to.id(), c.to.plug().map_or("", |p| p.reference));
            let housing = format!("{housing} × {ends}");
            rows.push((
                c.name,
                row![
                    c.name,
                    from,
                    to.trim_end(),
                    c.count(),
                    housing,
                    times(c.name)
                ],
            ));
        }
        if self.length("ribbon")? != self.length("ribbon-right")? {
            self.faults
                .push("the two ribbons to the levers differ".into());
        }
        for (name, from, to, wires, housing, cables) in [
            (
                "ribbon",
                "main J2 or J7",
                "lever J2 or J1",
                10,
                "T812110A101CEU × 2",
                2,
            ),
            ("knobs", "main J6", "knobs J1", 16, "T812116A101CEU × 2", 1),
            ("motor", "motor", "lever J4", 4, "XHP-4 × 1", 2),
            ("encoder", "motor", "lever J5", 8, "XHP-8 × 1", 2),
            ("sensor", "motor", "lever J6", 2, "PHR-2 × 1", 2),
        ] {
            rows.push((name, row![name, from, to, wires, housing, cables]));
        }
        let mut done = vec![];
        for (name, mut row) in rows {
            let route = self.length(name)?;
            // The loop lets a panel or a mechanism come out with its plugs in.
            let spare = self.parts["loop"][name].as_i64().unwrap_or(15);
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

    /// One row per print file, from the test slicing of cad/print_step.py.
    fn printed(&mut self) -> Result<Vec<Value>, Error> {
        let slices = load("cad/slice.json")?;
        let (mut rows, mut optional, mut grams, mut minutes) = (vec![], vec![], 0.0, 0);
        for (name, v) in object(&slices, "slice.json")? {
            let test = name.starts_with("test-"); // a test piece may show a warning, it stands in the table
            let warning = v["warn"][0].as_str();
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
                settings.join(", ")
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
    fn messages(&mut self) -> Result<Value, Error> {
        let source = std::fs::read_to_string(root().join("src-firmware/firmware/motor_text.h"))?;
        let source = source.replace("\r\n", "\n");
        let start = source
            .split_once("MOTOR_TEXTS[] = {")
            .ok_or("motor_text.h: no texts")?;
        let texts = start.1.split_once("\n};").ok_or("motor_text.h: no end")?.0;
        let word = r#""((?:[^"\\]|\\.)*)""#;
        let message = Regex::new(&format!(r"\{{{}\}}", [word; 4].join(r",\s*")))?;
        let found: Vec<_> = message.captures_iter(texts).collect::<Result<_, _>>()?;
        if found.is_empty() || found.len() != texts.matches("\n    {").count() {
            self.faults
                .push("motor_text.h: not every message was read".into());
        }
        let rows = found.iter().filter(|m| !m[4].is_empty());
        let rows = rows.map(|m| row![format!("{} / {}", &m[1], &m[2]), &m[3], &m[4]]);
        let head = row!["On the display", "What it means", "What to do"];
        Ok(table(head, rows.collect()))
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
            let need = if module(b.name) == "lever" { LEVERS } else { 1 };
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

    fn offer(&self) -> Result<Vec<Value>, Error> {
        let offer = &self.parts["offer"];
        let usd = |x: f64| format!("{x:.2} USD");
        let price = |v: &Value| v.as_f64().ok_or("offer: a price expected");
        let (mut rows, mut all) = (vec![], [0.0, 0.0]);
        for (name, v) in object(&offer["boards"], "offer")? {
            let (bare, fitting) = (price(&v[2])?, price(&v[3])?);
            let board = format!("`{name}` {}", text(&v[0], "offer")?);
            rows.push(row![
                board,
                v[1],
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
        let (shop, date) = (
            text(&offer["shop"], "offer")?,
            text(&offer["date"], "offer")?,
        );
        Ok(vec![
            json!(format!(
                "{shop}, {date}, boards for two desks, five bare boards of each. Without the motor chips, customs and VAT."
            )),
            table(head, rows),
            json!(format!(
                "DHL Express for all of them is {} more.",
                usd(price(&offer["dhl"])?)
            )),
        ])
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
        add("small", self.small()?);
        add("cuts", vec![self.cuts()?]);
        add("cables", self.cables()?);
        add("faults", vec![self.messages()?]);
        add("order", vec![self.order()?]);
        add("offer", self.offer()?);
        Ok(out)
    }
}

fn times(cable: &str) -> usize {
    if TWICE.contains(&cable) { LEVERS } else { 1 }
}

fn size(b: &Board) -> String {
    let (w, h) = b.size();
    format!("{w:.1} × {h:.1}")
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
    #[test]
    fn the_tables_of_the_documents_match_the_project() {
        super::run(true).unwrap();
    }
}
