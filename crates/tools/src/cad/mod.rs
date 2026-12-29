//! The 3D model of the desk: its files, checks and pictures, see docs/6-design.mdx. SolidCraft does the geometry.

mod board_parts;
mod board_print;
mod bodies;
mod cable_order;
mod cables;
mod drawings;
mod fit;
mod frame;
mod guide;
mod input;
mod label;
mod layout;
mod links;
mod mesh;
mod overlaps;
mod pdf;
mod pictures;
mod print;
mod publish;
mod service;
mod slicer;
mod solidcraft;
mod stability;
mod twin;
mod way;

pub use cables::wiring;
pub use input::{Inputs, Taken};

use schemars::{Schema, schema_for};

use crate::Done;
use crate::boards::Name;

const HELP: &str = "\
cargo tool cad <command> [--input FILE], needs SolidCraft but not its window
Reads cad/input/COMMAND.json, or FILE in its place

  bodies           writes cad/bodies.json, the list of all bodies the documents are made from
  overlaps         every body against every other one, and both levers over their whole travel
  fit              small contacts: encoders, knobs, plates, buzzer and the solids of the packages
  stability        weight, and the push at the grip that tips or slides the desk
  pictures         the pictures of the desk in review/
  print STEP [NAME...]  the print files: raw, export, verify, check, table, see docs/6-design.mdx
  boards NAME...   the part files of these boards from their files for the maker, then `links`
  drawings         sections, exploded views and the drawing of the desk in the model, drawings/dragonbridge-desk.pdf
  publish          dragonbridge-desk-public.sc, the model that may be passed on
  guide            the 3D model of the website, from the public model
  twin             the 3D model of the app, from the public model
  cables [NAME...]  the cables as solids and their lengths, cad/lengths.json
  service          can every module come out without pulling at a cable
  cable-order      drawings/cable-order.pdf for a maker of cables, after `cargo tool tables`
  label [--ce] [--three]  drawings/label.pdf, the rating label. --ce only after the signed declaration of conformity
  links PART...    shows changed files of part-files/ in the desk that is open in the window, and saves it";

/// What may stand in the input file of a command.
pub struct Input {
    pub command: &'static str,
    pub schema: Schema,
}

pub fn schemas() -> Vec<Input> {
    let of = |command, schema| Input { command, schema };
    vec![
        of("boards", schema_for!(board_parts::File)),
        of("cable-order", schema_for!(cable_order::File)),
        of("cables", schema_for!(cables::File)),
        of("desk", schema_for!(input::Desk)),
        of("drawings", schema_for!(drawings::File)),
        of("fit", schema_for!(fit::File)),
        of("guide", schema_for!(guide::Rules)),
        of("label", schema_for!(label::File)),
        of("overlaps", schema_for!(overlaps::File)),
        of("pictures", schema_for!(pictures::File)),
        of("print", schema_for!(print::File)),
        of("publish", schema_for!(publish::File)),
        of("service", schema_for!(service::File)),
        of("stability", schema_for!(stability::File)),
        of("twin", schema_for!(twin::Rules)),
    ]
}

/// Makes the part file of a board again and shows it in the open desk.
pub fn update_board(name: Name) -> Done {
    let inputs = Inputs::default();
    println!("{}", board_parts::write(&inputs, name)?);
    links::update(&inputs, &[board_parts::file(&inputs, name)?])
}

fn boards(inputs: &Inputs, names: &[String]) -> Done {
    let names: Vec<Name> = names.iter().map(|n| n.parse()).collect::<Result<_, _>>()?;
    let names = if names.is_empty() {
        Name::ALL.to_vec()
    } else {
        names
    };
    for said in crate::boards::parallel(&names, |n| board_parts::write(inputs, *n)) {
        println!("{}", said?);
    }
    Ok(())
}

pub fn run(args: &[String]) -> Done {
    let command = args.first().map_or("", String::as_str);
    let Taken { inputs, rest } = Inputs::take(command, args.get(1..).unwrap_or_default())?;
    let inputs = &inputs;
    match (command, rest.as_slice()) {
        ("boards", names) => boards(inputs, names),
        ("bodies", []) => bodies::write(inputs),
        ("overlaps", []) => overlaps::run(inputs),
        ("fit", []) => fit::run(inputs),
        ("stability", []) => stability::run(inputs),
        ("pictures", []) => pictures::draw(inputs),
        ("print", rest) => print::run(inputs, rest),
        ("drawings", []) => drawings::run(inputs),
        ("publish", []) => publish::run(inputs),
        ("guide", []) => guide::write(inputs),
        ("twin", []) => twin::write(inputs),
        ("cables", names) => cables::write(inputs, names),
        ("service", []) => service::run(inputs),
        ("cable-order", []) => cable_order::write(inputs),
        ("label", flags) => label::write(inputs, flags),
        ("links", parts @ [_, ..]) => links::update(inputs, parts),
        _ => Err(HELP.into()),
    }
}
