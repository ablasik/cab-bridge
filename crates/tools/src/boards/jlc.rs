//! The order files for JLCPCB, from KiCad: what is fitted (BOM) and where it stands (CPL). Needs no network.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use geo::Coord;
use rusqlite::{Connection, OpenFlags, OptionalExtension};

use super::fab::{self, NewFile};
use super::kicad::{self, Board, Hole, Kind, Name, Node, Pad, Part, Size, cli};
use super::parts;
use crate::{Done, Error};

/// A pin of a footprint as a direction from its middle, y up, seen from the side of the part.
struct Pin {
    name: &'static str,
    x: f64,
    y: f64,
}

fn pin(name: &'static str, x: f64, y: f64) -> Pin {
    Pin { name, x, y }
}

/// Pin 1 lower left, the last pin of the row lower right.
fn so(a: &'static str, b: &'static str, c: &'static str) -> Vec<Pin> {
    vec![pin(a, -1.0, -1.0), pin(b, 1.0, -1.0), pin(c, 1.0, 1.0)]
}

fn row(last: &'static str, side: f64) -> Vec<Pin> {
    vec![pin("1", side, 0.0), pin(last, -side, 0.0)]
}

fn sot() -> Vec<Pin> {
    vec![pin("1", 1.0, -1.0), pin("2", 1.0, 1.0), pin("3", -1.0, 0.0)]
}

/// By name: our own footprints count from either end.
fn diode() -> Vec<Pin> {
    vec![pin("K", -1.0, 0.0), pin("A", 1.0, 0.0)]
}

/// The pins as JLCPCB places them at 0 degrees. Read from the footprint viewer of the part pages
/// (jlcpcb.com/user-center/lcsvg/svg.html?code=NUMBER&detail=1), so the key is the order number: JLCPCB turns two parts
/// of one package differently, S8B one way and S7B, S9B and S4B the other.
fn zero(code: &str) -> Option<Vec<Pin>> {
    Some(match code {
        "C47023" => so("1", "14", "15"),
        "C29718" | "C10491" | "C2653785" | "C57928" | "C79988" | "C477943" => so("1", "4", "5"),
        "C2678061" => vec![
            pin("1", -1.25, -2.0),
            pin("7", 2.0, -1.25),
            pin("13", 1.25, 2.0),
        ],
        "C551603" | "C20917" | "C95343" | "C67274" | "C74127" => sot(),
        // Its sound opening looks up.
        "C94599" | "C13738" => so("1", "2", "3"),
        "C7420366" | "C151257" | "C19077558" | "C8598" | "C2297" | "C2296" | "C84256"
        | "C81598" => diode(),
        "C157974" | "C157915" | "C157972" => row("8", 1.0),
        "C144395" => row("4", 1.0),
        "C157968" => row("9", -1.0),
        "C7509519" => row("20", -1.0),
        // JLCPCB shows no footprint for it, taken as in the KiCad library: their engineers go by the printed dot.
        "C7500615" => vec![
            pin("1", -1.0, 4.0),
            pin("2", 1.0, 4.0),
            pin("10", 1.0, -4.0),
        ],
        "C19273364" => vec![
            pin("1", -1.5, 1.95),
            pin("8", 1.5, 1.95),
            pin("4", -1.2, -1.0),
            pin("5", 1.2, -1.0),
        ],
        "C114218" => vec![pin("1", 2.8, 7.7), pin("8", -4.9, 7.7), pin("9", -5.9, 7.7)],
        "C206010" | "C404024" => so("1", "8", "9"),
        // A quarter turn from the other SOT23-6.
        "C85364" => vec![pin("1", 1.0, -1.0), pin("3", 1.0, 1.0), pin("4", -1.0, 1.0)],
        // Pad 1 is the plus; the viewer does not name it: look at the preview.
        "C2836437" | "C2044311" | "C11366" => row("2", -1.0),
        "C131337" => row("2", 1.0),
        "C2678527" => so("1", "10", "11"),
        "C10429" => so("1", "3", "4"),
        "C6186" => vec![pin("1", 3.0, -2.3), pin("3", 3.0, 2.3), pin("4", -3.0, 0.0)],
        "C2862873" => vec![
            pin("1", -1.5, 1.0),
            pin("5", -1.5, -1.0),
            pin("6", 1.5, -1.0),
        ],
        // One round pin, no direction.
        "C7471742" => vec![pin("1", 0.0, 0.0)],
        // No footprint at JLCPCB, as in the KiCad library, like C7500615.
        "C7500633" => vec![
            pin("1", -1.0, 7.0),
            pin("2", 1.0, 7.0),
            pin("16", 1.0, -7.0),
        ],
        // The same.
        "C46628628" => vec![
            pin("1", -4.4, 3.75),
            pin("17", -3.75, -4.4),
            pin("33", 4.4, -3.75),
        ],
        "C3025063" => vec![
            pin("A1", -3.35, 2.37),
            pin("B1", 3.05, 2.37),
            pin("S3", -4.32, -2.37),
            pin("S4", 4.32, -2.37),
        ],
        _ => return None,
    })
}

