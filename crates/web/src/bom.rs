//! The parts list of a chosen desk with its cost. Counts come from docs/tables.json, which `cargo tool tables` writes from the boards
//! and the model, prices from parts.json. Nothing is counted a second time here.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::text::plain;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cables {
    Made,
    Own,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Options {
    pub desks: u32,
    pub cables: Cables,
    pub ballast: bool,
    pub wifi: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            desks: 1,
            cables: Cables::Made,
            ballast: false,
            wifi: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    Boards,
    Electronics,
    Mechanics,
    Printing,
    Small,
}

impl Group {
    pub const ALL: [Self; 5] = [
        Self::Boards,
        Self::Electronics,
        Self::Mechanics,
        Self::Printing,
        Self::Small,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Boards => "Circuit boards",
            Self::Electronics => "Electronics to solder and plug in",
            Self::Mechanics => "Mechanical parts",
            Self::Printing => "Printing",
            Self::Small => "Cables and small materials",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub group: Group,
    pub part: String,
    pub order: String,
    pub shop: String,
    /// Needed for the desks.
    pub need: u32,
    /// Bought: whole packs.
    pub buy: u32,
    pub unit: String,
    /// PLN net for one, None: nobody looked it up yet.
    pub price: Option<f64>,
}

impl Row {
    pub fn id(&self) -> String {
        format!("{}: {}, {}", self.group.name(), self.part, self.order)
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Block {
    Text(String),
    Grid {
        head: Vec<String>,
        rows: Vec<Vec<String>>,
    },
}

#[derive(Default, Deserialize)]
#[serde(transparent)]
pub struct Tables(pub HashMap<String, Vec<Block>>);

impl Tables {
    /// Rows of the first table with this name, none without it.
    pub fn rows(&self, name: &str) -> &[Vec<String>] {
        let blocks = self.0.get(name).into_iter().flatten();
        let mut grids = blocks.filter_map(|b| match b {
            Block::Grid { rows, .. } => Some(rows.as_slice()),
            Block::Text(_) => None,
        });
        grids.next().unwrap_or_default()
    }
}

/// Five boards of one kind in the offer, prices in USD. An array in parts.json, as [`Priced`], [`Small`] and [`Body`] are:
/// the fields stand in its order.
#[derive(Deserialize)]
pub struct Board {
    pub revision: String,
    /// How many of the five carry parts.
    pub fitted: u32,
    pub bare: f64,
    pub fitting: f64,
}

#[derive(Default, Deserialize)]
pub struct Offer {
    pub date: String,
    pub dhl: f64,
    pub boards: HashMap<String, Board>,
}

impl Offer {
    /// The boards of two desks from JLCPCB, in USD.
    pub fn boards(&self) -> f64 {
        self.boards.values().map(|b| b.bare + b.fitting).sum()
    }
}

/// A mechanical part in a shop.
#[derive(Deserialize)]
pub struct Priced {
    pub order: String,
    pub shop: String,
    /// PLN net for one.
    pub price: Option<f64>,
    /// Pieces in a pack.
    pub pack: u32,
}

/// A cable, a tool or a material.
#[derive(Deserialize)]
pub struct Small {
    pub name: String,
    /// A number with its unit, such as "2 m".
    pub amount: String,
    pub shop: String,
    /// PLN net for one.
    pub price: Option<f64>,
    pub usage: String,
}

/// A body of the 3D model.
#[derive(Deserialize)]
pub struct Body {
    /// How its name starts.
    pub start: String,
    /// The part that is bought for it.
    pub part: String,
}

#[derive(Default, Deserialize)]
pub struct Parts {
    pub seen: String,
    pub mech: HashMap<String, Priced>,
    pub small: Vec<Small>,
    pub bodies: Vec<Body>,
    pub offer: Offer,
}

#[derive(Deserialize)]
pub struct Slice {
    pub part: String,
    pub g: f64,
    pub min: u32,
}

pub type Slices = serde_json::Map<String, serde_json::Value>;

/// What a part is printed of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    BlueCarbon,
    BlackPetg,
    BlackAsa,
}

impl Material {
    const ALL: [Self; 3] = [Self::BlueCarbon, Self::BlackPetg, Self::BlackAsa];

