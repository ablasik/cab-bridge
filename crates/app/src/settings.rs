//! Connection, language, look and the desk's own settings.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cab_bridge::commands::{bridge, serial};
use cab_bridge::serial::wifi;
use cab_bridge::settings::BridgeMode;
use cab_bridge_ui as kit;
use egui::{Align, Layout, Ui, vec2};

use crate::about::{About, VERSION};
use crate::i18n::{Language, tr};
use crate::live::BAUD;
use crate::page::{Content, Cx};
use crate::prefs::Theme;
use crate::widgets::{self};
use cab_bridge_ui::{INSET, line};

#[derive(Default)]
struct Ports {
    listed: Vec<String>,
    /// The desk, or the port of the last time.
    suggested: Option<String>,
    /// The only Pico that is plugged in.
    desk: Option<String>,
}

#[derive(Default)]
pub struct Settings {
    ports: Arc<Mutex<Ports>>,
    chosen: String,
    /// A connect or disconnect is under way.
    busy: Arc<AtomicBool>,
    /// The box about the app, while it is open.
    about: Option<About>,
}

impl Content for Settings {
    fn open(&mut self, cx: &mut Cx<'_>) {
        self.refresh(cx);
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let kit::Panels { page, side } = kit::page(ui, ui.max_rect().expand(INSET));
        kit::column(ui, page, "settings", |ui| {
            kit::scroll(ui, "settings", |ui| self.list(ui, cx));
        });
        kit::column(ui, side, "connection", |ui| {
            kit::scroll(ui, "connection", |ui| {
                kit::title(ui, tr("Connection"), None);
                self.connection(ui, cx);
                controller(ui, cx);
            });
        });
        if let Some(about) = &mut self.about
            && !about.show(ui.ctx())
        {
            self.about = None;
        }
    }
}

impl Settings {
    fn refresh(&self, cx: &Cx<'_>) {
        let ports = Arc::clone(&self.ports);
        cx.run(move |bridge| {
            let last = serial::get_last_serial(bridge).map(|l| l.port);
            let desk = serial::find_controller();
            let found = Ports {
                listed: serial::list_serial_ports().unwrap_or_default(),
                suggested: desk.clone().or(last),
                desk,
            };
            *ports
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = found;
            Ok(())
        });
    }

    fn list(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        kit::page_title(ui, tr("Settings"), None);
        kit::list_line(ui);

        kit::setting_row(ui, None, tr("Appearance"), None, |ui| {
            let themes = [Theme::Light, Theme::Dark, Theme::System];
            let labels = [
                tr("Light theme"),
                tr("Dark theme"),
                tr("Same as the system"),
            ];
            let was = themes.iter().position(|t| *t == cx.prefs.values.theme);
            let mut chosen = was.unwrap_or(2);
            kit::named_dropdown(ui, "theme", tr("Appearance"), &mut chosen, &labels);
            if let Some(&theme) = themes.get(chosen) {
                cx.prefs.values.theme = theme;
            }
        });
        let hint = tr("Also changes the screen of the desk.");
        kit::setting_row(ui, None, tr("Language"), Some(hint), |ui| {
            let all = [Language::Polish, Language::English];
            let was = usize::from(cx.prefs.language() != Language::Polish);
            let mut chosen = was;
            let names = ["Polski", "English"];
            kit::named_dropdown(ui, "language", tr("Language"), &mut chosen, &names);
            if chosen != was
                && let Some(&language) = all.get(chosen)
            {
                // Unsaved changes stay: the app only translates the names in them.
                cx.prefs.values.language = Some(language);
            }
        });
        chosen_game(ui, cx);
        let texts = cx.v.chosen_game.texts(cab_bridge_ui::text::language());
        let hint = texts.map(|t| t.option.as_str()).filter(|t| !t.is_empty());
        kit::setting_row(ui, None, tr("Send to the game"), hint, |ui| {
            let mut on = bridge::get_bridge_mode(cx.link.bridge()) == BridgeMode::Mqtt;
            if kit::switch(ui, tr("Send to the game"), &mut on).changed() {
                let mode = if on {
                    BridgeMode::Mqtt
                } else {
                    BridgeMode::Disabled
                };
                cx.link.set_bridge_mode(mode);
            }
        });
        virtual_desk(ui, cx);
        let version = std::format!("v{VERSION}");
        kit::setting_row(ui, None, "CabBridge", Some(&version), |ui| {
            if kit::button(ui, tr("About"), kit::Button::Normal).clicked() {
                self.about = Some(About::default());
            }
        });
    }