/// Two equal ends, pin 1 at the left.
const EVEN: [&str; 3] = ["R_", "C_", "PTC_"];

const FIELDS: &str =
    "Reference,Value,Footprint,Assembly,LCSC,Manufacturer,MPN,Package,Datasheet,Cathode";
/// The fields that must be the same in the schematic and on the board.
const SHARED: [&str; 7] = [
    "Assembly",
    "LCSC",
    "Manufacturer",
    "MPN",
    "Package",
    "Datasheet",
    "Cathode",
];
const BOM: [&str; 4] = ["Comment", "Designator", "Footprint", "JLCPCB Part #"];
const CPL: [&str; 5] = ["Designator", "Mid X", "Mid Y", "Layer", "Rotation"];

/// Lines of a CSV file by column name.
type Line = BTreeMap<String, String>;
/// The line of one part.
struct Entry {
    reference: String,
    line: Line,
}
/// In the order of the file.
type Lines = Vec<Entry>;
type Rows = Vec<Vec<String>>;

/// What JLCPCB gets for a board, with the names of the columns in the first row.
#[derive(Debug)]
struct Orders {
    /// What is fitted.
    bom: Rows,
    /// Where it stands.
    cpl: Rows,
}

fn middle(pads: &[&Pad]) -> Coord {
    let half = |f: fn(&Pad) -> f64| {
        let all = pads.iter().map(|p| f(p));
        let least = all.clone().fold(f64::INFINITY, f64::min);
        f64::midpoint(least, all.fold(f64::NEG_INFINITY, f64::max))
    };
    Coord {
        x: half(|p| p.x),
        y: half(|p| p.y),
    }
}

/// Degrees counter-clockwise from the footprint of JLCPCB to ours, seen from the side of the part.
fn turn(part: &Part, pads: &[&Pad], code: &str) -> Result<i32, Error> {
    let name = &part.reference;
    let m = if part.front { 1.0 } else { -1.0 };
    let Coord { x, y } = middle(pads);
    let mut pins: BTreeMap<String, Coord> = BTreeMap::new();
    for (i, p) in pads.iter().enumerate() {
        // Each socket of the Pico counts its own 20 pins.
        let number = match part.fp.as_str() {
            "PICO_SOCKET" => (i + 1).to_string(),
            _ => p.number.clone(),
        };
        let from_middle = Coord {
            x: m * (p.x - x),
            y: p.y - y,
        };
        pins.insert(number, from_middle);
    }
    if pads.len() == 2 {
        for p in pads.iter().filter(|p| p.name == "K" || p.name == "A") {
            let at = pins.get(&p.number).copied();
            let at = at.ok_or_else(|| format!("{name}: no pin {}", p.number))?;
            pins.insert(p.name.clone(), at);
        }
    }
    let known = zero(code);
    if known.is_none() && !EVEN.iter().any(|e| part.fp.starts_with(e)) {
        return Err(format!("{name}: {code} has no verified JLCPCB orientation").into());
    }
    let polar = |z: &Vec<Pin>| z.iter().any(|p| p.name == "K");
    if pads.len() == 2 && pins.contains_key("K") && !known.as_ref().is_some_and(polar) {
        return Err(format!("{name}: missing diode polarity for {code}").into());
    }
    let mut angles = vec![];
    for Pin {
        name: pin,
        x: u,
        y: v,
    } in known.unwrap_or_else(|| row("2", -1.0))
    {
        let at = pins.get(pin);
        let Coord { x, y } = *at.ok_or_else(|| format!("{name}: {code} has no pin {pin}"))?;
        angles.push((y.atan2(x) - v.atan2(u)).to_degrees());
    }
    let near = |a: i32| {
        let off = |r: &f64| ((r - f64::from(a) + 180.0).rem_euclid(360.0) - 180.0).abs();
        angles.iter().all(|r| off(r) < 45.0)
    };
    let fit: Vec<i32> = [0, 90, 180, 270].into_iter().filter(|a| near(*a)).collect();
    match fit[..] {
        [angle] => Ok(angle),
        _ => Err(format!("{name}: pins do not meet the pads at one angle: {angles:?}").into()),
    }
}

