//! What happened in the app, and the report for help.

use cab_bridge_ui::Choice;
use std::time::SystemTime;

use cab_bridge::error::BridgeError;
use cab_bridge_diagnostics::{Event, EventId, Section};
use cab_bridge_ui as kit;
use cab_bridge_ui::Palette;
use egui::{Align, Layout, RichText, Sense, Ui, WidgetInfo};
use egui_lucide::Lucide;
use tracing::Level;

use super::Panel;
use crate::i18n::{self, tr};
use crate::live::{Link, View};
use crate::page::Cx;
use cab_bridge_ui::note;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Filter {
    #[default]
    All,
    Problems,
    Errors,
}

impl Filter {
    fn takes(self, level: Level) -> bool {
        // The worst level is the smallest one.
        match self {
            Self::All => true,
            Self::Problems => level <= Level::WARN,
            Self::Errors => level == Level::ERROR,
        }
    }
}

#[derive(Default)]
pub struct Diagnostics {
    filter: Filter,
    /// The event whose details are shown.
    open: Option<EventId>,
    /// Bring that one into view.
    scroll: bool,
}

impl Diagnostics {
    pub fn open(&mut self, event: EventId) {
        *self = Self {
            open: Some(event),
            scroll: true,
            ..Self::default()
        };
    }

    pub fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>, tests: &Panel) {
        if kit::wide_button(ui, tr("Save report"), kit::Button::Normal).clicked() {
            save(cx, tests);
        }
        ui.add_space(4.0);
        note(
            ui,
            tr(
                "The report stays on this computer. It has the log, the settings and the state of the desk, without the Wi-Fi password of the desk.",
            ),
        );
        ui.add_space(8.0);
        // Shows the data from the desk over the page.
        if kit::wide_button(ui, tr("Data from the desk"), kit::Button::Normal).clicked() {
            cx.nav.log_open = !cx.nav.log_open;
        }
        ui.add_space(12.0);
        let filters = [
            Choice::new(Filter::All, tr("All events")),
            Choice::new(Filter::Problems, tr("Problems")),
            Choice::new(Filter::Errors, tr("Only errors")),
        ];
        kit::segmented(ui, &mut self.filter, &filters);
        ui.add_space(8.0);
        let (events, filter) = (cx.log.events(), self.filter);
        let mut shown = events
            .iter()
            .rev()
            .filter(|e| filter.takes(e.level))
            .peekable();
        if shown.peek().is_none() {
            note(ui, tr("No events"));
        }
        for event in shown {
            self.row(ui, event);
        }
    }

    fn row(&mut self, ui: &mut Ui, event: &Event) {
        let p = Palette::get();
        let open = self.open == Some(event.id);
        let (picture, color, level) = match event.level {
            Level::ERROR => (Lucide::CircleAlert, p.danger, tr("Error")),
            Level::WARN => (Lucide::TriangleAlert, p.warning, tr("Warning")),
            _ => (Lucide::Info, p.dim, tr("Information")),
        };
        let text = event.shown.as_deref().unwrap_or_else(|| tr(&event.text));
        let text = match event.times {
            1 => text.to_owned(),
            times => format!("{text} ×{times}"),
        };
        let time = event.time.strftime("%H:%M:%S").to_string();
        let row = ui.scope(|ui| {
            ui.set_width(ui.available_width());
            ui.add_space(8.0);
            ui.horizontal_top(|ui| {
                ui.label(
                    RichText::new(&time)
                        .monospace()
                        .size(cab_bridge_ui::size::SMALL)
                        .color(p.dim),
                );
                ui.add(kit::icon(picture, kit::ICON, color));
                let fold = if open {
                    Lucide::ChevronUp
                } else {
                    Lucide::ChevronDown
                };
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    ui.add(kit::icon(fold, kit::ICON, p.dim));
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.label(
                            RichText::new(&text)
                                .size(cab_bridge_ui::size::NOTE)
                                .color(p.ink),
                        );
                    });
                });
            });
            ui.add_space(8.0);
        });
        let head = row.response.interact(Sense::click());
        let label = format!("{time} {level}: {text}");
        head.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, open, &label));
        if head.hovered() || head.has_focus() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        kit::focus_ring(ui, &head);
        if head.clicked() {
            self.open = (!open).then_some(event.id);
        }
        if open {
            if std::mem::take(&mut self.scroll) {
                head.scroll_to_me(Some(Align::Center));
            }
            details(ui, event);
        }
        kit::line(ui);
    }
}