    fn connection(&mut self, ui: &mut Ui, cx: &Cx<'_>) {
        let connected = cx.v.port.is_some();
        kit::note(
            ui,
            if connected {
                tr("Desk connected")
            } else {
                tr("Desk not connected")
            },
        );
        ui.add_space(8.0);

        let (found, suggested, desk) = {
            let ports = self
                .ports
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                ports.listed.clone(),
                ports.suggested.clone(),
                ports.desk.clone(),
            )
        };
        // Only a choice of the driver stays: the desk may be plugged into another port by now.
        let chosen = Some(self.chosen.clone()).filter(|port| !port.is_empty());
        let value = cx.v.port.clone().or(chosen).or(suggested);
        let value = value.unwrap_or_default();
        // The last port stays listed when it is unplugged, so its name is visible.
        let mut listed: Vec<&str> = Vec::new();
        // Wi-Fi first, where nobody has to scroll for it. macOS lists each port twice, and "tty" waits for a modem.
        let ports = found.iter().map(String::as_str);
        let ports = ports.filter(|port| !port.starts_with("/dev/tty."));
        for port in [wifi::HOST]
            .into_iter()
            .chain(ports)
            .chain([value.as_str()])
        {
            if !port.is_empty() && !listed.contains(&port) {
                listed.push(port);
            }
        }

        let choice = PortChoice {
            value: &value,
            listed: &listed,
            desk: desk.as_deref(),
        };
        let refresh = self.port_row(ui, cx, &choice);
        if refresh {
            self.refresh(cx);
        }
        if value.is_empty() {
            ui.add_space(8.0);
            kit::note(
                ui,
                tr("No desk found. Check the DATA cable, or choose Wi-Fi."),
            );
        }
        ui.add_space(16.0);
        line(ui);
    }

    /// The list of ports with the button that connects. True when the list was opened.
    fn port_row(&mut self, ui: &mut Ui, cx: &Cx<'_>, choice: &PortChoice<'_>) -> bool {
        let value = choice.value;
        let connected = cx.v.port.is_some();
        let busy = self.busy.load(Ordering::Relaxed);
        let mut refresh = false;
        // From the right, so the list of ports takes what the button leaves.
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 36.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                let (label, style) = if connected {
                    (tr("Disconnect"), kit::Button::Normal)
                } else {
                    (tr("Connect"), kit::Button::Primary)
                };
                let enabled = !busy && (connected || !value.is_empty());
                ui.add_enabled_ui(enabled, |ui| {
                    if kit::button(ui, label, style).clicked() {
                        self.toggle(cx, connected, value.to_owned());
                    }
                });
                if busy {
                    ui.spinner();
                }
                ui.add_enabled_ui(!connected, |ui| {
                    let shown = if value.is_empty() {
                        tr("Select port").to_owned()
                    } else {
                        choice.name(value)
                    };
                    let menu = kit::dropdown_menu(ui, "port", &shown, |ui| {
                        self.port_entries(ui, choice);
                    });
                    menu.widget_info(|| {
                        let label = std::format!("{}: {shown}", tr("Port"));
                        egui::WidgetInfo::labeled(egui::Role::ComboBox, ui.is_enabled(), label)
                    });
                    refresh = menu.clicked();
                });
            },
        );
        refresh
    }

    fn port_entries(&mut self, ui: &mut Ui, choice: &PortChoice<'_>) {
        for &port in choice.listed {
            let on = choice.value == port;
            if ui.selectable_label(on, choice.name(port)).clicked() {
                port.clone_into(&mut self.chosen);
            }
        }
    }

    fn toggle(&self, cx: &Cx<'_>, connected: bool, port: String) {
        cx.link.take_over();
        let busy = Arc::clone(&self.busy);
        busy.store(true, Ordering::Relaxed);
        cx.run(move |bridge| {
            let done = if connected {
                serial::serial_disconnect(bridge);
                Ok(())
            } else {
                serial::serial_connect(port, BAUD, bridge)
            };
            busy.store(false, Ordering::Relaxed);
            done
        });
    }
}

/// Only with a second game there is something to choose.
fn chosen_game(ui: &mut Ui, cx: &Cx<'_>) {
    let games = &cx.v.games;
    if games.len() < 2 {
        return;
    }
    // The changes belong to a vehicle of the old game.
    let free = !cx.draft.dirty();
    let hint = (!free).then(|| tr("Save or discard the changes of the vehicle first."));
    kit::setting_row(ui, None, tr("Game"), hint, |ui| {
        let id = &cx.v.chosen_game.id;
        let was = games.iter().position(|g| g.id == *id).unwrap_or(0);
        let mut chosen = was;
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        ui.add_enabled_ui(free, |ui| {
            kit::named_dropdown(ui, "game", tr("Game"), &mut chosen, &names);
        });
        if chosen != was
            && let Some(game) = games.get(chosen)
        {
            cx.link.choose_game(game.id.clone());
        }
    });
}

