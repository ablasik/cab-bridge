//! The look, the controls and the texts of DragonBridge. The controls are those of egui, styled once in `theme`:
//! what egui lacks (switch, segments, notice) is drawn here.

mod controls;
pub mod fonts;
mod notice;
pub mod text;
pub mod theme;

pub use controls::{
    Button, button, button_at, checkbox, dropdown, dropdown_menu, icon, number_field, row,
    search_field, section, segmented, slider, switch, text_field, wide_button,
};
pub use fonts::heading;
pub use notice::{Mood, notice};
pub use theme::{Palette, rgb};

/// Once for a window: the faces, and the loader that the icons need.
pub fn install(ctx: &egui::Context) {
    fonts::install(ctx);
    egui_extras::install_image_loaders(ctx);
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    use super::*;

    #[derive(Default)]
    struct Form {
        pressed: bool,
        on: bool,
        tab: u8,
        choice: usize,
        far: i32,
        closed: bool,
    }

    #[test]
    fn the_controls_answer_by_their_names() {
        let form = Form {
            far: 500,
            ..Default::default()
        };
        let mut window = Harness::new_ui_state(
            |ui, f: &mut Form| {
                theme::apply(ui.ctx(), true);
                // The faces are there from the next pass on.
                if ui.ctx().cumulative_pass_nr() == 0 {
                    return install(ui.ctx());
                }
                ui.set_max_width(400.0);
                f.pressed |= button(ui, "Save", Button::Primary).clicked();
                switch(ui, "Send", &mut f.on);
                segmented(ui, &mut f.tab, &[(1, "One"), (2, "Two")]);
                let name = ui.label("Value").id;
                dropdown(ui, "list", &mut f.choice, &["Red", "Blue"]).labelled_by(name);
                slider(ui, &mut f.far, 0..=100, 1.0).labelled_by(name);
                number_field(ui, &mut f.far, 0..=100, 1.0).labelled_by(name);
                let free = ui.max_rect();
                f.closed |= notice(ui.ctx(), free, "Saved", Mood::Good, "Close", 0.5);
            },
            form,
        );
        window.run();
        for name in ["Save", "Send", "Two", "Close"] {
            window.get_by_label(name).click();
            window.run();
        }
        window.get_by_value("Red").click();
        window.run();
        window.get_by_label("Blue").click();
        window.run();
        let f = window.state();
        assert!(f.pressed && f.on && f.closed);
        assert_eq!((f.tab, f.choice), (2, 1));
        assert_eq!(f.far, 500, "a value outside of the range stays");
    }
}
