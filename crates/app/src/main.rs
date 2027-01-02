//! The CabBridge app.

// No console window beside it on Windows. Its log goes into a file.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// Only for its feature. See Cargo.toml.
#[cfg(windows)]
use wgpu as _;

mod about;
mod auto_connect;
mod buttons;
mod buttons_picture;
mod controller;
mod desk_buttons;
mod desk_page;
mod desk_stage;
#[cfg(debug_assertions)]
mod drive;
mod editor;
mod errors;
mod feels;
mod functions;
mod haptics;
mod haptics_controls;
mod haptics_curve;
mod haptics_device;
mod haptics_graph;
mod haptics_simulator;
mod i18n;
mod lcd;
mod lever;
mod levers;
mod levers_assignment;
mod levers_calibration;
mod levers_haptics;
mod live;
mod log_drawer;
mod logo;
mod number;
mod page;
mod prefs;
#[cfg(test)]
mod profile_tests;
mod readout;
mod ready;
mod screen;
mod service;
mod settings;
mod signals;
mod sketch;
mod telemetry;
mod twin;
mod vehicles;
mod viewport;
mod virtual_desk;
mod widgets;

use crate::i18n::{Value, format};
use std::fs::{File, TryLockError};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use cab_bridge_diagnostics::{EventId, Log, Started};
use cab_bridge_ui as kit;
use egui::{Align2, Color32, Key, Rangef, Rect, Sense, Stroke, UiBuilder, pos2, vec2};
use egui_lucide::Lucide;

use cab_bridge_ui::{INSET, heading, paint_icon};
use cab_bridge_ui::{Mood, Palette, Unsaved};
use i18n::{Language, tr};
use live::{Link, View};
use page::{Content, Cx, Draft, Nav, Notice, Page};
use prefs::{Prefs, Theme};
use widgets::ask_to_save;

const HEADER: f32 = 66.0;
const SAVE_BAR: f32 = 52.0;
/// How long a good message stays.
const NOTICE: Duration = Duration::from_secs(6);

/// Every page keeps its state while another one is open.
#[derive(Default)]
struct Pages {
    levers: levers::Levers,
    buttons: buttons::Buttons,
    screen: screen::Screen,
    telemetry: telemetry::Telemetry,
    vehicles: vehicles::Vehicles,
    editor: editor::Editor,
    haptics: haptics::Haptics,
    service: service::Service,
    settings: settings::Settings,
}

impl Pages {
    /// None is the first page, which has nothing of its own.
    fn get(&mut self, page: Page) -> &mut dyn Content {
        match page {
            Page::Desk => &mut self.telemetry,
            Page::Levers => &mut self.levers,
            Page::Buttons => &mut self.buttons,
            Page::Screen => &mut self.screen,
            Page::Vehicles => &mut self.vehicles,
            Page::Editor => &mut self.editor,
            Page::Haptics => &mut self.haptics,
            Page::Service => &mut self.service,
            Page::Settings => &mut self.settings,
        }
    }
}

/// A message with the time it came.
struct Said {
    notice: Notice,
    since: Instant,
}

