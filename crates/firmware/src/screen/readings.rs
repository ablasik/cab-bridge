//! The pages that only show something: state, levers and buttons.

use super::{EDGE, GAP, LEFT, RIGHT, Screen, TOP, WIDE, warnings};
use crate::assets::{DIAL_24, INFO_24, KEY_24, LEVER_24, LIGHT_24, LINK_24, POWER_24, WIFI_24};
use crate::buttons::Buttons;
use crate::config::UsedLever;
use crate::desk::{Desk, VERSION};
use crate::drawing::{Area, Canvas, Color, Mask, Size, area, label};
use crate::lever::{LeverConfig, Position};
use crate::motor::{MotorFault, MotorState, MotorView};
use crate::platform::Platform;
use crate::state::{InputState, LeverStatus};
use crate::wifi::WifiState;
use alloc::format;
use alloc::string::String;

pub(super) struct Tile<'a> {
    pub(super) icon: &'static Mask,
    pub(super) title: &'a str,
    pub(super) value: &'a str,
    pub(super) color: Color,
}

const fn position(at: Position) -> i32 {
    at.get() as i32
}

const FULL: i32 = position(Position::MAX);
const MIDDLE: i32 = position(Position::NEUTRAL);

/// How far a lever is, as the screen and the page say it. A drive lever brakes below 0.
pub fn percent(lever: &LeverConfig, at: Position) -> i32 {
    let at = position(at);
    if lever.cruise_from_stop() {
        (at - MIDDLE).max(0) * 100 / (FULL - MIDDLE)
    } else if lever.neutral.is_some() {
        (at - MIDDLE) * 100 / (MIDDLE - 1)
    } else {
        at * 100 / FULL
    }
}

/// Where a lever stands, as the driver reads it.
pub(super) fn value_text(lever: &LeverConfig, at: Option<Position>) -> String {
    match at {
        None => "--".into(),
        Some(at) if lever.cruise_from_stop() && at <= Position::NEUTRAL => "OFF".into(),
        Some(at) => format!("{}%", percent(lever, at)),
    }
}

/// Where a lever is on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Travel {
    /// From 0 to 1000.
    pub at: i32,
    /// It has its zero in the middle.
    pub centered: bool,
}

impl Travel {
    pub(super) fn of(lever: &LeverConfig, at: Position) -> Self {
        let cruise = lever.cruise_from_stop();
        Self {
            at: if cruise {
                percent(lever, at) * 10
            } else {
                position(at) * 1000 / FULL
            },
            centered: !cruise && lever.neutral.is_some(),
        }
    }
}

impl Canvas {
    /// A name above its value.
    pub(super) fn tile(&mut self, place: Area, tile: &Tile<'_>) {
        let Area { x, y, w, h } = place;
        let ui = self;
        ui.card(place, false);
        let look = ui.look();
        let middle = y + h / 3;
        ui.draw(tile.icon, x + 12, middle - 12, look.secondary);
        let title = label(x + 44, middle, w - 56, Size::S16, look.secondary);
        ui.text(tile.title, &title);
        let value = label(x + 14, y + h * 8 / 11, w - 28, Size::S22, tile.color);
        ui.text(tile.value, &value);
    }

    /// A bar from the zero of a lever to where it is.
    pub(super) fn travel(&mut self, bar: Area, travel: Option<Travel>) {
        let Area { x: start, y, w, h } = bar;
        let ui = self;
        let look = ui.look();
        ui.round(bar, h / 2, look.border);
        let Some(Travel { at, centered }) = travel else {
            return;
        };
        let x = at * w / 1000;
        let zero = if centered { w / 2 } else { 0 };
        let filled = area(start + x.min(zero), y, (x - zero).abs().max(1), h);
        ui.fill(filled, look.accent);
        if centered {
            ui.fill(area(start + zero - 1, y - 2, 2, h + 4), look.secondary);
        }
        ui.round(area(start + x - 2, y - 4, 4, h + 8), 2, look.ink);
    }
}

