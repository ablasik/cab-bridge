//! Connection, language, look and the desk's own settings.

use crate::i18n::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use dragon_bridge::commands::{bridge, serial};
use dragon_bridge::serial::wifi;
use dragon_bridge::settings::BridgeMode;
use dragon_bridge_ui as kit;
use egui::{Align, Color32, Layout, OpenUrl, Rect, RichText, Stroke, Ui, UiBuilder, vec2};

use crate::about::{About, VERSION};
use crate::i18n::{Language, format, tr};
use crate::live::BAUD;
use crate::page::{Content, Cx, Page};
use crate::prefs::Theme;
use crate::widgets::{self, heading, note};
use dragon_bridge_ui::Palette;

/// The page reaches to the edges of the window, past the margin the window leaves.
const INSET: f32 = 28.0;
const CONTROL: f32 = 176.0;

#[derive(Default)]
struct Ports {
    listed: Vec<String>,
    /// The desk, or the port of the last time.
    suggested: Option<String>,
}

#[derive(Default)]
pub struct Settings {
    ports: Arc<Mutex<Ports>>,
    chosen: String,
    /// A connect or disconnect is under way.
    busy: Arc<AtomicBool>,
    /// The editor waits for the answer whether to discard the changes of the vehicle.
    leaving: bool,
    about: Option<About>,
}

