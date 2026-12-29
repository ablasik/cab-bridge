//! Supplies, levers, buttons, the lamp test and the service report.

use std::sync::mpsc;
use std::time::SystemTime;

use dragon_bridge::commands::controller as desk;
use dragon_bridge::state::Bridge;
use dragon_bridge_ui as kit;
use egui::{Align2, FontId, RichText, Sense, Stroke, Ui, vec2};
use serde_json::{Value, json};

use crate::controller::Live;
use crate::i18n::tr;
use crate::live::Link;
use crate::page::Cx;
use crate::twin::{self, RINGS};
use crate::widgets::{heading, note};
use dragon_bridge_ui::Palette;

/// LeverStatus in src-firmware/firmware/inputs.h.
const STATUS: [&str; 7] = [
    /* tr */ "Inactive",
    /* tr */ "Ready",
    /* tr */ "No sensor",
    /* tr */ "No magnet",
    /* tr */ "Calibration needed",
    /* tr */ "Searching",
    /* tr */ "No power",
];

#[derive(Default)]
pub struct Panel {
    /// Whether the desk was there and which settings it had: the panel starts over with them.
    of: (bool, Option<u32>),
    /// The desk was asked to test its lamps and not yet to stop.
    pub(super) lamps_on: bool,
    recording: bool,
    /// How far the left and the right lever went, and the buttons pressed meanwhile.
    pub(super) ranges: [Option<(f32, f32)>; 2],
    pub(super) buttons: Vec<u8>,
    message: Option<&'static str>,
    /// A lamp request on its way: on or off, and whether the desk took it.
    answer: Option<(bool, mpsc::Receiver<bool>)>,
}

/// The lamp test is for a desk that stands still with a healthy supply, never while the game drives.
pub(super) fn can_test(live: Option<&Live>) -> bool {
    live.is_some_and(|l| {
        l.playing == Some(false)
            && l.sweeping != Some(true)
            && l.lamp_supply
            && !l.weak_five
            && !l.lamp_short
    })
}

impl Panel {
    /// Forgets what was recorded. A lamp test that runs is still to be ended.
    pub fn reset(&mut self) {
        *self = Self {
            of: self.of,
            lamps_on: self.lamps_on,
            answer: self.answer.take(),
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
            log::warn!("Lamp test: {e}");
        }
    }

    pub fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let v = cx.v;
        let of = (v.port.is_some(), v.config.as_ref().and_then(|c| c.revision));
        if self.of != of {
            self.of = of;
            self.reset();
        }
        // A desk that is gone ends its test by itself.
        self.lamps_on &= v.port.is_some();
        self.hear();
        let live = twin::live(v);
        let p = Palette::get();
        let connected = v.port.is_some() && twin::is_desk(v) && v.receiving();
        let levers = twin::levers(v);
        let pressed: Vec<u8> = RINGS
            .into_iter()
            .filter(|n| connected && v.controller.is_button_pressed(*n))
            .collect();
        if self.recording && live.is_some_and(|l| l.playing == Some(false)) {
            let positions = levers.map(|i| i.and_then(|i| twin::position(v, i)));
            self.record(positions, &pressed);
        }

        supplies(ui, v.config.as_ref().map(|c| c.version.as_str()), live);
        for (i, name) in ["Left lever", "Right lever"].into_iter().enumerate() {
            let reading = levers[i].and_then(|id| live?.levers.get(id));
            ui.add_space(10.0);
            ui.label(RichText::new(tr(name)).font(heading(14.0)).color(p.ink));
            let raw = reading.map_or("—".into(), |l| l.raw.to_string());
            let temperature = reading
                .and_then(|l| l.temperature)
                .map_or("—".into(), |t| format!("{t} °C"));
            ui.label(format!("{} {raw} · {temperature}", tr("Sensor")));
            let status = reading.map_or("—".into(), |l| {
                let status = *STATUS.get(usize::from(l.status)).unwrap_or(&STATUS[0]);
                match l.fault {
                    0 => tr(status).to_owned(),
                    fault => format!("{} · {} {fault}", tr(status), tr("Drive fault")),
                }
            });
            ui.label(status);
            if let Some((low, high)) = self.ranges[i] {
                let percent = |n: f32| format!("{}%", (n * 100.0).round());
                ui.label(format!(
                    "{} · {} – {}",
                    tr("Travel recorded"),
                    percent(low),
                    percent(high)
                ));
            }
            ui.add_space(4.0);
            ui.separator();
        }

