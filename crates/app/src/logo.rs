//! The logo: the desk with its lever on a tile, and the name.

use dragon_bridge_ui::theme::{Palette, is_dark, rgb};
use egui::{Color32, Image, Rect, Ui, Vec2, vec2};

const MARK: &str = include_str!("../assets/mark.svg");
const WORD: &str = include_str!("../assets/wordmark.svg");
/// The digits of the colour in both files that stand for the one of the theme.
const PLACE: &str = "000001";

fn paint(ui: &Ui, svg: &str, name: &str, color: Color32, rect: Rect) {
    let [r, g, b, _] = color.to_array();
    let hex = format!("{r:02x}{g:02x}{b:02x}");
    let uri = format!("bytes://{name}-{hex}.svg");
    Image::from_bytes(uri, svg.replace(PLACE, &hex).into_bytes()).paint_at(ui, rect);
}

pub fn mark(ui: &Ui, rect: Rect) {
    let tile = if is_dark() {
        rgb(0x3d_3f_44)
    } else {
        rgb(0x23_24_27)
    };
    paint(ui, MARK, "mark", tile, rect);
}

/// The size of the name with this height, from the top of the b to the foot of the g.
pub fn word_size(height: f32) -> Vec2 {
    vec2(height * 482.0 / 104.0, height)
}

pub fn word(ui: &Ui, rect: Rect) {
    paint(ui, WORD, "wordmark", Palette::get().ink, rect);
}
