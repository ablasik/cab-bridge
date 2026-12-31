//! What every button does.

use cab_bridge::models::ControllerProfile;
use cab_bridge_ui as kit;
use egui::{Atom, Button, IdSalt, RichText, Stroke, vec2};

use crate::buttons_picture::{self, Buttons as Chosen};
use crate::desk_buttons::{EMERGENCY_BUTTON, name_of};
use crate::functions::{all_functions, assign_button, assign_lamp, function_key, function_of};
use crate::i18n::{Value, format, tr};
use crate::page::{Content, Cx};
use crate::twin;
use cab_bridge_ui::Palette;
use cab_bridge_ui::note;

/// Below this height the whole panel scrolls, not only the list.
const SHORT: f32 = 540.0;

#[derive(Default)]
pub struct Buttons {
    search: String,
    /// The button the panel shows.
    shown: Option<u8>,
    /// Buttons held in the last frame, to see a new press.
    before: u64,
    /// Scroll the list to the function of the button.
    reveal: bool,
}

/// Bits of the buttons pressed on the controller. On the desk one of them is the end of a lever.
fn pressed(cx: &Cx<'_>) -> u64 {
    if cx.v.port.is_none() {
        return 0;
    }
    let end = if twin::is_desk(cx.v) {
        1 << EMERGENCY_BUTTON
    } else {
        0
    };
    cx.v.controller.buttons & !end
}

impl Buttons {
    /// Pressing a button on the controller selects it here.
    fn follow(&mut self, cx: &mut Cx<'_>) {
        let now = pressed(cx);
        let fresh = now & !self.before;
        self.before = now;
        if fresh != 0 {
            cx.nav.button = u8::try_from(fresh.trailing_zeros()).ok();
        } else if cx.nav.button.is_none() && twin::is_desk(cx.v) {
            cx.nav.button = Some(6);
        }
    }
}

impl Content for Buttons {
    fn open(&mut self, cx: &mut Cx<'_>) {
        self.before = pressed(cx);
        self.search.clear();
        self.reveal = true;
    }

    fn picture(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) -> Option<egui::Rect> {
        self.follow(cx);
        let chosen = Chosen::of(cx);
        buttons_picture::show(ui, cx, &chosen)
    }

    fn show(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        let chosen = Chosen::of(cx);
        let (Some(index), Some(profile)) = (chosen.index, cx.draft.profile(cx.v).cloned()) else {
            let hint = tr("Press a button on the controller to select it.");
            kit::title(ui, tr("Buttons"), Some(hint));
            return;
        };
        if self.shown != Some(index) {
            self.shown = Some(index);
            self.search.clear();
            self.reveal = true;
        }
        let p = Palette::get();
        let hint = tr("Pressing a button selects it here too.");
        kit::title(ui, &name_of(index, chosen.desk), Some(hint));
        let tall = ui.available_height() > SHORT;

        // Only the buttons of the desk have lamps.
        if chosen.desk {
            kit::subtitle(ui, tr("Light"));
            note(ui, tr("Lights up together with:"));
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for led in &profile.leds {
                    let here = led.button == Some(index);
                    let dot = IdSalt::new("dot");
                    let name = RichText::new(&led.name).color(if here { p.ink } else { p.dim });
                    let atoms = (Atom::custom(dot, vec2(10.0, 10.0)), name);
                    let stroke = Stroke::new(1.0, if here { p.primary } else { p.line });
                    let chip = Button::selectable(here, atoms)
                        .frame_when_inactive(true)
                        .stroke(stroke)
                        .min_size(vec2(0.0, 28.0));
                    let chip = if here { chip } else { chip.fill(p.card) };
                    let chip = chip.atom_ui(ui);
                    if let Some(rect) = chip.rect(dot) {
                        let fill = twin::color(led.color);
                        let edge = Stroke::new(1.0, p.ink.gamma_multiply(0.3));
                        ui.painter().circle(rect.center(), 5.0, fill, edge);
                    }
                    let name = &led.name;
                    chip.response.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Button, true, here, name)
                    });
                    if chip.response.clicked() {
                        let button = (!here).then_some(index);
                        cx.draft.change(cx.v, |p| assign_lamp(p, led.index, button));
                    }
                }
            });
            ui.add_space(16.0);
            kit::line(ui);
            ui.add_space(12.0);
        }
        kit::subtitle(ui, tr("What it does in the game"));
        now(ui, cx, &profile, index);
        ui.add_space(4.0);
        let id = ui.make_persistent_id("search-functions");
        if kit::search_field(ui, id, &mut self.search, tr("Search functions")).changed() {
            self.reveal = true;
        }
        ui.add_space(8.0);
        let functions = Functions {
            profile: &profile,
            button: index,
            desk: chosen.desk,
        };

        if tall {
            egui::ScrollArea::vertical()
                .id_salt(("functions", index))
                .max_height(ui.available_height().max(145.0))
                .auto_shrink(false)
                .show(ui, |ui| self.list(ui, cx, &functions));
        } else {
            // Scrolling to the function would push the name of the button out of sight.
            self.reveal = false;
            self.list(ui, cx, &functions);
        }
    }
}

