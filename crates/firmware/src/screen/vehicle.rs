//! The functions of the vehicle that `DragonBridge` offers.

use super::{Action, CARD, FOOT, PlaceInList, Screen, Scrolled, TOP, moved};
use crate::assets::{
    ADJUST_24, ADJUST_48, ALERT_24, ALERT_48, ARROW_20, BRAKE_24, BRAKE_48, CAB_24, CAB_48,
    DIAL_24, DIAL_48, HOLD_20, LIGHT_24, LIGHT_48, LINK_48, PANTO_24, PANTO_48, PULSE_24, PULSE_48,
    TOGGLE_24, TOGGLE_48, WIPER_24, WIPER_48,
};
use crate::desk::Desk;
use crate::drawing::{ACCENT, FOCUS, INK, Mask, SECONDARY, SURFACE, Size, WARNING, area, label};
use crate::platform::Platform;
use crate::shared::KnobAction;
use crate::telemetry::Control;
use crate::text::{Glyphs, glyphs};
use heapless::Vec;

/// What the driver is doing with the selected function.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Step {
    #[default]
    Browse,
    /// The function had this name: another one must not get the command.
    Choose(Glyphs<16>),
    Confirm(Glyphs<16>),
}

#[derive(Debug, Clone, Default)]
pub(super) struct Menu {
    selected: usize,
    step: Step,
}

/// How many functions the copy of the screen in the app gets: two on each side of the chosen one.
const ROWS: usize = 5;

/// One line of the vehicle page, for the copy of the screen in the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VehicleRow {
    pub label: Glyphs<16>,
    pub value: Glyphs<8>,
}

/// Only vehicle functions: the other pages can show private settings.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VehicleRows {
    pub rows: Vec<VehicleRow, ROWS>,
    pub selected: Option<usize>,
    pub choosing: bool,
    pub confirming: bool,
}

/// An icon in both sizes.
#[derive(Clone, Copy)]
struct Symbol {
    small: &'static Mask,
    large: &'static Mask,
}

const fn symbol(small: &'static Mask, large: &'static Mask) -> Symbol {
    Symbol { small, large }
}

/// A custom profile may use any wording. Only the icon is inferred, never the action.
fn symbol_of(control: &Control) -> Symbol {
    struct Known {
        word: &'static str,
        symbol: Symbol,
    }
    const fn known(word: &'static str, symbol: Symbol) -> Known {
        Known { word, symbol }
    }
    const WORDS: [Known; 12] = [
        known("Tempomat", symbol(&DIAL_24, &DIAL_48)),
        known("Cruise", symbol(&DIAL_24, &DIAL_48)),
        known("anto", symbol(&PANTO_24, &PANTO_48)),
        known("Wiper", symbol(&WIPER_24, &WIPER_48)),
        known("Wycier", symbol(&WIPER_24, &WIPER_48)),
        known("light", symbol(&LIGHT_24, &LIGHT_48)),
        known("wiat", symbol(&LIGHT_24, &LIGHT_48)),
        known("Lamp", symbol(&LIGHT_24, &LIGHT_48)),
        known("Cab", symbol(&CAB_24, &CAB_48)),
        known("kabin", symbol(&CAB_24, &CAB_48)),
        known("brake", symbol(&BRAKE_24, &BRAKE_48)),
        known("Ham.", symbol(&BRAKE_24, &BRAKE_48)),
    ];
    let has = |word: &str| {
        let mut parts = control.label.windows(word.len());
        parts.any(|part| part == word.as_bytes())
    };
    let named = WORDS.iter().find(|known| has(known.word));
    named.map_or_else(
        || match (control.confirm, control.choice, control.value.is_empty()) {
            (true, ..) => symbol(&ALERT_24, &ALERT_48),
            (false, true, _) => symbol(&ADJUST_24, &ADJUST_48),
            (false, false, false) => symbol(&TOGGLE_24, &TOGGLE_48),
            (false, false, true) => symbol(&PULSE_24, &PULSE_48),
        },
        |known| known.symbol,
    )
}

fn is_unknown(control: &Control) -> bool {
    control.value.as_slice() == b"?"
}

impl Screen {
    fn leave_vehicle(&mut self) {
        self.in_menu = false;
        self.vehicle.step = Step::Browse;
    }

