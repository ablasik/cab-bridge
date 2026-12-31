//! The logo and the colours. The app, the website and the desk take them from here: nobody keeps a copy.
#![no_std]

extern crate alloc;

use alloc::string::String;
use core::fmt::Write as _;

/// The desk with its lever on a tile: the icon of the program, of the website and beside the name.
pub const MARK: &str = include_str!("../assets/mark.svg");
/// The name, in the colour of the text around it.
pub const WORDMARK: &str = include_str!("../assets/wordmark.svg");
/// How wide the name is for a height of one.
pub const WORDMARK_RATIO: f32 = 482.0 / 104.0;

/// The colours of a theme, as 0xrrggbb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub ink: u32,
    pub dim: u32,
    pub card: u32,
    /// Behind a list that fills the page.
    pub page: u32,
    /// Buttons.
    pub field: u32,
    pub line: u32,
    /// The edge of a field.
    pub edge: u32,
    pub hover: u32,
    /// What is chosen in a list.
    pub chosen: u32,
    pub primary: u32,
    pub on_primary: u32,
    pub success: u32,
    pub warning: u32,
    pub danger: u32,
    /// What is live or chosen on the desk, and the bar behind it.
    pub live: u32,
    pub on_live: u32,
    pub track: u32,
    /// Behind the desk: the picture runs into it.
    pub stage: u32,
    pub floor: u32,
}

pub const LIGHT: Palette = Palette {
    ink: 0x1a_1b_1d,
    dim: 0x5a_5c_61,
    card: 0xff_ff_ff,
    page: 0xf4_f4_f2,
    field: 0xf4_f4_f2,
    line: 0xdc_dc_d9,
    edge: 0x8a_8b_87,
    hover: 0xe6_e6_e3,
    chosen: 0xdd_dd_d9,
    primary: 0x23_24_27,
    on_primary: 0xff_ff_ff,
    success: 0x00_6e_3b,
    warning: 0x8b_52_00,
    danger: 0xb5_23_29,
    live: 0xf0_b4_29,
    on_live: 0x1a_1b_1d,
    track: 0xd0_d0_cc,
    stage: 0xd3_d3_d0,
    floor: 0xf5_f5_f3,
};

/// Also the colours of the screen of the desk.
pub const DARK: Palette = Palette {
    ink: 0xf1_f1_ef,
    dim: 0xba_bb_bd,
    card: 0x24_25_28,
    page: 0x19_1a_1c,
    field: 0x2e_2f_33,
    line: 0x3d_3f_43,
    edge: 0x78_7a_80,
    hover: 0x38_3a_3e,
    chosen: 0x48_4a_4d,
    primary: 0xf1_f1_ef,
    on_primary: 0x17_18_1a,
    success: 0x5c_d0_8d,
    warning: 0xf2_ab_69,
    danger: 0xf8_83_7c,
    live: 0xf0_b4_29,
    on_live: 0x1a_1b_1d,
    track: 0x43_45_4a,
    stage: 0x35_36_3a,
    floor: 0x40_42_46,
};

/// Behind the desk in the picture of the cab at night. The page round it has the same colour.
pub const CAB: u32 = 0x0c_0d_0e;

/// A colour with its name in a style sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Named {
    pub name: &'static str,
    pub color: u32,
}

impl Palette {
    pub fn named(&self) -> [Named; 19] {
        let named = |name, color| Named { name, color };
        [
            named("ink", self.ink),
            named("dim", self.dim),
            named("card", self.card),
            named("page", self.page),
            named("field", self.field),
            named("line", self.line),
            named("edge", self.edge),
            named("hover", self.hover),
            named("chosen", self.chosen),
            named("primary", self.primary),
            named("on-primary", self.on_primary),
            named("success", self.success),
            named("warning", self.warning),
            named("danger", self.danger),
            named("live", self.live),
            named("on-live", self.on_live),
            named("track", self.track),
            named("stage", self.stage),
            named("floor", self.floor),
        ]
    }

    /// The colours as variables of a style sheet, `--ink` and so on. The start of the names is for a part of a page
    /// that keeps one theme.
    pub fn css(&self, start: &str) -> String {
        let mut css = String::new();
        for Named { name, color } in self.named() {
            if write!(css, "--{start}{name}:#{color:06x};").is_err() {
                // Writing into a String does not fail.
            }
        }
        css
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG 2: the light of a colour, from 0 to 1.
    fn light(color: u32) -> f64 {
        let [_, r, g, b] = color.to_be_bytes().map(|v| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                // 2.4 = 12 / 5, and there is no `powf` without the standard library.
                extern crate std;
                std::primitive::f64::powf((v + 0.055) / 1.055, 2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    fn contrast(a: u32, b: u32) -> f64 {
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_text_can_be_read() {
        for p in [LIGHT, DARK] {
            for ground in [p.card, p.page] {
                for text in [p.ink, p.dim, p.success, p.warning, p.danger, p.primary] {
                    let found = contrast(text, ground);
                    assert!(found >= 4.5, "{text:06x} on {ground:06x}: {found:.2}");
                }
            }
            // WCAG asks for 3 where the edge shows what a control is.
            for ground in [p.card, p.page] {
                let found = contrast(p.edge, ground);
                assert!(found >= 3.0, "the edge on {ground:06x}: {found:.2}");
            }
            // Rows under the pointer and chosen rows have details in these colours.
            for (ground, text) in [p.hover, p.chosen]
                .into_iter()
                .flat_map(|g| [p.ink, p.dim, p.success, p.warning].map(|t| (g, t)))
                .chain([(p.hover, p.danger)])
            {
                let found = contrast(text, ground);
                assert!(found >= 4.5, "{text:06x} on {ground:06x}: {found:.2}");
            }
            assert!(contrast(p.on_primary, p.primary) >= 4.5);
            assert!(contrast(p.on_live, p.live) >= 4.5);
        }
    }

    #[test]
    fn a_style_sheet_gets_every_colour() {
        let css = DARK.css("night-");
        assert!(css.starts_with("--night-ink:#f1f1ef;"), "{css}");
        assert_eq!(css.matches(';').count(), 19);
    }

    #[test]
    fn the_name_takes_the_colour_of_the_text() {
        assert!(WORDMARK.contains("currentColor"));
        assert!(!MARK.contains("currentColor"));
    }
}