impl Content for Settings {
    fn open(&mut self, cx: &mut Cx<'_>) {
        self.refresh(cx);
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let p = Palette::get();
        let whole = ui.max_rect().expand(INSET);
        let widgets::Panels {
            page: list,
            side: right,
        } = widgets::split_panel(whole);
        ui.set_clip_rect(whole);
        // Below the line of the header.
        let fill = list.with_min_y(list.top() + 1.0);
        ui.painter().rect_filled(fill, 0.0, p.page);
        ui.painter()
            .vline(right.left(), right.y_range(), Stroke::new(1.0, p.line));
        column(ui, list, "list", |ui| self.list(ui, cx));
        column(ui, right, "connection", |ui| {
            widgets::title(ui, tr("Connection"));
            self.connection(ui, cx);
            controller(ui, cx);
        });

        if self.leaving {
            let answer = widgets::ask_to_discard(ui.ctx());
            if answer == Some(true) {
                cx.draft.discard();
                open_editor(cx);
            }
            self.leaving = answer.is_none();
        }
        if let Some(about) = &mut self.about
            && !about.show(ui.ctx(), cx)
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
            let found = Ports {
                listed: serial::list_serial_ports().unwrap_or_default(),
                suggested: serial::find_controller().or(last),
            };
            *ports
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = found;
            Ok(())
        });
    }

    fn list(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let p = Palette::get();
        let title = RichText::new(tr("Settings")).font(heading(26.0));
        ui.label(title.color(p.ink));
        ui.add_space(14.0);

        row(ui, tr("Appearance"), None, |ui| {
            let themes = [Theme::Light, Theme::Dark, Theme::System];
            let labels = [
                tr("Light theme"),
                tr("Dark theme"),
                tr("Same as the system"),
            ];
            let was = themes.iter().position(|t| *t == cx.prefs.values.theme);
            let mut chosen = was.unwrap_or(2);
            choose(ui, "theme", tr("Appearance"), &mut chosen, &labels);
            if let Some(&theme) = themes.get(chosen) {
                cx.prefs.values.theme = theme;
            }
        });
        let hint = tr("Also changes the screen of the desk.");
        row(ui, tr("Language"), Some(hint), |ui| {
            let all = [Language::Polish, Language::English];
            let was = usize::from(cx.prefs.language() != Language::Polish);
            let mut chosen = was;
            let names = ["Polski", "English"];
            choose(ui, "language", tr("Language"), &mut chosen, &names);
            if chosen != was
                && let Some(&language) = all.get(chosen)
            {
                // Unsaved changes stay: the app only translates the names in them.
                cx.prefs.values.language = Some(language);
            }
        });
        let hint = tr("Needs External input in the control options of the game.");
        row(ui, tr("Send to SimRail"), Some(hint), |ui| {
            let mut on = bridge::get_bridge_mode(cx.link.bridge()) == BridgeMode::Mqtt;
            if kit::switch(ui, tr("Send to SimRail"), &mut on).changed() {
                let mode = if on {
                    BridgeMode::Mqtt
                } else {
                    BridgeMode::Disabled
                };
                cx.run(move |b| {
                    bridge::set_bridge_mode(mode, b);
                    Ok(())
                });
            }
        });
        let hint = tr("Add vehicles, import and share them, and change every detail.");
        row(ui, tr("Profile editor"), Some(hint), |ui| {
            if kit::button(ui, tr("Open"), kit::Button::Normal).clicked() {
                if cx.draft.dirty() {
                    self.leaving = true;
                } else {
                    open_editor(cx);
                }
            }
        });
        let hint = tr("The data from the desk, for when something does not work.");
        row(ui, tr("Log"), Some(hint), |ui| {
            let label = if cx.nav.log_open {
                tr("Close")
            } else {
                tr("Open")
            };
            if kit::button(ui, label, kit::Button::Normal).clicked() {
                cx.nav.log_open = !cx.nav.log_open;
            }
        });
        let version = std::format!("v{VERSION}");
        row(ui, "DragonBridge", Some(&version), |ui| {
            if kit::button(ui, tr("About"), kit::Button::Normal).clicked() {
                self.about = Some(About::default());
            }
        });
        advanced(ui, cx);
    }

    fn connection(&mut self, ui: &mut Ui, cx: &Cx<'_>) {
        let p = Palette::get();
        let connected = cx.v.port.is_some();
        ui.add_space(14.0);
        heading_and_hint(
            ui,
            tr("Connection to the desk"),
            Some(if connected {
                tr("Desk connected")
            } else {
                tr("Desk not connected")
            }),
        );
        ui.add_space(8.0);

        let (found, suggested) = {
            let ports = self
                .ports
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (ports.listed.clone(), ports.suggested.clone())
        };
        if self.chosen.is_empty() {
            self.chosen = suggested.unwrap_or_default();
        }
        let value = cx.v.port.clone().unwrap_or_else(|| self.chosen.clone());
        // The last port stays listed when it is unplugged, so its name is visible.
        let mut listed: Vec<&str> = Vec::new();
        for port in found
            .iter()
            .map(String::as_str)
            .chain([value.as_str(), wifi::HOST])
        {
            if !port.is_empty() && !listed.contains(&port) {
                listed.push(port);
            }
        }

        let choice = PortChoice {
            value: &value,
            listed: &listed,
        };
        let refresh = self.port_row(ui, cx, &choice);
        if refresh {
            self.refresh(cx);
        }
        ui.add_space(14.0);
        line(ui, p.line);
    }

    /// The list of ports with the button that connects. True when the list was opened.
    fn port_row(&mut self, ui: &mut Ui, cx: &Cx<'_>, choice: &PortChoice<'_>) -> bool {
        let value = choice.value;
        let connected = cx.v.port.is_some();
        let busy = self.busy.load(Ordering::Relaxed);
        let mut refresh = false;
        // From the right, so the list of ports takes what the button leaves.
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 20.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                let (label, style) = if connected {
                    (tr("Disconnect"), kit::Button::Normal)
                } else {
                    (tr("Connect"), kit::Button::Primary)
                };
                let enabled = !busy && (connected || !self.chosen.is_empty());
                ui.add_enabled_ui(enabled, |ui| {
                    if kit::button(ui, label, style).clicked() {
                        self.toggle(cx, connected);
                    }
                });
                if busy {
                    ui.spinner();
                }
                ui.add_enabled_ui(!connected, |ui| {
                    let shown = if value.is_empty() {
                        tr("Select port").to_owned()
                    } else {
                        port_name(value)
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
            if ui.selectable_label(on, port_name(port)).clicked() {
                port.clone_into(&mut self.chosen);
            }
        }
    }

    fn toggle(&self, cx: &Cx<'_>, connected: bool) {
        cx.link.take_over();
        let (busy, port) = (Arc::clone(&self.busy), self.chosen.clone());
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

fn advanced(ui: &mut Ui, cx: &mut Cx<'_>) {
    ui.add_space(8.0);
    kit::section(ui, "advanced", tr("Advanced settings"), false, |ui| {
        let available = !cx.draft.dirty() && cx.v.port.is_none() && !cx.v.game;
        let hint = if available {
            tr("Explore the digital twin with simulated inputs.")
        } else {
            tr("Disconnect the desk and SimRail and save any profile changes first.")
        };
        row(ui, tr("Local demo"), Some(hint), |ui| {
            ui.add_enabled_ui(available, |ui| {
                if kit::button(ui, tr("Start demo"), kit::Button::Normal).clicked() {
                    cx.nav.start_demo = true;
                    cx.nav.go(Page::Telemetry);
                }
            });
        });
    });
}

/// The port that is shown, and those to choose from.
struct PortChoice<'a> {
    value: &'a str,
    listed: &'a [&'a str],
}

fn port_name(port: &str) -> String {
    if port == wifi::HOST {
        "Wi-Fi".to_owned()
    } else {
        port.to_owned()
    }
}

/// Wiring, Wi-Fi and updates restart the controller, so they stay on its own page.
fn controller(ui: &mut Ui, cx: &Cx<'_>) {
    let p = Palette::get();
    let mut hint = cx.v.config.as_ref().map_or_else(String::new, |config| {
        let version = format(
            "firmware {version}",
            &[Value::new("version", &config.version)],
        );
        std::format!("{}, {version}. ", config.board)
    });
    hint += tr("Opens the page of the desk in your browser.");
    if cx.v.wireless() {
        hint += " ";
        hint += tr(
            "It asks for a name and a password: dragonbridge, and what the desk shows on its page Status.",
        );
    }
    ui.add_space(14.0);
    heading_and_hint(ui, tr("Modules, Wi-Fi and updates"), Some(&hint));
    ui.add_space(8.0);
    ui.add_enabled_ui(cx.v.port.is_some(), |ui| {
        if kit::button(ui, tr("Open"), kit::Button::Normal).clicked() {
            let host = if cx.v.wireless() {
                wifi::HOST
            } else {
                "192.168.7.1"
            };
            ui.ctx()
                .open_url(OpenUrl::new_tab(std::format!("http://{host}")));
        }
    });
    ui.add_space(14.0);
    line(ui, p.line);
}

fn open_editor(cx: &mut Cx<'_>) {
    let active = cx.v.profile.as_ref().map(|p| p.name.clone());
    cx.nav.open_editor(active);
}

fn column(ui: &mut Ui, rect: Rect, salt: &str, add: impl FnOnce(&mut Ui)) {
    let builder = UiBuilder::new()
        .max_rect(rect.shrink2(vec2(INSET + 4.0, INSET)))
        .id_salt(salt);
    ui.scope_builder(builder, |ui| {
        egui::ScrollArea::vertical()
            .id_salt(salt)
            .auto_shrink(false)
            .show(ui, add);
    });
}

fn line(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, color);
}

