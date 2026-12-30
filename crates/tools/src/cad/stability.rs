//! Weight of the desk and the push at the grip that tips or slides it: the table "Stability" in docs/6-design.mdx.
//! Printed parts count with their sliced weight (cad/slice.json), all others with volume x density.

use std::collections::{BTreeMap, HashMap};

use regex_lite::Regex;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::bodies::{bounds, plain};
use super::input::{Desk, Inputs};
use super::solidcraft::{SolidCraft, field, list, platform, word};
use crate::{Done, Error};

/// stability.json
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    /// Middle of the grip above the table, mm.
    grip_height: f64,
    /// Friction of the feet on the table.
    friction: Vec<f64>,
    feet: String,
    ballast: Ballast,
    /// Not in the weight: part of the name of a component.
    left_out: String,
    /// Bodies of the desk whose print file names another body.
    sliced_as: BTreeMap<String, String>,
    /// By the name of the component and the body, "COMPONENT|BODY". The first that fits.
    density: Vec<Density>,
}

/// The box with steel balls.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Ballast {
    grams: f64,
    /// Its place from the front to the rear.
    y: f64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Density {
    body: String,
    g_cm3: f64,
    #[serde(default, rename = "why")]
    _why: String,
}

/// Grams of every printed body, from the test slicing.
fn printed(sliced_as: &BTreeMap<String, String>) -> Result<HashMap<String, f64>, Error> {
    let text = std::fs::read(platform().join("cad/slice.json"))?;
    let sliced: Map<String, Value> = serde_json::from_slice(&text)?;
    let grams = |v: &Value| v["g"].as_f64().ok_or("a print without a weight");
    let mut out = HashMap::new();
    for (name, print) in &sliced {
        if !name.starts_with("test") {
            out.insert(word(&print["part"]), grams(print)?);
        }
    }
    for (body, print) in sliced_as {
        let print = sliced
            .get(print)
            .ok_or_else(|| format!("slice.json: no {print}"))?;
        out.insert(body.clone(), grams(print)?);
    }
    Ok(out)
}

/// "NAME (2)" is a further copy.
fn uncounted(name: &str) -> &str {
    match name.rsplit_once(" (") {
        Some((first, n)) if n.trim_end_matches(')').bytes().all(|b| b.is_ascii_digit()) => first,
        _ => name,
    }
}

/// A part, or all of them.
#[derive(Clone, Copy)]
struct Mass {
    grams: f64,
    /// Its middle, from the front to the rear.
    y: f64,
}

/// The first and the last row of feet, y.
#[derive(Clone, Copy)]
struct Feet {
    front: f64,
    rear: f64,
}

/// The desk as it stands on the table.
struct Standing {
    parts: Vec<Mass>,
    feet: Feet,
}

impl Standing {
    fn whole(&self) -> Mass {
        let grams = self.parts.iter().map(|p| p.grams).sum::<f64>();
        let turning = self.parts.iter().map(|p| p.grams * p.y).sum::<f64>();
        Mass {
            grams,
            y: turning / grams,
        }
    }
}

fn say(file: &File, name: &str, desk: &Standing) {
    let Mass { grams, y } = desk.whole();
    let kg = grams / 1000.0;
    let push = |arm: f64| kg * 9.81 * arm / file.grip_height;
    let slides = file.friction.iter();
    let slides = slides.map(|f| format!("{:.1} N (friction {f})", kg * 9.81 * f));
    println!(
        "{name}: {kg:.2} kg, tips rearwards at {:.1} N, forwards at {:.1} N, slides at {}",
        push(desk.feet.rear - y),
        push(y - desk.feet.front),
        slides.collect::<Vec<_>>().join(", "),
    );
}

fn standing(inputs: &Inputs, file: &File) -> Result<Standing, Error> {
    let desk: Desk = inputs.read("desk")?;
    let printed = printed(&file.sliced_as)?;
    let density = file
        .density
        .iter()
        .map(|d| Ok((Regex::new(&d.body)?, d.g_cm3)));
    let density = density.collect::<Result<Vec<_>, Error>>()?;
    let feet = Regex::new(&file.feet)?;
    let mut sc = SolidCraft::open(&desk.model())?;
    let mut rows = Feet {
        front: f64::INFINITY,
        rear: f64::NEG_INFINITY,
    };
    for (name, body) in sc.bodies()? {
        if feet.is_match(&name) {
            let [_, y, _] = bounds(&body)?.middle();
            rows = Feet {
                front: rows.front.min(y),
                rear: rows.rear.max(y),
            };
        }
    }
    if !rows.front.is_finite() {
        return Err(format!("no body is a foot: {}", file.feet).into());
    }
    let all = sc.run("assembly.mass_properties", json!({"every_placement": true}))?;
    let mut parts = vec![];
    for part in list(field(&all, "occurrences")) {
        let home = part["path"].to_string() + &word(&part["component"]) + &word(&part["name"]);
        if home.contains(&file.left_out) || home.contains(&desk.left_out) {
            continue;
        }
        let mut grams = 0.0;
        for body in list(&part["bodies"]) {
            let name = word(&body["name"]);
            if let Some(g) = printed.get(uncounted(plain(&name))) {
                grams += g;
                continue;
            }
            let full = format!("{}|{name}", word(&part["name"]));
            let fitting = density.iter().find(|d| d.0.is_match(&full));
            let density = fitting.ok_or_else(|| format!("no density for {full}"))?.1;
            grams += body["volume_mm3"]
                .as_f64()
                .ok_or("a body without a volume")?
                / 1000.0
                * density;
        }
        if grams > 0.0 {
            let middle = field(part, "mass/center_of_mass_mm/1").as_f64();
            let y = middle.ok_or_else(|| format!("no centre of mass: {home}"))?;
            parts.push(Mass { grams, y });
        }
    }
    Ok(Standing { parts, feet: rows })
}

/// Of the desk without ballast, kg.
pub fn kilograms(inputs: &Inputs) -> Result<f64, Error> {
    let file: File = inputs.read("stability")?;
    Ok(standing(inputs, &file)?.whole().grams / 1000.0)
}

pub fn run(inputs: &Inputs) -> Done {
    let file: File = inputs.read("stability")?;
    let mut desk = standing(inputs, &file)?;
    say(&file, "three modules", &desk);
    let Ballast { grams, y } = file.ballast;
    desk.parts.push(Mass { grams, y });
    say(&file, "the same with the ballast box", &desk);
    Ok(())
}
