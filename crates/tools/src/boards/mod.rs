//! The boards: checks, production files and the drawings of their schematics, see docs/5-electronics.mdx.

mod fab;
mod gerber;
mod jlc;
mod kicad;
pub mod list;
mod parts;
mod power;
#[expect(
    clippy::cast_possible_truncation,
    reason = "steps of a grid on one sheet of paper"
)]
mod retro;
#[expect(
    clippy::cast_possible_truncation,
    reason = "steps of a grid on one sheet of paper"
)]
mod retro_sheets;
mod spacing;
pub mod tables;

use crate::Done;
pub use fab::parallel;
pub use gerber::{Drill, Face, Look};
pub use kicad::Name;
pub use kicad::{Board, Cable, End, Part, Plug, canon, pcb, projects, round};

const HELP: &str = "\
cargo tool board <command>, NAME is main, lever, panel, knobs or lid

  save NAME                checks the saved board and writes its production files; replaces nothing until all is good
  check NAME               the same checks on the project and the Gerber files as they are
  spacing                  room between joints, parts under or in other parts: to read after a change of the placement
  power                    calculates the supplies
  jlc [NAME...] [--check]  order files for JLCPCB, or whether they are up to date
  parts [WORDS]            searches the catalogue of JLCPCB, without words: which parts cost a feeder fee
  retro [NAME...]          draws the schematics again in the old style";

pub fn run(args: &[String]) -> Done {
    let (flags, rest): (Vec<_>, Vec<_>) = args
        .iter()
        .skip(1)
        .cloned()
        .partition(|a| a.starts_with('-'));
    let check = flags == ["--check"];
    // Before anything runs: `save lid --check` must not write.
    if !flags.is_empty() && (!check || args.first().is_none_or(|a| a != "jlc")) {
        return Err(HELP.into());
    }
    let names = || {
        rest.iter()
            .map(|n| n.parse::<Name>())
            .collect::<Result<Vec<_>, _>>()
    };
    match (args.first().map_or("", String::as_str), &rest[..]) {
        ("save", [name]) => fab::save(name.parse()?),
        ("check", [name]) => fab::check(name.parse()?),
        ("spacing", []) => spacing::run(),
        ("power", []) => power::run(),
        ("jlc", []) => jlc::run(&Name::ALL, check),
        ("jlc", _) => jlc::run(&names()?, check),
        ("parts", []) => parts::fees(&jlc::saved()?),
        ("parts", words) => parts::search(words),
        ("retro", _) => {
            names()?;
            retro::draw(&rest, &kicad::pcb().join("retro"))
        }
        _ => Err(HELP.into()),
    }
}