#[derive(Clone, Copy)]
struct Slot {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

fn slot(x: f64, y: f64, w: f64, h: f64) -> Slot {
    Slot { x, y, w, h }
}

/// Standard open drills, including slots and thermal vias. A mask over the other end of a via does not close a hole in
/// the solderable land.
fn check_paste(name: Name, parts: &[Part], vias: &[Hole], fitted: &[&Part]) -> Done {
    let mut holes: Vec<_> = vias.iter().map(|v| slot(v.x, v.y, v.d, v.d)).collect();
    for p in parts.iter().flat_map(|p| &p.pads) {
        match p.kind {
            Kind::Flat(_) => {}
            Kind::Round { drill: d, .. } => holes.push(slot(p.x, p.y, d, d)),
            Kind::Slot { drill, .. } => holes.push(slot(p.x, p.y, drill.width, drill.height)),
        }
    }
    for part in fitted {
        for pad in &part.pads {
            let Kind::Flat(Size { width, height }) = pad.kind else {
                continue;
            };
            for &Slot { x, y, w, h } in &holes {
                let d = w.min(h);
                let (dx, dy) = ((x - pad.x).abs(), (y - pad.y).abs());
                let dx = (dx - (width + w - d) / 2.0).max(0.0);
                let dy = (dy - (height + h - d) / 2.0).max(0.0);
                if dx.hypot(dy) - d / 2.0 <= 0.2 + 1e-9 {
                    let at = format!("{name} {}.{}", part.reference, pad.number);
                    return Err(format!("{at}: hole at {x:.2}, {y:.2} in or beside paste").into());
                }
            }
        }
    }
    Ok(())
}

/// One thing that the machine puts down.
struct Placement<'a> {
    label: String,
    pads: Vec<&'a Pad>,
}

/// What the machine places for a part: the Pico carrier stands for two 20-pin sockets.
fn placements(part: &Part) -> Result<Vec<Placement<'_>>, Error> {
    let mut pads: Vec<&Pad> = part.pads.iter().collect();
    if part.fp != "PICO_SOCKET" {
        return Ok(vec![Placement {
            label: part.reference.clone(),
            pads,
        }]);
    }
    // KiCad may order the pads anew when it saves.
    pads.sort_by_key(|p| p.number.parse().unwrap_or(0));
    if !pads
        .iter()
        .map(|p| p.number.parse().unwrap_or(0))
        .eq(1..=40)
    {
        return Err("Expected Pico socket pads 1 through 40".into());
    }
    let right = pads.split_off(20);
    let name = &part.reference;
    Ok(vec![
        Placement {
            label: format!("{name}A"),
            pads,
        },
        Placement {
            label: format!("{name}B"),
            pads: right,
        },
    ])
}

fn is_code(code: &str) -> bool {
    let digits = code.strip_prefix('C').unwrap_or_default();
    !digits.is_empty() && !digits.starts_with('0') && digits.bytes().all(|b| b.is_ascii_digit())
}

/// Our own library of the parts that JLCPCB fits, by order number.
fn library(directory: &Path) -> Result<BTreeMap<String, Line>, Error> {
    let file = Node::read(&directory.join("JLCPCB.kicad_sym"))?;
    let mut out = BTreeMap::new();
    for symbol in file.every("symbol") {
        let code = symbol.field("LCSC");
        let keys = ["MPN", "Manufacturer", "Package", "Datasheet"];
        let line = keys.map(|k| (k.to_owned(), symbol.field(k).to_owned()));
        if !is_code(code) || out.insert(code.to_owned(), line.into()).is_some() {
            return Err(format!("Invalid or duplicate catalogue number: {code}").into());
        }
    }
    Ok(out)
}

/// Keeps the actual centre even when it falls between hundredths of a millimetre.
fn coordinate(v: f64) -> String {
    let text = format!("{v:.5}");
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    format!("{whole}.{:0<2}mm", fraction.trim_end_matches('0'))
}

fn strings(row: &[&str]) -> Vec<String> {
    row.iter().map(std::string::ToString::to_string).collect()
}

/// What one row of the BOM orders.
#[derive(PartialEq, Eq)]
struct OrderedPart {
    mpn: String,
    package: String,
    code: String,
}

/// The labels on the board that take the same part.
struct Group {
    part: OrderedPart,
    labels: Vec<String>,
}

/// The value of a column, empty when there is none.
fn value_of(line: &Line, key: &str) -> String {
    line.get(key).cloned().unwrap_or_default()
}

