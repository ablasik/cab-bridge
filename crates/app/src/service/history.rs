//! The last minute of the supply and the motors.

use crate::i18n::Value;
use crate::live::View;
use crate::readout::fixed;
use crate::twin;
use crate::widgets::side_name;
use cab_bridge_scene::Side;
use egui::{RichText, Sense, Stroke, Ui, pos2, vec2};

use crate::controller::Live;
use crate::i18n::{self, tr};
use cab_bridge_ui as kit;
use cab_bridge_ui::Palette;

const SAMPLES: usize = 60;

#[derive(Default)]
pub struct History {
    pub(super) samples: Vec<Sample>,
    taken: f64,
}

pub(super) struct Sample {
    volts: Option<f32>,
    temperature: Option<f32>,
    faults: Vec<Fault>,
}

struct Fault {
    lever: usize,
    code: u32,
}

impl History {
    /// Keeps the last minute with the desk, also when the desk is gone or another page is open.
    pub fn follow(&mut self, v: &View, now: f64) {
        if let Some(live) = twin::live(v) {
            self.take(live, now);
        }
    }

    /// Takes a sample each second.
    fn take(&mut self, live: &Live, now: f64) {
        if !self.samples.is_empty() && now - self.taken < 1.0 {
            return;
        }
        self.taken = now;
        if self.samples.len() == SAMPLES {
            self.samples.remove(0);
        }
        self.samples.push(Sample {
            volts: live.port_mv.map(|mv| mv as f32 / 1000.0),
            temperature: live
                .levers
                .iter()
                .filter_map(|l| l.temperature)
                .reduce(f32::max),
            faults: (live.levers.iter().enumerate())
                .filter(|(_, l)| l.fault != 0)
                .map(|(lever, l)| Fault {
                    lever,
                    code: l.fault,
                })
                .collect(),
        });
    }

    pub fn show(&self, ui: &mut Ui, v: &View) {
        if self.samples.is_empty() {
            return;
        }
        let title = if twin::live(v).is_some() {
            tr("Last minute")
        } else {
            tr("Last minute before the desk was gone")
        };
        let p = Palette::get();
        ui.add_space(24.0);
        kit::subtitle(ui, title);
        let volts: Vec<_> = self.samples.iter().map(|s| s.volts).collect();
        plot(ui, "USB-C", "V", &volts);
        let temperatures: Vec<_> = self.samples.iter().map(|s| s.temperature).collect();
        plot(ui, tr("Peak motor temperature"), "°C", &temperatures);
        let mut said = Vec::new();
        for Fault { lever, code } in self.samples.iter().flat_map(|s| &s.faults) {
            let side = Side::ALL
                .into_iter()
                .find(|s| twin::lever(v, *s) == Some(*lever));
            let number = (lever + 1).to_string();
            let name = side.map_or_else(
                || i18n::format("Lever {n}", &[Value::new("n", &number)]),
                |side| side_name(side).to_owned(),
            );
            let warning = format!("{name} · {} {code}", tr("Motor fault"));
            if !said.contains(&warning) {
                ui.label(RichText::new(&warning).color(p.danger));
                said.push(warning);
            }
        }
    }
}

fn plot(ui: &mut Ui, label: &str, unit: &str, values: &[Option<f32>]) {
    let known = values.iter().flatten().copied();
    let Some(min) = known.clone().reduce(f32::min) else {
        return;
    };
    let max = known.fold(min, f32::max);
    let p = Palette::get();
    ui.add_space(12.0);
    let range = format!("{} – {} {unit}", fixed(min.into(), 2), fixed(max.into(), 2));
    kit::ends(
        ui,
        |ui| {
            ui.label(label);
        },
        |ui| ui.label(kit::strong(range)),
    );
    let (rect, plot) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
    plot.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, label));
    ui.painter().rect_filled(rect, kit::RADIUS, p.hover);
    // The newest value is at the right end, one step for each second.
    let (low, high) = (min.floor() - 1.0, max.ceil() + 1.0);
    let step = rect.width() / SAMPLES as f32;
    let point = |i: usize, v: f32| {
        let x = rect.right() - (values.len() - i) as f32 * step;
        let part = (v - low) / (high - low);
        pos2(
            x,
            rect.bottom() - (5.0 + 50.0 * part) * rect.height() / 60.0,
        )
    };
    let stroke = Stroke::new(2.0, p.primary);
    for (i, value) in values.iter().enumerate() {
        let Some(value) = *value else { continue };
        let at = point(i, value);
        ui.painter().line_segment([at, at + vec2(2.0, 0.0)], stroke);
        if let Some(before) = i
            .checked_sub(1)
            .and_then(|j| Some(point(j, values.get(j).copied().flatten()?)))
        {
            ui.painter()
                .line_segment([before + vec2(2.0, 0.0), at], stroke);
        }
    }
}
