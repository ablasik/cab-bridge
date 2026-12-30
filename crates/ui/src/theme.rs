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
    pub on_live: Color32,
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

const LIGHT: Palette = of(&dragon_bridge_brand::LIGHT);
const DARK_PALETTE: Palette = of(&dragon_bridge_brand::DARK);

/// The colours of the brand for egui.
const fn of(brand: &dragon_bridge_brand::Palette) -> Palette {
    Palette {
        ink: rgb(brand.ink),
        dim: rgb(brand.dim),
        card: rgb(brand.card),
        page: rgb(brand.page),
        field: rgb(brand.field),
        line: rgb(brand.line),
        edge: rgb(brand.edge),
        hover: rgb(brand.hover),
        chosen: rgb(brand.chosen),
        primary: rgb(brand.primary),
        on_primary: rgb(brand.on_primary),
        success: rgb(brand.success),
        warning: rgb(brand.warning),
        danger: rgb(brand.danger),
        live: rgb(brand.live),
        on_live: rgb(brand.on_live),
        track: rgb(brand.track),
        stage: rgb(brand.stage),
        floor: rgb(brand.floor),
    }
}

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
