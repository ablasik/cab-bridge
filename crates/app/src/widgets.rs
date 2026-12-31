//! Pieces that know the desk and the vehicles. What only draws is a component of crates/ui.

use cab_bridge::serial::{settings_page, wifi};
use cab_bridge_scene::Side;
use cab_bridge_ui as kit;
use egui::Ui;

use crate::i18n::{self, Value, tr};
use crate::live::View;

/// Wiring, Wi-Fi and updates restart the controller, so they stay on its own page.
/// This is the hint for the button to it.
pub fn controller_hint(v: &View) -> String {
    let config = v.config.as_ref().filter(|_| v.port.is_some());
    let mut hint = config.map_or_else(String::new, |config| {
        let version = Value::new("version", &config.version);
        let firmware = i18n::format("firmware {version}", &[version]);
        format!("{}, {firmware}. ", config.board)
    });
    hint += tr("Opens the page of the desk in your browser.");
    if v.wireless() {
        hint += " ";
        hint += tr(
            "It asks for a name and a password: cabbridge, and what the desk shows on its page Status.",
        );
    }
    hint
}

/// The button that opens the page of the desk.
pub fn controller_button(ui: &mut Ui, v: &View) {
    let open = |ui: &mut Ui| kit::button(ui, tr("Open"), kit::Button::Normal);
    if ui.add_enabled_ui(v.port.is_some(), open).inner.clicked() {
        let host = if let Some(page) = v.port.as_deref().and_then(settings_page::virtual_page) {
            page.to_string()
        } else if v.wireless() {
            wifi::HOST.to_owned()
        } else {
            "192.168.7.1".to_owned()
        };
        ui.ctx()
            .open_url(egui::OpenUrl::new_tab(format!("http://{host}")));
    }
}

/// What the window calls the levers of the desk.
pub fn side_name(side: Side) -> &'static str {
    match side {
        Side::Drive => tr("Drive lever"),
        Side::Brake => tr("Train brake"),
    }
}

/// How one vehicle of a list is marked.
#[derive(Clone, Copy)]
pub struct Marks {
    pub chosen: bool,
    /// The one that drives.
    pub active: bool,
}

/// Whether unsaved changes may get lost. None as long as it is not answered.
pub fn ask_to_discard(ctx: &egui::Context) -> Option<bool> {
    let text = tr("You have unsaved changes. Discard them?");
    kit::ask_danger(ctx, tr("Unsaved changes"), text, tr("Discard"))
}

/// One step of the changes back, or forth again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Undo,
    Redo,
}

/// The keys for it, unless a text is being typed: that has steps of its own.
pub fn step_keys(ui: &Ui) -> Option<Step> {
    if ui.ctx().text_edit_focused() {
        return None;
    }
    let command = egui::Modifiers::COMMAND;
    let pressed = |modifiers, key| ui.input_mut(|i| i.consume_key(modifiers, key));
    // With Shift first: the keys without it fit both.
    if pressed(command | egui::Modifiers::SHIFT, egui::Key::Z) || pressed(command, egui::Key::Y) {
        Some(Step::Redo)
    } else if pressed(command, egui::Key::Z) {
        Some(Step::Undo)
    } else {
        None
    }
}

