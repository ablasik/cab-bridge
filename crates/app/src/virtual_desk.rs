//! The firmware of the desk in this window: it runs on this computer, the window is connected to it as to a real desk, and
//! the picture of the desk operates it.

use cab_bridge::commands::serial;
use cab_bridge::error::BridgeError;
use cab_bridge_scene::{Knob, Part, Side};
use cab_bridge_simulator::alive::{AliveDesk, Hand};
use cab_bridge_ui as kit;
use egui::{Context, Ui};
use egui_lucide::Lucide;

use crate::i18n::tr;
use crate::lcd::{Lcd, Monitor};
use crate::live::{BAUD, Link, View};
use crate::page::{Nav, Page};
use crate::widgets::side_name;
use cab_bridge_ui::note;

#[derive(Default)]
pub struct VirtualDesk {
    desk: Option<AliveDesk>,
    /// Where the hand holds the levers, by [`Side`], in percent.
    levers: [f64; 2],
    game: bool,
    /// Its screen on the screen page.
    monitor: Monitor,
}

impl VirtualDesk {
    /// Does what the settings page asked for.
    pub fn follow(&mut self, ctx: &Context, nav: &mut Nav, link: &Link) {
        if self.desk.as_ref().is_some_and(|desk| !desk.runs()) {
            self.desk = None;
        }
        nav.virtual_runs = self.desk.is_some();
        match nav.virtual_desk.take() {
            Some(true) if self.desk.is_none() => {
                let wake = ctx.clone();
                match AliveDesk::start(move || wake.request_repaint()) {
                    Ok(desk) => {
                        let port = desk.address().to_string();
                        self.desk = Some(desk);
                        self.levers = [0.0; 2];
                        self.game = true;
                        link.take_over();
                        link.run(move |bridge| serial::serial_connect(port, BAUD, bridge));
                        nav.go(Page::Desk);
                    }
                    Err(source) => nav.fail(&BridgeError::Open {
                        port: tr("Virtual desk").into(),
                        source: source.into(),
                    }),
                }
            }
            Some(false) => {
                link.disconnect();
                self.desk = None;
            }
            _ => {}
        }
        nav.virtual_runs = self.desk.is_some();
    }

    /// Whether the window is connected to it.
    pub fn is_on(&self, v: &View) -> bool {
        let address = self.desk.as_ref().map(|desk| desk.address().to_string());
        address.is_some() && address == v.port
    }

    /// The pixels that the firmware drew.
    pub fn screen(&self) -> Option<Lcd> {
        let pixels = self.desk.as_ref()?.pixels();
        (!pixels.is_empty()).then(|| Lcd::screen(pixels))
    }

    /// Its screen as big as there is room.
    pub fn show_screen(&mut self, ui: &mut Ui, lcd: Lcd) {
        self.monitor.glass(ui, lcd, 0.0);
    }

    fn touch(&self, hand: Hand) {
        if let Some(desk) = &self.desk {
            desk.touch(hand);
        }
    }

    /// A click on the 3D desk.
    pub fn click(&self, part: Part) {
        match part {
            Part::Button(bit) => self.touch(Hand::Button(bit)),
            Part::Knob(Knob::Menu) => self.touch(Hand::Press { long: false }),
            Part::Knob(Knob::Lights) => self.touch(Hand::Lights(1)),
            Part::Lever(_) | Part::Screen => {}
        }
    }

    /// What a click cannot do, below the 3D desk.
    pub fn show(&mut self, ui: &mut Ui) {
        kit::frame(ui, |ui| {
            let game = kit::ends(
                ui,
                |ui| note(ui, tr("Click the buttons and knobs of the desk")),
                |ui| {
                    let switch = kit::switch(ui, tr("Simulated game"), &mut self.game);
                    note(ui, tr("Simulated game"));
                    switch
                },
            );
            if game.changed() {
                self.touch(Hand::Game(self.game));
            }
            ui.columns(2, |columns| {
                for (side, ui) in Side::ALL.into_iter().zip(columns) {
                    let label = ui.label(side_name(side));
                    let lever = side.of_mut(&mut self.levers);
                    // The drive lever brakes below 0, as its page says it.
                    let range = match side {
                        Side::Drive => -100.0..=100.0,
                        Side::Brake => 0.0..=100.0,
                    };
                    let slider = kit::slider(ui, lever, range, 1.0).labelled_by(label.id);
                    let percent = *lever;
                    if slider.changed() {
                        self.touch(match side {
                            Side::Drive => Hand::Drive(percent / 200.0 + 0.5),
                            Side::Brake => Hand::Brake(percent / 100.0),
                        });
                    }
                }
            });
            kit::controls_wrapped(ui, |ui| {
                note(ui, "MENU");
                self.turns(ui, "MENU", Hand::Menu);
                if kit::button(ui, tr("Press"), kit::Button::Normal).clicked() {
                    self.touch(Hand::Press { long: false });
                }
                if kit::button(ui, tr("Hold"), kit::Button::Normal).clicked() {
                    self.touch(Hand::Press { long: true });
                }
                ui.add_space(16.0);
                note(ui, tr("Lights"));
                self.turns(ui, tr("Lights"), Hand::Lights);
            });
        });
    }

    /// Two buttons that turn a knob by one click.
    fn turns(&self, ui: &mut Ui, knob: &str, hand: fn(i32) -> Hand) {
        for (icon, way, clicks) in [
            (Lucide::RotateCcw, tr("Turn left"), -1),
            (Lucide::RotateCw, tr("Turn right"), 1),
        ] {
            let name = format!("{knob}: {way}");
            if kit::icon_button(ui, icon, &name, kit::Palette::get().ink).clicked() {
                self.touch(hand(clicks));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use egui_kittest::kittest::Queryable as _;

    use cab_bridge::commands::controller;

    use super::*;
    use crate::testing::{Language, Window, picture, window};

    fn wait(window: &mut Window, what: &str, mut done: impl FnMut(&mut Window) -> bool) {
        let start = Instant::now();
        while !done(window) {
            assert!(start.elapsed() < Duration::from_secs(30), "no {what}");
            std::thread::sleep(Duration::from_millis(20));
            window.run_steps(1);
        }
    }

    /// The real firmware answers to the window, and its picture changes with the knob.
    #[test]
    fn the_firmware_runs_in_the_window() {
        let mut window = window(Language::English, Page::Settings);
        window.state().link.change(|v| {
            *v = View {
                profile: v.profile.take(),
                ..View::default()
            };
        });
        window.run_steps(2);
        window.get_by_label("Start").click();
        window.run_steps(2);
        wait(&mut window, "desk", |window| {
            let app = window.state();
            let v = app.link.view();
            app.virtual_desk.is_on(&v) && v.receiving()
        });
        let config = controller::controller_config(window.state().link.bridge()).unwrap();
        assert_eq!(config["levers"][0]["points"], 7, "{config}");
        let shown = |window: &Window| window.state().virtual_desk.screen();
        let before = shown(&window);
        picture(&mut window, "virtual-desk");
        window.get_by_label("MENU: Turn right").click();
        wait(&mut window, "other page", |window| shown(window) != before);
        window.state().virtual_desk.touch(Hand::Drive(1.0));
        wait(&mut window, "lever", |window| {
            window.state().link.view().controller.axes[0] == 16_383
        });
        window.state_mut().nav.virtual_desk = Some(false);
        window.run_steps(2);
        wait(&mut window, "end", |window| {
            window.state().link.view().port.is_none()
        });
        assert!(shown(&window).is_none());
    }
}
