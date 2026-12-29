//! Supplies, levers, buttons, the lamp test and the service report.

use std::sync::mpsc;
use std::time::SystemTime;

use dragon_bridge::commands::controller as desk;
use dragon_bridge::state::Bridge;
use dragon_bridge_scene::Side;
use dragon_bridge_ui as kit;
use egui::{Align2, FontId, RichText, Sense, Stroke, Ui, vec2};
use serde_json::json;

use crate::controller::{LeverStatus, Live, Reading};
use crate::i18n::tr;
use crate::live::Link;
use crate::page::Cx;
use crate::twin::{self, RINGS};
use crate::widgets::{heading, note, side_name};
use dragon_bridge_ui::Palette;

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
    /// Of its settings.
    revision: Option<u32>,
}

#[derive(Default)]
pub struct Panel {
    /// The panel starts over with another one.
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
        for side in Side::ALL {
            let reading = twin::lever(v, side).and_then(|i| live?.levers.get(i));
            lever(ui, side, reading, side.of(self.ranges));
        }
        ui.add_space(8.0);
        self.rings(ui, &pressed);
        ui.add_space(4.0);
        note(
            ui,
            tr("Move both levers and press the buttons. Numbers are protocol bits."),
        );
        ui.add_space(8.0);
        self.record_button(ui, live);
        ui.add_space(6.0);
        self.lamp_buttons(ui, cx, live);
        ui.add_space(6.0);
        if wide_button(ui, tr("Copy service report"), live.is_some()) {
            let text = self.report(v.config.as_ref(), live, SystemTime::now());
            ui.ctx().copy_text(text);
            self.message = Some(/* tr */ "Report copied");
        }
        ui.add_space(6.0);
        let message = self.message.or_else(|| {
            (!can_test(live)).then_some(
                /* tr */ "Connect the desk and close the game before testing.",
            )
        });
        if let Some(message) = message {
            let text = ui.label(
                RichText::new(tr(message))
                    .size(13.0)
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
        if wide_button(ui, label, live.is_some() && (self.recording || quiet)) {
            if !self.recording {
                (self.ranges, self.buttons) = Default::default();
            }
            self.recording = !self.recording;
        }
    }

    fn lamp_buttons(&mut self, ui: &mut Ui, cx: &Cx<'_>, live: Option<&Live>) {
        const HEIGHT: f32 = 40.0;
        const STOP: f32 = 110.0;
        let busy = self.request.is_some();
        ui.horizontal(|ui| {
            let start = ui.available_width() - STOP - ui.spacing().item_spacing.x;
            ui.allocate_ui(vec2(start, HEIGHT), |ui| {
                if wide_button(ui, tr("Test lamps"), can_test(live) && !busy) {
                    self.lamps(cx, true);
                }
            });
            ui.allocate_ui(vec2(STOP, HEIGHT), |ui| {
                let answers = live.is_some_and(|l| l.playing.is_some());
                if wide_button(ui, tr("Stop test"), answers && !busy) {
                    self.lamps(cx, false);
                }
            });
        });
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
                "Write rejected. Check drive and connection."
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
        let (rect, cell) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
        let (fill, ink) = if down {
            (p.primary, p.on_primary)
        } else if self.buttons.contains(&n) {
            (p.success.gamma_multiply(0.3), p.ink)
        } else {
            (p.hover, p.ink)
        };
        cell.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Label, true, down, n.to_string())
        });
        ui.painter().rect_filled(rect, 4.0, fill);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            n,
            FontId::proportional(12.0),
            ink,
        );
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

/// True when it was clicked.
fn wide_button(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    let button = |ui: &mut Ui| kit::wide_button(ui, label, kit::Button::Normal);
    ui.add_enabled_ui(enabled, button).inner.clicked()
}

/// What the desk says about a lever, and how far it went in a recording.
fn lever(ui: &mut Ui, side: Side, reading: Option<&Reading>, travel: Option<Travel>) {
    let none = || "—".to_owned();
    ui.add_space(10.0);
    let name = RichText::new(side_name(side)).font(heading(14.0));
    ui.label(name.color(Palette::get().ink));
    let raw = reading.map_or_else(none, |l| l.raw.to_string());
    let temperature = reading
        .and_then(|l| l.temperature)
        .map_or_else(none, |t| format!("{t} °C"));
    ui.label(format!("{} {raw} · {temperature}", tr("Sensor")));
    ui.label(reading.map_or_else(none, |l| match l.fault {
        0 => status(l.status).to_owned(),
        fault => format!("{} · {} {fault}", status(l.status), tr("Drive fault")),
    }));
    if let Some(Travel { low, high }) = travel {
        let percent = |n: f32| format!("{}%", (n * 100.0).round());
        let recorded = tr("Travel recorded");
        ui.label(format!("{recorded} · {} – {}", percent(low), percent(high)));
    }
    ui.add_space(4.0);
    ui.separator();
}

/// Firmware and the three voltages.
fn supplies(ui: &mut Ui, version: Option<&str>, live: Option<&Live>) {
    let fault = || tr("Fault detected").to_owned();
    let none = || "—".to_owned();
    let port = live
        .and_then(|l| l.port_mv)
        .map_or_else(none, |mv| format!("{:.2} V", f64::from(mv) / 1000.0));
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
    let p = Palette::get();
    for pair in cards.chunks(2) {
        ui.columns(2, |columns| {
            for (ui, (label, value)) in columns.iter_mut().zip(pair) {
                egui::Frame::new()
                    .stroke(Stroke::new(1.0, p.line))
                    .corner_radius(6)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        note(ui, *label);
                        ui.label(RichText::new(value).font(heading(13.0)).color(p.ink));
                    });
            }
        });
    }
}