struct App {
    desk: viewport::Viewport,
    link: Link,
    nav: Nav,
    draft: Draft,
    prefs: Prefs,
    pages: Pages,
    virtual_desk: virtual_desk::VirtualDesk,
    drawer: log_drawer::LogDrawer,
    log: Log,
    /// The language the bridge knows.
    language: Language,
    /// The newest at the end, which is the one that shows. Errors wait below it until they are closed.
    notices: Vec<Said>,
    /// Frames came in during the last pass.
    received: bool,
    /// The window was asked to close while something was unsaved.
    closing: bool,
    /// The window is gone: a second start gets no answer any more.
    gone: Arc<AtomicBool>,
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        bridge: cab_bridge::state::Bridge,
        prefs: Prefs,
        log: Log,
        crash: Option<EventId>,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        cab_bridge_ui::install(&cc.egui_ctx);
        #[cfg(debug_assertions)]
        drive::install(&cc.egui_ctx);
        i18n::install();
        let language = prefs.language();
        cab_bridge::commands::profile::set_language(language, &bridge);
        let ctx = cc.egui_ctx.clone();
        let mut nav = Nav::default();
        if crash.is_some() {
            nav.tell_of_a_crash(crash);
        }
        Ok(Self {
            desk: viewport::Viewport::new()?,
            link: Link::new(bridge, move || ctx.request_repaint()),
            nav,
            draft: Draft::default(),
            prefs,
            pages: Pages::default(),
            virtual_desk: virtual_desk::VirtualDesk::default(),
            drawer: log_drawer::LogDrawer::default(),
            log,
            language,
            notices: Vec::new(),
            received: false,
            closing: false,
            gone: Arc::default(),
        })
    }

    fn header(&mut self, ui: &mut egui::Ui, rect: Rect, v: &View) {
        let p = Palette::get();
        let y = rect.center().y;
        ui.painter().rect_filled(rect, 0.0, p.card);
        let line = Stroke::new(1.0, p.line);
        ui.painter().hline(rect.x_range(), rect.bottom(), line);
        logo::mark(
            ui,
            Rect::from_center_size(pos2(rect.left() + 44.0, y), vec2(32.0, 32.0)),
        );
        let name =
            Align2::LEFT_CENTER.anchor_size(pos2(rect.left() + 70.0, y), logo::word_size(27.0));
        logo::word(ui, name);

        self.page_tabs(ui, rect, name.right() + 40.0);
        self.header_buttons(ui, rect, v);
    }

    /// The pages from the left.
    fn page_tabs(&mut self, ui: &egui::Ui, rect: Rect, mut left: f32) {
        let p = Palette::get();
        let y = rect.center().y;
        for (page, picture, label) in [
            (Page::Desk, Lucide::Box, tr("Desk")),
            (Page::Vehicles, Lucide::TrainFront, tr("Vehicles")),
            (Page::Service, Lucide::Wrench, tr("Service")),
        ] {
            let active = match page {
                Page::Desk => self.nav.page.beside_the_desk() || self.nav.page == Page::Haptics,
                Page::Vehicles => matches!(self.nav.page, Page::Vehicles | Page::Editor),
                Page::Levers
                | Page::Buttons
                | Page::Screen
                | Page::Editor
                | Page::Haptics
                | Page::Service
                | Page::Settings => self.nav.page == page,
            };
            let ink = if active { p.primary } else { p.dim };
            let text =
                ui.painter()
                    .layout_no_wrap(label.into(), heading(cab_bridge_ui::size::NAME), ink);
            let width = text.size().x + 58.0;
            let at = Rect::from_min_size(pos2(left, rect.top()), vec2(width, rect.height()));
            left += width + 4.0;
            let tab = ui.interact(at, ui.scope_id().with(("page", label)), Sense::click());
            tab.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, label));
            let inside = at.shrink2(vec2(0.0, 12.0));
            if tab.hovered() || tab.has_focus() {
                ui.painter().rect_filled(inside, kit::RADIUS, p.hover);
            }
            kit::focus_ring_at(ui, &tab, inside);
            let tab = kit::with_keys(tab, label, page.keys());
            if active {
                mark_open_page(ui, at.x_range().shrink(8.0), rect.bottom());
            }
            paint_icon(ui, picture, pos2(at.left() + 24.0, y), 18.0, ink);
            ui.painter()
                .galley(pos2(at.left() + 41.0, y - text.size().y / 2.0), text, ink);
            // Opening the page again would throw away what runs on it.
            if tab.clicked() && page != self.nav.page {
                self.nav.go(page);
            }
        }
    }

    /// The state of the desk and the game, the theme and the settings, from the right.
    fn header_buttons(&mut self, ui: &mut egui::Ui, rect: Rect, v: &View) {
        let p = Palette::get();
        let y = rect.center().y;
        let mut right = rect.right() - INSET + 8.0;
        let gear = Rangef::new(right - 32.0, right);
        let mut keys = Page::Settings.keys();
        let mut item = |ui: &mut egui::Ui,
                        picture: Lucide,
                        text: &str,
                        tip: &str,
                        color: Color32,
                        open: bool| {
            let label =
                ui.painter()
                    .layout_no_wrap(text.into(), heading(cab_bridge_ui::size::BODY), p.ink);
            let icon = if text.is_empty() { 32.0 } else { 42.0 };
            let width = label.size().x + icon;
            let at = Rect::from_min_size(pos2(right - width, y - 16.0), vec2(width, 32.0));
            right -= width + 4.0;
            let id = ui.scope_id().with(("header", tip));
            let button = ui.interact(at, id, Sense::click());
            // Only the first one has keys, the settings.
            let button = kit::with_keys(button, tip, keys.take());
            button.widget_info(|| {
                if open {
                    egui::WidgetInfo::selected(egui::Role::Button, true, true, tip)
                } else {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, tip)
                }
            });
            if button.hovered() || button.has_focus() {
                ui.painter().rect_filled(at, kit::RADIUS, p.hover);
            }
            kit::focus_ring_at(ui, &button, at);
            paint_icon(ui, picture, pos2(at.left() + 16.0, y), kit::ICON, color);
            let at = pos2(at.left() + 31.0, y - label.size().y / 2.0);
            ui.painter().galley(at, label, p.ink);
            button.clicked()
        };
        let here = self.nav.page == Page::Settings;
        let ink = if here { p.primary } else { p.dim };
        let mut settings = item(ui, Lucide::Settings, "", tr("Settings"), ink, here);
        if here {
            mark_open_page(ui, gear, rect.bottom());
        }
        let dark = cab_bridge_ui::theme::is_dark();
        let (sun, theme) = if dark {
            (Lucide::Sun, tr("Light theme"))
        } else {
            (Lucide::Moon, tr("Dark theme"))
        };
        if item(ui, sun, "", theme, p.dim, false) {
            self.prefs.values.theme = if dark { Theme::Light } else { Theme::Dark };
        }
        let state = |on: bool| if on { p.success } else { p.dim };
        // The desk page says what the game needs, the settings have nothing about it.
        let game = item(
            ui,
            Lucide::Activity,
            if v.game {
                &v.chosen_game.name
            } else {
                tr("No game")
            },
            &game_text(v),
            state(v.game),
            false,
        );
        let DeskStatus {
            picture,
            text,
            tip,
            color,
        } = desk_status(v);
        settings |= item(ui, picture, text, tip, color, false);
        if game && !self.nav.page.beside_the_desk() {
            self.nav.go(Page::Desk);
        }
        // Opening the page again would throw away what is open on it.
        if settings && !here {
            self.nav.go(Page::Settings);
        }
    }

    /// Appears under every page as long as the vehicle has unsaved changes.
    fn save_bar(&mut self, ui: &mut egui::Ui, rect: Rect, v: &View) {
        let Some(profile) = self.draft.profile(v) else {
            return;
        };
        let p = Palette::get();
        let text = i18n::format(
            "Unsaved changes: {name}",
            &[Value::new("name", profile.title())],
        );
        ui.painter().rect_filled(rect, 0.0, p.card);
        let top = Rect::from_min_size(rect.min, vec2(rect.width(), 2.0));
        ui.painter().rect_filled(top, 0.0, p.primary);
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        let inside = rect.shrink2(vec2(INSET, 0.0));
        ui.scope_builder(UiBuilder::new().max_rect(inside).layout(layout), |ui| {
            if kit::button(ui, tr("Save"), kit::Button::Primary).clicked() {
                self.save_draft();
            }
            if kit::button(ui, tr("Discard changes"), kit::Button::Normal).clicked() {
                self.draft.discard();
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(text)
                            .size(cab_bridge_ui::size::BODY)
                            .color(p.ink),
                    )
                    .truncate(),
                );
            });
        });
    }

    fn save_draft(&mut self) {
        if !self.draft.dirty() {
            return;
        }
        match self.draft.save(&self.link) {
            Ok(()) => self.nav.say(tr("Changes saved")),
            Err(e) => self.nav.fail(&e),
        }
    }

    /// Whether leaving the window or the vehicle would lose something.
    fn dirty(&mut self) -> bool {
        let page = self.nav.page;
        self.draft.dirty() || self.pages.get(page).dirty()
    }

    /// Goes to the page that was asked for, once nothing gets lost by it.
    fn travel(&mut self, ctx: &egui::Context, v: &View, gpu: Option<&egui_wgpu::RenderState>) {
        let Some(next) = self.nav.wanted else { return };
        let page = self.nav.page;
        if next != page && self.pages.get(page).dirty() {
            match ask_to_save(ctx) {
                None => return,
                Some(Unsaved::Stay) => {}
                Some(Unsaved::Save) => _ = self.save_page(v, gpu),
                Some(Unsaved::Discard) => self.pages.get(page).discard(),
            }
            // Refused, or another question comes first.
            if self.pages.get(page).dirty() {
                self.nav.wanted = None;
                return;
            }
        }
        // The editor reads the saved vehicle: changes of the desk pages would be lost under it.
        if next == Page::Editor && self.draft.dirty() {
            match ask_to_save(ctx) {
                None => return,
                Some(Unsaved::Stay) => {}
                Some(Unsaved::Save) => self.save_draft(),
                Some(Unsaved::Discard) => self.draft.discard(),
            }
            if self.draft.dirty() {
                self.nav.wanted = None;
                return;
            }
        }
        self.nav.wanted = None;
        if next != page {
            self.pages.get(page).leave(&self.link);
        }
        self.nav.page = next;
        let mut cx = Cx {
            v,
            link: &self.link,
            nav: &mut self.nav,
            draft: &mut self.draft,
            prefs: &mut self.prefs,
            desk: &mut self.desk,
            log: &self.log,
            gpu,
        };
        self.pages.get(next).open(&mut cx);
    }

    fn shortcuts(&mut self, ui: &egui::Ui, v: &View, gpu: Option<&egui_wgpu::RenderState>) {
        // The haptics editor has keys of its own, and a question is answered first.
        if self.nav.page == Page::Haptics || ui.memory(|m| m.top_modal_layer().is_some()) {
            return;
        }
        let pressed = |key| ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, key));
        let numbers = Page::NUMBERS.into_iter().zip(Page::SHORTCUTS);
        for (key, page) in numbers.chain([(Key::Comma, Page::Settings)]) {
            // Opening the page again would throw away what runs on it.
            if pressed(key) && page != self.nav.page {
                self.nav.go(page);
            }
        }
        if pressed(Key::J) {
            self.nav.log_open = !self.nav.log_open;
        }
        if pressed(Key::S) && !self.save_page(v, gpu) {
            self.save_draft();
        }
    }

    /// True when the open page saves something of its own.
    fn save_page(&mut self, v: &View, gpu: Option<&egui_wgpu::RenderState>) -> bool {
        let page = self.nav.page;
        let mut cx = Cx {
            v,
            link: &self.link,
            nav: &mut self.nav,
            draft: &mut self.draft,
            prefs: &mut self.prefs,
            desk: &mut self.desk,
            log: &self.log,
            gpu,
        };
        self.pages.get(page).save(&mut cx)
    }

    /// The icon of the app asks for a look when the desk goes silent behind the game. Not after a disconnect by hand.
    fn call_for_a_lost_desk(&mut self, ctx: &egui::Context, v: &View) {
        // Nothing else wakes an idle window when the desk goes silent.
        if let Some(time) = v.silent_in() {
            ctx.request_repaint_after(time);
        }
        let receiving = v.receiving();
        let lost = self.received && !receiving && (v.reconnecting || v.port.is_some());
        if lost && !ctx.input(|i| i.focused) {
            let once = egui::UserAttentionType::Informational;
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(once));
        }
        self.received = receiving;
    }

    fn close_guard(&mut self, ctx: &egui::Context, v: &View, gpu: Option<&egui_wgpu::RenderState>) {
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.closing = true;
        }
        if !self.closing {
            return;
        }
        let page = self.nav.page;
        match ask_to_save(ctx) {
            None => return,
            Some(Unsaved::Stay) => {}
            Some(Unsaved::Save) => {
                if self.pages.get(page).dirty() {
                    self.save_page(v, gpu);
                }
                self.save_draft();
            }
            Some(Unsaved::Discard) => {
                self.draft.discard();
                self.pages.get(page).discard();
            }
        }
        self.closing = false;
        // What was refused keeps the window open.
        if !self.dirty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn notices(&mut self, ui: &egui::Ui, free: Rect) {
        let said = self.nav.take_notice();
        self.say(said);
        let problems: Vec<_> = self.link.problems().collect();
        for problem in problems {
            self.nav.fail(&problem);
            let said = self.nav.take_notice();
            self.say(said);
        }
        // Whoever drives looks at the game: an error waits until it is closed.
        self.notices
            .retain(|n| n.notice.mood == Mood::Bad || n.since.elapsed() < NOTICE);
        let Some(Said { notice, since }) = self.notices.last() else {
            return;
        };
        let left = NOTICE.saturating_sub(since.elapsed());
        let left = left.as_secs_f32() / NOTICE.as_secs_f32();
        let passes = notice.mood == Mood::Good;
        let message = kit::Message {
            text: &notice.text,
            mood: notice.mood,
            details: notice.event.map(|_| tr("Details")),
            close: tr("Close"),
            left: passes.then_some(left),
        };
        let pressed = kit::notice(ui.ctx(), free.shrink(INSET), &message);
        if passes {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if pressed == Some(kit::Pressed::Details)
            && let Some(event) = notice.event
        {
            self.nav.show_event(event);
        }
        if pressed.is_some() {
            self.notices.pop();
        }
    }

    /// The same words are there once.
    fn say(&mut self, notice: Option<Notice>) {
        let Some(notice) = notice else { return };
        self.notices.retain(|n| n.notice.text != notice.text);
        let since = Instant::now();
        self.notices.push(Said { notice, since });
    }
}

