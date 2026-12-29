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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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

#[derive(Deserialize)]
#[serde(transparent)]
pub struct Tables(pub HashMap<String, Vec<Block>>);

impl Tables {
    /// Rows of the first table with this name.
    pub fn rows(&self, name: &str) -> &[Vec<String>] {
        let grid = self.0[name].iter().find_map(|b| match b {
            Block::Grid { rows, .. } => Some(rows),
            Block::Text(_) => None,
        });
        grid.unwrap_or_else(|| panic!("no table {name}"))
    }
}

/// Name, revision and prices in USD of a board.
#[derive(Deserialize)]
pub struct Board(pub String, pub u32, pub f64, pub f64);

#[derive(Deserialize)]
pub struct Offer {
    pub date: String,
    pub dhl: f64,
    pub boards: HashMap<String, Board>,
}

impl Offer {
    /// The boards of two desks from JLCPCB, in USD.
    pub fn boards(&self) -> f64 {
        self.boards.values().map(|b| b.2 + b.3).sum()
    }
}

#[derive(Deserialize)]
pub struct Parts {
    pub seen: String,
    /// Order number, shop, price, pieces in a pack.
    pub mech: HashMap<String, (String, String, Option<f64>, u32)>,
    /// Name, amount, shop, price, use.
    pub small: Vec<(String, String, String, Option<f64>, String)>,
    /// How a body of the model starts, and what is bought for it.
    pub bodies: Vec<(String, String)>,
    pub offer: Offer,
}

#[derive(Deserialize)]
pub struct Slice {
    pub part: String,
    pub g: f64,
    pub min: u32,
}

pub type Slices = serde_json::Map<String, serde_json::Value>;

fn material(part: &str) -> &'static str {
    let blue = ["Housing", "Side cover", "Control top", "Panel"];
    if part.starts_with("Frame") {
        "ASA, black"
    } else if blue.iter().any(|p| part.starts_with(p)) {
        "PETG-CF, Dusk Blue"
    } else {
        "PETG, black"
    }
}

