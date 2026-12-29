//! What a visitor chose, as the browser keeps it, and as the first website, in TypeScript, kept it.

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::bom::{Cables, Choices, Options};
use crate::data::USD;

/// State that is kept from one visit to the next.
pub trait Saved: Default + Serialize + DeserializeOwned {
    /// The same state as the first website wrote it.
    fn first(json: &str) -> Option<Self>;

    /// None: nobody knows what this is, and it must not be written over.
    fn read(json: &str) -> Option<Self> {
        serde_json::from_str(json)
            .ok()
            .or_else(|| Self::first(json))
    }
}

/// The finished steps of the guide, such as 2-3.
impl Saved for BTreeSet<String> {
    fn first(json: &str) -> Option<Self> {
        let steps: HashMap<String, bool> = serde_json::from_str(json).ok()?;
        Some(ticked(steps).collect())
    }
}

fn ticked(all: HashMap<String, bool>) -> impl Iterator<Item = String> {
    all.into_iter().filter(|(_, on)| *on).map(|(id, _)| id)
}

/// The desk of the configurator.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Desk {
    pub options: Options,
    pub plate: usize,
    pub choices: Choices,
    pub usd: f64,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            options: Options::default(),
            plate: 0,
            choices: Choices::default(),
            usd: USD,
        }
    }
}

impl Saved for Desk {
    fn first(json: &str) -> Option<Self> {
        #[derive(Deserialize)]
        struct First {
            options: FirstOptions,
            /// N1 to N5.
            plate: String,
            have: HashMap<String, bool>,
            prices: HashMap<String, f64>,
            vat: bool,
            shipping: f64,
            usd: f64,
        }
        #[derive(Deserialize)]
        struct FirstOptions {
            desks: u32,
            cables: FirstCables,
            ballast: bool,
            wifi: bool,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "lowercase")]
        enum FirstCables {
            Made,
            Own,
        }
        let old: First = serde_json::from_str(json).ok()?;
        let plate = old.plate.strip_prefix('N')?.parse::<usize>().ok()?;
        Some(Self {
            options: Options {
                desks: old.options.desks.clamp(1, 20),
                cables: match old.options.cables {
                    FirstCables::Made => Cables::Made,
                    FirstCables::Own => Cables::Own,
                },
                ballast: old.options.ballast,
                wifi: old.options.wifi,
            },
            plate: plate.checked_sub(1)?,
            choices: Choices {
                have: ticked(old.have).collect(),
                prices: old.prices,
                vat: old.vat,
                shipping: old.shipping,
            },
            usd: old.usd,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: &str = r#"{"options":{"desks":2,"cables":"made","ballast":true,"wifi":false},"plate":"N2",
        "have":{"Printing: Nozzle, 0.6":true,"Printing: Glue, x":false},"prices":{"Printing: Nozzle, 0.6":12.5},
        "vat":false,"shipping":30,"usd":4.2}"#;

    #[test]
    fn the_state_of_the_first_website_is_taken_over() {
        let desk = Desk::read(FIRST).unwrap();
        let id = "Printing: Nozzle, 0.6".to_owned();
        let expected = Desk {
            options: Options {
                desks: 2,
                cables: Cables::Made,
                ballast: true,
                wifi: false,
            },
            plate: 1,
            choices: Choices {
                have: vec![id.clone()],
                prices: [(id, 12.5)].into(),
                vat: false,
                shipping: 30.0,
            },
            usd: 4.2,
        };
        assert_eq!(desk, expected);
        let again = serde_json::to_string(&desk).unwrap();
        assert_eq!(Desk::read(&again), Some(expected));

        let done = BTreeSet::read(r#"{"1-1":true,"1-2":false,"2-3":true}"#).unwrap();
        assert_eq!(done, ["1-1", "2-3"].map(String::from).into());
        let again = serde_json::to_string(&done).unwrap();
        assert_eq!(BTreeSet::read(&again), Some(done));
    }

    #[test]
    fn what_nobody_knows_is_not_taken_for_an_empty_state() {
        for json in ["", "{", "[1]", r#"{"1-1":"yes"}"#] {
            assert_eq!(BTreeSet::<String>::read(json), None, "{json}");
        }
        assert_eq!(Desk::read("{}"), None);
        assert_eq!(Desk::read(&FIRST.replace("N2", "X9")), None);
        assert_eq!(Desk::read(&FIRST.replace("made", "found")), None);
    }
}