    fn of(part: &str) -> Self {
        if part.starts_with("Frame") {
            Self::BlackAsa
        } else if starts(part, &["Housing", "Side cover", "Control top", "Panel"]) {
            Self::BlueCarbon
        } else {
            Self::BlackPetg
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::BlueCarbon => "PETG-CF, Dusk Blue",
            Self::BlackPetg => "PETG, black",
            Self::BlackAsa => "ASA, black",
        }
    }

    /// How its roll is called in the list of small materials.
    fn roll(self) -> &'static str {
        match self {
            Self::BlueCarbon => "PETG-CF",
            Self::BlackPetg | Self::BlackAsa => self.name(),
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Weight {
    pub material: Material,
    pub grams: f64,
}

/// All prints together.
#[derive(Debug, Default, PartialEq)]
pub struct Printing {
    pub weights: Vec<Weight>,
    pub minutes: u32,
}

pub fn printing(slices: &Slices, o: &Options) -> Printing {
    let mut out = Printing::default();
    for (file, slice) in slices {
        if file.starts_with("test-") || (file.starts_with("optional-") && !o.ballast) {
            continue;
        }
        let Ok(slice) = Slice::deserialize(slice) else {
            continue;
        };
        let pieces = file
            .rsplit_once("-x")
            .and_then(|(_, n)| n.parse().ok())
            .unwrap_or(1);
        let n = pieces * o.desks;
        let material = Material::of(&slice.part);
        let grams = f64::from(n) * slice.g;
        match out.weights.iter_mut().find(|w| w.material == material) {
            Some(sum) => sum.grams += grams,
            None => out.weights.push(Weight { material, grams }),
        }
        out.minutes += n * slice.min;
    }
    out
}

// What one order needs once, however many desks: a tool, a roll or a bottle.
const ONCE: [&str; 9] = [
    "Thread locker",
    "Foam sheet",
    "Closed-cell foam",
    "Cable ties Hell",
    "Grease",
    "Wire 26",
    "Nozzle",
    "Solder",
    "Filament PETG, a little",
];
const OWN_CABLES: [&str; 4] = ["PH housing", "XH housing", "Crimp contact", "Ribbon socket"];

fn starts(text: &str, with: &[&str]) -> bool {
    with.iter().any(|w| text.starts_with(w))
}

/// Every row of the parts list, `usd`: what a dollar costs in PLN.
pub fn rows(tables: &Tables, parts: &Parts, slices: &Slices, usd: f64, o: &Options) -> Vec<Row> {
    let weights = printing(slices, o).weights;
    let electronics = tables.rows("electronics").iter();
    let model = tables.rows("model").iter();
    let small = parts.small.iter();
    board_rows(&parts.offer, usd, o)
        .into_iter()
        .chain(electronics.filter_map(|row| electronics_row(row, o)))
        .chain(model.filter_map(|row| mechanics_row(row, &parts.mech, o)))
        .chain(small.filter_map(|part| small_row(part, &weights, o)))
        .collect()
}

/// The boards and their delivery.
fn board_rows(offer: &Offer, usd: f64, o: &Options) -> [Row; 2] {
    // Five boards of each kind and parts on two of them: the smallest order is enough for two desks.
    let orders = o.desks.div_ceil(2);
    [
        Row {
            group: Group::Boards,
            part: "All five boards with their parts, made for two desks".into(),
            order: format!("gerber/ and assembly/, offer of {}", offer.date),
            shop: "JLCPCB".into(),
            need: orders,
            buy: orders,
            unit: if orders > 1 { "orders" } else { "order" }.into(),
            price: Some(offer.boards() * usd),
        },
        Row {
            group: Group::Boards,
            part: "Delivery of the boards, DHL Express".into(),
            order: String::new(),
            shop: "JLCPCB".into(),
            need: orders,
            buy: orders,
            unit: String::new(),
            price: Some(offer.dhl * usd),
        },
    ]
}

/// None: JLCPCB fits the part, or these cables are bought finished. Also for a row that [`crate::data::check`] refuses.
fn electronics_row(row: &[String], o: &Options) -> Option<Row> {
    let [part, order, _, _, desk, _, fitted, shop, listed, ..] = row else {
        return None;
    };
    // The motor chip is not in the offer: JLCPCB had none.
    let chip = order.starts_with("Analog Devices TMC9660");
    let number = fitted.strip_prefix('C').unwrap_or_default();
    if number.starts_with(|c: char| c.is_ascii_digit()) && !chip {
        return None;
    }
    let cable = starts(part, &OWN_CABLES);
    if cable && o.cables == Cables::Made {
        return None;
    }
    let (order, shop) = if chip {
        ("TMC9660ATB+ (DigiKey), not in the offer", "DigiKey")
    } else {
        (order.as_str(), shop.as_str())
    };
    let need = desk.parse::<u32>().ok()? * o.desks;
    Some(Row {
        group: if cable {
            Group::Small
        } else {
            Group::Electronics
        },
        part: part.clone(),
        order: order.into(),
        shop: shop.into(),
        need,
        buy: need,
        unit: String::new(),
        price: listed.parse().ok().filter(|p| *p != 0.0),
    })
}

/// None: a row that [`crate::data::check`] refuses.
fn mechanics_row(row: &[String], prices: &HashMap<String, Priced>, o: &Options) -> Option<Row> {
    let [part, desk, _, order, shop, ..] = row else {
        return None;
    };
    let priced = prices.get(part);
    // The ballast box takes eight screws and eight inserts, the table counts them.
    let boxed = starts(part, &["M3×10 DIN 7991", "Heat-set insert M3"]);
    let spare = if boxed && !o.ballast { 8 } else { 0 };
    let need = desk.parse::<u32>().ok()?.saturating_sub(spare) * o.desks;
    Some(Row {
        group: Group::Mechanics,
        part: part.clone(),
        order: order.clone(),
        shop: shop.clone(),
        need,
        buy: need.next_multiple_of(priced.map_or(1, |p| p.pack.max(1))),
        unit: String::new(),
        price: priced.and_then(|p| p.price),
    })
}

struct Amount<'a> {
    number: u32,
    unit: &'a str,
}

/// An amount such as "2 m". Without a number it is one.
fn amount(text: &str) -> Amount<'_> {
    let unit = text.trim_start_matches(|c: char| c.is_ascii_digit());
    match text.strip_suffix(unit).unwrap_or_default().parse() {
        Ok(number) => Amount {
            number,
            unit: unit.trim(),
        },
        Err(_) => Amount {
            number: 1,
            unit: "",
        },
    }
}

/// Rolls of a kilogram, with a tenth more for brims, supports and a failed print.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a few rolls"
)]
fn rolls(grams: f64) -> u32 {
    (grams * 1.1 / 1000.0).ceil() as u32
}