fn details(ui: &mut Ui, event: &Event) {
    let p = Palette::get();
    let mut line = |name: &str, text: &str| {
        ui.label(
            RichText::new(name)
                .size(cab_bridge_ui::size::SMALL)
                .color(p.dim),
        );
        let text = RichText::new(text)
            .monospace()
            .size(cab_bridge_ui::size::SMALL)
            .color(p.ink);
        ui.add(egui::Label::new(text).wrap().selectable(true));
        ui.add_space(8.0);
    };
    if let Some(cause) = &event.cause {
        line(tr("Cause"), cause);
    }
    line(tr("In the log"), &event.text);
    line(tr("Source"), &event.source);
}

fn save(cx: &mut Cx<'_>, tests: &Panel) {
    let today = jiff::ZonedDateTime::now().strftime("%Y-%m-%d");
    let dialog = rfd::FileDialog::new()
        .add_filter("TXT", &["txt"])
        .set_file_name(format!("cab-bridge-{today}.txt"));
    let Some(path) = dialog.save_file() else {
        return;
    };
    match cx
        .log
        .write_report(&path, &sections(cx.v, cx.link, cx.gpu, tests))
    {
        Ok(()) => cx.nav.say(tr("Report saved")),
        Err(e) => cx.nav.fail(&BridgeError::Export(e)),
    }
}

/// What the app knows about itself, the computer and the desk.
pub(super) fn sections(
    v: &View,
    link: &Link,
    gpu: Option<&egui_wgpu::RenderState>,
    tests: &Panel,
) -> [Section; 5] {
    let gpu = gpu.map(|g| g.adapter.get_info());
    let app = format!(
        "version: {}\ntime: {}\nsystem: {} {}\ngraphics: {}\nlanguage: {}\ngame: {} on port {}\ngame connected: {}\nvehicle: {}",
        env!("CARGO_PKG_VERSION"),
        jiff::ZonedDateTime::now(),
        std::env::consts::OS,
        std::env::consts::ARCH,
        gpu.map_or_else(|| "none".into(), |g| format!("{} ({})", g.name, g.backend)),
        i18n::language(),
        v.chosen_game.id,
        v.chosen_game.port,
        v.game,
        v.profile.as_ref().map_or("none", |p| p.name.as_str()),
    );
    // By name and not all of it: the password of the desk stays out, and so does what is added later.
    let settings = link.bridge().lock().user_settings.clone();
    let settings = format!(
        "last vehicle: {:?}\nlast port: {:?}\nconnects by itself: {}\nto the game: {:?}\nknows the password of the desk: {}\nstored stops: {:#?}",
        settings.last_profile,
        settings.last_serial,
        settings.auto_connect,
        settings.bridge_mode,
        settings.desk_key.is_some(),
        settings.calibrations,
    );
    let desk = format!(
        "port: {:?}\nreceiving: {}\nsettings: {:#?}\nstate: {}",
        v.port,
        v.receiving(),
        v.config,
        tests.report(v.config.as_ref(), v.live.as_ref(), SystemTime::now()),
    );
    let vehicle = v.profile.as_ref();
    let vehicle = vehicle.map_or_else(String::new, |p| {
        serde_json::to_string_pretty(p).unwrap_or_else(|e| e.to_string())
    });
    // The bridge keeps the line with the password out of these.
    let lines = v.log.iter().rev().take(100).rev();
    let lines: Vec<_> = lines.map(|l| format!("{} {}", l.time, l.shown())).collect();
    [
        ("App", app),
        ("Settings", settings),
        ("Desk", desk),
        ("Vehicle", vehicle),
        ("Last lines of the desk", lines.join("\n")),
    ]
    .map(|(title, text)| Section { title, text })
}