/// The desk in the header.
struct DeskStatus {
    picture: Lucide,
    text: &'static str,
    tip: &'static str,
    color: Color32,
}

/// A fault has a picture and words of its own: the colour alone is not seen by everyone.
fn desk_status(v: &View) -> DeskStatus {
    let p = Palette::get();
    let fault = |text| DeskStatus {
        picture: Lucide::TriangleAlert,
        text,
        tip: text,
        color: p.warning,
    };
    let connected = |picture, text| DeskStatus {
        picture,
        text,
        tip: tr("Desk connected"),
        color: p.success,
    };
    match &v.port {
        None if v.reconnecting => fault(tr("Looking for the desk")),
        None => DeskStatus {
            picture: Lucide::Unplug,
            text: tr("No desk"),
            tip: tr("Desk not connected"),
            color: p.dim,
        },
        Some(_) if !v.receiving() && !v.waking() => fault(tr("No data from the desk")),
        Some(_) if v.is_virtual() => connected(Lucide::Monitor, tr("Virtual desk")),
        Some(_) if v.wireless() => connected(Lucide::Wifi, "Wi-Fi"),
        Some(_) => connected(Lucide::Usb, "USB"),
    }
}

fn game_text(v: &View) -> String {
    let name = [Value::new("game", &v.chosen_game.name)];
    if v.game {
        format("{game} connected", &name)
    } else {
        format("{game} not connected", &name)
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let language = self.prefs.language();
        let _language = cab_bridge_ui::text::scope(language.id());
        if language != self.language {
            self.language = language;
            self.draft.localize(language);
            self.link.set_language(language);
        }
        let dark = self.prefs.dark(ui.ctx());
        cab_bridge_ui::theme::apply(ui.ctx(), dark);

        self.virtual_desk
            .follow(ui.ctx(), &mut self.nav, &self.link);
        let v = self.link.view();
        self.call_for_a_lost_desk(ui.ctx(), &v);
        let gpu = frame.wgpu_render_state();
        self.pages.haptics.follow(&v);
        self.pages.service.follow(&v, ui.input(|i| i.time));
        // First of all: a question over the window would take the Escape that stops the lever.
        if self.nav.page == Page::Haptics {
            self.pages.haptics.before(ui.ctx(), &v, &self.link);
        }
        #[cfg(target_os = "macos")]
        if [Key::Q, Key::W]
            .into_iter()
            .any(|key| ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, key)))
        {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        #[cfg(target_os = "macos")]
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::M)) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        self.shortcuts(ui, &v, gpu);
        self.close_guard(ui.ctx(), &v, gpu);
        self.travel(ui.ctx(), &v, gpu);

        let whole = ui.max_rect();
        let (top, rest) = whole.split_top_bottom_at_y(whole.top() + HEADER);
        let bar = if self.draft.dirty() { SAVE_BAR } else { 0.0 };
        let (page, save_bar) = rest.split_top_bottom_at_y(rest.bottom() - bar);
        ui.painter().rect_filled(page, 0.0, Palette::get().card);
        self.header(ui, top, &v);

        let mut cx = Cx {
            v: &v,
            link: &self.link,
            nav: &mut self.nav,
            draft: &mut self.draft,
            prefs: &mut self.prefs,
            desk: &mut self.desk,
            log: &self.log,
            gpu,
        };
        let name = cx.nav.page;
        let content = self.pages.get(name);
        if name.beside_the_desk() {
            ui.scope_builder(UiBuilder::new().max_rect(page), |ui| {
                desk_page::show(ui, &mut cx, &mut self.virtual_desk, content);
            });
        } else {
            ui.scope_builder(
                UiBuilder::new().max_rect(page.shrink(INSET)).id_salt(name),
                |ui| {
                    content.show(ui, &mut cx);
                },
            );
        }
        if cx.nav.log_open {
            ui.scope_builder(UiBuilder::new().max_rect(page).id_salt("log"), |ui| {
                self.drawer.show(ui, &mut cx);
            });
        }
        if bar > 0.0 {
            self.save_bar(ui, save_bar, &v);
        }
        self.notices(ui, page);
        self.prefs.follow_zoom(ui.ctx());
        if let Some(problem) = self.prefs.save_changes() {
            self.nav
                .fail(&cab_bridge::error::BridgeError::SaveSettings(problem));
        }
    }

    /// Only the window is kept: what is open on a page starts over.
    fn persist_egui_memory(&self) -> bool {
        false
    }

    fn on_exit(&mut self) {
        self.gone.store(true, Ordering::Relaxed);
        // Also the pages that are not open: a force curve stays on the desk while another page is open.
        let bridge = self.link.bridge();
        self.pages.haptics.follow(&self.link.view());
        self.pages.haptics.quit(bridge);
        self.pages.service.quit(bridge);
        cab_bridge::stop(self.link.bridge());
    }
}

