//! A page as an input file describes it: texts, lines and shapes with their places in mm from the lower left corner.

use std::collections::BTreeMap;

use regex_lite::Regex;
use schemars::JsonSchema;
use serde::Deserialize;

use super::pdf::{Align, Fill, Page, Point, Style, Weight, at, millimetres};
use crate::{Done, Error};

/// One thing on a page.
#[derive(Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Element {
    Text(Text),
    Line(Line),
    Box(Rectangle),
    Circle(Circle),
    HalfCircle(HalfCircle),
    Group(Group),
}

/// {name} stands for a value that the command knows.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Text {
    at: [f64; 2],
    #[serde(rename = "text")]
    written: String,
    /// Height of the letters: mm on the label, points on the cable order.
    size: f64,
    #[serde(default)]
    weight: Thickness,
    #[serde(default)]
    align: Side,
    /// Drawn behind the text, with 0, 0 where the text ends.
    #[serde(default)]
    then: Vec<Element>,
}

#[derive(Deserialize, JsonSchema, Default, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Thickness {
    #[default]
    Plain,
    Bold,
}

/// Which side of the text stands at its place.
#[derive(Deserialize, JsonSchema, Default, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Side {
    #[default]
    Left,
    Middle,
    Right,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Line {
    from: [f64; 2],
    to: [f64; 2],
    width: f64,
    /// A name from the colours of the file. Without it black.
    color: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rectangle {
    /// The lower left corner.
    at: [f64; 2],
    size: [f64; 2],
    /// Of the line around it. Without it the box is black.
    line: Option<f64>,
    /// Radius of the corners, only with a line.
    #[serde(default)]
    round: f64,
}

/// Black.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Circle {
    middle: [f64; 2],
    radius: f64,
}

/// The left half of a circle, a letter C.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HalfCircle {
    middle: [f64; 2],
    radius: f64,
    line: f64,
}

/// More things with a place and a scale of their own.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Group {
    at: [f64; 2],
    #[serde(default = "whole")]
    scale: f64,
    #[serde(default)]
    ends: Ends,
    /// Drawn only then.
    only: Option<Condition>,
    draw: Vec<Element>,
}

fn whole() -> f64 {
    1.0
}

/// How the ends of the lines look.
#[derive(Deserialize, JsonSchema, Default, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Ends {
    #[default]
    Flat,
    Round,
}

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    /// With the flag --ce.
    Ce,
}

/// How texts come onto the page.
#[derive(Clone, Copy)]
pub enum Letters {
    /// As shapes, with every letter that Arial has. The size is in mm.
    Shapes,
    /// As text that can be searched: plain ASCII. The size is in points.
    Text,
}

/// What the command knows about a page.
pub struct Values<'a> {
    pub letters: Letters,
    pub texts: BTreeMap<&'static str, String>,
    /// #rrggbb by their names.
    pub colors: &'a BTreeMap<String, String>,
    pub conditions: Vec<Condition>,
}

impl Values<'_> {
    fn fill(&self, text: &str) -> Result<String, Error> {
        let mut out = text.to_owned();
        for name in Regex::new(r"\{(\w+)\}")?.captures_iter(text) {
            let value = self.texts.get(&name[1]);
            let value = value.ok_or_else(|| format!("no value {} for: {text}", &name[0]))?;
            out = out.replace(&name[0], value);
        }
        Ok(out)
    }

    fn color(&self, name: &str) -> Result<[u8; 3], Error> {
        let name = self.fill(name)?;
        let hex = self.colors.get(&name).and_then(|c| c.strip_prefix('#'));
        let number = hex.and_then(|h| u32::from_str_radix(h, 16).ok());
        let [_, r, g, b] = number
            .ok_or_else(|| format!("no colour {name}"))?
            .to_be_bytes();
        Ok([r, g, b])
    }
}

fn point([x, y]: [f64; 2]) -> Point {
    at(x, y)
}

fn text(page: &mut Page, t: &Text, values: &Values) -> Done {
    let written = values.fill(&t.written)?;
    let style = Style {
        size: t.size,
        weight: match t.weight {
            Thickness::Plain => Weight::Plain,
            Thickness::Bold => Weight::Bold,
        },
        align: match t.align {
            Side::Left => Align::Left,
            Side::Middle => Align::Middle,
            Side::Right => Align::Right,
        },
    };
    let place = point(t.at);
    let size = match values.letters {
        Letters::Shapes => t.size,
        Letters::Text => millimetres(t.size),
    };
    let width = page.width(&written, size, style.weight)?;
    let start = match style.align {
        Align::Left => place.x,
        Align::Middle => place.x - width / 2.0,
        Align::Right => place.x - width,
    };
    match values.letters {
        Letters::Shapes => page.shapes(at(start, place.y), &written, size, style.weight)?,
        Letters::Text => page.text(place, &written, style)?,
    }
    if t.then.is_empty() {
        return Ok(());
    }
    page.within(at(start + width, place.y), 1.0, |page| {
        draw(page, &t.then, values)
    })
}

/// Draws all of them, one over the other.
pub fn draw(page: &mut Page, elements: &[Element], values: &Values) -> Done {
    for element in elements {
        match element {
            Element::Text(t) => text(page, t, values)?,
            Element::Line(l) => {
                let color = l.color.as_deref().map(|c| values.color(c)).transpose()?;
                page.color(color.unwrap_or_default());
                page.line(l.width, [l.from[0], l.from[1], l.to[0], l.to[1]]);
            }
            Element::Box(b) => {
                let place = [b.at[0], b.at[1], b.size[0], b.size[1]];
                page.color([0; 3]);
                match b.line {
                    None => page.rectangle(0.0, place, Fill::Full),
                    Some(line) if b.round > 0.0 => page.round_rectangle(line, place, b.round),
                    Some(line) => page.rectangle(line, place, Fill::Empty),
                }
            }
            Element::Circle(c) => {
                page.circle([c.middle[0], c.middle[1], c.radius], Fill::Full);
            }
            Element::HalfCircle(c) => {
                page.color([0; 3]);
                page.left_half(c.line, [c.middle[0], c.middle[1], c.radius]);
            }
            Element::Group(g) => {
                if g.only.is_some_and(|c| !values.conditions.contains(&c)) {
                    continue;
                }
                page.within(point(g.at), g.scale, |page| {
                    match g.ends {
                        Ends::Flat => {}
                        Ends::Round => page.round_ends(),
                    }
                    draw(page, &g.draw, values)
                })?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_filled_in_and_a_missing_one_is_an_error() {
        let colors = [("red".to_owned(), "#c0262b".to_owned())].into();
        let values = Values {
            letters: Letters::Text,
            texts: [("cable", "lid".to_owned()), ("color", "red".to_owned())].into(),
            colors: &colors,
            conditions: vec![],
        };
        assert_eq!(values.fill("Cable \"{cable}\"").unwrap(), "Cable \"lid\"");
        assert_eq!(values.color("{color}").unwrap(), [0xc0, 0x26, 0x2b]);
        assert!(values.fill("{length} mm").is_err() && values.color("blue").is_err());
    }
}
