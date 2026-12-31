//! Supplies, levers, buttons, the lamp test and the service report.

use std::sync::mpsc;
use std::time::SystemTime;

use cab_bridge::commands::controller as desk;
use cab_bridge::state::Bridge;
use cab_bridge_scene::Side;
use cab_bridge_ui as kit;
use egui::{FontId, RichText, Sense, Stroke, StrokeKind, Ui, vec2};
use egui_lucide::Lucide;
use serde_json::json;

use crate::controller::{LeverStatus, Live, Reading};
use crate::desk_buttons::name_of;
use crate::i18n::tr;
use crate::live::Link;
use crate::page::Cx;
use crate::readout::fixed;
use crate::twin::{self, RINGS};
use crate::widgets::side_name;
use cab_bridge_ui::Palette;
use cab_bridge_ui::note;

fn status(of: LeverStatus) -> &'static str {
    match of {
        LeverStatus::Off | LeverStatus::Unknown(_) => tr("Inactive"),
        LeverStatus::Ready => tr("Ready"),
        LeverStatus::NoSensor => tr("No sensor"),
        LeverStatus::NoMagnet => tr("No magnet"),
        LeverStatus::NotCalibrated => tr("Calibration needed"),
        LeverStatus::Searching => tr("Searching"),
        LeverStatus::NoPower => tr("No power"),
    }
}

/// How far a lever went, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Travel {
    pub(super) low: f32,
    pub(super) high: f32,
}

/// A lamp request on its way.
struct Request {
    /// Whether it turns the lamps on.
    on: bool,
    /// Whether the desk took it.
    answer: mpsc::Receiver<bool>,
}

/// The desk that the panel is about.
#[derive(Clone, Copy, Default, PartialEq)]
struct Desk {
    connected: bool,
    /// The revision of its settings.
    revision: Option<u32>,
}

#[derive(Default)]
pub struct Panel {
    /// The panel starts over when the desk changes.
    of: Desk,
    /// The desk was asked to test its lamps and not yet to stop.
    pub(super) lamps_on: bool,
    recording: bool,
    /// What the levers did by [`Side`], and the buttons pressed meanwhile.
    pub(super) ranges: [Option<Travel>; 2],
    pub(super) buttons: Vec<u8>,
    message: Option<&'static str>,
    request: Option<Request>,
}

/// The lamp test is for a desk that stands still with a healthy supply, never while the game drives.
pub(super) fn can_test(live: Option<&Live>) -> bool {
    live.is_some_and(|l| l.is_idle() && l.is_supplied())
}

impl Panel {
    /// Forgets what was recorded. A lamp test that runs is still to be ended.
    pub fn reset(&mut self) {
        *self = Self {
            of: self.of,
            lamps_on: self.lamps_on,
            request: self.request.take(),
            ..Self::default()
        };
    }

    /// Ends a lamp test: the page is left.
    pub fn leave(&mut self, link: &Link) {
        // Its answer would tell of a test that is over.
        self.request = None;
        if std::mem::take(&mut self.lamps_on) {
            link.run(|bridge| desk::test_lamps(false, bridge));
        }
    }

    /// Ends a lamp test before the app does, and waits for the desk.
    pub fn quit(&mut self, bridge: &Bridge) {
        if std::mem::take(&mut self.lamps_on)
            && let Err(e) = desk::test_lamps(false, bridge)
        {
            tracing::warn!(cause = %e.full(), "The lamp test was not stopped");
        }
    }

    pub fn show(&mut self, ui: &mut Ui, cx: &Cx<'_>) {
        let v = cx.v;
        let of = Desk {
            connected: v.port.is_some(),
            revision: v.config.as_ref().and_then(|c| c.revision),
        };
        if self.of != of {
            self.of = of;
            self.reset();
        }
        // A desk that is gone ends its test by itself.
        self.lamps_on &= v.port.is_some();
        self.hear();
        let live = twin::live(v);
        let pressed = if twin::connected(v) {
            twin::pressed(v)
        } else {
            Vec::new()
        };
        if self.recording && live.is_some_and(|l| l.playing == Some(false)) {
            let positions = twin::levers(v).map(|i| i.and_then(|i| twin::position(v, i)));
            self.record(positions, &pressed);
        }

        supplies(ui, v.config.as_ref().map(|c| c.version.as_str()), live);
        ui.add_space(12.0);
        ui.columns(2, |columns| {
            for (side, ui) in Side::ALL.into_iter().zip(columns) {
                let reading = twin::lever(v, side).and_then(|i| live?.levers.get(i));
                lever(ui, side, reading, side.of(self.ranges));
            }
        });
        ui.add_space(12.0);
        kit::line(ui);
        ui.add_space(8.0);
        self.rings(ui, &pressed);
        ui.add_space(4.0);
        note(ui, tr("Move both levers and press the buttons."));
        ui.add_space(8.0);
        if let Some(reason) = held_back(live) {
            note(ui, tr(reason));
            ui.add_space(8.0);
        }
        self.record_button(ui, live);
        ui.add_space(8.0);
        self.lamp_button(ui, cx, live);
        ui.add_space(8.0);
        if let Some(message) = self.message {
            let text = ui.label(
                RichText::new(tr(message))
                    .size(cab_bridge_ui::size::NOTE)
                    .color(Palette::get().ink),
            );
            ui.ctx().accesskit_node_builder(text.id, |node| {
                node.set_live(egui::accesskit::Live::Polite);
            });
        }
    }

