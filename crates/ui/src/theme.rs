//! The colours of DragonBridge and the style that gives them to every control of egui.

use std::cell::Cell;

use egui::style::WidgetVisuals;
use egui::{Color32, CornerRadius, Stroke, Style, TextStyle, Theme, Visuals, vec2};

/// Height of a button and a field.
pub(crate) const HEIGHT: f32 = 36.0;
pub(crate) const RADIUS: u8 = 6;

thread_local! {
    static DARK: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub ink: Color32,
    pub dim: Color32,
    pub card: Color32,
    /// Behind a list that fills the page.
    pub page: Color32,
    /// Buttons.
    pub field: Color32,
    pub line: Color32,
    /// The edge of a field.
    pub edge: Color32,
    pub hover: Color32,
    /// What is chosen in a list.
    pub chosen: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    /// A live value, and the bar behind it.
    pub live: Color32,
    pub track: Color32,
    /// Behind the desk: the picture runs into it.
    pub stage: Color32,
    pub floor: Color32,
}

/// A colour written as 0xrrggbb.
pub const fn rgb(hex: u32) -> Color32 {
    let [_, r, g, b] = hex.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

const LIGHT: Palette = Palette {
    ink: rgb(0x192133),
    dim: rgb(0x515b6d),
    card: rgb(0xffffff),
    page: rgb(0xf3f6fa),
    field: rgb(0xf3f6fa),
    line: rgb(0xd8dee7),
    edge: rgb(0xb9c0cb),
    hover: rgb(0xe2e6ec),
    chosen: rgb(0xd0def5),
    primary: rgb(0x26426f),
    on_primary: rgb(0xfcfcfc),
    success: rgb(0x007640),
    warning: rgb(0x985a00),
    danger: rgb(0xc1272d),
    live: rgb(0xf0b429),
    track: rgb(0xced4dc),
    stage: rgb(0xcfd2d6),
    floor: rgb(0xf4f7fc),
};

const DARK_PALETTE: Palette = Palette {
    ink: rgb(0xecf0f5),
    dim: rgb(0xa9b2c0),
    card: rgb(0x242a35),
    page: rgb(0x191e2a),
    field: rgb(0x2d3441),
    line: rgb(0x3b4351),
    edge: rgb(0x566072),
    hover: rgb(0x363e4d),
    chosen: rgb(0x34507d),
    primary: rgb(0x6c9fe6),
    on_primary: rgb(0x0b111c),
    success: rgb(0x5cd08d),
    warning: rgb(0xe9b44c),
    danger: rgb(0xf5746c),
    live: rgb(0xf0b429),
    track: rgb(0x3f4754),
    stage: rgb(0x303b4b),
    floor: rgb(0x394658),
};

impl Palette {
    /// The colours of the theme this thread draws in.
    pub fn get() -> Self {
        if is_dark() { DARK_PALETTE } else { LIGHT }
    }
}

pub fn is_dark() -> bool {
    DARK.get()
}

/// Call it every frame: egui is styled again only after a change.
pub fn apply(ctx: &egui::Context, dark: bool) {
    DARK.set(dark);
    let styled = egui::Id::unique("DragonBridge style");
    if ctx.data(|d| d.get_temp(styled)) == Some(dark) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(styled, dark));
    ctx.set_theme(if dark { Theme::Dark } else { Theme::Light });
    ctx.global_style_mut(|style| restyle(style, dark));
}

fn restyle(style: &mut Style, dark: bool) {
    let p = Palette::get();
    style.spacing.item_spacing = vec2(8.0, 4.0);
    style.spacing.button_padding = vec2(14.0, 7.0);
    style.spacing.slider_rail_height = 6.0;
    style.interaction.tooltip_delay = 0.3;
    style.interaction.show_tooltips_only_when_still = false;
    for (name, size) in [(TextStyle::Body, 14.0), (TextStyle::Button, 14.0)] {
        style
            .text_styles
            .insert(name, egui::FontId::proportional(size));
    }

    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let look = |fill, edge, ink| WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(1.0, edge),
        corner_radius: CornerRadius::same(RADIUS),
        fg_stroke: Stroke::new(1.0, ink),
        expansion: 0.0,
    };
    v.widgets.noninteractive = look(p.card, p.line, p.ink);
    v.widgets.inactive = look(p.field, p.line, p.ink);
    v.widgets.hovered = look(p.hover, p.edge, p.ink);
    v.widgets.active = look(p.hover, p.primary, p.ink);
    v.widgets.open = look(p.hover, p.edge, p.ink);
    v.selection.bg_fill = p.chosen;
    v.selection.stroke = Stroke::new(1.0, p.ink);
    v.weak_text_color = Some(p.dim);
    v.hyperlink_color = p.primary;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.danger;
    v.extreme_bg_color = p.card;
    v.text_edit_bg_color = Some(p.card);
    v.panel_fill = p.card;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.line);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);
    style.visuals = v;
}
