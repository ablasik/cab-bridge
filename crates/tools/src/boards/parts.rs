//! The parts catalogue of JLCPCB on this computer, renewed when it is older than a week (0.5 GB, not in git).
//!
//! The copy leaves some parts out and counts pieces that JLCPCB must order first, so whether a part is in stock is read
//! on its page or in the order, not here.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use regex_lite::Regex;
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, params_from_iter};

use super::fab;
use super::jlc::PartsList;
use super::kicad::Board;
use crate::{Done, Error, run};

const URL: &str = "https://cdfer.github.io/jlcpcb-parts-database/jlcpcb-components.sqlite3";
const WEEK: Duration = Duration::from_hours(168);
/// USD for a kind that needs a feeder of its own.
const FEE: f64 = 3.09;
/// Standard PCBA, the boards with inner layers: for every kind the machine places, from the free list too. Both prices
/// from the quote of 2026-12-27.
const LOAD: f64 = 1.55;
/// Placed by machine by its page at JLCPCB, by hand in the copy.
const MACHINE: &str = "C7471742";

pub fn database() -> PathBuf {
    fab::work().join("jlc-db/parts.sqlite3")
}

struct Found {
    code: i64,
    mpn: String,
    maker: String,
    package: String,
    free: bool,
    stock: i64,
    price: f64,
    description: String,
    process: String,
}

impl Found {
    fn read(r: &Row) -> rusqlite::Result<Self> {
        let price: String = r.get("price")?;
        // "1-9:0.0123,10-99:0.0100"
        let price = price.split_once(':').map_or("", |p| p.1);
        let number = price.split(|c: char| !c.is_ascii_digit() && c != '.');
        let number = number.into_iter().next().unwrap_or_default();
        let kind: Option<String> = r.get("library_type")?;
        Ok(Self {
            code: r.get("lcsc")?,
            mpn: r.get("mfr")?,
            maker: r.get("manufacturer")?,
            package: r.get("package")?,
            free: kind.as_deref() == Some("base")
                || r.get::<_, Option<bool>>("preferred")? == Some(true),
            stock: r.get("stock")?,
            price: number.parse().unwrap_or(0.0),
            description: r.get("description")?,
            process: r
                .get::<_, Option<String>>("assembly_process")?
                .unwrap_or_default(),
        })
    }

    fn line(&self) -> String {
        let maker: String = self.maker.chars().take(22).collect();
        let text: String = self.description.chars().take(90).collect();
        let fee = if self.free { "free" } else { "fee" };
        format!(
            "C{:<10} {:<22} {maker:<22} {:<14} {fee:<5} {:>8} pcs {:8.4} USD  {text}",
            self.code, self.mpn, self.package, self.stock, self.price
        )
    }
}

fn open() -> Result<Connection, Error> {
    let file = database();
    let age = file.metadata().and_then(|m| m.modified()).ok();
    let age = age.and_then(|t| t.elapsed().ok());
    if age.is_none_or(|a| a > WEEK) {
        println!("fetching the catalogue, 0.5 GB");
        std::fs::create_dir_all(file.parent().ok_or("no folder")?)?;
        let new = file.with_extension("new");
        let fetched = run(Command::new("curl")
            .args(["-fL", "--progress-bar", "--connect-timeout", "30"])
            // A line that hangs, not one that is slow.
            .args(["--speed-limit", "1000", "--speed-time", "60", "-o"])
            .arg(&new)
            .arg(URL));
        match fetched {
            Ok(()) => std::fs::rename(&new, &file)?,
            Err(e) if file.exists() => println!("not renewed, the old one is used: {e}"),
            Err(e) => return Err(format!("no catalogue: {e}").into()),
        }
    }
    Ok(Connection::open_with_flags(
        file,
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?)
}

/// Every word in the name, package or description. The index inside the file is empty, so the table is read.
fn find(db: &Connection, words: &[&str], most: usize) -> Result<Vec<Found>, Error> {
    let one = "(mfr || ' ' || package || ' ' || description || ' C' || lcsc) LIKE ?";
    let all = vec![one; words.len()].join(" AND ");
    let mut query = db.prepare(&format!("SELECT * FROM jlc_components WHERE {all}"))?;
    let like = params_from_iter(words.iter().map(|w| format!("%{w}%")));
    let mut found = query
        .query_map(like, Found::read)?
        .collect::<Result<Vec<_>, _>>()?;
    found.sort_by_key(|f| (!f.free, -f.stock));
    found.truncate(most);
    Ok(found)
}

pub fn search(words: &[String]) -> Done {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let found = find(&open()?, &words, 20)?;
    if found.is_empty() {
        println!("nothing found");
    }
    for part in found {
        println!("{}", part.line());
    }
    Ok(())
}

/// The order number without its C, as the catalogue has it.
pub fn number(code: &str) -> Result<i64, Error> {
    let digits = code.get(1..).ok_or("an empty order number")?;
    Ok(digits.parse()?)
}

/// Every part of these parts lists: does it cost the feeder fee, and is there a free one of the same value.
pub fn fees(lists: &[PartsList]) -> Done {
    let db = open()?;
    let mut query = db.prepare("SELECT * FROM jlc_components WHERE lcsc = ?")?;
    let value = Regex::new(r"(?:^|[^\d.])([\d.]+(?:uF|nF|pF|k?Ω|MΩ))")?;
    let (mut lost, mut total) = (vec![], 0.0);
    for PartsList { name, csv: list } in lists {
        let standard = !Board::read(*name)?.inner.is_empty();
        let mut fee = vec![];
        for line in csv::Reader::from_reader(&list[..]).records() {
            let line = line?;
            let (Some(mpn), Some(code)) = (line.get(0), line.get(3)) else {
                return Err(format!("{name}: a row of the parts list has four cells").into());
            };
            let mpn = mpn.to_owned();
            let found = query.query_row([number(code)?], Found::read).optional()?;
            let Some(part) = found else {
                lost.push(format!(
                    "{name} {mpn} https://jlcpcb.com/parts/componentSearch?searchTxt={code}"
                ));
                fee.push(mpn);
                continue;
            };
            let machine = code == MACHINE;
            if standard {
                if part.process != "THT" || machine {
                    fee.push(mpn);
                }
            } else if !part.free && (part.process == "SMT" || machine) {
                // Legs through the board are soldered by hand, without a feeder.
                let sizes = ["0402", "0603", "0805", "1206", "1210"];
                let value = value.captures(&part.description).map(|c| c[1].to_owned());
                if let (Some(v), true) = (value, sizes.contains(&part.package.as_str())) {
                    let same = find(&db, &[&part.package, &v], 5)?;
                    let same = same.iter().filter(|f| f.free).take(3);
                    let same: Vec<_> = same.map(|f| format!("C{} {}", f.code, f.mpn)).collect();
                    if !same.is_empty() {
                        println!(
                            "  {name}: {mpn} costs the fee, without it: {}",
                            same.join(", ")
                        );
                    }
                }
                fee.push(mpn);
            }
        }
        let cost = fee.len() as f64 * if standard { LOAD } else { FEE };
        total += cost;
        let what = if standard {
            "every kind placed by machine".into()
        } else {
            fee.join(", ")
        };
        println!(
            "{name:<7} {:>2} kinds with fee, {cost:6.2} USD: {what}",
            fee.len()
        );
    }
    println!("fees of all boards {total:.2} USD");
    if lost.is_empty() {
        println!("all parts are in the copy");
    } else {
        let lost = lost.join("\n  ");
        println!("not in the copy, counted with the fee, look at the page:\n  {lost}");
    }
    Ok(())
}