/// None: the chosen desk does not need it.
fn small_row(small: &Small, weights: &[Weight], o: &Options) -> Option<Row> {
    let text = small.name.as_str();
    let left_out = match o.cables {
        Cables::Own => text.starts_with("Finished cables"),
        Cables::Made => text.starts_with("Wire 26"),
    };
    if left_out || (text.starts_with("Steel balls") && !o.ballast) {
        return None;
    }
    let filament = text.starts_with("Filament ");
    let material = Material::ALL
        .into_iter()
        .find(|m| filament && text.contains(m.roll()));
    let weight = weights.iter().find(|w| Some(w.material) == material);
    let Amount {
        number: count,
        unit,
    } = amount(&small.amount);
    let need = match weight {
        Some(w) => rolls(w.grams),
        None if starts(text, &ONCE) => count,
        None => count * o.desks,
    };
    let unit = match unit {
        _ if weight.is_some() => "kg",
        "each" => "",
        unit => unit,
    };

    let words = plain(text);
    let (name, rest) = words.split_once(", ").unwrap_or((&words, ""));
    let (part, order) = if text.starts_with("Raspberry Pi Pico") {
        let w = if o.wifi { " W" } else { "" };
        let part = format!("Raspberry Pi Pico 2{w} with headers");
        (part, small.usage.as_str())
    } else if filament || text.starts_with("Cable ties") {
        (words.replacen(", 1 kg", "", 1), small.usage.as_str())
    } else if rest.is_empty() {
        (name.into(), small.usage.as_str())
    } else {
        (name.into(), rest)
    };
    let (shop, price) = match small.price {
        _ if small.shop == "at hand" => (small.shop.as_str(), Some(0.0)),
        None => ("", None),
        price => (small.shop.as_str(), price),
    };
    Some(Row {
        group: if starts(text, &["Filament", "Nozzle"]) {
            Group::Printing
        } else {
            Group::Small
        },
        part,
        order: order.into(),
        shop: shop.into(),
        need,
        buy: need,
        unit: unit.into(),
        price,
    })
}

