//! The functions of the vehicle that `CabBridge` offers.

use super::parts::{Action, End, Focus, PlaceInList, Row, Scrolled, Signs, is_seen};
use super::{CARD, FOOT, GAP, LEFT, Page, RADIUS, Screen, TOP, WIDE, moved};
use crate::assets::{
    ADJUST_24, ADJUST_48, ALERT_24, ALERT_48, BRAKE_24, BRAKE_48, CAB_24, CAB_48, DIAL_24, DIAL_48,
    LIGHT_24, LIGHT_48, LINK_48, PANTO_24, PANTO_48, PULSE_24, PULSE_48, TOGGLE_24, TOGGLE_48,
    WIPER_24, WIPER_48,
};
use crate::config::{Language, Theme};
use crate::desk::Desk;
use crate::drawing::{Canvas, Mask, Size, area, label};
use crate::platform::Platform;
use crate::shared::KnobAction;
use crate::telemetry::{Control, Waiting};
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

/// What the driver is asked on the vehicle page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    Value,
    Command,
}

/// The vehicle page as a picture: the screen of the desk, and its copy in the app.
#[derive(Debug, Clone, Copy)]
pub struct Functions<'a> {
    pub language: Language,
    pub theme: Theme,
    pub controls: &'a [Control],
    /// The chosen one.
    pub at: usize,
    /// The knob goes through the list, not through the pages.
    pub in_menu: bool,
    pub question: Option<Question>,
}

impl Functions<'_> {
    /// The whole screen of a desk that is connected. Nothing without memory for it.
    pub fn picture(&self) -> Option<Canvas> {
        let mut canvas = Canvas::new()?;
        canvas.use_theme(self.theme);
        canvas.rail(Page::Vehicle, self.in_menu);
        let signs = Signs {
            link: true,
            wifi: false,
        };
        canvas.title(&glyphs::<38>(Page::Vehicle.title(self.language)), signs);
        canvas.clear_body();
        self.draw(&mut canvas);
        Some(canvas)
    }

    fn draw(&self, ui: &mut Canvas) {
        let Some(current) = self.controls.get(self.at) else {
            let title = self.language.say("Brak funkcji", "No controls");
            return empty(ui, &ADJUST_48, 153, &Waiting::new(title, ""));
        };
        match self.question {
            Some(question) => self.question(ui, current, question),
            None => self.list(ui, current),
        }
    }

    fn list(&self, ui: &mut Canvas, current: &Control) {
        let say = |polish, english| self.language.say(polish, english);
        let (at, count) = (self.at, self.controls.len());
        let list = Scrolled::new(&alloc::vec![CARD + GAP; count], at);
        ui.between(TOP, FOOT);
        let rows = self.controls.iter().enumerate();
        for (y, (number, control)) in (list.start()..)
            .step_by((CARD + GAP).unsigned_abs() as usize)
            .zip(rows)
        {
            if is_seen(y, CARD) {
                let focus = if self.in_menu && number == at {
                    Focus::Here
                } else {
                    Focus::Away
                };
                self.row(ui, control, y, focus);
            }
        }
        ui.everywhere();
        ui.scroll_thumb(list);
        let place = Some(PlaceInList { at, count });
        if self.in_menu {
            let act = if current.choice {
                say("Ustaw", "Set value")
            } else if current.confirm {
                say("Dalej", "Next")
            } else {
                say("Wykonaj", "Apply")
            };
            let leave = Action::hold(say("Wróć", "Back"));
            ui.actions(&[Action::press(act), leave], place);
        } else {
            let select = Action::press(say("Wybierz", "Select"));
            let turn = Action::turn(say("Zmień stronę", "Change page"));
            ui.actions(&[select, turn], place);
        }
    }

    fn row(&self, ui: &mut Canvas, control: &Control, y: i32, focus: Focus) {
        let say = |polish, english| self.language.say(polish, english);
        let hint = if control.value.is_empty() {
            Some(say("Wciśnij", "Press"))
        } else if !is_unknown(control) {
            None
        } else if control.choice {
            Some(say("Ustaw", "Set"))
        } else {
            Some(say("Przełącz", "Toggle"))
        };
        let live = hint.is_none();
        let value = glyphs::<16>(hint.unwrap_or_default());
        let row = Row {
            icon: symbol_of(control).small,
            title: &control.label,
            value: if live { &control.value } else { &value },
            live,
            end: match (control.confirm, control.choice) {
                (true, _) => End::Care,
                (false, true) => End::Arrow,
                (false, false) => End::Nothing,
            },
        };
        ui.row(y, &row, focus);
    }

    /// Choosing a value, or asking before a command that cannot be taken back.
    fn question(&self, ui: &mut Canvas, current: &Control, question: Question) {
        let say = |polish, english| self.language.say(polish, english);
        let confirming = question == Question::Command;
        let look = ui.look();
        let (icon, color, title) = if confirming {
            let title = say("Potwierdź polecenie", "Confirm command");
            (&ALERT_48, look.warning, title)
        } else {
            let title = say("Wybierz wartość", "Choose a value");
            (symbol_of(current).large, look.live, title)
        };
        ui.round(area(LEFT, 64, 68, 68), 14, look.surface);
        ui.draw(icon, LEFT + 10, 74, color);
        let space = WIDE - 84;
        ui.text(title, &label(LEFT + 84, 80, space, Size::S19, color));
        ui.glyphs(
            &current.label,
            &label(LEFT + 84, 114, space, Size::S32, look.ink),
        );
        if confirming {
            let question = say("Wysłać polecenie do gry?", "Send command to the game?");
            ui.text(question, &label(LEFT, 198, WIDE, Size::S26, look.ink));
            let cancel = say(
                "Przytrzymaj żółtą gałkę, aby anulować",
                "Hold the yellow knob to cancel",
            );
            ui.text(cancel, &label(LEFT, 238, WIDE, Size::S19, look.secondary));
            let send = Action::press(say("Wyślij", "Send"));
            let cancel = Action::hold(say("Anuluj", "Cancel"));
            return ui.actions(&[send, cancel], None);
        }
        ui.round(area(LEFT, 158, WIDE, 104), RADIUS + 4, look.accent);
        ui.round(area(LEFT + 2, 160, WIDE - 4, 100), RADIUS + 2, look.focus);
        let value = if is_unknown(current) {
            glyphs("...")
        } else {
            current.value.clone()
        };
        let place = label(LEFT + 12, 210, WIDE - 24, Size::S48, look.ink).middle();
        ui.glyphs(&value, &place);
        let next = if current.confirm {
            say("Dalej", "Next")
        } else {
            say("Wyślij", "Send")
        };
        let turn = Action::turn(say("Zmień", "Change"));
        let cancel = Action::hold(say("Anuluj", "Cancel"));
        ui.actions(&[turn, Action::press(next), cancel], None);
    }
}