/// What KiCad exported for a part is what its board says.
fn verify(part: &Part, item: &Line, position: &Line) -> Result<(), String> {
    let item = |key: &str| value_of(item, key);
    let position = |key: &str| value_of(position, key);
    let fault = |text: &str| Err(text.to_owned());

    let value = item("Value");
    if part.footprint != item("Footprint") || part.value != value || position("Val") != value {
        return fault("value or footprint mismatch");
    }
    let rotation: f64 = position("Rot")
        .parse()
        .map_err(|e: std::num::ParseFloatError| e.to_string())?;
    let off = (rotation - part.rotation).rem_euclid(360.0);
    if off > 1e-5 {
        return fault("rotation mismatch");
    }
    let side = if part.front { "top" } else { "bottom" };
    if position("Side") != side {
        return fault("side mismatch");
    }
    match SHARED.iter().find(|k| item(k) != part.field(k)) {
        Some(key) => fault(&format!("schematic and PCB disagree on {key}")),
        None => Ok(()),
    }
}

/// What to order for a part that JLCPCB fits.
fn assembly_data(
    part: &Part,
    item: &Line,
    library: &BTreeMap<String, Line>,
) -> Result<OrderedPart, String> {
    let item = |key: &str| value_of(item, key);
    let (code, mpn, package) = (item("LCSC"), item("MPN"), item("Package"));
    let filled = !mpn.trim().is_empty()
        && !item("Manufacturer").trim().is_empty()
        && item("Datasheet").starts_with("https://");
    if item("Assembly") != "JLCPCB" || !is_code(&code) || !filled || package != part.fp {
        return Err(format!("missing or invalid assembly data for {code}"));
    }
    let ours = |l: &Line| l.iter().all(|(k, v)| item(k) == *v);
    if !library.get(&code).is_some_and(ours) {
        return Err(format!("{code} does not match the project JLCPCB library"));
    }
    let cathode = item("Cathode");
    let marked = |p: &Pad| p.number == cathode && p.name == "K";
    if !cathode.is_empty() && !part.pads.iter().any(marked) {
        return Err("cathode pin mismatch".to_owned());
    }
    Ok(OrderedPart { mpn, package, code })
}

/// The two order files of a board. Everything that KiCad exported is compared with the board first.
fn assemble(
    board: &Board,
    symbols: &Lines,
    positions: &Lines,
    library: &BTreeMap<String, Line>,
) -> Result<Orders, Error> {
    let name = board.name;
    let keys = |lines: &Lines| {
        let keys = lines.iter().map(|l| l.reference.clone());
        keys.collect::<BTreeSet<_>>()
    };
    let (a, b) = (keys(symbols), keys(positions));
    if a != b {
        let only: Vec<_> = a.symmetric_difference(&b).collect();
        return Err(format!("{name}: BOM/CPL mismatch {only:?}").into());
    }
    let positions: BTreeMap<_, _> = positions.iter().map(|l| (&l.reference, &l.line)).collect();
    let mut groups: Vec<Group> = vec![];
    let (mut cpl, mut fitted, mut seen) = (vec![strings(&CPL)], vec![], BTreeSet::new());
    for Entry {
        reference,
        line: item,
    } in symbols
    {
        let part = board.part(reference)?;
        let position = positions.get(reference).copied();
        let position = position.ok_or_else(|| format!("{name} {reference}: no position"))?;
        let fault = |text: String| format!("{name} {reference}: {text}");
        verify(part, item, position).map_err(fault)?;
        if value_of(item, "Assembly") == "Manual" {
            continue;
        }
        let OrderedPart { mpn, package, code } =
            assembly_data(part, item, library).map_err(fault)?;
        let number = |key: &str| value_of(position, key).parse::<f64>();
        fitted.push(part);
        for Placement { label, pads } in placements(part)? {
            if !seen.insert(label.to_uppercase()) {
                return Err(format!("{name}: duplicate placement {label}").into());
            }
            let key = OrderedPart {
                mpn: mpn.clone(),
                package: package.clone(),
                code: code.clone(),
            };
            match groups.iter_mut().find(|g| g.part == key) {
                Some(group) => group.labels.push(label.clone()),
                None => groups.push(Group {
                    part: key,
                    labels: vec![label.clone()],
                }),
            }
            // The absolute origin of KiCad, the same as in the Gerber files. JLCPCB uses the centre of the pads, which
            // need not be the anchor of the footprint.
            let Coord { x, y } = middle(&pads);
            let x = coordinate(number("PosX")? + (x - part.x));
            let y = coordinate(number("PosY")? + (y - part.y));
            let layer = if part.front { "Top" } else { "Bottom" };
            let angle = turn(part, &pads, &code)?.to_string();
            cpl.push(vec![label, x, y, layer.into(), angle]);
        }
    }
    check_paste(name, &board.parts, &board.vias, &fitted)?;
    if cpl.len() == 1 {
        return Err(format!("{name}: no JLCPCB parts found").into());
    }
    let mut bom = vec![strings(&BOM)];
    for Group { part, labels } in groups {
        let OrderedPart { mpn, package, code } = part;
        bom.push(vec![mpn, labels.join(","), package, code]);
    }
    Ok(Orders { bom, cpl })
}

