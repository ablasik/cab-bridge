//! The pages that only show something: state, levers and buttons.

use super::{H, Screen, TOP, W, row_y, warnings};
use crate::assets::{DIAL_24, GRID_24, LEVER_24, LIGHT_24, LINK_24, POWER_24, WIFI_24};
use crate::buttons::Buttons;
use crate::config::UsedLever;
use crate::desk::Desk;
use crate::drawing::{
    ACCENT, BORDER, Color, DANGER, INK, Label, Mask, PAPER, SECONDARY, SUCCESS, SURFACE, Size,
    WARNING, area, label,
};
use crate::lever::{LeverConfig, Position};
use crate::motor::{MotorFault, MotorState, MotorView};
use crate::platform::Platform;
use crate::state::{InputState, LeverStatus};
use crate::wifi::WifiState;
use alloc::format;
use alloc::string::String;

struct StatusLine<'a> {
    icon: &'static Mask,
    title: &'a str,
    value: &'a str,
    color: Color,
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

impl Screen {
    fn status_line(&mut self, row: usize, line: &StatusLine<'_>) {
        let y = 85 + row_y(row);
        let ui = &mut self.canvas;
        if row > 0 {
            ui.fill(area(60, y - 22, 400, 1), BORDER);
        }
        ui.draw(line.icon, 21, y - 12, SECONDARY);
        ui.text(line.title, &label(60, y, 150, Size::S19, SECONDARY));
        let value = label(215, y, 247, Size::S19, line.color).right();
        ui.text(line.value, &value);
    }

    pub(super) fn draw_status<P: Platform>(&mut self, desk: &mut Desk<P>, state: &InputState) {
        self.clear_body();
        let links = desk.links();
        let value = if links.stream {
            "Wi-Fi"
        } else if links.cable {
            "USB"
        } else {
            desk.say("Brak połączenia", "Disconnected")
        };
        let link = StatusLine {
            icon: &LINK_24,
            title: "DragonBridge",
            value,
            color: if links.any() { SUCCESS } else { WARNING },
        };
        self.status_line(0, &link);
        let wifi = StatusLine {
            icon: &WIFI_24,
            title: "Wi-Fi",
            value: &desk.wifi_status(),
            color: INK,
        };
        self.status_line(1, &wifi);
        let view = desk.wifi_view(false);
        if view.is_some_and(|view| matches!(view.state, WifiState::Connected { .. })) {
            let key = StatusLine {
                icon: &GRID_24,
                title: desk.say("Hasło pulpitu", "Desk password"),
                value: &desk.config.network.key,
                color: INK,
            };
            self.status_line(2, &key);
        } else {
            self.lever_count(desk, state);
        }
        let lights = StatusLine {
            icon: &LIGHT_24,
            title: desk.say("Światła", "Lights"),
            value: &format!("{} {}", desk.say("Pozycja", "Position"), state.lights),
            color: INK,
        };
        self.status_line(3, &lights);
        let (value, color) = if state.supply.faults.lamp_short {
            (desk.say("Zwarcie", "Short circuit"), DANGER)
        } else if state.supply.lamps {
            (desk.say("Zasilanie OK", "Power OK"), SUCCESS)
        } else {
            (warnings::charger_text(desk, state), WARNING)
        };
        let lamps = StatusLine {
            icon: &POWER_24,
            title: desk.say("Lampki", "Lamps"),
            value,
            color,
        };
        self.status_line(4, &lamps);
        if state.supply.lamps {
            self.navigation(desk);
        } else {
            self.footer(warnings::charger_help(desk, state), WARNING);
        }
    }

    fn lever_count<P: Platform>(&mut self, desk: &Desk<P>, state: &InputState) {
        let all = desk.config.used().count();
        let works = |status| status == LeverStatus::Ok;
        let working = state.levers.iter().filter(|lever| works(lever.status));
        let working = working.count();
        let value = match desk.config.language {
            crate::config::Language::Polish => format!("Działa {working} z {all}"),
            crate::config::Language::English => format!("{working} of {all} working"),
        };
        let levers = StatusLine {
            icon: &LEVER_24,
            title: desk.say("Dźwignie", "Levers"),
            value: &value,
            color: if working == all { SUCCESS } else { WARNING },
        };
        self.status_line(2, &levers);
    }