fn virtual_desk(ui: &mut Ui, cx: &mut Cx<'_>) {
    let runs = cx.nav.virtual_runs;
    let available = runs || cx.v.port.is_none();
    let hint = if available {
        tr("Runs the firmware of the desk in this window. Click through it without the hardware.")
    } else {
        tr("Disconnect the desk first.")
    };
    kit::setting_row(ui, None, tr("Virtual desk"), Some(hint), |ui| {
        ui.add_enabled_ui(available, |ui| {
            let label = tr(if runs { "End" } else { "Start" });
            if kit::button(ui, label, kit::Button::Normal).clicked() {
                cx.nav.virtual_desk = Some(!runs);
            }
        });
    });
}

/// The port that is shown, and those to choose from.
struct PortChoice<'a> {
    value: &'a str,
    listed: &'a [&'a str],
    /// The one that is a desk, by its USB name.
    desk: Option<&'a str>,
}

impl PortChoice<'_> {
    fn name(&self, port: &str) -> String {
        let name = port_name(port);
        if self.desk == Some(port) {
            format!("{} · {name}", tr("Desk"))
        } else {
            name
        }
    }
}

fn port_name(port: &str) -> String {
    if port == wifi::HOST {
        "Wi-Fi".to_owned()
    } else if serial::virtual_desk(port).is_some() {
        tr("Virtual desk").to_owned()
    } else {
        port.to_owned()
    }
}

fn controller(ui: &mut Ui, cx: &Cx<'_>) {
    let hint = widgets::controller_hint(cx.v);
    ui.add_space(16.0);
    kit::subtitle(ui, tr("Modules, Wi-Fi and updates"));
    kit::note(ui, hint);
    ui.add_space(8.0);
    widgets::controller_button(ui, cx.v);
    ui.add_space(16.0);
    line(ui);
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable as _;

    use super::*;
    use crate::page::Page;
    use crate::testing::{Language, picture, window};

    #[test]
    fn the_theme_is_chosen_here() {
        let mut window = window(Language::English, Page::Settings);
        window
            .get_by_label("Pico 2 W, firmware 3.3.0. Opens the page of the desk in your browser.");
        picture(&mut window, "settings-light");
        window
            .get_by_label("Appearance: Same as the system")
            .click();
        window.run();
        window
            .get_all_by_label("Dark theme")
            .last()
            .unwrap()
            .click();
        window.run();
        assert_eq!(window.state().prefs.values.theme, Theme::Dark);
        picture(&mut window, "settings-dark");
    }

    #[test]
    fn another_language_keeps_the_changes_without_a_question() {
        let mut window = window(Language::English, Page::Settings);
        let app = window.state_mut();
        let v = app.link.view();
        app.draft.change(&v, |p| p.locomotive = "Other".into());
        window.run();
        window.get_by_label("Language: English").click();
        window.run();
        window.get_all_by_label("Polski").last().unwrap().click();
        window.run();
        window.get_by_label("Język: Polski");
        assert!(window.query_by_label("Odrzuć").is_none());
        let app = window.state();
        let v = app.link.view();
        let kept = app.draft.profile(&v).map(|p| p.locomotive.as_str());
        assert!(app.draft.dirty());
        assert_eq!(kept, Some("Other"));
    }

    #[test]
    fn about_shows_the_licences() {
        let mut window = window(Language::English, Page::Settings);
        window.get_by_label("About").click();
        window.run();
        picture(&mut window, "about");
        window.get_by_label("Discord").click();
        window.step();
        assert!(
            window
                .output()
                .platform_output
                .commands
                .iter()
                .any(|c| matches!(
                    c,
                    egui::OutputCommand::OpenUrl(o) if o.url == "https://discord.gg/simrail"
                ))
        );
        window.get_by_label("Licences").click();
        window.run();
        window.get_by_label("IBM Plex Sans · OFL-1.1").click();
        window.run();
        window.get_by_label_contains("Reserved Font Name \"Plex\"");
        picture(&mut window, "licences");
        window.key_press(egui::Key::Escape);
        window.run();
        assert!(window.query_by_label("Back").is_none());
        window.get_by_label("About").click();
        window.run();
        window.set_size(egui::vec2(1024.0, 600.0));
        window.run();
        picture(&mut window, "about-small");
        window.get_by_label("Close").click();
        window.run();
        assert!(window.query_by_label("Licences").is_none());
        window.set_size(egui::vec2(1600.0, 1000.0));
        window.state().link.change(|v| {
            v.port = None;
            v.game = false;
        });
        window.run();
        picture(&mut window, "settings-free");
        window.set_size(egui::vec2(1024.0, 600.0));
        window.run();
        picture(&mut window, "settings-small");
    }
}
