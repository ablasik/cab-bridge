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

/// The pointer of the upper knob. That of the menu has the colour of everything live.
const BLUE: egui::Color32 = egui::Color32::from_rgb(0x2f, 0x7d, 0xe1);
/// A knob with its arrows.
const KNOB: f32 = 136.0;

#[derive(Default)]
pub struct VirtualDesk {
    desk: Option<AliveDesk>,
    /// Where the hand holds the levers, by [`Side`], in percent.
    levers: [f64; 2],
    game: bool,
    /// Where the knobs stand, in clicks.
    lights: i32,
    menu: i32,
    /// The hand holds the menu knob down.
    down: bool,
    /// The knob was on the page in the last frame.
    seen: bool,
    /// Shows the screen of the desk on the screen page.
    monitor: Monitor,
}

impl VirtualDesk {
    /// Does what the settings page asked for.
    pub fn follow(&mut self, ctx: &Context, nav: &mut Nav, link: &Link) {
        if self.desk.as_ref().is_some_and(|desk| !desk.runs()) {
            self.desk = None;
        }
        // On another page nobody can let go of it.
        if !std::mem::take(&mut self.seen) {
            self.push(false);
        }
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

    /// The screen, as big as there is room.
    pub fn show_screen(&mut self, ui: &mut Ui, lcd: Lcd) {
        self.monitor.glass(ui, lcd, 0.0);
    }

    fn touch(&self, hand: Hand) {
        if let Some(desk) = &self.desk {
            desk.touch(hand);
        }
    }

    /// A click on the 3D desk.
    pub fn click(&mut self, part: Part) {
        match part {
            Part::Button(bit) => self.touch(Hand::Button(bit)),
            Part::Knob(Knob::Menu) => {
                self.push(true);
                self.push(false);
            }
            Part::Knob(Knob::Lights) => self.turn(Knob::Lights, 1),
            Part::Lever(_) | Part::Screen => {}
        }
    }

    /// What a click cannot do, below the 3D desk.
    pub fn show(&mut self, ui: &mut Ui) {
        kit::frame(ui, |ui| {
            let game = kit::ends(
                ui,
                |ui| {
                    note(
                        ui,
                        tr(
                            "Click buttons, turn the knobs, press or hold the yellow one (← → Enter)",
                        ),
                    );
                },
                |ui| {
                    let switch = kit::switch(ui, tr("Simulated game"), &mut self.game);
                    note(ui, tr("Simulated game"));
                    switch
                },
            );
            if game.changed() {
                self.touch(Hand::Game(self.game));
            }
            // The levers fill what the knobs leave.
            ui.horizontal(|ui| {
                let knobs = 2.0 * KNOB + ui.spacing().item_spacing.x;
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width() - knobs - 32.0);
                    for side in Side::ALL {
                        self.lever(ui, side);
                    }
                });
                ui.add_space(16.0);
                self.turn_knob(ui, Knob::Lights);
                self.turn_knob(ui, Knob::Menu);
            });
        });
    }

    fn lever(&mut self, ui: &mut Ui, side: Side) {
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

    /// A knob of the desk with its colour, and an arrow on each side for one click.
    fn turn_knob(&mut self, ui: &mut Ui, knob: Knob) {
        let menu = knob == Knob::Menu;
        let name = tr(if menu { "Yellow knob" } else { "Blue knob" });
        let turned = self.turned(knob);
        let palette = kit::Palette::get();
        let (ink, mark) = (palette.ink, if menu { palette.live } else { BLUE });
        let arrow = |ui: &mut Ui, icon, way| {
            kit::icon_button(ui, icon, &format!("{name}: {way}"), ink).clicked()
        };
        ui.vertical(|ui| {
            ui.set_width(KNOB);
            ui.vertical_centered(|ui| ui.label(kit::strong(name)));
            let mut clicks = 0;
            let row = egui::Layout::left_to_right(egui::Align::Center);
            let touched = ui
                .allocate_ui_with_layout(egui::vec2(KNOB, 72.0), row, |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    clicks -= i32::from(arrow(ui, Lucide::RotateCcw, tr("Turn left")));
                    let touched = kit::knob(ui, name, mark, turned, menu);
                    clicks += i32::from(arrow(ui, Lucide::RotateCw, tr("Turn right")));
                    touched
                })
                .inner;
            self.turn(knob, clicks + touched.clicks);
            if menu {
                self.push(touched.held);
                if touched.pressed {
                    self.push(true);
                    self.push(false);
                }
                self.seen = true;
            }
        });
    }

    fn turned(&self, knob: Knob) -> i32 {
        match knob {
            Knob::Lights => self.lights,
            Knob::Menu => self.menu,
        }
    }

    fn turn(&mut self, knob: Knob, clicks: i32) {
        if clicks == 0 {
            return;
        }
        match knob {
            Knob::Lights => {
                self.lights += clicks;
                self.touch(Hand::Lights(clicks));
            }
            Knob::Menu => {
                self.menu += clicks;
                self.touch(Hand::Menu(clicks));
            }
        }
    }

    fn push(&mut self, down: bool) {
        if self.down != down {
            self.down = down;
            self.touch(Hand::Push(down));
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

    /// What the screen shows once nothing moves on it any more.
    fn settled(window: &mut Window) -> Option<Lcd> {
        let mut last = None;
        let mut since = Instant::now();
        wait(window, "rest", |window| {
            let now = window.state().virtual_desk.screen();
            if now != last {
                (last, since) = (now, Instant::now());
            }
            since.elapsed() > Duration::from_millis(400)
        });
        window.state().virtual_desk.screen()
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
        window.get_by_label("Yellow knob: Turn right").click();
        wait(&mut window, "other page", |window| shown(window) != before);
        // The arrows and Enter work the same knob, and a click presses it.
        let before = settled(&mut window);
        window.key_press(egui::Key::ArrowRight);
        wait(&mut window, "arrow", |window| shown(window) != before);
        // The settings are the sixth page, a press opens them also without a game.
        window.key_press(egui::Key::ArrowLeft);
        for _ in 0..4 {
            window.key_press(egui::Key::ArrowRight);
        }
        wait(&mut window, "settings", |window| {
            window.state().virtual_desk.menu == 5
        });
        let before = settled(&mut window);
        window
            .get_by_role_and_label(egui::accesskit::Role::Button, "Yellow knob")
            .click();
        wait(&mut window, "press", |window| shown(window) != before);
        let before = settled(&mut window);
        window.key_down(egui::Key::Enter);
        window.run_steps(1);
        assert!(window.state().virtual_desk.down);
        std::thread::sleep(Duration::from_millis(1000));
        window.key_up(egui::Key::Enter);
        wait(&mut window, "hold", |window| shown(window) != before);
        wait(&mut window, "release", |window| {
            !window.state().virtual_desk.down
        });
        // The mouse button held on the knob holds it too, until it is let go.
        let knob = window.get_by_role_and_label(egui::accesskit::Role::Button, "Yellow knob");
        let place = knob.rect().center();
        let button = |pressed| egui::Event::PointerButton {
            pos: place,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        window.event(egui::Event::PointerMoved(place));
        window.event(button(true));
        wait(&mut window, "held knob", |window| {
            window.state().virtual_desk.down
        });
        window.event(button(false));
        wait(&mut window, "free knob", |window| {
            !window.state().virtual_desk.down
        });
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
