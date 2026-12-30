//! The logo, from crates/brand.

use dragon_bridge_brand::{MARK, WORDMARK, WORDMARK_RATIO};
use dragon_bridge_ui::Palette;
use egui::{Image, Rect, Ui, Vec2, vec2};

pub fn mark(ui: &Ui, rect: Rect) {
    Image::from_bytes("bytes://mark.svg", MARK.as_bytes()).paint_at(ui, rect);
}

/// The size of the name with this height, from the top of the b to the foot of the g.
pub fn word_size(height: f32) -> Vec2 {
    vec2(height * WORDMARK_RATIO, height)
}

pub fn word(ui: &Ui, rect: Rect) {
    let [r, g, b, _] = Palette::get().ink.to_array();
    // An address with a # in it does not load.
    let hex = format!("{r:02x}{g:02x}{b:02x}");
    let svg = WORDMARK.replace("currentColor", &format!("#{hex}"));
    let uri = format!("bytes://wordmark-{hex}.svg");
    Image::from_bytes(uri, svg.into_bytes()).paint_at(ui, rect);
}

#[cfg(test)]
mod tests {
    use super::MARK;
    use resvg::{tiny_skia, usvg};

    /// The icons of the program are pictures of the same mark. `ICONS=1` draws the PNG files again.
    #[test]
    fn the_icons_show_the_mark() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("icons");
        let tree = usvg::Tree::from_str(MARK, &usvg::Options::default()).unwrap();
        for (name, size) in [
            ("32x32.png", 32),
            ("128x128.png", 128),
            ("128x128@2x.png", 256),
            ("icon.png", 512),
            ("icon-source.png", 1024),
        ] {
            let mut drawn = tiny_skia::Pixmap::new(size, size).unwrap();
            let scale = size as f32 / tree.size().width();
            let place = tiny_skia::Transform::from_scale(scale, scale);
            resvg::render(&tree, place, &mut drawn.as_mut());
            let file = folder.join(name);
            if std::env::var_os("ICONS").is_some() {
                drawn.save_png(&file).unwrap();
            }
            let kept = tiny_skia::Pixmap::load_png(&file).unwrap();
            assert!(
                kept.data() == drawn.data(),
                "{name} is an old picture: ICONS=1 draws it again"
            );
        }
    }
}