/// Settings and own vehicles. Takes over the folder of `DragonBridge`, as the app was called before.
fn data_folder(all: &std::path::Path) -> std::path::PathBuf {
    let (data, before) = (
        all.join("com.cabbridge.app"),
        all.join("com.dragonbridge.app"),
    );
    if data.exists() || !before.exists() {
        return data;
    }
    // Windows keeps a folder in its place while the old app runs. Then its lock stops this one.
    match std::fs::rename(&before, &data) {
        Ok(()) => data,
        Err(_) => before,
    }
}

/// How often the running app looks whether it was started once more.
const LOOK: Duration = Duration::from_millis(300);

/// What a second start finds.
#[derive(Debug, PartialEq, Eq)]
enum Other {
    /// It came to the front.
    Shown,
    /// It was closing and is gone, and the lock is ours.
    Closed,
    Silent,
}

/// A second start asks the running app, which has the lock, to come to the front.
fn ask_to_show(running: &File, file: &std::path::Path) -> Other {
    if std::fs::write(file, "").is_err() {
        return Other::Silent;
    }
    for _ in 0..10 {
        std::thread::sleep(LOOK);
        if !file.exists() {
            return Other::Shown;
        }
        if running.try_lock().is_ok() {
            return Other::Closed;
        }
    }
    let _taken = std::fs::remove_file(file);
    Other::Silent
}

