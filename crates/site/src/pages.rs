//! The pages of the site.

use std::collections::BTreeMap;

use dragon_bridge_web::bom::{Choices, Options, cost, pln, printing, rows};
use dragon_bridge_web::data::{GITHUB, PARTS, SLICES, TABLES, USD, figure, safety};
use dragon_bridge_web::steps;
use maud::{DOCTYPE, Html, html};

use crate::Error;
use crate::documents::{self, line};

/// A link in the head of every page.
struct Entry {
    file: &'static str,
    name: &'static str,
}

const MENU: [Entry; 4] = [
    Entry {
        file: "index.html",
        name: "The desk",
    },
    Entry {
        file: "guide.html",
        name: "Build guide",
    },
    Entry {
        file: "configure.html",
        name: "Configurator",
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

/// The logo: the same files as in the app.
fn brand() -> Html {
    const MARK: &str = include_str!("../../app/assets/mark.svg");
    const WORD: &str = include_str!("../../app/assets/wordmark.svg");
    // The colour in both files that stands for the one of the place.
    let drawn = |svg: &str, colour| Html::from_already_escaped(svg.replace("#000001", colour));
    html! {
        span.mark aria-hidden="true" { (drawn(MARK, "#3d3f44")) }
        span.word role="img" aria-label="CabBridge" { (drawn(WORD, "#fff")) }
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
            "DragonBridge".to_owned()
        } else {
            format!("{title} – DragonBridge")
        };
        html! {
            (DOCTYPE)
            html lang="en" {
                head {
                    meta charset="utf-8";
                    meta name="viewport" content="width=device-width, initial-scale=1";
                    title { (title) }
                    meta name="description" content="An open, 3D-printable control desk for SimRail: build guide in 3D, configurator with parts list and costs, documentation.";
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
                    @if *page != "guide.html" {
                        footer {
                            p {
                                "© Andrzej Błasik. An independent project without any connection to the makers of the \
                                 vehicles or of SimRail. "
                                a href={ (root) "licences.html" } { "Licences" }
                            }
                        }
                    }
                }
            }
        }
        .into_string()
    }
}

/// A page that crates/web fills. Both files carry the version, so that they fit each other.
fn live(id: &str, version: &str) -> Html {
    let start = format!(
        "const failed = () => {{ document.querySelector('p.wait')?.setAttribute('hidden', ''); \
         document.getElementById('failed').hidden = false }}\n\
         import('./web.js?v={version}').then((web) => \
         web.default({{ module_or_path: './web_bg.wasm?v={version}' }})).catch((e) => {{ console.error(e); failed() }})"
    );
    html! {
        main id=(id) data-version=(version) {
            p.wait { "Loading" }
            p.wait #failed hidden {
                "This page did not load. Try again, or read "
                a href="documents/2-build.html" { "Build" } " and "
                a href="documents/3-parts.html" { "Parts" } "."
            }
            noscript {
                p.wait {
                    "This page needs JavaScript and WebAssembly. All steps and parts are also in "
                    a href="documents/2-build.html" { "Build" } " and "
                    a href="documents/3-parts.html" { "Parts" } "."
                }
            }
        }
        script type="module" { (Html::from_already_escaped(start)) }
    }
}

/// A line of "The desk in figures".
struct Fact {
    name: &'static str,
    value: String,
}

fn fact(name: &'static str) -> Result<Fact, Error> {
    let value = figure(name).ok_or_else(|| format!("no figure {name} in the first chapter"))?;
    Ok(Fact { name, value })
}

fn home() -> Result<Html, Error> {
    let facts: Vec<_> = FACTS.into_iter().map(fact).collect::<Result<_, _>>()?;
    let safety = safety().ok_or("no section Safety in the first chapter")?;
    let options = Options::default();
    let list = rows(&TABLES, &PARTS, &SLICES, USD, &options);
    let total = pln(cost(&list, &Choices::default()).total.round()).replace(".00", "");
    let hours = (f64::from(printing(&SLICES, &options).minutes) / 60.0).round();
    let steps: usize = steps::CHAPTERS.iter().map(|c| c.steps.len()).sum();
    Ok(html! {
        main {
            section.hero {
                div {
                    h1 { "Drive SimRail with real levers, buttons and lamps" }
                    p {
                        "DragonBridge is an open control desk you print and build yourself. The game gets the position \
                         of the lever, the desk gets the lamps and pressures of the train back."
                    }
                    p.links {
                        a.button.main href="guide.html" { "See how it is built" }
                        a.button href="configure.html" { "Choose yours and its cost" }
                    }
                }
                img src="hero.webp" width="1500" height="1050" alt="Blue control desk with a T-shaped drive lever, a display, twelve buttons and a brake lever with a ball grip";
            }
            section.status {
                h2 { "Nobody has built this desk yet" }
                p {
                    "It is checked on the computer only. Print the test pieces and one lever before you order boards \
                     and parts for the whole desk. "
                    a href="documents/1-desk.html#not-tested-yet" { "What is not tested" }
                }
            }
            section.band.three {
                div {
                    strong { (steps) }
                    h3 { "steps in 3D" }
                    p { "Every part flies to its place. Turn the desk, look inside, tick off what is done." }
                    a href="guide.html" { "Open the guide" }
                }
                div {
                    strong { (total) }
                    h3 { "for the parts priced so far" }
                    p { "With VAT and the delivery of the boards, without other shipping and the parts that have no price yet. The list says which." }
                    a href="configure.html" { "Open the parts list" }
                }
                div {
                    strong { (hours) " h" }
                    h3 { "of printing" }
                    p { "On a printer with a bed of 256 mm. The files are STEP, turned as they lie on the bed." }
                    a href={ (GITHUB) "/tree/master/hardware/platform/print" } { "Open the print files" }
                }
            }
            section.band.facts {
                h2 { "The desk in figures" }
                dl { @for f in facts { div { dt { (f.name) } dd { (f.value) } } } }
            }
            section.band.safety {
                h2 { "Safety" }
                ul { @for rule in safety { li { (line(&rule, "")) } } }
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

/// The notices of what the browser gets. Written by `cargo tool licenses`.
fn licences() -> Result<Html, Error> {
    let list = include_str!("../assets/licenses.json");
    let list: serde_json::Value = serde_json::from_str(list)?;
    let missing = |what: &str| Error::from(format!("licenses.json has no {what}"));
    let text = |v: &serde_json::Value, key: &str| {
        let found = v.get(key).and_then(serde_json::Value::as_str);
        found.map(str::to_owned).ok_or_else(|| missing(key))
    };
    let entries = list.get("entries").and_then(serde_json::Value::as_array);
    let entries = entries.ok_or_else(|| missing("entries"))?;
    let texts = list.get("texts").ok_or_else(|| missing("texts"))?;
    Ok(html! {
        main.band {
            h1 { "Licences" }
            p {
                "The code of DragonBridge and the hardware have "
                a href="documents/1-desk.html#licences" { "licences of their own" }
                ". The guide and the configurator contain these libraries:"
            }
            @for e in entries {
                details {
                    summary { (text(e, "name")?) " " (text(e, "version")?) " · " (text(e, "license")?) }
                    @for id in e.get("texts").and_then(serde_json::Value::as_array).ok_or_else(|| missing("texts"))? {
                        pre { (text(texts, id.as_str().ok_or_else(|| missing("id of a text"))?)?) }
                    }
                }
            }
        }
    })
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
        page("licences.html", "Licences", &licences()?),
        page("guide.html", "Build guide", &live("guide", version)),
        page(
            "configure.html",
            "Configurator",
            &live("configurator", version),
        ),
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
