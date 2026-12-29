//! The little of Markdown that a step of the guide or a cell of a table uses. Whole chapters go through comrak.

use std::sync::LazyLock;

use regex_lite::Regex;

const REPO: &str = "https://github.com/ablasik/dragon-bridge/blob/master/";

/// An expression of the program. A broken one fits nothing, and [`crate::data::check`] tells of it.
#[derive(Clone, Debug)]
pub struct Pattern(Result<Regex, regex_lite::Error>);

impl Pattern {
    pub fn new(source: &str) -> Self {
        Self(Regex::new(source))
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.regex().is_some_and(|r| r.is_match(text))
    }

    /// # Errors
    ///
    /// Fails when the pattern is no regular expression.
    pub fn check(&self) -> Result<(), regex_lite::Error> {
        self.0.as_ref().map(drop).map_err(Clone::clone)
    }

    fn regex(&self) -> Option<&Regex> {
        self.0.as_ref().ok()
    }
}

pub(crate) static MARKS: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"\*\*(.+?)\*\*|`([^`]+)`|\[([^\]]+)\]\(([^)]+)\)"));
pub(crate) static LINK: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"\[([^\]]+)\]\([^)]+\)"));

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inline {
    Plain(String),
    Strong(String),
    Code(String),
    Link { text: String, href: String },
}

/// Where a link of a chapter in docs/ leads: to a page of this site, or to a file on GitHub. `root` is the way from the
/// page to the root of the site.
pub fn address(href: &str, root: &str) -> String {
    if ["https:", "http:", "mailto:", "#"]
        .iter()
        .any(|s| href.starts_with(s))
    {
        return href.into();
    }
    let (file, place) = href
        .split_once('#')
        .map_or((href, String::new()), |(f, p)| (f, format!("#{p}")));
    if let Some(page) = file.strip_suffix(".mdx").filter(|p| !p.contains('/')) {
        return format!("{root}documents/{page}.html{place}");
    }
    let path = match file.strip_prefix("../") {
        Some(outside) => outside.into(),
        None => format!("docs/{file}"),
    };
    format!("{REPO}{path}{place}")
}

pub fn inline(text: &str, root: &str) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut last = 0;
    for m in MARKS.regex().iter().flat_map(|r| r.captures_iter(text)) {
        let Some(whole) = m.get(0) else { continue };
        if whole.start() > last {
            out.push(Inline::Plain(
                text.get(last..whole.start()).unwrap_or_default().into(),
            ));
        }
        last = whole.end();
        out.push(if let Some(strong) = m.get(1) {
            Inline::Strong(plain(strong.as_str()))
        } else if let Some(code) = m.get(2) {
            Inline::Code(code.as_str().into())
        } else {
            Inline::Link {
                text: plain(&m[3]),
                href: address(&m[4], root),
            }
        });
    }
    if last < text.len() {
        out.push(Inline::Plain(text.get(last..).unwrap_or_default().into()));
    }
    out
}

/// The words without their marks.
pub fn plain(text: &str) -> String {
    let text = match LINK.regex() {
        Some(link) => link.replace_all(text, "$1"),
        None => text.into(),
    };
    text.replace("**", "").replace('`', "")
}

#[derive(Default)]
pub struct Section {
    pub title: String,
    pub intro: Vec<String>,
    pub steps: Vec<String>,
}

/// The chapters of a document, each with its numbered steps. Lines below a step belong to it.
pub fn sections(markdown: &str) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    for raw in markdown.lines() {
        if let Some(title) = raw.strip_prefix("## ") {
            out.push(Section {
                title: title.into(),
                ..Default::default()
            });
            continue;
        }
        let line = raw.trim();
        let Some(section) = out.last_mut() else {
            continue;
        };
        if line.is_empty() || line.starts_with(['<', '|']) {
            continue;
        }
        let step = raw
            .split_once(". ")
            .filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        if let Some((_, text)) = step {
            section.steps.push(text.into());
        } else if let Some(last) = section.steps.last_mut() {
            // A line that ends inside a sentence goes on in the next one.
            let ended = last.trim_end_matches('*').ends_with(['.', ':']);
            last.push(if ended { '\n' } else { ' ' });
            last.push_str(line);
        } else {
            let line = line.strip_prefix("- ").unwrap_or(line);
            section.intro.push(line.into());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marks_of_a_step_are_read() {
        assert_eq!(
            inline("a **b** `c`", ""),
            [
                Inline::Plain("a ".into()),
                Inline::Strong("b".into()),
                Inline::Plain(" ".into()),
                Inline::Code("c".into())
            ]
        );
        assert!(address("../LICENSE", "").ends_with("blob/master/LICENSE"));
        assert_eq!(address("#a", "../"), "#a");
        assert_eq!(
            address("2-build.mdx#cables", "../"),
            "../documents/2-build.html#cables"
        );
    }
}