/// Brings the window to the front when a second start asks for it, until the window is gone.
fn come_when_asked(
    ctx: egui::Context,
    file: std::path::PathBuf,
    gone: Arc<AtomicBool>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(LOOK);
            if gone.load(Ordering::Relaxed) {
                return;
            }
            if std::fs::remove_file(&file).is_ok() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                ctx.request_repaint();
            }
        }
    })
}

fn say_it_runs() {
    i18n::install();
    let system = cab_bridge_ui::text::chosen(i18n::SYSTEM);
    let _language = cab_bridge_ui::text::scope(system);
    rfd::MessageDialog::new()
        .set_title("CabBridge")
        .set_description(tr("CabBridge is already running."))
        .show();
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dirs = directories::BaseDirs::new().ok_or("no home folder")?;
    let data = data_folder(dirs.data_dir());
    std::fs::create_dir_all(&data)?;
    // Two running apps would take the connection to the game from each other. The system frees the file
    // when the process ends.
    let running = File::create(data.join("running.lock"))?;
    let show = data.join("show");
    if let Err(TryLockError::WouldBlock) = running.try_lock() {
        match ask_to_show(&running, &show) {
            Other::Shown => return Ok(()),
            Other::Closed => {}
            Other::Silent => {
                say_it_runs();
                return Ok(());
            }
        }
    }
    // From a time when nobody took it.
    let _none = std::fs::remove_file(&show);
    let Started { log, crash } = cab_bridge_diagnostics::start(&data);
    let prefs = Prefs::load(data.join("window.json"));
    // The place and the size of the window. eframe keeps it on a screen that is there.
    let window = data.join("window.ron");
    let ctx = egui::Context::default();
    ctx.set_embed_viewports(false);
    prefs.restore_zoom(&ctx);
    let bridge = cab_bridge::start(data, cab_bridge::profile::profiles_dir());
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("CabBridge")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!(
                "../icons/128x128@2x.png"
            ))?)
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([1024.0, 600.0]),
        // The menu of winit quits at once, without the question about unsaved changes.
        #[cfg(target_os = "macos")]
        event_loop_builder: Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS as _;
            builder.with_default_menu(false);
        })),
        persistence_path: Some(window),
        ..Default::default()
    };
    let create = move |cc: &eframe::CreationContext<'_>| -> Result<Box<dyn eframe::App>, _> {
        let app = App::new(cc, bridge, prefs, log, crash)?;
        app.link.resume();
        let _until_gone = come_when_asked(cc.egui_ctx.clone(), show, Arc::clone(&app.gone));
        Ok(Box::new(app))
    };
    Ok(eframe::run_native_ext(
        "CabBridge",
        options,
        Some(ctx),
        Box::new(create),
    )?)
}

/// The line under the page that is open, at the lower edge of the header.
fn mark_open_page(ui: &egui::Ui, across: Rangef, bottom: f32) {
    let line = Rect::from_x_y_ranges(across, bottom - 3.0..=bottom);
    ui.painter().rect_filled(line, 0.0, Palette::get().primary);
}

/// A window with a made-up desk, for the tests of the pages. It opens no port and connects to no game.
#[cfg(test)]
mod testing {
    pub use crate::i18n::Language;
    use cab_bridge::profile::ProfileDirs;
    use cab_bridge::state::{AppState, Bridge};
    use egui_kittest::Harness;
    use egui_kittest::wgpu::{create_render_state, default_wgpu_setup};
    use egui_wgpu::wgpu::{Backends, PollType, PowerPreference};
    use egui_wgpu::{RendererOptions, WgpuSetup, WgpuSetupExisting};
    use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

