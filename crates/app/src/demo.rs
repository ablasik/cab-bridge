//! A desk without a desk: the window shows made-up inputs instead of real ones. Only the view is
//! replaced, the bridge never hears of it.

use dragon_bridge::models::{AXIS_CENTER, AXIS_MAX, LampColor, axis_at};
use dragon_bridge_scene::{Knob, Part, Side};
use dragon_bridge_ui::{self as kit, Palette, rgb};
use egui::{Color32, RichText, Sense, Stroke, Ui, vec2};
use serde_json::json;

use crate::controller::DESK_FIRMWARE;
use crate::desk_buttons::{DESK_BUTTONS, DeskButton, name_of};
use crate::i18n::tr;
use crate::live::View;
use crate::number;
use crate::page::{Draft, Nav, Page};
use crate::twin::{self, RINGS};
use crate::widgets::{self, heading, note, side_name};

/// How often the replay moves, and how long a clicked button stays down.
const STEP: f64 = 0.08;
const HELD: f64 = 0.32;

/// The lamps of the screen, in its order.
const LAMPS: [u8; 8] = [6, 11, 60, 61, 3, 5, 62, 63];

#[derive(Clone, Debug, PartialEq)]
struct State {
    /// The levers by [`Side`], from 0 to 1.
    axes: [f64; 2],
    /// Clicks of the knobs, by [`Knob`].
    turns: [i32; 2],
    pressed: Vec<u8>,
    lit: Vec<u8>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            axes: [0.5, 0.0],
            turns: [0, 0],
            pressed: Vec::new(),
            lit: vec![1, 60],
        }
    }
}

/// A repeating bench sequence of 24 seconds.
fn sample(seconds: f64) -> State {
    let t = seconds % 24.0;
    let drive = if t < 4.0 {
        t / 4.0
    } else if t < 8.0 {
        1.0
    } else if t < 12.0 {
        (12.0 - t) / 4.0
    } else {
        0.0
    };
    let brake = ((t - 13.0) / 4.0).min((22.0 - t) / 3.0).clamp(0.0, 1.0);
    let lit: &[u8] = if t < 2.0 {
        &[1, 60, 3]
    } else if t < 12.0 {
        &[0, 37, 38]
    } else if t < 20.0 {
        &[0, 6]
    } else {
        &[1, 60, 5]
    };
    State {
        axes: [0.5 + drive * 0.5, brake],
        turns: [t / 2.0, t].map(|t| number::whole(t.floor())),
        pressed: if t % 1.0 < HELD {
            // One ring after the other.
            let turn = lit.iter().cycle().nth(number::index(t));
            turn.copied().into_iter().collect()
        } else {
            Vec::new()
        },
        lit: lit.to_vec(),
    }
}

/// A click: a knob turns by one, a button goes down and toggles its lamp. The direction has one lamp.
fn press(state: &mut State, part: Part) {
    match part {
        Part::Knob(knob) => {
            let turns = knob.of_mut(&mut state.turns);
            *turns = (*turns + 1) % 24;
        }
        Part::Button(id) if RINGS.contains(&id) => {
            let was = state.lit.contains(&id);
            if id < 3 {
                state.lit.retain(|n| *n > 2);
                state.lit.push(id);
            } else if was {
                state.lit.retain(|n| *n != id);
            } else {
                state.lit.push(id);
            }
            state.pressed = vec![id];
        }
        Part::Lever(_) | Part::Button(_) | Part::Screen => {}
    }
}

fn lamp_color(button: u8) -> LampColor {
    match button {
        0..3 => LampColor::White,
        6 | 60 => LampColor::Red,
        11 | 61 => LampColor::Orange,
        _ => LampColor::Green,
    }
}

/// A lamp in the list of the buttons.
fn dot(color: LampColor) -> Color32 {
    match color {
        LampColor::Orange => rgb(0xff_bc_36),
        LampColor::Green => rgb(0x58_e6_90),
        other @ (LampColor::Red | LampColor::Yellow | LampColor::Blue | LampColor::White) => {
            twin::color(other)
        }
    }
}

#[derive(Default)]
pub struct Demo {
    on: bool,
    playing: bool,
    /// The time of the window when the replay began, the time now, and when the button comes up.
    started: f64,
    now: f64,
    release: f64,
    state: State,
}

