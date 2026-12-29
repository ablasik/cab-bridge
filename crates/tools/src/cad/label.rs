//! The rating label for the underside of the control module, drawings/label.pdf, as label.json describes it.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Deserialize;

use super::input::{Desk, Inputs};
use super::layout::{self, Condition, Element, Letters, Values};
use super::pdf::{self, Fonts, Page, Size};
use super::solidcraft::platform;
use crate::{Done, Error};

/// The rating label. Values for its texts: {project}, {author}, {email}, {current}.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    title: String,
    /// Width and height, mm.
    size: [f64; 2],
    /// {current} of a desk with two motor levers, and with the flag --three.
    current: String,
    current_three_levers: String,
    draw: Vec<Element>,
}

/// Three motor levers need more current.
#[derive(Clone, Copy)]
enum Levers {
    Two,
    Three,
}

struct Variant {
    levers: Levers,
    /// CE only when the desk that carries it was assessed and its EU declaration of conformity is signed.
    conditions: Vec<Condition>,
}

impl Variant {
    fn read(flags: &[String]) -> Result<Self, Error> {
        let mut variant = Self {
            levers: Levers::Two,
            conditions: vec![],
        };
        for flag in flags {
            match flag.as_str() {
                "--ce" => variant.conditions.push(Condition::Ce),
                "--three" => variant.levers = Levers::Three,
                other => return Err(format!("label [--ce] [--three], not {other}").into()),
            }
        }
        Ok(variant)
    }
}

pub fn write(inputs: &Inputs, flags: &[String]) -> Done {
    let variant = Variant::read(flags)?;
    let (file, desk): (File, Desk) = (inputs.read("label")?, inputs.read("desk")?);
    let current = match variant.levers {
        Levers::Two => &file.current,
        Levers::Three => &file.current_three_levers,
    };
    let values = Values {
        letters: Letters::Shapes,
        texts: [
            ("project", desk.project.clone()),
            ("author", desk.author.clone()),
            ("email", desk.email.clone()),
            ("current", current.clone()),
        ]
        .into(),
        colors: &BTreeMap::new(),
        conditions: variant.conditions,
    };
    let fonts = Fonts::load()?;
    let mut page = Page::new(&fonts);
    layout::draw(&mut page, &file.draw, &values)?;
    let [width, height] = file.size;
    let size = Size { width, height };
    let pdf = pdf::file(&file.title, &desk.author, size, &[page])?;
    std::fs::write(platform().join("drawings/label.pdf"), pdf)?;
    println!("drawings/label.pdf");
    Ok(())
}