    use super::*;

    pub type Window = Harness<'static, App>;

    /// The app opens the graphics driver once, so all tests share one too. Vulkan on Linux crashes when several come and go
    /// at the same time.
    static GRAPHICS: LazyLock<WgpuSetup> = LazyLock::new(|| {
        let mut setup = default_wgpu_setup();
        if let WgpuSetup::CreateNew(new) = &mut setup {
            // Without OpenGL, which only one thread may use.
            new.instance_descriptor.backends = Backends::PRIMARY;
            if cfg!(windows) {
                // Use a graphics card where there is one: the fallback of Windows 11 24H2 crashes at the scene.
                new.native_adapter_selector = None;
                new.power_preference = PowerPreference::HighPerformance;
            }
        }
        let state = create_render_state(setup, RendererOptions::PREDICTABLE);
        WgpuSetup::Existing(WgpuSetupExisting {
            instance: state.instance,
            adapter: state.adapter,
            device: state.device,
            queue: state.queue,
        })
    });

    /// Without a graphics card a processor draws all windows, and many at once take too much time and memory.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    thread_local! {
        /// Until the end of the test, which has a thread of its own.
        static TURN: MutexGuard<'static, ()> =
            ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    }

    /// Waits for all frames so far. A processor may need longer for them than the ten seconds that a picture waits.
    fn finish_drawing() {
        if let WgpuSetup::Existing(graphics) = &*GRAPHICS {
            graphics.device.poll(PollType::wait_indefinitely()).unwrap();
        }
    }

    /// The Impuls at the desk, driving: connected, calibrated and with the game.
    pub fn window(language: Language, page: Page) -> Window {
        TURN.with(|_| ());
        let mut prefs = Prefs::default();
        prefs.values.language = Some(language);
        let mut window = Harness::builder()
            .with_size([1600.0, 1000.0])
            // Finished work of the other thread wakes the window for some more frames.
            .with_max_steps(20)
            .wgpu_setup(GRAPHICS.clone())
            .build_eframe(|cc| {
                let bundled =
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../profiles");
                // Nothing is saved: the folder of the user does not exist.
                let user = std::env::temp_dir().join("cab-bridge-no-profiles");
                let state = AppState {
                    bridge_mode: cab_bridge::settings::BridgeMode::Mqtt,
                    profile_dirs: ProfileDirs { user, bundled },
                    ..Default::default()
                };
                App::new(cc, Bridge::new(state), prefs, Log::default(), None).unwrap()
            });
        window.state().link.change(|v| {
            v.profile = serde_json::from_str(include_str!("../../../profiles/impuls2-desk.json")).ok();
            v.controller.axes = vec![8192, 0, -1, -1, -1, -1, -1, -1, 0];
            v.simulator.timestamp = 1;
            v.config = serde_json::from_str(r#"{"board":"Pico 2 W","version":"3.3.0","revision":7,"layout":1,"levers":[
                {"source":6,"points":7,"low":0,"neutral":8192,"high":16383,"zone":4,"emergency":0,"brake":0,"feel":1,"strength":100,"damping":0},
                {"source":10,"points":7,"low":0,"neutral":8192,"high":16383,"zone":4,"emergency":0,"brake":1,"feel":10,"strength":100,"damping":0}]}"#).ok();
            v.live = serde_json::from_str(r#"{"revision":7,"lampSupply":true,"powerBoard":true,"portMv":20000,"lampVolts":true,"playing":false,"lights":"8000000000000000",
                "levers":[{"raw":8192,"value":8192,"status":1,"temperature":35,"motor":3,"fault":0},{"raw":0,"value":0,"status":1,"temperature":35,"motor":3,"fault":0}]}"#).ok();
            v.port = Some("USB".into());
            v.game = true;
            v.hear_a_frame();
        });
        window.state_mut().nav.go(page);
        window.run();
        window
    }

    /// Draws the window, and saves the picture into the folder `PICTURES` when that is set.
    pub fn picture(window: &mut Window, name: &str) -> image::RgbaImage {
        finish_drawing();
        let picture = window.render().unwrap();
        if let Some(folder) = std::env::var_os("PICTURES") {
            let file = std::path::Path::new(&folder).join(format!("{name}.png"));
            picture.save(file).unwrap();
        }
        picture
    }
}

#[cfg(test)]
mod tests {
    use cab_bridge_scene::Shot;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    use super::testing::{picture, window};
    use super::*;

    #[test]
    fn the_header_marks_the_settings_only_while_they_are_open() {
        let header = |page, name| {
            let mut window = window(Language::English, page);
            let gear = window.get_by_role_and_label(egui::Role::Button, "Settings");
            let marked = gear.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
            // The line under the gear at the right end of the header.
            (marked, *picture(&mut window, name).get_pixel(1564, 64))
        };
        let (marked, line) = header(Page::Settings, "header-settings");
        let (other, plain) = header(Page::Desk, "header-desk");
        assert!(
            marked && !other,
            "marked in the settings: {marked}, on the desk: {other}"
        );
        assert_ne!(line, plain, "no line under the gear");
    }

    #[test]
    fn the_window_shows_the_desk_and_turns_to_a_part() {
        let mut window = window(Language::Polish, Page::Desk);
        window.get_by_label("Gotowy do jazdy");
        let blue = picture(&mut window, "desk-light").get_pixel(560, 690).0;
        assert!(blue[2] > blue[0] + 20, "no desk in the picture: {blue:?}");
        window.get_all_by_label("Hamulec").next().unwrap().click();
        window.run();
        assert_eq!(
            (window.state().nav.page, window.state().nav.lever),
            (Page::Levers, 1)
        );
        assert_eq!(window.state().desk.shot(), Shot::TrainBrake);
    }