impl Demo {
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// What the window shows instead of the real state. `now` is the time of the window in seconds.
    pub fn view(&mut self, real: View, now: f64, nav: &mut Nav, draft: &mut Draft) -> View {
        self.now = now;
        let free = !draft.dirty() && real.port.is_none() && !real.game;
        if std::mem::take(&mut nav.start_demo) && free {
            *self = Self {
                on: true,
                playing: true,
                started: now,
                now,
                ..Self::default()
            };
            nav.go(Page::Telemetry);
        }
        if !self.on {
            return real;
        }
        let page = nav.wanted.unwrap_or(nav.page);
        let elsewhere = matches!(
            page,
            Page::Settings | Page::Vehicles | Page::Service | Page::Editor
        );
        if !free || elsewhere {
            self.on = false;
            // Only the made-up vehicle can have been changed: it must not stay to be saved.
            draft.discard();
            return real;
        }
        self.tick();
        self.fake(real)
    }

    fn tick(&mut self) {
        if self.playing {
            let elapsed = self.now - self.started;
            if elapsed >= STEP {
                self.state = sample(elapsed);
            }
        } else if self.now >= self.release {
            self.state.pressed.clear();
        }
    }

    /// The real view with the inputs of the demo: a connected desk and a game that drives.
    fn fake(&self, mut v: View) -> View {
        let state = &self.state;
        let [drive, brake] = state.axes;
        let raw = state.axes.map(axis_at);
        v.port = Some("demo".into());
        v.game = true;
        v.hear_a_frame();
        v.controller.axes = vec![raw[0], raw[1], -1, -1, -1, -1, -1, -1, 0];
        v.controller.buttons = state.pressed.iter().fold(0, |mask, n| mask | 1 << n);

        let lever = |source, brake: u8, feel| {
            json!({"source": source, "points": 7, "low": 0, "neutral": AXIS_CENTER, "high": AXIS_MAX,
                "brake": brake, "feel": feel})
        };
        v.config = serde_json::from_value(json!({"version": DESK_FIRMWARE, "revision": 1,
            "layout": 1, "levers": [lever(6, 0, 1), lever(10, 1, 10)]}))
        .ok();
        let lit = state.lit.iter().fold(0u64, |mask, n| mask | 1 << n);
        v.live = serde_json::from_value(json!({"revision": 1, "lampSupply": true,
            "lightTurn": Knob::Lights.of(state.turns), "menuTurn": Knob::Menu.of(state.turns),
            "lights": format!("{lit:x}"),
            "levers": [{"raw": raw[0], "status": 1}, {"raw": raw[1], "status": 1}]}))
        .ok();

        let full = brake.max(1.0 - drive * 2.0);
        let pipe = (1.0 - full) * 5.0;
        let gauge = |name, topic, unit, max: f64, decimals: u8, zones| {
            json!({"name": name, "mqttTopic": topic, "unit": unit, "max": max,
                "decimals": decimals, "zones": zones})
        };
        let gauges = [
            gauge(
                tr("Brake pipe"),
                "pipe",
                "bar",
                6.0,
                1,
                json!([{"hi": 3.99, "severity": "critical"}, {"hi": 6.0}]),
            ),
            gauge(tr("Brake cylinder"), "cylinder", "bar", 4.0, 1, json!([])),
            gauge(tr("Drive lever"), "drive", "%", 100.0, 0, json!([])),
        ];
        // The lamps of the screen first, then the other rings, so every one has its colour.
        let others = RINGS.into_iter().filter(|n| !LAMPS.contains(n));
        let leds: Vec<_> = LAMPS
            .into_iter()
            .chain(others)
            .enumerate()
            .map(|(i, button)| {
                let name = if button == 6 {
                    "SHP"
                } else {
                    &name_of(button, true)
                };
                json!({"index": i, "name": name, "mqttTopic": format!("demo{button}"),
                    "color": lamp_color(button), "button": button})
            })
            .collect();
        v.profile = serde_json::from_value(json!({"name": "36WEd Impuls 2",
            "locomotive": "36WEd Impuls 2", "gauges": gauges, "leds": leds}))
        .ok();
        v.simulator.timestamp = 1;
        v.simulator.gauges = [
            ("pipe", pipe),
            ("cylinder", full * 4.0),
            ("drive", drive * 100.0),
        ]
        .map(|(topic, value)| (topic.to_owned(), value))
        .into();
        v.simulator.lamps = RINGS
            .into_iter()
            .map(|n| (format!("demo{n}"), state.lit.contains(&n)))
            .collect();
        v
    }

