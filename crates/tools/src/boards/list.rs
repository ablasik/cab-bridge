//! hardware/platform/parts.json: what is bought and what the tables have to know beside the boards and the
//! model.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Deserialize;

use crate::{Error, root};

/// Bought parts and the rules for counting them.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::partial_pub_fields,
    reason = "the tables do not read the schema"
)]
pub struct List {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    pub desk: Desk,
    /// Parts of the boards by their order number.
    pub boards: BTreeMap<String, Bought>,
    /// Values in KiCad that stand for an order number.
    pub same: BTreeMap<String, String>,
    /// Letter for the colour in the order number of a button, by its value in KiCad. The others are white.
    pub button_colours: BTreeMap<String, String>,
    /// Which way round a part goes. The first that fits.
    pub mounting: Vec<Mounting>,
    pub plugs: Plugs,
    /// Bodies of the model that are bought. The first that fits.
    pub bodies: Vec<Body>,
    /// Bodies that are only a part of another one: a regular expression from the start of the name.
    pub helpers: String,
    /// Bodies that are counted elsewhere: a regular expression from the start of the name.
    pub elsewhere: String,
    pub printed: Vec<Printed>,
    /// Mechanical parts, by `part` of `bodies`.
    pub mech: BTreeMap<String, Ordered>,
    pub small: Vec<Small>,
    /// Cables that do not run from one board to another.
    pub cables: Vec<Cable>,
    pub spare: Spare,
}

/// The desk that is counted.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Desk {
    /// Lever modules.
    pub levers: usize,
    /// Cables between boards that each lever module has.
    pub one_for_each_lever: Vec<String>,
}

/// A part that is ordered.
#[derive(Deserialize, JsonSchema, Clone)]
#[serde(deny_unknown_fields)]
pub struct Bought {
    pub what: String,
    pub shop: String,
    /// Where it stands in its life cycle.
    pub life: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Mounting {
    /// How the name of the footprint starts.
    pub footprint: String,
    pub how: String,
}

/// Parts of cables that are made at home.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Plugs {
    pub ph: Series,
    pub xh: Series,
    /// Ribbon sockets by their number of pins.
    pub ribbon: BTreeMap<u32, Stocked>,
}

/// Housings by their number of contacts, and the contact.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Series {
    pub housings: BTreeMap<usize, Stocked>,
    pub contact: Stocked,
}

/// From TME, unless it says something else.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Stocked {
    /// Order number.
    pub order: String,
    pub shop: Option<String>,
    pub life: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Body {
    /// A regular expression from the start of its name.
    pub start: String,
    /// The part that is bought for it.
    pub part: String,
}

/// Bodies that are printed. How each lies on the bed stands in cad/input/print.json.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::partial_pub_fields,
    reason = "the tables do not read all of them"
)]
pub struct Printed {
    /// A regular expression for the whole name.
    pub body: String,
    #[serde(rename = "how")]
    _how: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ordered {
    /// Order number.
    pub order: String,
    pub shop: String,
    /// Pieces in a pack.
    pub pack: u32,
}

/// A cable, a tool or a material.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Small {
    pub name: String,
    /// A number with its unit, such as "2 m".
    pub amount: String,
    pub shop: String,
    pub usage: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Cable {
    /// As in cad/input/cables.json.
    pub name: String,
    pub from: String,
    pub to: String,
    pub wires: usize,
    pub housings: String,
    /// For one desk.
    pub count: usize,
}

/// Length beyond the way in the model, mm: a panel or a mechanism comes out with its plugs in.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Spare {
    pub usual: i64,
    /// Cables that need another one.
    #[serde(default)]
    pub cables: BTreeMap<String, i64>,
}

pub const FILE: &str = "hardware/platform/parts.json";

impl List {
    pub fn read() -> Result<Self, Error> {
        let text = std::fs::read(root().join(FILE)).map_err(|e| format!("{FILE}: {e}"))?;
        Ok(serde_json::from_slice(&text).map_err(|e| format!("{FILE}: {e}"))?)
    }
}