    #[test]
    fn the_theme_changes_and_a_lost_desk_is_said() {
        let mut window = window(Language::English, Page::Desk);
        window.get_by_label("Ready to drive");
        window.get_by_label("Dark theme").click();
        window.run();
        window.get_by_label("Light theme");
        picture(&mut window, "desk-dark");
        window.state().link.change(|v| v.port = None);
        window.run();
        window.get_by_label("Connect the desk");
    }

    #[test]
    fn the_desk_has_other_cameras() {
        let mut window = window(Language::English, Page::Desk);
        window.state_mut().desk.look(Shot::Overhead);
        window.run();
        assert_eq!(window.state().desk.shot(), Shot::Overhead);
        picture(&mut window, "desk-overhead");
    }

    #[test]
    fn another_language_keeps_unsaved_changes() {
        let mut window = window(Language::English, Page::Desk);
        let app = window.state_mut();
        let v = app.link.view();
        app.draft.change(&v, |p| p.axes[1].name = "Mine".into());
        app.prefs.values.language = Some(Language::Polish);
        window.run();
        let app = window.state();
        assert!(app.draft.dirty());
        let v = app.link.view();
        let axes = &app.draft.profile(&v).unwrap().axes;
        assert_eq!(
            (axes[0].name.as_str(), axes[1].name.as_str()),
            ("Jazda/Hamulec", "Mine")
        );
    }

    #[test]
    fn changes_ask_for_a_save_and_can_be_undone() {
        let mut window = window(Language::English, Page::Desk);
        let app = window.state_mut();
        let v = app.link.view();
        app.draft.change(&v, |p| p.locomotive = "Other".into());
        window.run();
        window.get_by_label("Unsaved changes: Other");
        picture(&mut window, "save-bar");
        window.get_by_label("Discard changes").click();
        window.run();
        assert!(!window.state().draft.dirty());
    }

    /// The menu of macOS would end the app at once. Closing the window asks first.
    #[test]
    fn quitting_asks_about_unsaved_changes() {
        let mut window = window(Language::English, Page::Desk);
        let app = window.state_mut();
        let v = app.link.view();
        app.draft.change(&v, |p| p.locomotive = "Other".into());
        window.run();
        if cfg!(target_os = "macos") {
            window.input_mut().events.push(egui::Event::Key {
                key: Key::Q,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            });
            window.step();
            let asked = window.output().viewport_output.values();
            let mut asked = asked.flat_map(|v| &v.commands);
            assert!(asked.any(|c| matches!(c, egui::ViewportCommand::Close)));
        }
        let root = window.input_mut().viewports.entry(egui::ViewportId::ROOT);
        root.or_default().events.push(egui::ViewportEvent::Close);
        window.step();
        let answers = window.output().viewport_output.values();
        let mut answers = answers.flat_map(|v| &v.commands);
        assert!(answers.any(|c| matches!(c, egui::ViewportCommand::CancelClose)));
        window.run();
        window.get_by_label("Save them before you go on?");
    }

    /// Every page that has keys opens with them, and the settings with those of other programs.
    #[test]
    fn a_page_opens_with_its_keys() {
        let mut window = window(Language::English, Page::Desk);
        for page in [Page::Settings, Page::Vehicles, Page::Service, Page::Buttons] {
            let keys = page.keys().unwrap();
            window.key_press_modifiers(keys.modifiers, keys.logical_key);
            window.run();
            assert_eq!(window.state().nav.page, page);
        }
        assert_eq!(Page::Settings.keys().unwrap().logical_key, Key::Comma);
        assert!(Page::Editor.keys().is_none());
    }