/// The same 64-pin TMC9660, packed differently. A private inventory has no public number for the reel.
fn tray(bom: &Rows) -> Result<Rows, Error> {
    let reel = ["TMC9660ATB+T", "U1", "QFN64_9x9", "C46628628"];
    let has_chip = |r: &&Vec<String>| {
        let labels = r.get(1).map_or("", String::as_str);
        labels.split(',').any(|l| l == "U1")
    };
    let mut chips = bom.iter().skip(1).filter(has_chip);
    if chips.next().is_none_or(|r| *r != reel) || chips.next().is_some() {
        return Err("Check the lever U1 package before generating the tray BOM".into());
    }
    let swap = |r: &Vec<String>| {
        if *r == reel {
            strings(&["TMC9660ATB+", "U1", "QFN64_9x9", ""])
        } else {
            r.clone()
        }
    };
    Ok(bom.iter().map(swap).collect())
}

fn keyed(path: &Path, key: &str) -> Result<Lines, Error> {
    let mut out: Lines = vec![];
    for line in csv::Reader::from_path(path)?.deserialize() {
        let line: Line = line?;
        let reference = line.get(key).cloned().unwrap_or_default();
        if reference.is_empty() || out.iter().any(|l| l.reference == reference) {
            let text = "duplicate or empty reference";
            return Err(format!("{}: {text} {reference}", path.display()).into());
        }
        out.push(Entry { reference, line });
    }
    if out.is_empty() {
        return Err(format!("{}: empty KiCad export", path.display()).into());
    }
    Ok(out)
}

fn export(name: Name, directory: &Path) -> Result<Orders, Error> {
    let work = tempfile::tempdir()?;
    let (bom, positions) = (work.path().join("bom.csv"), work.path().join("pos.csv"));
    let project = |kind: &str| directory.join(format!("desk-{name}.kicad_{kind}"));
    cli(&[
        &"sch",
        &"export",
        &"bom",
        &"--fields",
        &FIELDS,
        &"--labels",
        &FIELDS,
        &"--exclude-dnp",
        &"-o",
        &bom,
        &project("sch"),
    ])?;
    cli(&[
        &"pcb",
        &"export",
        &"pos",
        &"--format",
        &"csv",
        &"--units",
        &"mm",
        &"--exclude-dnp",
        &"--exclude-bom",
        &"-o",
        &positions,
        &project("pcb"),
    ])?;
    let board = Board::read_from(name, directory)?;
    let (symbols, positions) = (keyed(&bom, "Reference")?, keyed(&positions, "Ref")?);
    assemble(&board, &symbols, &positions, &library(directory)?)
}

/// What the copy of the catalogue knows about a part.
struct Cached {
    mpn: String,
    stock: i64,
    present: bool,
    /// The day of the copy.
    fetched: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Unknown,
    NotListed,
    Shortage,
    InSnapshot,
}

impl Status {
    fn text(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::NotListed => "Not listed",
            Self::Shortage => "Shortage",
            Self::InSnapshot => "In snapshot",
        }
    }
}

