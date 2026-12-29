//! The lever in the 3D desk, and what it does when it is let go.

use dragon_bridge_scene::{Pose, Shot};
use dragon_bridge_ui as kit;
use egui::{RichText, Ui, UiBuilder, vec2};
use egui_lucide::Lucide;

use crate::haptics_controls as controls;
use crate::haptics_curve::{Knot, Profile, STOP, release, sample_force};
use crate::i18n::tr;
use crate::page::Cx;
use crate::widgets;
use dragon_bridge_ui::Palette;

#[derive(Default)]
pub struct Simulator {
    /// Where the lever stands, in degrees.
    pub x: f64,
    pub running: bool,
    /// In rad/s.
    velocity: f64,
    started: f64,
    last: f64,
}

impl Simulator {
    pub fn at(x: f64) -> Self {
        Self {
            x,
            ..Self::default()
        }
    }

    pub fn seek(&mut self, x: f64) {
        self.running = false;
        self.x = x;
    }

    fn step(&mut self, ui: &Ui, profile: &Profile, points: &[Knot]) {
        let now = ui.input(|i| i.time);
        (self.x, self.velocity) = release(points, profile, self.x, self.velocity, now - self.last);
        self.last = now;
        let rests = now - self.started > 0.3 && self.velocity.abs() < 0.0005;
        if now - self.started >= 4.0 || rests {
            self.running = false;
        }
        ui.ctx().request_repaint();
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx<'_>,
        profile: &Profile,
        points: &[Knot],
        side: usize,
        valid: bool,
    ) {
        let p = Palette::get();
        if self.running && valid {
            self.step(ui, profile, points);
        }
        let speed = if self.running { self.velocity } else { 0.0 };
        let newtons =
            sample_force(points, self.x * 100.0, speed) * f64::from(profile.strength) / 100.0;
        ui.horizontal(|ui| {
            widgets::title(ui, tr("3D simulation"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text = format!("{:.1}° · {newtons:.2} N", self.x);
                ui.label(RichText::new(text).size(13.0).color(p.ink));
            });
        });
        let height = (ui.ctx().content_rect().height() * 0.23).clamp(150.0, 275.0);
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
        ui.painter().rect_filled(rect, 8.0, p.hover);
        if let Some(gpu) = cx.gpu {
            let shot = [Shot::DriveLever, Shot::TrainBrake][side.min(1)];
            if cx.desk.shot() != shot {
                cx.desk.look(shot);
            }
            let angle = crate::number::narrow(-self.x);
            let mut pose = Pose::default();
            pose.levers[side.min(1)] = angle;
            ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                cx.desk.show(
                    ui,
                    gpu,
                    &pose,
                    (p.stage, p.floor),
                    crate::lcd::Lcd::driving(cx.v),
                );
            });
        }
        let mut x = self.x;
        let slider = kit::slider(ui, &mut x, -STOP..=STOP, 1.0);
        slider.widget_info(|| egui::WidgetInfo::slider(true, x, tr("Simulation angle")));
        if slider.changed() {
            self.seek((x * 10.0).round() / 10.0);
        }
        ui.horizontal(|ui| {
            let (picture, text) = if self.running {
                (Lucide::Pause, tr("Pause"))
            } else {
                (Lucide::Play, tr("Release lever"))
            };
            if controls::button(ui, Some(picture), text, kit::Button::Normal, valid).clicked() {
                self.running = !self.running;
                self.velocity = 0.0;
                self.started = ui.input(|i| i.time);
                self.last = self.started;
            }
            if controls::icon_button(ui, Lucide::RotateCcw, tr("Reset view"), true).clicked() {
                self.seek(0.0);
            }
        });
    }
}