/// A row of the list: what it is on the left, the control on the right, in the middle of its height.
fn row(ui: &mut Ui, title: &str, hint: Option<&str>, add: impl FnOnce(&mut Ui)) {
    ui.add_space(12.0);
    let width = ui.available_width();
    let text = (width - CONTROL - 14.0).max(0.0);
    let left = Layout::top_down(Align::Min);
    let used = ui
        .allocate_ui_with_layout(vec2(width, 36.0), left, |ui| {
            ui.set_min_height(36.0);
            ui.set_max_width(text);
            ui.spacing_mut().item_spacing.y = 2.0;
            // A title alone stands in the middle too.
            if hint.is_none() {
                ui.add_space(8.0);
            }
            heading_and_hint(ui, title, hint);
        })
        .response
        .rect;
    let right = Rect::from_x_y_ranges(
        used.left() + width - CONTROL..=used.left() + width,
        used.y_range(),
    );
    let layout = Layout::right_to_left(Align::Center);
    ui.scope_builder(UiBuilder::new().max_rect(right).layout(layout), add);
    ui.add_space(12.0);
    line(ui, Palette::get().line);
}

/// A dropdown named for a screen reader.
fn choose(ui: &mut Ui, id: &str, label: &str, chosen: &mut usize, options: &[&str]) {
    let menu = kit::dropdown(ui, id, chosen, options);
    let shown = options.get(*chosen).copied().unwrap_or_default();
    let name = std::format!("{label}: {shown}");
    menu.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name));
}

fn heading_and_hint(ui: &mut Ui, title: &str, hint: Option<&str>) {
    let p = Palette::get();
    ui.label(RichText::new(title).font(heading(16.0)).color(p.ink));
    if let Some(hint) = hint {
        note(ui, hint);
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable as _;

    use super::*;
    use crate::testing::{Language, picture, window};

    #[test]
    fn the_theme_and_the_log_are_chosen_here() {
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
        let log = window.get_all_by_label("Open").nth(1).unwrap();
        log.click();
        window.run();
        assert!(window.state().nav.log_open);
    }

    #[test]
    fn leaving_with_changes_asks_first() {
        let mut window = window(Language::Polish, Page::Settings);
        let app = window.state_mut();
        let v = app.link.view();
        app.draft.change(&v, |p| p.locomotive = "Other".into());
        window.run();
        picture(&mut window, "settings-pl");
        window.get_all_by_label("Otwórz").next().unwrap().click();
        window.run();
        window.get_by_label("Odrzuć").click();
        window.run();
        assert!(!window.state().draft.dirty());
        assert_eq!(window.state().nav.page, Page::Editor);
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
    fn the_demo_needs_a_free_app_and_about_shows_the_licences() {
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
        window.get_by_label("Advanced settings").click();
        window.run();
        picture(&mut window, "settings-demo");
        window.set_size(egui::vec2(1024.0, 600.0));
        window.run();
        picture(&mut window, "settings-small");
        window.get_by_label("Start demo").scroll_to_me();
        window.run();
        window.get_by_label("Start demo").click();
        window.run();
        assert!(window.state().demo.is_on());
        assert_eq!(window.state().nav.page, Page::Telemetry);
    }
}