/// What the reader set for the parts list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Choices {
    /// Rows somebody has at home already.
    pub have: Vec<String>,
    /// Prices typed in, PLN net for one.
    pub prices: HashMap<String, f64>,
    pub vat: bool,
    pub shipping: f64,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            have: Vec::new(),
            prices: HashMap::new(),
            vat: true,
            shipping: 0.0,
        }
    }
}

impl Choices {
    pub fn has(&self, id: &str) -> bool {
        self.have.iter().any(|h| h == id)
    }

    pub fn price(&self, row: &Row) -> Option<f64> {
        self.prices.get(&row.id()).copied().or(row.price)
    }
}

pub const VAT: f64 = 0.23;

#[derive(Debug, Default)]
pub struct Cost {
    pub total: f64,
    /// In the order of [`Group::ALL`].
    pub groups: [f64; 5],
    /// Parts without a price.
    pub open: usize,
}

pub fn cost(list: &[Row], c: &Choices) -> Cost {
    let mut out = Cost::default();
    let factor = if c.vat { 1.0 + VAT } else { 1.0 };
    for row in list.iter().filter(|r| !c.has(&r.id())) {
        match c.price(row) {
            Some(price) => {
                let [boards, electronics, mechanics, printing, small] = &mut out.groups;
                let sum = match row.group {
                    Group::Boards => boards,
                    Group::Electronics => electronics,
                    Group::Mechanics => mechanics,
                    Group::Printing => printing,
                    Group::Small => small,
                };
                *sum += price * f64::from(row.buy) * factor;
            }
            None => out.open += 1,
        }
    }
    out.total = out.groups.iter().sum::<f64>() + c.shipping;
    out
}

/// Money as the site writes it: 1,234.50 PLN.
pub fn pln(n: f64) -> String {
    let cents = format!("{n:.2}");
    let (whole, part) = cents.split_once('.').unwrap_or((&cents, "00"));
    let mut out = String::new();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    format!("{out}.{part} PLN")
}