/// What the desk waits for without a game, and how it gets it. `linked` to `CabBridge` already, which `told` what its game
/// needs.
pub fn waiting(language: Language, linked: bool, told: Option<&Waiting>) -> Waiting {
    match told {
        _ if !linked => Waiting::new(
            language.say("Czekam na CabBridge", "Waiting for CabBridge"),
            language.say("Połącz pulpit w aplikacji", "Connect the desk in the app"),
        ),
        Some(told) if !told.title.is_empty() => told.clone(),
        _ => Waiting::new(
            language.say("Czekam na grę", "Waiting for the game"),
            language.say("Uruchom ją na komputerze", "Start it on the computer"),
        ),
    }
}

/// A page that waits for something, with what to do about it.
fn empty(ui: &mut Canvas, icon: &Mask, y: i32, text: &Waiting) {
    let look = ui.look();
    ui.round(area(LEFT, y - 18, 68, 68), 14, look.surface);
    ui.draw(icon, LEFT + 10, y - 8, look.live);
    let space = WIDE - 84;
    ui.text(
        &text.title,
        &label(LEFT + 84, y, space, Size::S26, look.ink),
    );
    let below = label(LEFT + 84, y + 31, space, Size::S19, look.secondary);
    ui.text(&text.help, &below);
}

impl Screen {
    fn leave_vehicle(&mut self) {
        self.in_menu = false;
        self.vehicle.step = Step::Browse;
    }

    /// Tells `CabBridge` what the driver did: E = start choosing, T = turn, P = press, B = cancel.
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
                // A choice that waits for its confirmation is still open in CabBridge.
                if choosing || (confirming && control.choice) {
                    desk.send_line(format_args!("$E,{at},B"));
                }
                self.in_menu = choosing || confirming;
            }
            KnobAction::PushedAndTurned(_) => self.vehicle.step = step,
        }
    }

    pub(super) fn draw_vehicle<P: Platform>(&mut self, desk: &Desk<P>) {
        self.canvas.clear_body();
        let controls: alloc::vec::Vec<Control> = desk.telemetry.controls().cloned().collect();
        self.vehicle.selected = (self.vehicle.selected).min(controls.len().saturating_sub(1));
        let at = self.vehicle.selected;
        let Some(current) = controls.get(at) else {
            self.leave_vehicle();
            self.vehicle.selected = 0;
            return self.draw_no_controls(desk);
        };
        let question = match &self.vehicle.step {
            Step::Browse => None,
            Step::Choose(name) => Some((name, Question::Value)),
            Step::Confirm(name) => Some((name, Question::Command)),
        };
        // Another function came to this place.
        let question = question.filter(|(name, _)| **name == current.label);
        let question = question.map(|(_, question)| question);
        if question.is_none() {
            self.vehicle.step = Step::Browse;
        }
        let functions = Functions {
            language: desk.config.language,
            theme: desk.config.theme,
            controls: &controls,
            at,
            in_menu: self.in_menu,
            question,
        };
        functions.draw(&mut self.canvas);
    }

    fn draw_no_controls<P: Platform>(&mut self, desk: &Desk<P>) {
        let playing = desk.game_runs();
        let text = if playing {
            Waiting::new(
                desk.say("Brak funkcji", "No controls"),
                desk.say("Sprawdź Ekran w CabBridge", "Check Screen in CabBridge"),
            )
        } else {
            let told = desk.telemetry.waiting(desk.now());
            waiting(desk.config.language, desk.links().any(), told)
        };
        let setup = !playing && desk.setup_password().is_some();
        let y = if setup { 80 } else { 153 };
        let icon = if playing { &ADJUST_48 } else { &LINK_48 };
        empty(&mut self.canvas, icon, y, &text);
        if setup {
            self.draw_setup(desk, 180);
        }
        self.navigation(desk);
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
