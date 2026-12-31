//! The pages of the site.

use std::collections::BTreeMap;

use cab_bridge_brand::{MARK, WORDMARK};
use maud::{DOCTYPE, Html, html};

use crate::Error;
use crate::documents::{self, line};
use crate::text::plain;

const GITHUB: &str = "https://github.com/ablasik/cab-bridge";
const DESK: &str = include_str!("../../../docs/1-desk.mdx");

/// A link in the header of every page.
struct Entry {
    file: &'static str,
    name: &'static str,
}

const MENU: [Entry; 2] = [
    Entry {
        file: "index.html",
        name: "The desk",
    },
    Entry {
        file: "documents/1-desk.html",
        name: "Documentation",
    },
];

const FACTS: [&str; 8] = [
    "Width × depth × height",
    "Weight",
    "Force at the grip",
    "Feel",
    "Buttons",
    "Knobs",
    "Display",
    "Input",
];

/// The logo, from crates/brand.
fn brand() -> Html {
    let svg = |svg: &str| Html::from_already_escaped(svg.to_owned());
    html! {
        span.mark aria-hidden="true" { (svg(MARK)) }
        span.word role="img" aria-label="CabBridge" { (svg(WORDMARK)) }
    }
}

/// What stands round the content of a page.
struct Frame<'a> {
    title: &'a str,
    /// Its place in the menu.
    page: &'a str,
    /// The way from the page to the root of the site.
    root: &'a str,
    version: &'a str,
}

impl Frame<'_> {
    fn around(&self, content: &Html) -> String {
        let Self {
            title,
            page,
            root,
            version,
        } = self;
        let title = if title.is_empty() {
            "CabBridge".to_owned()
        } else {
            format!("{title} – CabBridge")
        };
        html! {
            (DOCTYPE)
            html lang="en" {
                head {
                    meta charset="utf-8";
                    meta name="viewport" content="width=device-width, initial-scale=1";
                    title { (title) }
                    meta name="description" content="An open, 3D-printable control desk for train simulators such as SimRail and MaSzyna: how to build it, parts list, documentation.";
                    link rel="icon" type="image/svg+xml" href={ (root) "favicon.svg" };
                    link rel="stylesheet" href={ (root) "style.css?v=" (version) };
                }
                body {
                    header.top {
                        a.brand href={ (root) "index.html" } { (brand()) }
                        nav aria-label="Pages" {
                            @for Entry { file, name } in MENU {
                                a href={ (root) (file) } aria-current=[(file == *page).then_some("page")] { (name) }
                            }
                            a href=(GITHUB) { "GitHub" }
                        }
                    }
                    (content)
                    footer {
                        p {
                            "© Andrzej Błasik. An independent project without any connection to the makers of the \
                             vehicles or games. "
                            a href={ (root) "licences.html" } { "Licences" }
                        }
                    }
                }
            }
        }
        .into_string()
    }
}

/// A line of "The desk in figures".
struct Fact {
    name: &'static str,
    value: String,
}

/// A value out of the tables "In figures".
fn figure(name: &str) -> Option<String> {
    let row = DESK
        .lines()
        .find(|l| l.starts_with(&format!("| {name} ")))?;
    Some(plain(row.split('|').nth(2)?.trim()))
}

/// The rules of the section "Safety".
fn safety() -> Vec<&'static str> {
    let section = DESK.lines().skip_while(|l| *l != "## Safety").skip(1);
    let section = section.take_while(|l| !l.starts_with("## "));
    section.filter_map(|l| l.strip_prefix("- ")).collect()
}

fn fact(name: &'static str) -> Result<Fact, Error> {
    let value = figure(name).ok_or_else(|| format!("no figure {name} in the first chapter"))?;
    Ok(Fact { name, value })
}

fn home() -> Result<Html, Error> {
    let facts: Vec<_> = FACTS.into_iter().map(fact).collect::<Result<_, _>>()?;
    let safety = safety();
    if safety.is_empty() {
        return Err("no rules of safety in the first chapter".into());
    }
    Ok(html! {
        main {
            section.hero {
                img src="night.webp" width="2880" height="1440" alt="Control desk in a dark cab: a T-shaped drive lever in front, a lit display, buttons with glowing rings and a brake lever with a ball grip";
                h1 { "Drive train simulators with real levers, buttons and lamps" }
                div {
                    p {
                        "CabBridge is an open control desk for SimRail and MaSzyna that you print and build yourself. The game gets the position \
                         of the lever, the desk gets the lamps and pressures of the train back."
                    }
                    p.links {
                        a.button.main href="documents/2-build.html" { "See how it is built" }
                        a.button href="documents/3-parts.html" { "See the parts" }
                    }
                }
            }
            section.status {
                h2 { "Nobody has built this desk yet" }
                p {
                    "It is checked on the computer only. Print the test pieces and one lever before you order boards \
                     and parts for the whole desk. "
                    a href="documents/1-desk.html#not-tested-yet" { "What is not tested" }
                }
            }
            section.band.facts {
                h2 { "The desk in figures" }
                dl { @for f in facts { div { dt { (f.name) } dd { (f.value) } } } }
            }
            section.band.safety {
                h2 { "Safety" }
                ul { @for rule in safety { li { (line(rule, "")) } } }
            }
        }
    })
}

fn chapter(now: &documents::Chapter) -> Result<Html, Error> {
    let text = now.text()?;
    Ok(html! {
        main.documents {
            nav aria-label="Chapters" {
                ol {
                    @for c in &documents::CHAPTERS {
                        li {
                            @if c.id == now.id {
                                a href={ "../documents/" (c.id) ".html" } aria-current="page" { (c.name) }
                                ul { @for h in &text.headings {
                                    li { a href={ "#" (h.anchor) } { (h.words) } }
                                } }
                            } @else {
                                a href={ "../documents/" (c.id) ".html" } { (c.name) small { (c.about) } }
                            }
                        }
                    }
                }
            }
            article { (text.html) }
        }
    })
}

/// The licences page. The font is the one thing on the site that is not ours.
fn licences() -> Html {
    html! {
        main.band {
            h1 { "Licences" }
            p {
                "The code of CabBridge and the hardware have "
                a href="documents/1-desk.html#licences" { "licences of their own" }
                ". The letters of this site are IBM Plex Sans:"
            }
            pre { (include_str!("../../ui/fonts/OFL-Plex-Sans.txt")) }
        }
    }
}

/// The HTML of every page by its file.
pub fn all(version: &str) -> Result<BTreeMap<String, String>, Error> {
    let page = |page: &str, title: &str, content: &Html| {
        let frame = Frame {
            title,
            page,
            root: "",
            version,
        };
        (page.to_owned(), frame.around(content))
    };
    let single = [
        page("index.html", "", &home()?),
        page("licences.html", "Licences", &licences()),
    ];
    let chapters = documents::CHAPTERS.iter().map(|c| {
        let frame = Frame {
            title: c.name,
            page: "documents/1-desk.html",
            root: "../",
            version,
        };
        let html = frame.around(&chapter(c)?);
        Ok((format!("documents/{}.html", c.id), html))
    });
    single.into_iter().map(Ok).chain(chapters).collect()
}