/// What the button does now, also while the list shows other functions.
fn now(ui: &mut egui::Ui, cx: &mut Cx<'_>, profile: &ControllerProfile, index: u8) {
    let current = profile.buttons.iter().find(|b| b.index == index);
    let name = current.map_or_else(|| tr("Not used"), |b| &b.name);
    let text = format("Now: {name}", &[Value::new("name", name)]);
    let name = |ui: &mut egui::Ui| {
        ui.label(kit::strong(text));
    };
    let taken = kit::controls(ui, |ui| {
        kit::ends(ui, name, |ui| {
            current.is_some() && kit::button(ui, tr("Unassign"), kit::Button::Small).clicked()
        })
    });
    if taken {
        cx.draft.change(cx.v, |p| assign_button(p, index, None));
    }
}

/// Polish letters sort right after their plain ones.
fn order(name: &str) -> String {
    let lower = name.to_lowercase();
    let fold = |c| match c {
        'ą' => "a~".into(),
        'ć' => "c~".into(),
        'ę' => "e~".into(),
        'ł' => "l~".into(),
        'ń' => "n~".into(),
        'ó' => "o~".into(),
        'ś' => "s~".into(),
        'ź' => "z~".into(),
        'ż' => "z~~".into(),
        c => String::from(c),
    };
    lower.chars().map(fold).collect()
}

/// The button whose function is chosen from the list.
struct Functions<'a> {
    profile: &'a cab_bridge::models::ControllerProfile,
    button: u8,
    /// It is on the desk.
    desk: bool,
}

impl Buttons {
    fn list(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>, of: &Functions<'_>) {
        let &Functions {
            profile,
            button: index,
            desk,
        } = of;
        let current = profile.buttons.iter().find(|b| b.index == index);
        let current = current.map(|b| function_key(&function_of(b)));
        let wanted = self.search.trim().to_lowercase();
        let mut found = all_functions(profile);
        found.retain(|f| f.name.to_lowercase().contains(&wanted));
        found.sort_by_cached_key(|f| order(&f.name));
        let reveal = std::mem::take(&mut self.reveal);
        for f in &found {
            let key = function_key(f);
            let on = current.as_ref() == Some(&key);
            let others: Vec<String> = profile
                .buttons
                .iter()
                .filter(|b| b.index != index && function_key(&function_of(b)) == key)
                .map(|b| name_of(b.index, desk))
                .collect();
            let row = choice(ui, on, &f.name, &others.join(", "));
            if on && reveal {
                row.scroll_to_me(None);
            }
            if row.clicked() {
                cx.draft.change(cx.v, |p| assign_button(p, index, Some(f)));
            }
        }
        if wanted.is_empty() && choice(ui, current.is_none(), tr("Not used"), "").clicked() {
            cx.draft.change(cx.v, |p| assign_button(p, index, None));
        }
        if found.is_empty() {
            ui.add_space(8.0);
            note(ui, tr("There is no such function."));
        }
    }
}

/// A function in the list, with the other buttons that do the same.
fn choice(ui: &mut egui::Ui, on: bool, name: &str, others: &str) -> egui::Response {
    let row = kit::Row {
        chosen: on,
        ..kit::Row::new(name)
    };
    kit::choice_row(ui, &row, others)
}

#[cfg(test)]
mod tests;
