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
    ink: rgb(0x19_21_33),
    dim: rgb(0x51_5b_6d),
    card: rgb(0xff_ff_ff),
    page: rgb(0xf3_f6_fa),
    field: rgb(0xf3_f6_fa),
    line: rgb(0xd8_de_e7),
    edge: rgb(0xb9_c0_cb),
    hover: rgb(0xe2_e6_ec),
    chosen: rgb(0xd0_de_f5),
    primary: rgb(0x26_42_6f),
    on_primary: rgb(0xfc_fc_fc),
    success: rgb(0x00_76_40),
    warning: rgb(0x98_5a_00),
    danger: rgb(0xc1_27_2d),
    live: rgb(0xf0_b4_29),
    track: rgb(0xce_d4_dc),
    stage: rgb(0xcf_d2_d6),
    floor: rgb(0xf4_f7_fc),
};

const DARK_PALETTE: Palette = Palette {
    ink: rgb(0xec_f0_f5),
    dim: rgb(0xa9_b2_c0),
    card: rgb(0x24_2a_35),
    page: rgb(0x19_1e_2a),
    field: rgb(0x2d_34_41),
    line: rgb(0x3b_43_51),
    edge: rgb(0x56_60_72),
    hover: rgb(0x36_3e_4d),
    chosen: rgb(0x34_50_7d),
    primary: rgb(0x6c_9f_e6),
    on_primary: rgb(0x0b_11_1c),
    success: rgb(0x5c_d0_8d),
    warning: rgb(0xe9_b4_4c),
    danger: rgb(0xf5_74_6c),
    live: rgb(0xf0_b4_29),
    track: rgb(0x3f_47_54),
    stage: rgb(0x30_3b_4b),
    floor: rgb(0x39_46_58),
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