/// Weight by material, in grams, and time of all prints, in minutes.
#[derive(Debug, Default, PartialEq)]
pub struct Printing {
    pub grams: Vec<(&'static str, f64)>,
    pub minutes: u32,
}

pub fn printing(slices: &Slices, o: &Options) -> Printing {
    let mut out = Printing::default();
    for (file, slice) in slices {
        if file.starts_with("test-") || (file.starts_with("optional-") && !o.ballast) {
            continue;
        }
        let slice = Slice::deserialize(slice).expect("a print of slice.json");
        let pieces = file
            .rsplit_once("-x")
            .and_then(|(_, n)| n.parse().ok())
            .unwrap_or(1);
        let n = pieces * o.desks;
        let m = material(&slice.part);
        let grams = f64::from(n) * slice.g;
        match out.grams.iter_mut().find(|(name, _)| *name == m) {
            Some((_, sum)) => *sum += grams,
            None => out.grams.push((m, grams)),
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

pub fn rows(tables: &Tables, parts: &Parts, slices: &Slices, usd: f64, o: &Options) -> Vec<Row> {
    let mut out = Vec::new();
    let offer = &parts.offer;
    // Five boards of each kind and parts on two of them: the smallest order is enough for two desks.
    let orders = o.desks.div_ceil(2);
    out.push(Row {
        group: Group::Boards,
        part: "All five boards with their parts, made for two desks".into(),
        order: format!("gerber/ and assembly/, offer of {}", offer.date),
        shop: "JLCPCB".into(),
        need: orders,
        buy: orders,
        unit: if orders > 1 { "orders" } else { "order" }.into(),
        price: Some(offer.boards() * usd),
    });
    out.push(Row {
        group: Group::Boards,
        part: "Delivery of the boards, DHL Express".into(),
        order: String::new(),
        shop: "JLCPCB".into(),
        need: orders,
        buy: orders,
        unit: String::new(),
        price: Some(offer.dhl * usd),
    });
    for row in tables.rows("electronics") {
        let [part, order, _, _, desk, _, fitted, shop, listed, ..] = row.as_slice() else {
            panic!("a short row of electronics")
        };
        // The motor chip is not in the offer: JLCPCB had none.
        let chip = order.starts_with("Analog Devices TMC9660");
        let number = fitted.strip_prefix('C').unwrap_or_default();
        if number.starts_with(|c: char| c.is_ascii_digit()) && !chip {
            continue;
        }
        let cable = starts(part, &OWN_CABLES);
        if cable && o.cables == Cables::Made {
            continue;
        }
        let need = desk.parse::<u32>().expect("a count") * o.desks;
        out.push(Row {
            group: if cable {
                Group::Small
            } else {
                Group::Electronics
            },
            part: part.clone(),
            order: if chip {
                "TMC9660ATB+ (DigiKey), not in the offer".into()
            } else {
                order.clone()
            },
            shop: if chip { "DigiKey".into() } else { shop.clone() },
            need,
            buy: need,
            unit: String::new(),
            price: listed.parse().ok().filter(|p| *p != 0.0),
        });
    }
    for row in tables.rows("model") {
        let [part, desk, _, order, shop, ..] = row.as_slice() else {
            panic!("a short row of the model")
        };
        let (price, pack) = parts.mech.get(part).map_or((None, 1), |m| (m.2, m.3));
        // The ballast box takes eight screws and eight inserts, the table counts them.
        let boxed = starts(part, &["M3×10 DIN 7991", "Heat-set insert M3"]);
        let spare = if boxed && !o.ballast { 8 } else { 0 };
        let need = (desk.parse::<u32>().expect("a count") - spare) * o.desks;
        out.push(Row {
            group: Group::Mechanics,
            part: part.clone(),
            order: order.clone(),
            shop: shop.clone(),
            need,
            buy: need.max(pack),
            unit: String::new(),
            price,
        });
    }
    let grams = printing(slices, o).grams;
    for (text, amount, shop, price, usage) in &parts.small {
        if (text.starts_with("Finished cables") && o.cables == Cables::Own)
            || (text.starts_with("Wire 26") && o.cables == Cables::Made)
            || (text.starts_with("Steel balls") && !o.ballast)
        {
            continue;
        }
        let filament = text.starts_with("Filament ");
        let roll = ["PETG-CF", "PETG, black", "ASA, black"]
            .into_iter()
            .find(|m| filament && text.contains(m));
        let kilos = roll.and_then(|m| grams.iter().find(|(name, _)| name.starts_with(m)));
        let digits = amount.len()
            - amount
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .len();
        let (n, unit) = match amount.split_at(digits) {
            ("", _) => (1, ""),
            (n, unit) => (n.parse().expect("a count"), unit.trim()),
        };
        // A tenth more for brims, supports and a failed print.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a few rolls"
        )]
        let need = match kilos {
            Some((_, g)) => (g * 1.1 / 1000.0).ceil() as u32,
            None if starts(text, &ONCE) => n,
            None => n * o.desks,
        };
        let pico = text.starts_with("Raspberry Pi Pico");
        let whole = filament || text.starts_with("Cable ties");
        let words = plain(text);
        let (name, rest) = words.split_once(", ").unwrap_or((&words, ""));
        let at_hand = shop == "at hand";
        out.push(Row {
            group: if text.starts_with("Filament") || text.starts_with("Nozzle") {
                Group::Printing
            } else {
                Group::Small
            },
            part: if pico {
                let w = if o.wifi { " W" } else { "" };
                format!("Raspberry Pi Pico 2{w} with headers")
            } else if whole {
                words.replacen(", 1 kg", "", 1)
            } else {
                name.into()
            },
            order: if pico || whole || rest.is_empty() {
                usage.clone()
            } else {
                rest.into()
            },
            shop: if price.is_none() && !at_hand {
                String::new()
            } else {
                shop.clone()
            },
            need,
            buy: need,
            unit: match unit {
                _ if kilos.is_some() => "kg",
                "each" => "",
                unit => unit,
            }
            .into(),
            price: if at_hand { Some(0.0) } else { *price },
        });
    }
    out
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
                out.groups[row.group as usize] += price * f64::from(row.buy) * factor;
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
        "Group,Part,Order number,Shop,Needed,To buy,Unit,PLN net each,PLN net,At home".to_string(),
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
        let two = Options {
            desks: 2,
            ..one.clone()
        };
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
            ..plain.clone()
        };
        let ballast = Options {
            ballast: true,
            ..own.clone()
        };
        let usb = Options {
            wifi: false,
            ..plain.clone()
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
        assert_eq!(pln(1234567.5), "1,234,567.50 PLN");
    }

    #[test]
    fn print_weight_and_time_are_those_of_docs_py() {
        let n = said(r"Together (\d+) g and (\d+) h (\d+) for the desk");
        let Printing { grams, minutes } = printing(&SLICES, &Options::default());
        let total: f64 = grams.iter().map(|(_, g)| g).sum();
        assert!((total - n[0]).abs() < 1.0);
        assert_eq!(f64::from(minutes), n[1] * 60.0 + n[2]);
    }
}
