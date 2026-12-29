//! The files of the repository that the website is made of.

use std::sync::LazyLock;

use serde::Deserialize as _;

use crate::bom::{Parts, Slice, Slices, Tables};
use crate::names::{BOUGHT, OWN};
use crate::steps::CHAPTERS;
use crate::text::{LINK, MARKS, Section, plain, sections};

pub const GITHUB: &str = "https://github.com/ablasik/dragon-bridge";
const DESK: &str = include_str!("../../../docs/1-desk.mdx");
const BUILD: &str = include_str!("../../../docs/2-build.mdx");
const TABLES_JSON: &str = include_str!("../../../docs/tables.json");
const PARTS_JSON: &str = include_str!("../../../hardware/platform/parts.json");
const SLICES_JSON: &str = include_str!("../../../hardware/platform/cad/slice.json");

/// Average rate of the National Bank of Poland, table 250/A/NBP/2026. The reader can type another one.
pub const USD: f64 = 4.1433;
pub const USD_DATE: &str = "2026-12-28";

/// docs/tables.json, written by `cargo tool tables`.
pub static TABLES: LazyLock<Tables> = LazyLock::new(|| read(TABLES_JSON).unwrap_or_default());
pub static PARTS: LazyLock<Parts> = LazyLock::new(|| read(PARTS_JSON).unwrap_or_default());
pub static SLICES: LazyLock<Slices> = LazyLock::new(|| read(SLICES_JSON).unwrap_or_default());
pub static GUIDE: LazyLock<Vec<Section>> = LazyLock::new(|| sections(BUILD));

fn read<T: serde::de::DeserializeOwned>(json: &str) -> serde_json::Result<T> {
    serde_json::from_str(json)
}

/// Whether everything built into the program can be read. The pages leave out what cannot, so the site is not written
/// without this.
///
/// # Errors
///
/// Fails when a built-in table, slice or pattern cannot be read, or a table has a wrong row.
pub fn check() -> Result<(), Box<dyn std::error::Error>> {
    read::<Tables>(TABLES_JSON)?;
    read::<Parts>(PARTS_JSON)?;
    for slice in read::<Slices>(SLICES_JSON)?.values() {
        Slice::deserialize(slice)?;
    }
    for table in [COUNTS_OF_ELECTRONICS, COUNTS_OF_MODEL] {
        let rows = TABLES.rows(table.name);
        if rows.is_empty() {
            return Err(format!("no table {}", table.name).into());
        }
        for row in rows {
            let count = row.get(table.count).and_then(|c| c.parse::<u32>().ok());
            if row.len() < table.columns || count.is_none() {
                return Err(format!("a wrong row of {}: {row:?}", table.name).into());
            }
        }
    }
    let names = BOUGHT
        .iter()
        .chain(OWN.iter())
        .map(|naming| &naming.pattern);
    let steps = CHAPTERS.iter().flat_map(super::steps::Chapter::patterns);
    for pattern in names.chain(steps).chain([&*MARKS, &*LINK]) {
        pattern.check()?;
    }
    Ok(())
}

/// What the parts list needs of a table.
struct Counts {
    name: &'static str,
    columns: usize,
    /// The column with the count of one desk.
    count: usize,
}

const COUNTS_OF_ELECTRONICS: Counts = Counts {
    name: "electronics",
    columns: 9,
    count: 4,
};
const COUNTS_OF_MODEL: Counts = Counts {
    name: "model",
    columns: 5,
    count: 1,
};

/// The rules of the section "Safety".
pub fn safety() -> Option<Vec<String>> {
    let found = sections(DESK).into_iter().find(|s| s.title == "Safety");
    found.map(|s| s.intro)
}

/// A value out of the tables "In figures".
pub fn figure(name: &str) -> Option<String> {
    let row = DESK
        .lines()
        .find(|l| l.starts_with(&format!("| {name} ")))?;
    Some(plain(row.split('|').nth(2)?.trim()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn everything_built_in_can_be_read() {
        super::check().unwrap();
    }
}