/// What to do with unsaved changes that can still be saved. None as long as it is not answered.
pub fn ask_to_save(ctx: &egui::Context) -> Option<kit::Unsaved> {
    let text = tr("Save them before you go on?");
    kit::ask_unsaved(ctx, tr("Unsaved changes"), text)
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable as _;

    use crate::page::Page;
    use crate::testing::{Language, Window, window};

    /// The code of the pages without its tests, by its file.
    fn pages() -> Vec<[String; 2]> {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        for folder in [source.clone(), source.join("service")] {
            for file in std::fs::read_dir(folder).unwrap() {
                let path = file.unwrap().path();
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                if path.is_dir() || name.ends_with("tests.rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                let code = text.split("#[cfg(test)]\nmod tests").next().unwrap();
                found.push([name, code.to_owned()]);
            }
        }
        found
    }

    /// A page puts components together. Letters, corners, frames and dialogs of its own would make it look different.
    #[test]
    fn the_pages_have_no_look_of_their_own() {
        let own = fancy_regex::Regex::new(
            r"(?x) heading\(\d | \.size\(\d | FontId::\w+\(\d | \.corner_radius\(\d | \.inner_margin\(\d
            | rect_filled\([^;]*?,\s(?!0\.0)\d+\.\d, | Modal::new | \.separator\(\) | CollapsingHeader | \.collapsing\(
            | add_space\((?!4\.0|8\.0|12\.0|16\.0|24\.0)\d",
        )
        .unwrap();
        let mut strange = Vec::new();
        for [name, code] in pages() {
            // The display has the sizes of the display, and the case around it is a picture too.
            if ["lcd.rs", "screen.rs", "log_drawer.rs"].contains(&name.as_str()) {
                continue;
            }
            for found in own.find_iter(&code) {
                strange.push(format!("{name}: {}", found.unwrap().as_str()));
            }
        }
        assert!(strange.is_empty(), "{strange:#?}");
    }

    /// Every panel begins with its title at the same place and in the same size.
    #[test]
    fn the_titles_of_the_panels_stand_at_one_place() {
        let mut places = Vec::new();
        for (page, title) in [
            (Page::Settings, "Connection"),
            (Page::Service, "Diagnostics"),
            (Page::Vehicles, "36WEd Impuls 2"),
            (Page::Screen, "Screen"),
            (Page::Buttons, "SHP and CA"),
            (Page::Levers, "Drive lever"),
        ] {
            let mut window = window(Language::English, page);
            let role = egui::accesskit::Role::Label;
            let find = |window: &Window| {
                let middle = window.ctx.content_rect().width() / 2.0;
                let labels = window.query_all_by_role_and_label(role, title);
                let places = labels.map(|n| n.rect()).filter(|r| r.left() > middle);
                places.min_by(|a, b| a.top().total_cmp(&b.top()))
            };
            // The list of the vehicles is read beside the window.
            for _ in 0..300 {
                if find(&window).is_some() {
                    break;
                }
                window.run_steps(4);
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let label = find(&window).unwrap_or_else(|| panic!("no title {title}"));
            places.push([label.left(), label.top(), label.height()].map(f32::round));
        }
        places.dedup();
        assert_eq!(places.len(), 1, "{places:?}");
    }

    /// The head of an editor reaches into the margin, but moves nothing below it there.
    #[test]
    fn an_editor_keeps_the_margin_of_the_page() {
        let window = window(Language::English, Page::Editor);
        let role = egui::accesskit::Role::Label;
        let profiles = window.get_by_role_and_label(role, "Vehicles").rect();
        assert_eq!(profiles.left(), cab_bridge_ui::INSET);
    }

    /// Before a vehicle was chosen every panel says so, below its title.
    #[test]
    fn a_panel_without_a_vehicle_leads_to_the_vehicles() {
        for page in [Page::Levers, Page::Buttons, Page::Screen] {
            let mut window = window(Language::English, page);
            window.state().link.change(|v| v.profile = None);
            window.run();
            window.get_by_label("First choose the vehicle you drive.");
        }
    }

    /// A part of the desk has one name and one menu: the dock. The camera has no parts, only places to look from.
    #[test]
    fn a_part_of_the_desk_is_in_one_menu() {
        for page in [Page::Levers, Page::Buttons, Page::Screen] {
            let window = window(Language::English, page);
            for part in ["Drive lever", "Train brake", "Buttons", "Screen"] {
                let role = egui::accesskit::Role::Button;
                let ways = window.query_all_by_role_and_label(role, part).count();
                assert_eq!(ways, 1, "{part}");
            }
            assert!(window.query_by_label("Camera").is_none());
        }
    }
}