    /// Tells `DragonBridge` what the driver did: E = start choosing, T = turn, P = press, B = cancel.
    pub(super) fn use_vehicle<P: Platform>(&mut self, desk: &mut Desk<P>, action: KnobAction) {
        let at = self.vehicle.selected;
        let count = desk.telemetry.controls().count();
        let Some(control) = desk.telemetry.controls().nth(at).cloned() else {
            return self.leave_vehicle();
        };
        let step = core::mem::take(&mut self.vehicle.step);
        if let Step::Choose(name) | Step::Confirm(name) = &step
            && *name != control.label
        {
            return;
        }
        let choosing = matches!(step, Step::Choose(_));
        let confirming = matches!(step, Step::Confirm(_));
        match action {
            KnobAction::Turned(steps) => {
                if choosing {
                    desk.send_line(format_args!("$E,{at},T,{steps}"));
                } else if !confirming {
                    self.vehicle.selected = moved(at, steps, count);
                }
                self.vehicle.step = step;
            }
            KnobAction::Pressed => {
                if control.choice && !choosing && !confirming {
                    self.vehicle.step = Step::Choose(control.label);
                    desk.send_line(format_args!("$E,{at},E"));
                } else if control.confirm && !confirming {
                    self.vehicle.step = Step::Confirm(control.label);
                } else {
                    desk.send_line(format_args!("$E,{at},P"));
                }
            }
            KnobAction::Held => {
                // A choice that waits for its confirmation is still open in DragonBridge.
                if choosing || (confirming && control.choice) {
                    desk.send_line(format_args!("$E,{at},B"));
                }
                self.in_menu = choosing || confirming;
            }
            KnobAction::PushedAndTurned(_) => self.vehicle.step = step,
        }
    }

    pub(super) fn draw_vehicle<P: Platform>(&mut self, desk: &Desk<P>) {
        self.clear_body();
        let count = desk.telemetry.controls().count();
        self.vehicle.selected = self.vehicle.selected.min(count.saturating_sub(1));
        let at = self.vehicle.selected;
        let Some(current) = desk.telemetry.controls().nth(at) else {
            self.leave_vehicle();
            self.vehicle.selected = 0;
            return self.draw_no_controls(desk);
        };
        if let Step::Choose(name) | Step::Confirm(name) = &self.vehicle.step {
            if *name == current.label {
                return self.draw_question(desk, current);
            }
            self.vehicle.step = Step::Browse;
        }
        let list = Scrolled::new(at, count);
        self.canvas.between(TOP, FOOT);
        for (row, control) in desk.telemetry.controls().enumerate() {
            if let Some(y) = list.top(row) {
                let chosen = self.in_menu && row == at;
                self.card(y, chosen);
                self.draw_control(desk, control, y + CARD / 2, chosen);
            }
        }
        self.canvas.everywhere();
        self.scroll_thumb(list);
        let place = Some(PlaceInList { at, count });
        if self.in_menu {
            let act = if current.choice {
                desk.say("Ustaw", "Set value")
            } else if current.confirm {
                desk.say("Dalej", "Next")
            } else {
                desk.say("Wykonaj", "Apply")
            };
            let leave = Action::hold(desk.say("Wróć do stron", "Leave list"));
            self.actions(Action::press(act), leave, place);
        } else {
            let select = Action::press(desk.say("Wybierz", "Select"));
            let turn = Action::turn(desk.say("Zmień stronę", "Change page"));
            self.actions(select, turn, place);
        }
    }

    fn draw_control<P: Platform>(
        &mut self,
        desk: &Desk<P>,
        control: &Control,
        y: i32,
        selected: bool,
    ) {
        let ui = &mut self.canvas;
        if selected {
            ui.note(">", 59, y);
        }
        let color = if selected { ACCENT } else { SECONDARY };
        ui.draw(symbol_of(control).small, 25, y - 12, color);
        ui.glyphs(&control.label, &label(61, y, 248, Size::S22, INK));
        let words = if control.value.is_empty() {
            Some(desk.say("Impuls", "Pulse"))
        } else if !is_unknown(control) {
            None
        } else if control.choice {
            Some(desk.say("Ustaw", "Set"))
        } else {
            Some(desk.say("Przełącz", "Toggle"))
        };
        let place = label(312, y, 115, Size::S19, SECONDARY).right();
        if let Some(words) = words {
            ui.text(words, &place);
        } else {
            let color = ACCENT;
            ui.glyphs(&control.value, &crate::drawing::Label { color, ..place });
        }
        if control.choice || control.confirm {
            let color = if control.confirm { WARNING } else { ACCENT };
            ui.draw(&ARROW_20, 436, y - 10, color);
        }
    }