    /// A click on the 3D desk.
    pub fn input(&mut self, part: Part) {
        if matches!(part, Part::Lever(_)) {
            return;
        }
        self.pause();
        press(&mut self.state, part);
    }

    fn pause(&mut self) {
        self.playing = false;
        self.release = self.now + HELD;
    }

    fn move_lever(&mut self, side: Side, to: f64) {
        self.pause();
        *side.of_mut(&mut self.state.axes) = to;
    }

    fn toggle_lights(&mut self) {
        self.pause();
        self.state.lit = if self.state.lit.len() == RINGS.len() {
            Vec::new()
        } else {
            RINGS.to_vec()
        };
    }

    /// The controls below the 3D desk.
    pub fn show(&mut self, ui: &mut Ui) {
        if self.playing || !self.state.pressed.is_empty() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(STEP));
        }
        let p = Palette::get();
        egui::Frame::new()
            .fill(p.card)
            .stroke(Stroke::new(1.0, p.line))
            .corner_radius(10)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                note(ui, tr("Click a button or turn a knob · Drag to rotate"));
                ui.columns(2, |columns| {
                    for (side, ui) in Side::ALL.into_iter().zip(columns) {
                        let mut percent = (side.of(self.state.axes) * 100.0).round();
                        let label = ui.label(format!("{} · {percent:.0}%", side_name(side)));
                        let slider =
                            kit::slider(ui, &mut percent, 0.0..=100.0, 1.0).labelled_by(label.id);
                        if slider.changed() {
                            self.move_lever(side, percent / 100.0);
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(tr("Simulated inputs · offline"))
                            .size(12.0)
                            .color(p.ink),
                    );
                    let replay = tr(if self.playing {
                        "Pause demo"
                    } else {
                        "Replay demo"
                    });
                    if kit::button(ui, replay, kit::Button::Small).clicked() {
                        if self.playing {
                            self.pause();
                        } else {
                            self.playing = true;
                            self.started = self.now;
                        }
                    }
                    if kit::button(ui, tr("Toggle demo lights"), kit::Button::Small).clicked() {
                        self.toggle_lights();
                    }
                    if kit::button(ui, tr("Exit demo"), kit::Button::Small).clicked() {
                        self.on = false;
                        ui.ctx().request_repaint();
                    }
                });
            });
    }

    /// Takes the place of the lever and button pages, which would talk to the desk. False leaves
    /// the page.
    pub fn panel(&mut self, ui: &mut Ui, page: Page) -> bool {
        let title = match page {
            Page::Levers => tr("Levers"),
            Page::Buttons => tr("Buttons"),
            Page::Desk
            | Page::Screen
            | Page::Telemetry
            | Page::Vehicles
            | Page::Editor
            | Page::Haptics
            | Page::Service
            | Page::Settings => return false,
        };
        widgets::title(ui, format!("{title} · {}", tr("Local demo")));
        ui.add_space(10.0);
        if page == Page::Levers {
            for side in Side::ALL {
                let part = side.of(self.state.axes);
                widgets::subtitle(ui, format!("{} · {:.0}%", side_name(side), part * 100.0));
                widgets::bar(ui, number::narrow(part));
            }
            return true;
        }
        for DeskButton {
            index: button,
            name,
            ..
        } in DESK_BUTTONS
        {
            let lit = self.state.lit.contains(&button);
            ui.horizontal(|ui| {
                let (ring, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                let color = if lit {
                    dot(lamp_color(button))
                } else {
                    Palette::get().line
                };
                // Dark inside, so a white lamp shows on a light panel too.
                let dark = rgb(0x1e_29_3b);
                ui.painter()
                    .circle(ring.center(), 8.0, dark, Stroke::new(3.0, color));
                let kind = if lit {
                    kit::Button::SmallSelected
                } else {
                    kit::Button::Small
                };
                let label = RichText::new(tr(name)).font(heading(13.0));
                if kit::button(ui, label, kind).clicked() {
                    self.input(Part::Button(button));
                }
            });
        }
        true
    }
}

#[cfg(test)]
mod tests;