    /// The ring of the focus, not only the shade of the pointer.
    #[test]
    fn the_focus_can_be_seen_in_the_header() {
        let mut window = window(Language::English, Page::Desk);
        let tab = |window: &testing::Window| {
            window
                .get_by_role_and_label(egui::Role::Button, "Vehicles")
                .rect()
        };
        let at = tab(&window);
        let edge = pos2(at.center().x, at.top() + 12.0);
        let ink = |window: &mut testing::Window, name| {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a place in the window"
            )]
            let (x, y) = (edge.x as u32, edge.y as u32);
            picture(window, name).get_pixel(x, y).0
        };
        let before = ink(&mut window, "focus-none");
        window
            .get_by_role_and_label(egui::Role::Button, "Vehicles")
            .focus();
        window.run();
        let after = ink(&mut window, "focus-tab");
        assert!(before[0] > 200 && after[0] < 100, "{before:?} {after:?}");
    }

    #[test]
    fn a_desk_that_went_silent_is_said_in_words() {
        let mut window = window(Language::Polish, Page::Desk);
        window.set_size(vec2(1280.0, 720.0));
        window.get_by_label("Ciemny").click();
        window.run();
        picture(&mut window, "status-connected");
        window.input_mut().focused = false;
        window.state().link.change(|v| v.heard = None);
        window.step();
        let commands = window.output().viewport_output.values();
        let mut commands = commands.flat_map(|v| &v.commands);
        assert!(commands.any(|c| matches!(c, egui::ViewportCommand::RequestUserAttention(_))));
        window.run();
        window.get_by_role_and_label(egui::Role::Button, "Pulpit nie wysyła danych");
        picture(&mut window, "status-silent");
        window.state().link.change(|v| {
            v.port = None;
            v.reconnecting = true;
        });
        window.run();
        window.get_by_role_and_label(egui::Role::Button, "Szukam pulpitu");
        picture(&mut window, "status-lost");
    }

    #[test]
    fn the_game_in_the_header_leads_to_what_it_needs() {
        let mut window = window(Language::English, Page::Service);
        window.state().link.change(|v| v.game = false);
        window.run();
        let role = egui::Role::Button;
        window
            .get_by_role_and_label(role, "SimRail not connected")
            .click();
        window.run();
        assert_eq!(window.state().nav.page, Page::Desk);
        window.get_by_label("Before driving");
    }

    #[test]
    fn whoever_has_no_desk_can_try_the_virtual_one() {
        let mut window = window(Language::Polish, Page::Desk);
        window.state().link.change(|v| v.port = None);
        window.run();
        picture(&mut window, "first-start");
        window.get_by_label("Pulpit z Wi-Fi wybierzesz w ustawieniach.");
        window.get_by_label("Wypróbuj bez pulpitu");
        // Not for somebody whose desk is only unplugged.
        let last = cab_bridge::settings::SerialConfig {
            port: "COM3".into(),
            baud: live::BAUD,
        };
        let bridge = window.state().link.bridge().clone();
        bridge.lock().user_settings.last_serial = Some(last);
        window.run();
        assert!(window.query_by_label("Wypróbuj bez pulpitu").is_none());
    }

    #[test]
    fn a_second_start_calls_the_first() {
        let file = std::env::temp_dir().join(format!("cabbridge-show-{}", std::process::id()));
        let lock = file.with_extension("lock");
        let first = File::create(&lock).unwrap();
        first.try_lock().unwrap();
        let second = File::create(&lock).unwrap();
        let gone = Arc::<AtomicBool>::default();
        let listens = come_when_asked(egui::Context::default(), file.clone(), Arc::clone(&gone));
        assert_eq!(ask_to_show(&second, &file), Other::Shown);
        // While the first one closes nobody would come.
        gone.store(true, Ordering::Relaxed);
        listens.join().unwrap();
        assert_eq!(ask_to_show(&second, &file), Other::Silent);
        assert!(!file.exists());
        drop(first);
        assert_eq!(ask_to_show(&second, &file), Other::Closed);
        for file in [file, lock] {
            std::fs::remove_file(file).unwrap();
        }
    }

    #[test]
    fn a_window_that_closes_answers_no_second_start() {
        let mut window = window(Language::English, Page::Desk);
        eframe::App::on_exit(window.state_mut());
        assert!(window.state().gone.load(Ordering::Relaxed));
    }

    #[test]
    fn an_idle_window_wakes_up_when_the_desk_goes_silent() {
        let mut window = window(Language::English, Page::Desk);
        let wakes = |window: &mut testing::Window| {
            window.run();
            let wanted = window.output().viewport_output.values();
            wanted.map(|v| v.repaint_delay).min().unwrap()
        };
        window.state().link.change(|v| *v = View::default());
        let never = wakes(&mut window);
        window.state().link.change(View::hear_a_frame);
        let wanted = wakes(&mut window);
        assert!(wanted < never && wanted > Duration::ZERO, "{wanted:?}");
    }

    /// Whoever drives does not look at this window for minutes.
    #[test]
    fn an_error_waits_until_it_is_closed() {
        let mut window = window(Language::English, Page::Desk);
        for text in ["First", "Second", "First"] {
            window.state_mut().nav.complain(text);
            window.run();
        }
        window.state_mut().nav.say("Saved");
        window.run_steps(1);
        let texts = |window: &testing::Window| {
            let all = window.state().notices.iter();
            all.map(|n| n.notice.text.clone()).collect::<Vec<_>>()
        };
        assert_eq!(texts(&window), ["Second", "First", "Saved"]);
        // Long after all of them came.
        let long_ago = Instant::now().checked_sub(NOTICE * 2).unwrap();
        for said in &mut window.state_mut().notices {
            said.since = long_ago;
        }
        window.run();
        assert_eq!(texts(&window), ["Second", "First"]);
        window.get_by_label("First");
        window.get_by_label("Close").click();
        window.run();
        window.get_by_label("Second");
    }

    #[test]
    fn every_page_opens_in_both_languages() {
        for language in Language::ALL {
            let mut window = window(language, Page::Desk);
            for page in Page::SHORTCUTS
                .into_iter()
                .chain([Page::Haptics, Page::Editor])
            {
                window.state_mut().nav.go(page);
                window.run();
                assert_eq!(window.state().nav.page, page);
            }
        }
    }

    #[test]
    fn the_settings_from_before_the_new_name_stay() {
        let all = std::env::temp_dir().join(format!("cabbridge-data-{}", std::process::id()));
        let before = all.join("com.dragonbridge.app");
        std::fs::create_dir_all(&before).unwrap();
        std::fs::write(before.join("settings.json"), "mine").unwrap();
        for _ in 0..2 {
            let data = super::data_folder(&all);
            assert_eq!(data, all.join("com.cabbridge.app"));
            assert_eq!(
                std::fs::read_to_string(data.join("settings.json")).unwrap(),
                "mine"
            );
            assert!(!before.exists());
        }
        // A folder of the new app is never replaced.
        std::fs::create_dir_all(&before).unwrap();
        assert_eq!(super::data_folder(&all), all.join("com.cabbridge.app"));
        assert!(before.exists());
        std::fs::remove_dir_all(all).unwrap();
    }
}
