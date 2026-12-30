//! What the line on top warns of.

use crate::config::{Language, UsedLever};
use crate::desk::Desk;
use crate::module::{ModuleId, Place, Side};
use crate::motor::MotorFault;
use crate::platform::Platform;
use crate::state::{InputState, LeverStatus};
use crate::time::seconds;
use alloc::borrow::ToOwned as _;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// The charger is read a moment after the start.
pub fn weak_charger<P: Platform>(desk: &Desk<P>, state: &InputState) -> bool {
    !state.supply.lamps && desk.now().as_ticks() > seconds(3).as_ticks()
}

pub fn charger_text<P: Platform>(desk: &Desk<P>, state: &InputState) -> &'static str {
    if state.board.power {
        desk.say("Za słaba ładowarka", "Charger too weak")
    } else {
        desk.say(
            "Układ zasilania nie odpowiada",
            "Power chip does not answer",
        )
    }
}

pub fn charger_help<P: Platform>(desk: &Desk<P>, state: &InputState) -> &'static str {
    if state.board.power {
        desk.say("Potrzeba USB-C 30 W, 20 V", "Needs USB-C 30 W, 20 V")
    } else {
        desk.say(
            "Odłącz USB-C i podłącz znowu",
            "Unplug USB-C, then plug it in",
        )
    }
}

fn lost_module<P: Platform>(desk: &Desk<P>, module: ModuleId) -> String {
    let number = match module.place {
        Place::First => 1,
        Place::Second => 2,
    };
    let side = match module.side {
        Side::Left => desk.say("Lewy moduł", "Left module"),
        Side::Right => desk.say("Prawy moduł", "Right module"),
    };
    format!(
        "{side} {number} {}",
        desk.say("nie działa", "does not work")
    )
}

/// A fault with what helps against it.
pub struct Warning {
    pub text: String,
    pub help: &'static str,
}

pub const fn calibration_help(language: Language) -> &'static str {
    language.say("Ustawienia, potem Kalibracja", "Settings, then Calibration")
}

fn diagnosis<P: Platform>(desk: &Desk<P>) -> &'static str {
    desk.say(
        "Szczegóły w diagnostyce WWW",
        "Details in the web diagnosis",
    )
}

fn cable_help<P: Platform>(desk: &Desk<P>) -> &'static str {
    desk.say("Sprawdź taśmę modułu", "Check the ribbon of the module")
}

/// What the driver has to know about this lever. A brake without its sensor stays where it was.
fn lever_fault<P: Platform>(
    desk: &Desk<P>,
    state: &InputState,
    used: &UsedLever<'_>,
) -> Option<Warning> {
    let name = desk.config.lever_name(used.number);
    let now = state.levers.get(used.number)?;
    // What its motor says names the fault better than the lever that has no angle because of it.
    let module = used.lever.source.module();
    let motor = module.map(|module| state.motors.of(module));
    let broken = motor.filter(|motor| motor.fault != MotorFault::None && state.supply.lamps);
    if let Some(motor) = broken {
        let text = motor.fault.text();
        let text = desk.say(text.polish, text.english);
        return Some(Warning {
            text: format!("{name}: {text}"),
            help: diagnosis(desk),
        });
    }
    let after = desk.say("Dopiero potem zadziała", "It works only after that");
    let (text, help) = match now.status {
        LeverStatus::Searching => (
            desk.say("szuka zera, puść dźwignię", "finds its zero, let go"),
            after,
        ),
        LeverStatus::NoSensor | LeverStatus::NoMagnet => (
            desk.say("dźwignia nie działa!", "lever does not work!"),
            if now.status == LeverStatus::NoSensor && module.is_some() {
                cable_help(desk)
            } else {
                diagnosis(desk)
            },
        ),
        _ if !now.held => return None,
        _ if used.lever.cruise_from_stop() => (desk.say("ustaw na OFF", "set it to OFF"), after),
        LeverStatus::Off | LeverStatus::Ok | LeverStatus::NotCalibrated | LeverStatus::NoPower => (
            desk.say("ustaw dźwignię na 0", "move the lever to 0"),
            after,
        ),
    };
    Some(Warning {
        text: format!("{name}: {text}"),
        help,
    })
}

/// In the order they take their turns. Of the controls only the first that does not work as the driver expects.
pub fn all<P: Platform>(desk: &Desk<P>, state: &InputState) -> Vec<Warning> {
    let mut all = Vec::new();
    let lost = state.lost.modules().next();
    let module = lost.map(|module| Warning {
        text: lost_module(desk, module),
        help: cable_help(desk),
    });
    let levers = || {
        let mut used = desk.config.used();
        used.find_map(|used| lever_fault(desk, state, &used))
    };
    all.extend(module.or_else(levers));
    let mut add = |is: bool, text: &str, help| {
        if is {
            let text = text.to_owned();
            all.push(Warning { text, help });
        }
    };
    let faults = state.supply.faults;
    add(
        faults.weak_five,
        desk.say("Awaria zasilania 5 V", "Fault of the 5 V supply"),
        diagnosis(desk),
    );
    add(
        faults.lamp_short,
        desk.say("Zwarcie zasilania lampek", "Short in the lamp supply"),
        diagnosis(desk),
    );
    let mut levers = state.levers.iter();
    let new = levers.any(|lever| lever.status == LeverStatus::NotCalibrated);
    add(
        super::no_emergency_brake(desk, state),
        desk.say("Brak hamulca nagłego!", "No emergency brake!"),
        if new {
            calibration_help(desk.config.language)
        } else {
            diagnosis(desk)
        },
    );
    add(
        weak_charger(desk, state),
        charger_text(desk, state),
        charger_help(desk, state),
    );
    all
}

/// The same for the line on top, which has room for one text at a time.
pub fn lines<P: Platform>(desk: &Desk<P>, state: &InputState) -> Vec<String> {
    let mut lines: Vec<_> = all(desk, state).into_iter().map(|one| one.text).collect();
    if weak_charger(desk, state) {
        lines.push(charger_help(desk, state).to_owned());
    }
    lines
}
