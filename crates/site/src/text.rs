//! The little of Markdown that a cell of a table uses. Whole chapters go through comrak.

use std::sync::LazyLock;

use regex_lite::Regex;

const REPO: &str = "https://github.com/ablasik/cab-bridge/blob/master/";

/// A regular expression of the program. A broken one matches nothing, and [`check`] reports it.
struct Pattern(Result<Regex, regex_lite::Error>);

impl Pattern {
    fn new(source: &str) -> Self {
        Self(Regex::new(source))
    }

    fn regex(&self) -> Option<&Regex> {
        self.0.as_ref().ok()
    }
}

static MARKS: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"\*\*(.+?)\*\*|`([^`]+)`|\[([^\]]+)\]\(([^)]+)\)"));
static LINK: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"\[([^\]]+)\]\([^)]+\)"));

/// Whether the expressions above can be read. The site is not written without this.
pub fn check() -> Result<(), regex_lite::Error> {
    for pattern in [&MARKS, &LINK] {
        pattern.0.as_ref().map_err(Clone::clone)?;
    }
    Ok(())
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marks_of_a_cell_are_read() {
        check().unwrap();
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