impl Screen {
    pub(super) fn draw_status<P: Platform>(&mut self, desk: &mut Desk<P>, state: &InputState) {
        const SPACE: i32 = 8;
        const ACROSS: i32 = (WIDE - SPACE) / 2;
        const HEIGHT: i32 = 73;
        self.canvas.clear_body();
        let look = self.canvas.look();
        let links = desk.links();
        let link = links.name().unwrap_or_else(|| desk.say("Brak", "None"));
        let wifi = desk.wifi_status();
        let levers = lever_count(desk, state);
        let all_work = levers.working == levers.all;
        let of = desk.say("z", "of");
        let levers = format!("{} {of} {}", levers.working, levers.all);
        let lights = format!("{}", state.lights);
        let (lamps, lamps_color) = if state.supply.faults.lamp_short {
            (desk.say("Zwarcie", "Short circuit"), look.danger)
        } else if state.supply.lamps {
            ("OK", look.success)
        } else {
            (warnings::charger_text(desk, state), look.warning)
        };
        let view = desk.wifi_view(false);
        let at_home = view.is_some_and(|view| matches!(view.state, WifiState::Connected { .. }));
        let (last_icon, last, last_value) = if at_home {
            let title = desk.say("Hasło pulpitu", "Desk password");
            (&KEY_24, title, desk.config.network.key.as_str())
        } else {
            (&INFO_24, desk.say("Oprogramowanie", "Firmware"), VERSION)
        };
        let good = |fine| if fine { look.success } else { look.warning };
        let tiles = [
            Tile {
                icon: &LINK_24,
                title: "CabBridge",
                value: link,
                color: good(links.any()),
            },
            Tile {
                icon: &WIFI_24,
                title: "Wi-Fi",
                value: &wifi,
                color: look.ink,
            },
            Tile {
                icon: &LEVER_24,
                title: desk.say("Dźwignie", "Levers"),
                value: &levers,
                color: good(all_work),
            },
            Tile {
                icon: &POWER_24,
                title: desk.say("Zasilanie lampek", "Lamp supply"),
                value: lamps,
                color: lamps_color,
            },
            Tile {
                icon: &LIGHT_24,
                title: desk.say("Gałka świateł", "Headlight knob"),
                value: &lights,
                color: look.ink,
            },
            Tile {
                icon: last_icon,
                title: last,
                value: last_value,
                color: look.ink,
            },
        ];
        for (number, tile) in (0..).zip(&tiles) {
            let x = LEFT + number % 2 * (ACROSS + SPACE);
            let y = TOP + EDGE + number / 2 * (HEIGHT + SPACE);
            let place = area(x, y, ACROSS, HEIGHT);
            self.canvas.tile(place, tile);
        }
        if state.supply.lamps {
            self.navigation(desk);
        } else {
            self.canvas
                .footer(warnings::charger_help(desk, state), look.warning);
        }
    }

    pub(super) fn draw_levers<P: Platform>(&mut self, desk: &Desk<P>, state: &InputState) {
        self.canvas.clear_body();
        let count = desk.config.used().count();
        if count == 0 {
            let color = self.canvas.look().warning;
            let none = label(LEFT, 160, WIDE, Size::S26, color).middle();
            self.canvas
                .text(desk.say("Brak dźwigni", "No levers"), &none);
        }
        let height = match count {
            0..=2 => 112,
            3..=4 => 54,
            _ => 26,
        };
        for (n, used) in (0..).zip(desk.config.used()) {
            let y = TOP + EDGE + n * (height + if count <= 4 { GAP } else { 3 });
            let place = area(LEFT, y, WIDE, height);
            self.canvas.card(place, false);
            self.draw_lever(desk, state, &used, place);
            if count <= 4 {
                self.draw_motor(desk, state, &used, y + if count <= 2 { 56 } else { 39 });
            }
            if count <= 2 {
                let at = state.axes.get(used.number).copied().flatten();
                let travel = at.map(|at| Travel::of(used.lever, at));
                self.canvas
                    .travel(area(LEFT + 14, y + 86, WIDE - 28, 8), travel);
            }
        }
        self.navigation(desk);
    }