    pub(super) fn draw_levers<P: Platform>(&mut self, desk: &Desk<P>, state: &InputState) {
        self.clear_body();
        let count = desk.config.used().count();
        if count == 0 {
            let none = label(20, 160, 440, Size::S26, WARNING).middle();
            self.canvas
                .text(desk.say("Brak dźwigni", "No levers"), &none);
        }
        let distance = match count {
            0..=2 => 104,
            3..=4 => 54,
            _ => 26,
        };
        for (y, used) in (78..).step_by(distance).zip(desk.config.used()) {
            self.draw_lever(desk, state, &used, y);
            if count <= 4 {
                self.draw_motor(desk, state, &used, y + 23);
            }
            if count <= 2 {
                let at = state.axes.get(used.number).copied().flatten();
                self.draw_travel(used.lever, at, y + 49);
            }
        }
        self.navigation(desk);
    }

    fn draw_lever<P: Platform>(
        &mut self,
        desk: &Desk<P>,
        state: &InputState,
        used: &UsedLever<'_>,
        y: i32,
    ) {
        let lever = used.lever;
        let status = state.levers.get(used.number).map(|lever| lever.status);
        let at = state.axes.get(used.number).copied().flatten();
        let value = at.map_or_else(
            || String::from("--"),
            |at| {
                if lever.cruise_from_stop() && at <= Position::NEUTRAL {
                    "OFF".into()
                } else {
                    format!("{}%", percent(lever, at))
                }
            },
        );
        let cruise = lever.cruise_from_stop();
        let icon = if cruise { &DIAL_24 } else { &LEVER_24 };
        let status = status.unwrap_or_default();
        let good = status == LeverStatus::Ok;
        let color = if good { SUCCESS } else { WARNING };
        let name = format!("{} {}", desk.say("Dźwignia", "Lever"), used.number + 1);
        let ui = &mut self.canvas;
        ui.draw(icon, 16, y - 12, SECONDARY);
        ui.text(&name, &label(52, y, 154, Size::S19, INK));
        let text = status_text(desk, status);
        ui.text(text, &label(205, y, 160, Size::S19, color));
        ui.text(&value, &label(370, y, 92, Size::S22, INK).right());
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
        let color = if fine { SECONDARY } else { DANGER };
        self.canvas.text(text, &label(52, y, 330, Size::S16, color));
        if let Some(temperature) = motor.temperature {
            let place = label(384, y, 78, Size::S16, SECONDARY).right();
            self.canvas
                .text(&format!("{} C", temperature.celsius()), &place);
        }
    }

    /// A bar from neutral to where the lever is.
    fn draw_travel(&mut self, lever: &LeverConfig, at: Option<Position>, y: i32) {
        const LENGTH: i32 = 410;
        let ui = &mut self.canvas;
        ui.round(area(52, y, LENGTH, 7), 3, BORDER);
        let Some(at) = at else {
            return;
        };
        let cruise = lever.cruise_from_stop();
        let x = if cruise {
            percent(lever, at) * LENGTH / 100
        } else {
            position(at) * LENGTH / FULL
        };
        let centered = !cruise && lever.neutral.is_some();
        let zero = if centered { LENGTH / 2 } else { 0 };
        let length = (x - zero).abs().max(1);
        ui.fill(area(52 + x.min(zero), y, length, 7), ACCENT);
        ui.round(area(50 + x, y - 4, 4, 15), 2, INK);
    }

    pub(super) fn draw_buttons<P: Platform>(&mut self, desk: &Desk<P>, state: &InputState) {
        self.clear_body();
        for number in 0..64 {
            let (x, y) = (10 + number % 8 * 58, 65 + number / 8 * 27);
            let on = state
                .buttons
                .contains(Buttons::from_bits_retain(1 << number));
            let (back, ink) = if on {
                (ACCENT, PAPER)
            } else {
                (SURFACE, SECONDARY)
            };
            self.canvas.round(area(x, y, 54, 24), 5, back);
            let place = Label {
                space: 54,
                ..label(x, y + 12, 54, Size::S16, ink).middle()
            };
            self.canvas.text(&format!("{number}"), &place);
        }
        if state.board.expander {
            let hint = desk.say(
                "Naciśnij przycisk na pulpicie",
                "Press a button on the desk",
            );
            self.footer(hint, SECONDARY);
        } else {
            let hint = desk.say(
                "Panel nie odpowiada. Diagnostyka WWW",
                "Panel offline. Check web diagnosis",
            );
            self.footer(hint, WARNING);
        }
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

const _: () = assert!(TOP < H && W > 0);
