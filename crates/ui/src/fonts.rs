//! IBM Plex Sans in two weights and Plex Mono (SIL OFL 1.1, see `fonts/`), in place of the faces of egui.

use std::sync::Arc;

use egui::epaint::text::VariationCoords;
use egui::{FontData, FontDefinitions, FontFamily, FontId};

pub const PLEX_SANS: &[u8] = include_bytes!("../fonts/IBMPlexSans-Variable.ttf");
pub const PLEX_MONO: &[u8] = include_bytes!("../fonts/IBMPlexMono-Regular.ttf");

const SEMIBOLD: &str = "semibold";

/// The bold face of titles.
pub fn heading(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();
    let faces = [
        ("plex", 400.0, FontFamily::Proportional),
        (SEMIBOLD, 600.0, FontFamily::Name(SEMIBOLD.into())),
    ];
    for (name, weight, family) in faces {
        let mut data = FontData::from_static(PLEX_SANS);
        data.tweak.coords = VariationCoords::new([(b"wght", weight)]);
        fonts.font_data.insert(name.into(), Arc::new(data));
        fonts.families.insert(family, vec![name.into()]);
    }
    let mono = Arc::new(FontData::from_static(PLEX_MONO));
    fonts.font_data.insert("plex-mono".into(), mono);
    let list = vec!["plex-mono".into(), "plex".into()];
    fonts.families.insert(FontFamily::Monospace, list);
    ctx.set_fonts(fonts);
}
