//! The files of the repository that the website is made of.

use std::sync::LazyLock;

use crate::bom::{Parts, Slices, Tables};
use crate::text::{Section, plain, sections};

pub const GITHUB: &str = "https://github.com/ablasik/dragon-bridge";
const DESK: &str = include_str!("../../../docs/1-desk.mdx");
const BUILD: &str = include_str!("../../../docs/2-build.mdx");

/// Average rate of the National Bank of Poland, table 250/A/NBP/2026. The reader can type another one.
pub const USD: f64 = 4.1433;
pub const USD_DATE: &str = "2026-12-28";

/// docs/tables.json, written by hardware/platform/docs.py.
pub static TABLES: LazyLock<Tables> =
    LazyLock::new(|| read(include_str!("../../../docs/tables.json")));
pub static PARTS: LazyLock<Parts> =
    LazyLock::new(|| read(include_str!("../../../hardware/platform/parts.json")));
pub static SLICES: LazyLock<Slices> =
    LazyLock::new(|| read(include_str!("../../../hardware/platform/cad/slice.json")));
pub static GUIDE: LazyLock<Vec<Section>> = LazyLock::new(|| sections(BUILD));

fn read<T: serde::de::DeserializeOwned>(json: &str) -> T {
    serde_json::from_str(json).expect("a file of the repository")
}

/// The rules of the section "Safety".
pub fn safety() -> Vec<String> {
    let found = sections(DESK).into_iter().find(|s| s.title == "Safety");
    found.expect("the section Safety").intro
}

/// A value out of the tables "In figures".
pub fn figure(name: &str) -> String {
    let row = DESK
        .lines()
        .find(|l| l.starts_with(&format!("| {name} ")))
        .unwrap_or_else(|| panic!("no figure {name}"));
    plain(row.split('|').nth(2).expect("a value").trim())
}
