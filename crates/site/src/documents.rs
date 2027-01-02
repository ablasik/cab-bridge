//! The chapters in docs/ as HTML. Beside Markdown they use `<Table name="..." />`, a table out of docs/tables.json.

use std::collections::HashMap;
use std::sync::LazyLock;

use comrak::nodes::{NodeHtmlBlock, NodeValue};
use comrak::{Arena, Options, format_html, parse_document};
use maud::{Html, html};
use regex_lite::Regex;
use serde::Deserialize;

use crate::Error;
use crate::text::{Inline, address, inline};

#[derive(Deserialize)]
#[serde(untagged)]
enum Block {
    Text(String),
    Grid {
        head: Vec<String>,
        rows: Vec<Vec<String>>,
    },
}

type Tables = HashMap<String, Vec<Block>>;

/// docs/tables.json, written by `cargo tool tables`.
static TABLES: LazyLock<serde_json::Result<Tables>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../docs/tables.json")));

pub struct Chapter {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub source: &'static str,
}

macro_rules! chapter {
    ($id:literal, $name:literal, $about:literal) => {
        Chapter {
            id: $id,
            name: $name,
            about: $about,
            source: include_str!(concat!("../../../docs/", $id, ".mdx")),
        }
    };
}

pub const CHAPTERS: [Chapter; 9] = [
    chapter!(
        "1-desk",
        "The desk",
        "Size, power, limits, safety, licences"
    ),
    chapter!(
        "2-build",
        "Build",
        "Printing, cables, first power-up, assembly"
    ),
    chapter!("3-parts", "Parts", "Counts, order numbers, shops"),
    chapter!(
        "4-use",
        "Use and repair",
        "Games, settings, screen, faults, taking it apart"
    ),
    chapter!(
        "5-electronics",
        "Electronics",
        "Every pin, every board, how to order them"
    ),
    chapter!(
        "6-design",
        "Design",
        "Why it is built this way, real levers, CAD"
    ),
    chapter!(
        "7-software",
        "Software",
        "Commands, protocol, adding a game, tests"
    ),
    chapter!(
        "8-simrail",
        "SimRail",
        "Connection, topics, the profiles against the wiki"
    ),
    chapter!(
        "9-maszyna",
        "MaSzyna",
        "Connection, topics, profiles, what was tried"
    ),
];

/// The way from a chapter to the root of the site.
const ROOT: &str = "../";

pub struct Heading {
    pub anchor: String,
    pub words: Html,
}

pub struct Text {
    pub html: Html,
    /// The headings of the second level.
    pub headings: Vec<Heading>,
}

/// A line with its bold words, code and links. `root`: see [`address`].
pub fn line(text: &str, root: &str) -> Html {
    html! {
        @for part in inline(text, root) {
            @match part {
                Inline::Plain(t) => (t),
                Inline::Strong(t) => strong { (t) },
                Inline::Code(t) => code { (t) },
                Inline::Link { text, href } => a href=(href) { (text) },
            }
        }
    }
}

fn table(name: &str) -> Result<Html, Error> {
    let tables = TABLES.as_ref().map_err(ToString::to_string)?;
    let blocks = tables.get(name);
    let blocks = blocks.ok_or_else(|| format!("no table {name} in docs/tables.json"))?;
    Ok(html! {
        @for block in blocks {
            @match block {
                Block::Text(text) => p { (line(text, ROOT)) },
                Block::Grid { head, rows } => div.table {
                    table {
                        thead { tr { @for cell in head { th { (cell) } } } }
                        tbody {
                            @for row in rows {
                                tr { @for cell in row { td { (line(cell, ROOT)) } } }
                            }
                        }
                    }
                }
            }
        }
    })
}