    fn record_button(&mut self, ui: &mut Ui, live: Option<&Live>) {
        let label = tr(if self.recording {
            "Stop recording"
        } else {
            "Record travel and buttons"
        });
        let quiet = live.is_some_and(|l| l.playing == Some(false));
        if wide_test(ui, label, live.is_some() && (self.recording || quiet)) {
            if !self.recording {
                (self.ranges, self.buttons) = Default::default();
            }
            self.recording = !self.recording;
        }
    }

    /// A test that somebody else began ends by itself after two minutes.
    fn lamp_button(&mut self, ui: &mut Ui, cx: &Cx<'_>, live: Option<&Live>) {
        let label = tr(if self.lamps_on {
            "Stop test"
        } else {
            "Test lamps"
        });
        let free = self.lamps_on || can_test(live);
        if wide_test(ui, label, free && self.request.is_none()) {
            self.lamps(cx, !self.lamps_on);
        }
    }

    fn lamps(&mut self, cx: &Cx<'_>, on: bool) {
        let (answer, heard) = mpsc::channel();
        cx.run(move |bridge| {
            // The answer goes below the buttons, not into a message of the window.
            // The page that asked may be gone.
            let taken = desk::test_lamps(on, bridge)
                .inspect_err(|e| tracing::warn!(cause = %e.full(), "The lamp test was refused"))
                .is_ok();
            if answer.send(taken).is_err() {
                // Nobody waits for the answer any more.
            }
            Ok(())
        });
        self.request = Some(Request { on, answer: heard });
        // A refused stop leaves the test to be stopped when the page is left.
        self.lamps_on |= on;
    }

    fn hear(&mut self) {
        let Some(Request { on, answer }) = &self.request else {
            return;
        };
        let Ok(taken) = answer.try_recv() else { return };
        self.message = Some(match (taken, on) {
            (false, _) =>
            /* tr */
            {
                "Write rejected. Check the motor and the connection."
            }
            (true, true) =>
            /* tr */
            {
                "Lamp test started · 2 min max"
            }
            (true, false) =>
            /* tr */
            {
                "Lamp test stopped"
            }
        });
        // A test that was refused does not run, one that was stopped does not either.
        if taken != *on {
            self.lamps_on = false;
        }
        self.request = None;
    }

    pub(super) fn record(&mut self, positions: [Option<f32>; 2], pressed: &[u8]) {
        for button in pressed {
            if !self.buttons.contains(button) {
                self.buttons.push(*button);
            }
        }
        for (range, position) in self.ranges.iter_mut().zip(positions) {
            if let Some(at) = position {
                let before = range.unwrap_or(Travel { low: at, high: at });
                *range = Some(Travel {
                    low: before.low.min(at),
                    high: before.high.max(at),
                });
            }
        }
    }