    fn draw_no_controls<P: Platform>(&mut self, desk: &Desk<P>) {
        let playing = desk.game_runs();
        let (title, hint) = if playing {
            (
                desk.say("Brak funkcji", "No controls"),
                desk.say(
                    "Sprawdź Ekran w DragonBridge",
                    "Check Screen in DragonBridge",
                ),
            )
        } else if desk.links().any() {
            (
                desk.say("Czekam na SimRail", "Waiting for SimRail"),
                desk.say(
                    "Włącz External input w SimRail",
                    "Enable External input in SimRail",
                ),
            )
        } else {
            (
                desk.say("Czekam na DragonBridge", "Waiting for DragonBridge"),
                desk.say("Połącz pulpit w aplikacji", "Connect the desk in the app"),
            )
        };
        let setup = !playing && desk.setup_password().is_some();
        let y = if setup { 92 } else { 153 };
        let icon = if playing { &ADJUST_48 } else { &LINK_48 };
        self.canvas.draw(icon, 20, y - 10, ACCENT);
        self.canvas.text(title, &label(86, y, 380, Size::S26, INK));
        self.canvas
            .text(hint, &label(86, y + 31, 380, Size::S19, SECONDARY));
        if setup {
            self.draw_setup(desk, 164);
        }
        self.navigation(desk);
    }

    /// Choosing a value, or asking before a command that cannot be taken back.
    fn draw_question<P: Platform>(&mut self, desk: &Desk<P>, current: &Control) {
        let confirming = matches!(self.vehicle.step, Step::Confirm(_));
        let (icon, color, title) = if confirming {
            let title = desk.say("Potwierdź polecenie", "Confirm command");
            (&ALERT_48, WARNING, title)
        } else {
            let title = desk.say("Wybierz wartość", "Choose a value");
            (symbol_of(current).large, ACCENT, title)
        };
        let ui = &mut self.canvas;
        ui.round(area(18, 80, 68, 68), 14, SURFACE);
        ui.draw(icon, 28, 90, color);
        ui.text(title, &label(104, 96, 358, Size::S19, color));
        ui.glyphs(&current.label, &label(104, 130, 358, Size::S32, INK));
        if confirming {
            let question = desk.say("Wysłać polecenie do SimRail?", "Send command to SimRail?");
            ui.text(question, &label(20, 198, 440, Size::S26, INK));
            let cancel = desk.say("Przytrzymaj MENU, aby anulować", "Hold MENU to cancel");
            ui.text(cancel, &label(20, 238, 440, Size::S19, SECONDARY));
            let send = Action::press(desk.say("Wyślij", "Send"));
            let cancel = Action::hold(desk.say("Anuluj", "Cancel"));
            return self.actions(send, cancel, None);
        }
        ui.round(area(18, 167, 444, 92), 14, FOCUS);
        let value = if is_unknown(current) {
            glyphs("...")
        } else {
            current.value.clone()
        };
        ui.glyphs(&value, &label(30, 213, 420, Size::S48, INK).middle());
        let next = if current.confirm {
            desk.say("Dalej", "Next")
        } else {
            desk.say("Wyślij", "Send")
        };
        let turn = Action::turn(desk.say("Zmień", "Change"));
        self.actions(turn, Action::press(next), None);
        self.canvas.draw(&HOLD_20, 334, FOOT + 9, ACCENT);
        let cancel = desk.say("Anuluj", "Cancel");
        self.canvas
            .text(cancel, &label(362, 301, 100, Size::S16, INK));
    }

    /// The rows that are on the screen now.
    pub fn vehicle_rows<P>(&self, desk: &Desk<P>) -> VehicleRows {
        let hidden =
            self.page != super::Page::Vehicle || self.rest.dark || self.test != super::Test::Off;
        let count = desk.telemetry.controls().count();
        if hidden || count == 0 {
            return VehicleRows::default();
        }
        let first = self.vehicle.selected.saturating_sub(2);
        let first = first.min(count.saturating_sub(ROWS));
        let shown = desk.telemetry.controls().skip(first).take(ROWS);
        let rows: Vec<_, ROWS> = shown
            .map(|control| VehicleRow {
                label: control.label.clone(),
                value: control.value.clone(),
            })
            .collect();
        let selected = self.vehicle.selected.checked_sub(first);
        let selected = selected.filter(|at| self.in_menu && *at < rows.len());
        VehicleRows {
            choosing: selected.is_some() && matches!(self.vehicle.step, Step::Choose(_)),
            confirming: selected.is_some() && matches!(self.vehicle.step, Step::Confirm(_)),
            rows,
            selected,
        }
    }
}