        ui.add_space(8.0);
        self.rings(ui, &pressed);
        ui.add_space(4.0);
        note(
            ui,
            tr("Move both levers and press the buttons. Numbers are protocol bits."),
        );
        ui.add_space(8.0);

        let idle = live.is_some_and(|l| l.playing == Some(false));
        let record = tr(if self.recording {
            "Stop recording"
        } else {
            "Record travel and buttons"
        });
        let enabled = live.is_some() && (self.recording || idle);
        if ui
            .add_enabled_ui(enabled, |ui| {
                kit::wide_button(ui, record, kit::Button::Normal)
            })
            .inner
            .clicked()
        {
            if !self.recording {
                (self.ranges, self.buttons) = Default::default();
            }
            self.recording = !self.recording;
        }

        let free = can_test(live);
        let busy = self.answer.is_some();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let stop = 110.0;
            let start = ui.available_width() - stop - ui.spacing().item_spacing.x;
            let height = 40.0;
            ui.allocate_ui(vec2(start, height), |ui| {
                if ui
                    .add_enabled_ui(free && !busy, |ui| {
                        kit::wide_button(ui, tr("Test lamps"), kit::Button::Normal)
                    })
                    .inner
                    .clicked()
                {
                    self.lamps(cx, true);
                }
            });
            ui.allocate_ui(vec2(stop, height), |ui| {
                let enabled = live.is_some_and(|l| l.playing.is_some()) && !busy;
                if ui
                    .add_enabled_ui(enabled, |ui| {
                        kit::wide_button(ui, tr("Stop test"), kit::Button::Normal)
                    })
                    .inner
                    .clicked()
                {
                    self.lamps(cx, false);
                }
            });
        });
        ui.add_space(6.0);
        let report = tr("Copy service report");
        if ui
            .add_enabled_ui(live.is_some(), |ui| {
                kit::wide_button(ui, report, kit::Button::Normal)
            })
            .inner
            .clicked()
        {
            let text = self.report(v.config.as_ref(), live, SystemTime::now());
            ui.ctx().copy_text(text);
            self.message = Some(/* tr */ "Report copied");
        }
        ui.add_space(6.0);
        let message = self.message.or((!free).then_some(
            /* tr */ "Connect the desk and close the game before testing.",
        ));
        if let Some(message) = message {
            let text = ui.label(RichText::new(tr(message)).size(13.0).color(p.ink));
            ui.ctx().accesskit_node_builder(text.id, |node| {
                node.set_live(egui::accesskit::Live::Polite)
            });
        }
    }

    fn lamps(&mut self, cx: &Cx<'_>, on: bool) {
        let (answer, heard) = mpsc::channel();
        cx.run(move |bridge| {
            // The answer goes below the buttons, not into a message of the window.
            answer.send(desk::test_lamps(on, bridge).is_ok()).ok();
            Ok(())
        });
        self.answer = Some((on, heard));
        // A refused stop leaves the test to be stopped when the page is left.
        self.lamps_on |= on;
    }

    fn hear(&mut self) {
        let Some((on, heard)) = &self.answer else {
            return;
        };
        let Ok(taken) = heard.try_recv() else { return };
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
        self.answer = None;
    }

    pub(super) fn record(&mut self, positions: [Option<f32>; 2], pressed: &[u8]) {
        for button in pressed {
            if !self.buttons.contains(button) {
                self.buttons.push(*button);
            }
        }
        for (range, position) in self.ranges.iter_mut().zip(positions) {
            if let Some(at) = position {
                let (low, high) = range.unwrap_or((at, at));
                *range = Some((low.min(at), high.max(at)));
            }
        }
    }

    fn rings(&self, ui: &mut Ui, pressed: &[u8]) {
        let p = Palette::get();
        let gap = 4.0;
        let width = (ui.available_width() - 5.0 * gap) / 6.0;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            for row in RINGS.chunks(6) {
                ui.horizontal(|ui| {
                    for n in row {
                        let (rect, cell) =
                            ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
                        let down = pressed.contains(n);
                        let (fill, ink) = if down {
                            (p.primary, p.on_primary)
                        } else if self.buttons.contains(n) {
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
                });
            }
        });
    }

    pub(super) fn report(
        &self,
        config: Option<&crate::controller::Config>,
        live: Option<&Live>,
        date: SystemTime,
    ) -> String {
        let ranges = self
            .ranges
            .map(|r| r.map_or(Value::Array(Vec::new()), |(low, high)| json!([low, high])));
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