impl Chapter {
    pub fn text(&self) -> Result<Text, Error> {
        let tables = Regex::new(r#"^<Table name="(\w+)" />\s*$"#)?;
        // comrak puts the anchor into an empty link beside the words, a heading can carry it itself.
        let heading = Regex::new(r#"<h([1-6])><a [^>]*id="([^"]*)"[^>]*></a>(.*?)</h[1-6]>"#)?;
        let tag = Regex::new("<[^>]+>")?;

        let mut options = Options::default();
        options.extension.table = true;
        options.extension.autolink = true;
        options.extension.strikethrough = true;
        options.extension.tasklist = true;
        options.extension.header_id_prefix = Some(String::new());
        // The chapters are ours, and the tables go in as HTML.
        options.render.r#unsafe = true;

        let arena = Arena::new();
        let root = parse_document(&arena, self.source, &options);
        for node in root.descendants() {
            let value = &mut node.data_mut().value;
            if let NodeValue::Link(link) = value {
                link.url = address(&link.url, ROOT);
            } else if let NodeValue::HtmlBlock(block) = value {
                let found = tables.captures(&block.literal);
                let name = found.ok_or_else(|| {
                    format!(
                        "{}: only <Table name=\"...\" /> is known, not {}",
                        self.id, block.literal
                    )
                })?;
                *block = NodeHtmlBlock::new(table(&name[1])?.into_string());
            }
        }
        let mut html = String::new();
        format_html(root, &options, &mut html)?;
        let html = heading.replace_all(&html, r#"<h$1 id="$2">$3</h$1>"#);
        // A table wider than the page scrolls by itself. Those of tables.json have their frame already.
        let html = html
            .replace("<table>\n", "<div class=\"table\"><table>\n")
            .replace("</table>\n", "</table></div>\n");
        let titles = Regex::new(r#"<h2 id="([^"]*)">(.*?)</h2>"#)?;
        let headings = titles
            .captures_iter(&html)
            .map(|m| Heading {
                anchor: m[1].to_string(),
                words: Html::from_already_escaped(tag.replace_all(&m[2], "").into_owned()),
            })
            .collect();
        Ok(Text {
            html: Html::from_already_escaped(html),
            headings,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;
    use std::process::Command;

    use super::*;
    use crate::ROOT as REPOSITORY;

    #[test]
    fn every_link_of_the_site_leads_somewhere() {
        let pages = crate::pages::all("1").unwrap();
        let assets = crate::assets().unwrap();
        let link = Regex::new(r#"(?:href|src)="([^"]*)""#).unwrap();
        let mut wrong = Vec::new();
        for (page, html) in &pages {
            for m in link.captures_iter(html) {
                let href = &m[1];
                let on_github = href
                    .strip_prefix("https://github.com/ablasik/cab-bridge/")
                    .and_then(|r| {
                        r.strip_prefix("blob/master/")
                            .or_else(|| r.strip_prefix("tree/master/"))
                    });
                let good = if let Some(file) = on_github {
                    let file = file.split('#').next().unwrap_or(file).replace("%20", " ");
                    Path::new(REPOSITORY).join(file).exists()
                } else if href.contains(':') {
                    true
                } else {
                    let (path, place) = href.split_once('#').unwrap_or((href, ""));
                    let path = path.split('?').next().unwrap_or(path);
                    let target = match path.strip_prefix("../") {
                        Some(rest) => rest,
                        None if path.is_empty() => page,
                        None => path,
                    };
                    assets.contains_key(target)
                        || pages.get(target).is_some_and(|to| {
                            place.is_empty() || to.contains(&format!("id=\"{place}\""))
                        })
                };
                if !good {
                    wrong.push(format!("{page}: {href}"));
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    }

    /// The Markdown files outside of the chapters. GitHub finds those in `.github` only by these names.
    const OTHERS: [&str; 6] = [
        "README.md",
        "AGENTS.md",
        ".github/CODE_OF_CONDUCT.md",
        ".github/CONTRIBUTING.md",
        ".github/SECURITY.md",
        ".github/pull_request_template.md",
    ];

    #[test]
    fn every_link_outside_of_the_chapters_leads_somewhere() {
        let link = Regex::new(r"\]\(([^)\s]+)\)").unwrap();
        let read = |f: &str| std::fs::read_to_string(Path::new(REPOSITORY).join(f)).unwrap();
        let texts = OTHERS.map(|f| (f, read(f)));
        let links = texts
            .iter()
            .flat_map(|(from, text)| link.captures_iter(text).map(move |m| (*from, m)));
        for (from, m) in links {
            let (file, place) = m[1].split_once('#').unwrap_or((&m[1], ""));
            if m[1].contains(':') || file.is_empty() {
                continue;
            }
            let file = match (from.strip_prefix(".github/"), file.strip_prefix("../")) {
                (Some(_), Some(root)) => root.to_owned(),
                (Some(_), None) => format!(".github/{file}"),
                (None, _) => file.to_owned(),
            };
            assert!(Path::new(REPOSITORY).join(&file).exists(), "{}", &m[1]);
            let chapter = CHAPTERS
                .iter()
                .find(|c| file == format!("docs/{}.mdx", c.id));
            if let Some(chapter) = chapter.filter(|_| !place.is_empty()) {
                let html = chapter.text().unwrap().html.into_string();
                assert!(html.contains(&format!("id=\"{place}\"")), "{}", &m[1]);
            }
        }
    }

    #[test]
    fn every_table_is_shown() {
        let all: String = CHAPTERS.iter().map(|c| c.source).collect();
        let tables = TABLES.as_ref().unwrap();
        let left = tables
            .keys()
            .filter(|t| !all.contains(&format!("<Table name=\"{t}\" />")));
        assert_eq!(left.collect::<Vec<_>>(), Vec::<&String>::new());
    }

    #[test]
    fn the_documentation_is_in_docs_only() {
        let files = Command::new("git")
            .current_dir(REPOSITORY)
            .args(["ls-files", "-co", "--exclude-standard", "*.md", "*.mdx"])
            .output()
            .unwrap();
        let known: BTreeSet<_> = CHAPTERS
            .iter()
            .map(|c| format!("docs/{}.mdx", c.id))
            .collect();
        let files = String::from_utf8(files.stdout).unwrap();
        let other = files
            .lines()
            .filter(|f| !OTHERS.contains(f) && !known.contains(*f))
            .filter(|f| Path::new(REPOSITORY).join(f).exists());
        assert_eq!(other.collect::<Vec<_>>(), Vec::<&str>::new());
    }
}