    fn draw_lever<P: Platform>(
        &mut self,
        desk: &Desk<P>,
        state: &InputState,
        used: &UsedLever<'_>,
        place: Area,
    ) {
        let lever = used.lever;
        let status = state.levers.get(used.number).map(|lever| lever.status);
        let at = state.axes.get(used.number).copied().flatten();
        let value = value_text(lever, at);
        let cruise = lever.cruise_from_stop();
        let icon = if cruise { &DIAL_24 } else { &LEVER_24 };
        let status = status.unwrap_or_default();
        let (y, size) = match place.h {
            ..=30 => (place.y + 13, Size::S19),
            31..=60 => (place.y + 17, Size::S22),
            _ => (place.y + 27, Size::S32),
        };
        let name = desk.config.lever_name(used.number);
        let ui = &mut self.canvas;
        let look = ui.look();
        let good = status == LeverStatus::Ok;
        let color = if good { look.success } else { look.warning };
        ui.draw(icon, LEFT + 12, y - 12, look.secondary);
        ui.text(&name, &label(LEFT + 46, y, 130, Size::S19, look.ink));
        let text = status_text(desk, status);
        ui.text(text, &label(LEFT + 180, y, 110, Size::S19, color));
        let value_at = label(RIGHT - 104, y, 90, size, look.ink).right();
        ui.text(&value, &value_at);
    }

    fn draw_motor<P: Platform>(
        &mut self,
        desk: &Desk<P>,
        state: &InputState,
        used: &UsedLever<'_>,
        y: i32,
    ) {
        let module = used.lever.source.module();
        let motor = module.map_or_else(MotorView::default, |module| state.motors.of(module));
        let fine = motor.fault == MotorFault::None;
        let text = if fine && motor.state != MotorState::Running {
            desk.say("Silnik zatrzymany", "Motor stopped")
        } else {
            let text = motor.fault.text();
            desk.say(text.polish, text.english)
        };
        let look = self.canvas.look();
        let color = if fine { look.secondary } else { look.danger };
        self.canvas
            .text(text, &label(LEFT + 46, y, 270, Size::S16, color));
        if let Some(temperature) = motor.temperature {
            let place = label(RIGHT - 74, y, 60, Size::S16, look.secondary).right();
            self.canvas
                .text(&format!("{} C", temperature.celsius()), &place);
        }
    }

    pub(super) fn draw_buttons<P: Platform>(&mut self, desk: &Desk<P>, state: &InputState) {
        self.canvas.clear_body();
        let look = self.canvas.look();
        for number in 0..64 {
            let (x, y) = (LEFT + number % 8 * 50, TOP + EDGE + number / 8 * 30);
            let on = state
                .buttons
                .contains(Buttons::from_bits_retain(1 << number));
            let (back, ink) = if on {
                (look.accent, look.on_accent)
            } else {
                (look.surface, look.secondary)
            };
            self.canvas.round(area(x, y, 48, 27), 7, back);
            let place = label(x, y + 14, 48, Size::S16, ink).middle();
            self.canvas.text(&format!("{number}"), &place);
        }
        if state.board.expander {
            let hint = desk.say(
                "Naciśnij przycisk na pulpicie",
                "Press a button on the desk",
            );
            self.canvas.footer(hint, look.secondary);
        } else {
            let hint = desk.say(
                "Panel nie odpowiada. Diagnostyka WWW",
                "Panel offline. Check web diagnosis",
            );
            self.canvas.footer(hint, look.warning);
        }
    }
}

struct LeverCount {
    working: usize,
    all: usize,
}

fn lever_count<P: Platform>(desk: &Desk<P>, state: &InputState) -> LeverCount {
    let works = |status| status == LeverStatus::Ok;
    let working = state.levers.iter().filter(|lever| works(lever.status));
    LeverCount {
        working: working.count(),
        all: desk.config.used().count(),
    }
}

fn status_text<P: Platform>(desk: &Desk<P>, status: LeverStatus) -> &'static str {
    match status {
        LeverStatus::Off => desk.say("wył.", "off"),
        LeverStatus::Ok => "ok",
        LeverStatus::NoSensor => desk.say("czujnik?", "no sensor"),
        LeverStatus::NoMagnet => desk.say("magnes?", "no magnet"),
        LeverStatus::NotCalibrated => desk.say("kalibruj", "calibrate"),
        LeverStatus::Searching => desk.say("szuka zera", "finds zero"),
        LeverStatus::NoPower => desk.say("brak 20 V", "no 20 V"),
    }
}
