//! One drawing of every cable for a maker of cables: drawings/cable-order.pdf, from the boards and the cutting list in
//! docs/tables.json.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::cables;
use super::input::{Desk, Inputs};
use super::layout::{self, Element, Letters, Values};
use super::pdf::{self, Fill, Fonts, Page, Size, at};
use super::solidcraft::{field, list, platform, word};
use crate::boards::{Board, Name};
use crate::{Done, Error};

/// The order for a maker of cables, one page for each cable.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    title: String,
    /// Width and height of a page, mm.
    size: [f64; 2],
    /// As they are printed, #rrggbb.
    colors: BTreeMap<String, String>,
    /// On every page. Values: `{number}`, `{cable}`, `{quantity}`, `{end_a}`, `{end_b}`, `{wire}`, `{length}`,
    /// `{measured}`.
    page: Vec<Element>,
    wires: Rows,
    notes: Notes,
    sheets: Vec<Sheet>,
}

/// The wires, one below the other.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Rows {
    /// y of the first one.
    top: f64,
    /// From one to the next.
    step: f64,
    /// The same on a page with many wires.
    step_many: f64,
    /// From this many wires on, the page uses `step_many`.
    many: usize,
    /// Around the contacts of all wires.
    plugs: Vec<Plug>,
    /// One wire: y 0 is its line. Values: {signal}, {a}, {b}, {color}.
    draw: Vec<Element>,
}

/// A box as high as all wires together.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Plug {
    /// Its left side.
    x: f64,
    width: f64,
    line: f64,
    /// So far above the first wire, and below the last one.
    above: f64,
    below: f64,
}

/// The notes of a cable, one below the other.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Notes {
    /// y of the first one.
    top: f64,
    step: f64,
    /// One note, y 0 is its line. Value: {note}.
    draw: Vec<Element>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Sheet {
    cable: String,
    /// Without it: as the cutting list says.
    length: Option<u32>,
    /// Between which points the length counts.
    measured: String,
    /// The plugs at A and B.
    ends: [String; 2],
    wire: String,
    signals: Signals,
    /// What stands at end B instead of the number of the contact.
    end_b: Option<String>,
    notes: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Signals {
    /// From a plug of a board.
    Plug([String; 2]),
    Names(Vec<String>),
    /// A ribbon with so many wires, the first one red.
    Ribbon(usize),
}

/// One wire: contact at A, colour, contact at B, signal.
struct Wire {
    a: String,
    color: String,
    b: String,
    signal: String,
}

fn wires(inputs: &Inputs, sheet: &Sheet) -> Result<Vec<Wire>, Error> {
    let (signals, colors) = match &sheet.signals {
        Signals::Ribbon(count) => {
            let look = |i| if i == 0 { "red" } else { "grey" }.to_owned();
            (vec![String::new(); *count], (0..*count).map(look).collect())
        }
        Signals::Names(names) => (names.clone(), cables::colors(inputs, &sheet.cable)?),
        Signals::Plug([board, reference]) => {
            let board = Board::read(board.parse::<Name>()?)?;
            let pads = &board.part(reference)?.pads;
            let names = pads.iter().map(|p| p.name.clone()).collect();
            (names, cables::colors(inputs, &sheet.cable)?)
        }
    };
    if signals.len() != colors.len() {
        let text = "wires, but another number of signals";
        return Err(format!("{}: {} {text}", sheet.cable, colors.len()).into());
    }
    let all = (1..).zip(signals).zip(colors);
    let wire = |((number, signal), color)| {
        let a = i32::to_string(&number);
        let b = sheet.end_b.clone().unwrap_or_else(|| a.clone());
        Wire {
            a,
            color,
            b,
            signal,
        }
    };
    Ok(all.map(wire).collect())
}

fn within(page: &mut Page, y: f64, draw: &[Element], values: &Values) -> Done {
    page.within(at(0.0, y), 1.0, |page| layout::draw(page, draw, values))
}

/// What a page is made from.
struct Order<'a> {
    fonts: &'a Fonts,
    file: &'a File,
    /// The cutting list.
    cuts: &'a Value,
}

impl<'a> Order<'a> {
    fn values(&self, texts: BTreeMap<&'static str, String>) -> Values<'a> {
        Values {
            letters: Letters::Text,
            texts,
            colors: &self.file.colors,
            conditions: vec![],
        }
    }

    fn page(&self, number: usize, sheet: &Sheet, wires: &[Wire]) -> Result<Page<'a>, Error> {
        let row = list(self.cuts).iter().find(|r| r[0] == *sheet.cable);
        let row = row.ok_or_else(|| format!("{} is not in the cutting list", sheet.cable))?;
        let length = sheet.length.map(|l| l.to_string());
        let mut page = Page::new(self.fonts);
        let [end_a, end_b] = sheet.ends.clone();
        let texts = [
            ("number", number.to_string()),
            ("cable", sheet.cable.clone()),
            ("quantity", word(&row[5])),
            ("end_a", end_a),
            ("end_b", end_b),
            ("wire", sheet.wire.clone()),
            ("length", length.unwrap_or_else(|| word(&row[7]))),
            ("measured", sheet.measured.clone()),
        ];
        layout::draw(&mut page, &self.file.page, &self.values(texts.into()))?;
        self.wires(&mut page, wires)?;
        let notes = &self.file.notes;
        for (i, note) in sheet.notes.iter().enumerate() {
            let values = self.values([("note", note.clone())].into());
            let y = notes.top - i as f64 * notes.step;
            within(&mut page, y, &notes.draw, &values)?;
        }
        Ok(page)
    }

    fn wires(&self, page: &mut Page<'a>, wires: &[Wire]) -> Done {
        let rows = &self.file.wires;
        let step = if wires.len() < rows.many {
            rows.step
        } else {
            rows.step_many
        };
        let last = rows.top - (wires.len() as f64 - 1.0) * step;
        for plug in &rows.plugs {
            let low = last - step + plug.below;
            let high = rows.top + plug.above - low;
            page.color([0; 3]);
            page.rectangle(plug.line, [plug.x, low, plug.width, high], Fill::Empty);
        }
        for (i, wire) in wires.iter().enumerate() {
            let texts = [
                ("signal", wire.signal.clone()),
                ("a", wire.a.clone()),
                ("b", wire.b.clone()),
                ("color", wire.color.clone()),
            ];
            let y = rows.top - i as f64 * step;
            within(page, y, &rows.draw, &self.values(texts.into()))?;
        }
        Ok(())
    }
}

pub fn write(inputs: &Inputs) -> Done {
    let (file, desk): (File, Desk) = (inputs.read("cable-order")?, inputs.read("desk")?);
    let tables: Value =
        serde_json::from_slice(&std::fs::read(crate::root().join("docs/tables.json"))?)?;
    let fonts = Fonts::load()?;
    let order = Order {
        fonts: &fonts,
        file: &file,
        cuts: field(&tables, "cuts/0/rows"),
    };
    let mut pages = vec![];
    for (number, sheet) in (1..).zip(&file.sheets) {
        pages.push(order.page(number, sheet, &wires(inputs, sheet)?)?);
    }
    let [width, height] = file.size;
    let pdf = pdf::file(&file.title, &desk.author, Size { width, height }, &pages)?;
    std::fs::write(platform().join("drawings/cable-order.pdf"), pdf)?;
    println!("drawings/cable-order.pdf");
    Ok(())
}