    fn rings(&self, ui: &mut Ui, pressed: &[u8]) {
        let gap = 4.0;
        let width = (ui.available_width() - 5.0 * gap) / 6.0;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            for row in RINGS.chunks(6) {
                ui.horizontal(|ui| {
                    for &n in row {
                        self.ring(ui, n, width, pressed.contains(&n));
                    }
                });
            }
        });
    }

    /// The ring of one button of the desk: down now, or pressed before.
    fn ring(&self, ui: &mut Ui, n: u8, width: f32, down: bool) {
        let p = Palette::get();
        let name = name_of(n, true);
        let (rect, cell) = ui.allocate_exact_size(vec2(width, 36.0), Sense::hover());
        let tested = self.buttons.contains(&n);
        // Only an outline: a filled one looks like a button to click.
        let (fill, edge, ink) = match (down, tested) {
            (true, _) => (p.primary, p.primary, p.on_primary),
            (false, true) => (p.page, p.success, p.ink),
            (false, false) => (p.page, p.line, p.dim),
        };
        let said = if tested {
            format!("{name}, {}", tr("pressed"))
        } else {
            name.clone()
        };
        cell.widget_info(|| egui::WidgetInfo::selected(egui::Role::Label, true, down, &said));
        let edge = Stroke::new(1.0, edge);
        ui.painter()
            .rect(rect, kit::RADIUS, fill, edge, StrokeKind::Inside);
        if tested && !down {
            let at = rect.right_top() + vec2(-9.0, 9.0);
            kit::paint_icon(ui, Lucide::Check, at, 12.0, p.success);
        }
        let font = FontId::proportional(cab_bridge_ui::size::SMALL);
        let mut words = egui::text::LayoutJob::simple(name, font, ink, width - 8.0);
        words.halign = egui::Align::Center;
        let words = ui.painter().layout_job(words);
        let top = rect.center() - vec2(0.0, words.size().y / 2.0);
        ui.painter().galley(top, words, ink);
    }

    pub(super) fn report(
        &self,
        config: Option<&crate::controller::Config>,
        live: Option<&Live>,
        date: SystemTime,
    ) -> String {
        let ranges = self
            .ranges
            .map(|r| r.map_or(json!([]), |r| json!([r.low, r.high])));
        let report = json!({
            "date": format!("{:.3}", jiff::Timestamp::try_from(date).unwrap_or_default()),
            "version": config.map(|c| &c.version),
            "revision": config.and_then(|c| c.revision),
            "sensors": live,
            "test": {"ranges": ranges, "buttons": self.buttons},
        });
        format!("{report:#}")
    }
}

/// What the tests wait for, the first thing first.
pub(super) fn held_back(live: Option<&Live>) -> Option<&'static str> {
    let Some(live) = live else {
        return Some(/* tr */ "The tests need a connected desk.");
    };
    if live.playing != Some(false) {
        Some(
            /* tr */ "The tests wait until the game no longer drives the desk.",
        )
    } else if live.sweeping == Some(true) {
        Some(
            /* tr */ "The lamp test waits until the levers have found their zero.",
        )
    } else if live.supply_fault() {
        Some(
            /* tr */ "The lamp test waits until the lamp and 5 V supplies are in order.",
        )
    } else if !live.lamp_supply {
        Some(
            /* tr */ "The lamps need a USB-C charger with 20 V and 1.5 A.",
        )
    } else {
        None
    }
}

/// True when it was clicked.
fn wide_test(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    let button = |ui: &mut Ui| kit::wide_button(ui, label, kit::Button::Normal);
    ui.add_enabled_ui(enabled, button).inner.clicked()
}

/// What the desk says about a lever, and how far it went in a recording.
fn lever(ui: &mut Ui, side: Side, reading: Option<&Reading>, travel: Option<Travel>) {
    let none = || "—".to_owned();
    kit::subtitle(ui, side_name(side));
    let raw = reading.map_or_else(none, |l| l.raw.to_string());
    let temperature = reading
        .and_then(|l| l.temperature)
        .map_or_else(none, |t| format!("{t} °C"));
    ui.label(format!("{} {raw} · {temperature}", tr("Sensor")));
    ui.label(reading.map_or_else(none, |l| match l.fault {
        0 => status(l.status).to_owned(),
        fault => format!("{} · {} {fault}", status(l.status), tr("Motor fault")),
    }));
    if let Some(Travel { low, high }) = travel {
        let recorded = tr("Travel recorded");
        ui.label(format!(
            "{recorded} · {} – {}",
            kit::percent(low),
            kit::percent(high)
        ));
    }
}

/// Firmware and the three voltages.
fn supplies(ui: &mut Ui, version: Option<&str>, live: Option<&Live>) {
    let fault = || tr("Fault detected").to_owned();
    let none = || "—".to_owned();
    let port = live
        .and_then(|l| l.port_mv)
        .map_or_else(none, |mv| format!("{} V", fixed(f64::from(mv) / 1000.0, 2)));
    let five = live.map_or_else(none, |l| if l.weak_five { fault() } else { "OK".into() });
    let twelve = match live.and_then(|l| Some((l.lamp_volts?, l.lamp_short))) {
        Some((_, true)) => fault(),
        Some((true, false)) => "OK".into(),
        _ => none(),
    };
    let cards = [
        (tr("Firmware"), version.map_or_else(none, str::to_owned)),
        ("USB-C", port),
        ("5 V", five),
        ("12 V", twelve),
    ];
    ui.columns(cards.len(), |columns| {
        for (ui, (label, value)) in columns.iter_mut().zip(cards) {
            kit::frame(ui, |ui| {
                note(ui, label);
                ui.label(kit::strong(value));
            });
        }
    });
}