/// Compares the parts with the copy of the catalogue on this computer, apart from the two files for JLCPCB.
fn stock(name: Name, bom: &Rows, database: &Path, folder: &Path) -> Result<Vec<String>, Error> {
    if !database.is_file() {
        let text = "stock unknown. cargo tool board parts fetches the catalogue";
        return Ok(vec![format!("{name}: {text}")]);
    }
    let db = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut find = db.prepare(
        "SELECT mfr, stock, present, date(fetched_at, 'unixepoch') FROM jlc_components WHERE lcsc = ?",
    )?;
    let head = [
        "LCSC",
        "MPN",
        "References",
        "Qty per board",
        "Cached stock",
        "Fetched UTC",
        "Status",
    ];
    let (mut rows, mut said) = (vec![strings(&head)], vec![]);
    let mut dates = vec![];
    for row in bom.iter().skip(1) {
        let [mpn, labels, _, code] = &row[..] else {
            return Err(format!("{name}: a row of the BOM has four cells").into());
        };
        let found = find
            .query_row([parts::number(code)?], |r| {
                Ok(Cached {
                    mpn: r.get(0)?,
                    stock: r.get(1)?,
                    present: r.get(2)?,
                    fetched: r.get(3)?,
                })
            })
            .optional()?;
        let count = labels.split(',').count();
        let (left, date, status) = match found {
            None => (String::new(), String::new(), Status::Unknown),
            Some(cached) if cached.mpn.trim() != mpn => {
                let actual = cached.mpn;
                let text = format!("{code} catalogue MPN {actual:?} differs from {mpn:?}");
                return Err(format!("{name}: {text}").into());
            }
            Some(cached) => {
                let status = if !cached.present {
                    Status::NotListed
                } else if cached.stock < i64::try_from(count)? {
                    Status::Shortage
                } else {
                    Status::InSnapshot
                };
                dates.push(cached.fetched.clone());
                (cached.stock.to_string(), cached.fetched, status)
            }
        };
        if status != Status::InSnapshot {
            said.push(format!("{name}: {code} {mpn}: {}", status.text()));
        }
        let count = count.to_string();
        let status = status.text();
        rows.push(strings(&[code, mpn, labels, &count, &left, &date, status]));
    }
    std::fs::create_dir_all(folder)?;
    let report = folder.join(format!("desk-{name}-stock.csv"));
    std::fs::write(&report, lines(&rows)?)?;
    let oldest = dates.iter().min().map_or("unknown", String::as_str);
    let matches = format!("{}/{} catalogue matches", dates.len(), rows.len() - 1);
    let text = format!("Oldest record {oldest}. Verify current stock at JLCPCB.");
    said.push(format!("{name}: {matches}. {text} {}", report.display()));
    Ok(said)
}

fn lines(rows: &Rows) -> Result<Vec<u8>, Error> {
    let mut out = csv::Writer::from_writer(vec![]);
    for row in rows {
        out.write_record(row)?;
    }
    Ok(out.into_inner().map_err(|e| e.to_string())?)
}

/// The order files of one board, with what there is to say about them.
pub struct Made {
    pub files: Vec<NewFile>,
    pub said: Vec<String>,
}

/// The project is not checked here.
pub fn files(name: Name, directory: &Path) -> Result<Made, Error> {
    let Orders { bom, cpl } = export(name, directory)?;
    let mut said = stock(name, &bom, &super::parts::database(), &fab::work())?;
    said.push(format!(
        "{name}: {} placements, {} BOM rows",
        cpl.len() - 1,
        bom.len() - 1
    ));
    let file = |kind: &str, rows: &Rows| -> Result<NewFile, Error> {
        Ok(NewFile {
            path: folder().join(format!("desk-{name}-{kind}.csv")),
            content: lines(rows)?,
        })
    };
    let mut out = vec![file("parts", &bom)?, file("placement", &cpl)?];
    if name == Name::Lever {
        out.push(file("tray-bom", &tray(&bom)?)?);
    }
    Ok(Made { files: out, said })
}

pub fn folder() -> PathBuf {
    kicad::pcb().join("assembly")
}

/// The parts list of a board, as CSV.
pub struct PartsList {
    pub name: Name,
    pub csv: Vec<u8>,
}

/// The parts lists as they are saved, by board.
pub fn saved() -> Result<Vec<PartsList>, Error> {
    let mut names = Name::ALL;
    names.sort_by_key(|n| n.id());
    let read = |name: Name| {
        let csv = std::fs::read(folder().join(format!("desk-{name}-parts.csv")))?;
        Ok(PartsList { name, csv })
    };
    names.into_iter().map(read).collect()
}