/// For a spreadsheet.
pub fn csv(list: &[Row], c: &Choices) -> String {
    let mut lines = vec![
        "Group,Part,Order number,Shop,Needed,To buy,Unit,PLN net each,PLN net,At home".to_owned(),
    ];
    lines.extend(list.iter().map(|r| {
        let price = c.price(r);
        [
            r.group.name().into(),
            r.part.clone(),
            r.order.clone(),
            r.shop.clone(),
            r.need.to_string(),
            r.buy.to_string(),
            r.unit.clone(),
            price.map_or(String::new(), |p| format!("{p:.4}")),
            price.map_or(String::new(), |p| format!("{:.2}", p * f64::from(r.buy))),
            if c.has(&r.id()) { "yes" } else { "" }.into(),
        ]
        .map(|v: String| format!("\"{}\"", v.replace('"', "\"\"")))
        .join(",")
    }));
    lines.join("\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{PARTS, SLICES, TABLES};
    use regex_lite::Regex;

    fn list(o: &Options) -> Vec<Row> {
        rows(&TABLES, &PARTS, &SLICES, 4.0, o)
    }

    fn net() -> Choices {
        Choices {
            vat: false,
            ..Default::default()
        }
    }

    /// Numbers out of the sentences that `cargo tool tables` wrote.
    fn said(words: &str) -> Vec<f64> {
        let texts = TABLES.0.values().flatten().filter_map(|b| match b {
            Block::Text(t) => Some(t.as_str()),
            Block::Grid { .. } => None,
        });
        let all = texts.collect::<Vec<_>>().join("\n");
        let found = Regex::new(words).unwrap().captures(&all).expect(words);
        let numbers = found.iter().skip(1).flatten();
        numbers.map(|m| m.as_str().parse().unwrap()).collect()
    }

    #[test]
    fn the_sums_are_those_of_docs_py() {
        let sum = |o: &Options, g: Group| cost(&list(o), &net()).groups[g as usize];
        let near = |a: f64, b: f64| assert!((a - b).abs() < 0.02, "{a} is not {b}");
        let one = Options {
            ballast: true,
            ..Default::default()
        };
        let two = Options { desks: 2, ..one };
        near(
            sum(&Options::default(), Group::Electronics),
            said(r"Together ([\d.]+) PLN net for the parts of one desk")[0],
        );
        near(
            sum(&one, Group::Mechanics),
            said(r"Together ([\d.]+) PLN net for one desk")[0],
        );
        near(
            sum(&two, Group::Mechanics),
            said(r"for one desk and ([\d.]+) PLN for two")[0],
        );
        near(PARTS.offer.boards(), 416.82);
    }

    #[test]
    fn options_change_the_list() {
        let has = |o: &Options, part: &str| list(o).iter().any(|r| r.part.starts_with(part));
        let plain = Options::default();
        let own = Options {
            cables: Cables::Own,
            ..plain
        };
        let ballast = Options {
            ballast: true,
            ..own
        };
        let usb = Options {
            wifi: false,
            ..plain
        };
        assert!(has(&plain, "Finished cables") && !has(&plain, "Crimp contact"));
        assert!(!has(&own, "Finished cables") && has(&own, "Crimp contact"));
        assert!(!has(&own, "Steel balls") && has(&ballast, "Steel balls"));
        assert!(has(&usb, "Raspberry Pi Pico 2 with") && has(&plain, "Raspberry Pi Pico 2 W with"));
        let mut ids: Vec<_> = list(&ballast).iter().map(Row::id).collect();
        let all = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all);
        // One order of boards is enough for two desks, not for three.
        let orders = [1, 2, 3].map(|desks| {
            list(&Options {
                desks,
                ..Default::default()
            })[0]
                .buy
        });
        assert_eq!(orders, [1, 1, 2]);
    }

    #[test]
    fn what_is_at_home_costs_nothing_and_open_prices_are_counted() {
        let all = list(&Options::default());
        let open = cost(&all, &net()).open;
        let row = all.iter().find(|r| r.price.is_none()).unwrap();
        let mut priced = net();
        priced.prices.insert(row.id(), 10.0);
        assert_eq!(cost(&all, &priced).open, open - 1);
        let mut have = net();
        have.have = all.iter().map(Row::id).collect();
        assert_eq!(cost(&all, &have).total, 0.0);
        assert_eq!(csv(&all, &net()).split("\r\n").count(), all.len() + 1);
        assert_eq!(pln(1_234_567.5), "1,234,567.50 PLN");
    }

    #[test]
    fn print_weight_and_time_are_those_of_docs_py() {
        let n = said(r"Together (\d+) g and (\d+) h (\d+) for the desk");
        let Printing { weights, minutes } = printing(&SLICES, &Options::default());
        let total: f64 = weights.iter().map(|w| w.grams).sum();
        assert!((total - n[0]).abs() < 1.0);
        assert_eq!(f64::from(minutes), n[1] * 60.0 + n[2]);
    }
}
