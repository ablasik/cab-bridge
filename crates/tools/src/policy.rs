//! Which licences may ship without a decision by the owner.

use std::iter::Peekable;

const ALLOWED: [&str; 14] = [
    "0BSD",
    "Apache-2.0",
    "BlueOak-1.0.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "BSL-1.0",
    "CC0-1.0",
    "ISC",
    "MIT",
    "MIT-0",
    "Unicode-3.0",
    "Unlicense",
    "Zlib",
    // Fonts inside a program: the notice goes along, and nobody sells the font by itself.
    "OFL-1.1",
];
const COPYLEFT: [&str; 10] = [
    "GPL",
    "MPL",
    "EPL",
    "CDDL",
    "EUPL",
    "OSL",
    "CC-BY-SA",
    "SSPL",
    "CPL",
    "Sleepycat",
];

/// From the best to the worst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    /// The terms allow the package as it is.
    Fine,
    /// It needs a decision.
    Copyleft,
    /// No SPDX id we know.
    Unknown,
}

/// Some crates still write "MIT/Apache-2.0" or "Apache-2.0 / MIT".
pub fn normalize(expression: &str) -> String {
    let spaced = expression.replace('/', " OR ");
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// OR picks the best term, AND needs all.
pub fn judge(expression: &str) -> Verdict {
    let spaced = normalize(expression)
        .replace('(', " ( ")
        .replace(')', " ) ");
    let mut tokens = spaced.split_whitespace().peekable();
    let verdict = either(&mut tokens);
    if tokens.next().is_some() {
        return Verdict::Unknown;
    }
    verdict
}

fn either<'a>(tokens: &mut Peekable<impl Iterator<Item = &'a str>>) -> Verdict {
    let mut best = both(tokens);
    while tokens.next_if_eq(&"OR").is_some() {
        best = best.min(both(tokens));
    }
    best
}

fn both<'a>(tokens: &mut Peekable<impl Iterator<Item = &'a str>>) -> Verdict {
    let mut worst = term(tokens);
    while tokens.next_if_eq(&"AND").is_some() {
        worst = worst.max(term(tokens));
    }
    worst
}

fn term<'a>(tokens: &mut Peekable<impl Iterator<Item = &'a str>>) -> Verdict {
    match tokens.next() {
        Some("(") => {
            let mut inner: Vec<&str> = Vec::new();
            let mut open = 1;
            for token in tokens.by_ref() {
                open += match token {
                    "(" => 1,
                    ")" => -1,
                    _ => 0,
                };
                if open == 0 {
                    return judge(&inner.join(" "));
                }
                inner.push(token);
            }
            Verdict::Unknown
        }
        None | Some("AND" | "OR" | ")") => Verdict::Unknown,
        Some(_) if tokens.next_if_eq(&"WITH").is_some() => {
            tokens.next();
            Verdict::Unknown
        }
        Some(id) if ALLOWED.contains(&id) => Verdict::Fine,
        Some(id) if COPYLEFT.iter().any(|c| id.contains(c)) => Verdict::Copyleft,
        Some(_) => Verdict::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_of_terms_takes_the_permissive_one_and_a_conjunction_needs_all() {
        for (expression, verdict) in [
            ("MIT", Verdict::Fine),
            ("MIT/Apache-2.0", Verdict::Fine),
            ("(MIT OR Apache-2.0) AND Unicode-3.0", Verdict::Fine),
            ("GPL-3.0-only OR MIT", Verdict::Fine),
            ("MIT AND LGPL-2.1-or-later", Verdict::Copyleft),
            ("MPL-2.0", Verdict::Copyleft),
            ("GPL-2.0-only OR LGPL-3.0-only", Verdict::Copyleft),
            ("SEE LICENSE IN LICENSE.md", Verdict::Unknown),
            ("Apache-2.0 WITH LLVM-exception", Verdict::Unknown),
            ("MIT AND", Verdict::Unknown),
            ("(MIT", Verdict::Unknown),
            ("MIT)", Verdict::Unknown),
            ("MIT AND Mystery-1.0", Verdict::Unknown),
        ] {
            assert_eq!(judge(expression), verdict, "{expression}");
        }
    }
}