/// Writes the order files of these boards, or only looks whether they are up to date.
pub fn run(names: &[Name], check: bool) -> Done {
    let directory = kicad::projects();
    let one = |name: &Name| {
        fab::check_project(*name, &directory, false)?;
        files(*name, &directory)
    };
    let mut all = vec![];
    for made in fab::parallel(names, one) {
        let Made { files, said } = made?;
        println!("{}", said.join("\n"));
        all.extend(files);
    }
    if !check {
        return fab::replace(&all);
    }
    let old = |f: &&NewFile| std::fs::read(&f.path).ok().as_ref() != Some(&f.content);
    let stale: Vec<_> = all.iter().filter(old).map(|f| &f.path).collect();
    if stale.is_empty() {
        println!("the order files are up to date");
        return Ok(());
    }
    Err(format!("Stale assembly files: {stale:?}").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What KiCad exports for a board, made from the project without KiCad.
    struct Inputs {
        board: Board,
        symbols: Lines,
        positions: Lines,
        library: BTreeMap<String, Line>,
    }

    impl Inputs {
        fn new(name: Name) -> Self {
            let folder = kicad::projects();
            let board = Board::read(name).unwrap();
            let sheet = Node::read(&folder.join(format!("desk-{name}.kicad_sch"))).unwrap();
            let mut symbols: Lines = vec![];
            for s in sheet.every("symbol") {
                let reference = s.field("Reference").to_owned();
                if !reference.starts_with('#') && !symbols.iter().any(|l| l.reference == reference)
                {
                    let line = FIELDS
                        .split(',')
                        .map(|k| (k.to_owned(), s.field(k).to_owned()));
                    symbols.push(Entry {
                        reference,
                        line: line.collect(),
                    });
                }
            }
            let (x0, y1) = (board.bounds.left, board.bounds.upper);
            let position = |p: &Part| {
                let side = if p.front { "top" } else { "bottom" };
                let line = [
                    ("Val", p.value.clone()),
                    ("PosX", (100.0 + p.x - x0).to_string()),
                    ("PosY", (p.y - y1 - 100.0).to_string()),
                    ("Side", side.to_owned()),
                    ("Rot", p.rotation.to_string()),
                ];
                let line = line.map(|(k, v)| (k.to_owned(), v));
                Entry {
                    reference: p.reference.clone(),
                    line: line.into(),
                }
            };
            let positions = board.parts.iter().map(position).collect();
            let library = library(&folder).unwrap();
            Self {
                board,
                symbols,
                positions,
                library,
            }
        }

        fn assemble(&self) -> Result<Orders, String> {
            assemble(&self.board, &self.symbols, &self.positions, &self.library)
                .map_err(|e| e.to_string())
        }

        fn fault(&self) -> String {
            self.assemble().unwrap_err()
        }
    }

    fn labels(bom: &Rows) -> BTreeSet<&str> {
        bom[1..].iter().flat_map(|r| r[1].split(',')).collect()
    }

    fn place<'a>(cpl: &'a Rows, label: &str) -> Vec<&'a str> {
        let row = cpl.iter().find(|r| r[0] == label).unwrap();
        row[1..].iter().map(String::as_str).collect()
    }

    #[test]
    fn the_libraries_and_all_boards_agree() {
        for name in Name::ALL {
            let inputs = Inputs::new(name);
            let file = kicad::projects().join(format!("cabbridge-{name}.kicad_sym"));
            let own = Node::read(&file).unwrap();
            for Entry { reference, line } in &inputs.symbols {
                let master = own.every("symbol").find(|s| s.at(1) == reference).unwrap();
                for key in SHARED {
                    assert_eq!(line[key], master.field(key), "{name} {reference} {key}");
                }
            }
            let Orders { bom, cpl } = inputs.assemble().unwrap();
            let placed: BTreeSet<&str> = cpl[1..].iter().map(|r| r[0].as_str()).collect();
            assert_eq!(labels(&bom), placed);
            assert!(!placed.iter().any(|l| l.starts_with("SW")));
            // The saved files have the same rows and parts, in the order of KiCad.
            let sorted = |text: Vec<u8>| {
                let mut file = csv::ReaderBuilder::new()
                    .has_headers(false)
                    .from_reader(&text[..]);
                let rows = file.records().map(|row| {
                    let cells = row.unwrap();
                    let parts = |cell: &str| cell.split(',').map(String::from).collect();
                    cells.iter().map(parts).collect()
                });
                rows.collect::<BTreeSet<Vec<BTreeSet<String>>>>()
            };
            for (kind, rows) in [("placement", &cpl), ("parts", &bom)] {
                let saved = folder().join(format!("desk-{name}-{kind}.csv"));
                assert_eq!(
                    sorted(lines(rows).unwrap()),
                    sorted(std::fs::read(saved).unwrap()),
                    "{name} {kind}"
                );
            }
        }
    }

    #[test]
    fn an_open_via_cannot_hide_in_a_thermal_pad() {
        for (name, reference) in [
            (Name::Main, "U1"),
            (Name::Main, "U4"),
            (Name::Lever, "U1"),
            (Name::Lever, "U6"),
        ] {
            let board = Board::read(name).unwrap();
            let part = board.part(reference).unwrap();
            let pad = part.pads.iter().find(|p| p.name == "EP").unwrap();
            for off in [0.0, pad.kind.size().width / 2.0 + 0.34] {
                let vias = [Hole {
                    x: pad.x + off,
                    y: pad.y,
                    d: 0.3,
                }];
                let fault = check_paste(name, std::slice::from_ref(part), &vias, &[part]);
                assert!(
                    fault.unwrap_err().to_string().contains("hole"),
                    "{name} {reference} {off}"
                );
            }
        }
    }

    #[test]
    fn the_tray_only_changes_the_order_number_of_u1() {
        let reel = Inputs::new(Name::Lever).assemble().unwrap().bom;
        let tray_bom = tray(&reel).unwrap();
        let changed: Vec<_> = reel.iter().zip(&tray_bom).filter(|(a, b)| a != b).collect();
        assert_eq!(reel.len(), tray_bom.len());
        assert_eq!(changed.len(), 1);
        assert_eq!(
            *changed[0].0,
            ["TMC9660ATB+T", "U1", "QFN64_9x9", "C46628628"]
        );
        assert_eq!(*changed[0].1, ["TMC9660ATB+", "U1", "QFN64_9x9", ""]);
        assert!(tray(&tray_bom).is_err());
        let mut twice = reel.clone();
        twice.push(changed[0].0.clone());
        assert!(tray(&twice).is_err());
    }

    #[test]
    fn the_sockets_of_the_pico_go_by_the_numbers_of_the_pins() {
        let board = Board::read(Name::Main).unwrap();
        let mut pico = board.part("A1").unwrap().clone();
        pico.pads.reverse();
        let sockets = placements(&pico).unwrap();
        let angles: Vec<_> = sockets
            .iter()
            .map(|s| turn(&pico, &s.pads, "C7509519").unwrap())
            .collect();
        assert_eq!(
            (sockets[0].label.as_str(), sockets[1].label.as_str()),
            ("A1A", "A1B")
        );
        assert_eq!(angles, [180, 0]);
    }

    #[test]
    fn known_placements_stay_as_they_are() {
        let lid = Inputs::new(Name::Lid).assemble().unwrap().cpl;
        assert_eq!(lid.len(), 2);
        assert_eq!(
            place(&lid, "J1"),
            ["138.50mm", "-115.85mm", "Bottom", "180"]
        );
        let main = Inputs::new(Name::Main).assemble().unwrap().cpl;
        assert_eq!(place(&main, "J1"), ["142.65mm", "-105.015mm", "Top", "180"]);
        assert_eq!(place(&main, "A1A"), ["137.00mm", "-151.21mm", "Top", "180"]);
        assert_eq!(place(&main, "A1B"), ["137.00mm", "-168.99mm", "Top", "0"]);
        assert_eq!((place(&main, "D3")[3], place(&main, "D1")[3]), ("180", "0"));
        assert_eq!(coordinate(-105.015), "-105.015mm");
    }

    #[test]
    fn a_missing_position_or_a_wrong_code_is_refused() {
        let mut inputs = Inputs::new(Name::Lid);
        let library = std::mem::take(&mut inputs.library);
        assert!(inputs.fault().contains("library"));
        inputs.library = library;
        let j1 = inputs.symbols.iter_mut().find(|l| l.reference == "J1");
        j1.unwrap().line.insert("LCSC".into(), "C123".into());
        assert!(inputs.fault().contains("disagree"));
        inputs.positions.clear();
        assert!(inputs.fault().contains("BOM/CPL"));
    }

    #[test]
    fn a_part_that_is_not_fitted_is_in_neither_file() {
        let mut inputs = Inputs::new(Name::Main);
        inputs.symbols.retain(|l| l.reference != "C1");
        inputs.positions.retain(|l| l.reference != "C1");
        let Orders { bom, cpl } = inputs.assemble().unwrap();
        assert!(!labels(&bom).contains("C1"));
        assert!(!cpl.iter().any(|r| r[0] == "C1"));
    }

    #[test]
    fn the_stock_report_names_shortages_and_refuses_another_part() {
        let folder = tempfile::tempdir().unwrap();
        let database = folder.path().join("cache.sqlite3");
        let db = Connection::open(&database).unwrap();
        db.execute_batch(
            "CREATE TABLE jlc_components(lcsc INTEGER, mfr TEXT, stock INTEGER, present INTEGER, fetched_at INTEGER);
             INSERT INTO jlc_components VALUES(1, 'TEST', 1, 1, 1700000000)",
        )
        .unwrap();
        let mut bom = vec![
            strings(&BOM),
            strings(&["TEST", "R1,R2", "R_0603", "C1"]),
            strings(&["OTHER", "R3", "R_0603", "C2"]),
        ];
        stock(Name::Lid, &bom, &database, folder.path()).unwrap();
        let report = std::fs::read_to_string(folder.path().join("desk-lid-stock.csv")).unwrap();
        let rows: Vec<&str> = report.lines().skip(1).collect();
        assert_eq!(
            rows,
            [
                "C1,TEST,\"R1,R2\",2,1,2023-11-14,Shortage",
                "C2,OTHER,R3,1,,,Unknown"
            ]
        );
        bom[1][0] = "WRONG".into();
        let fault = stock(Name::Lid, &bom, &database, folder.path()).unwrap_err();
        assert!(fault.to_string().contains("catalogue MPN"));
    }
}
