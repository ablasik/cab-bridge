//! The steps from a new install to the first drive, on the desk page.

use crate::i18n::Value;
use dragon_bridge::commands::bridge::get_bridge_mode;
use dragon_bridge::models::KNOB_AXIS;
use dragon_bridge::settings::BridgeMode;
use dragon_bridge_ui as kit;
use egui::{Frame, RichText, Stroke, Ui};

use crate::desk_buttons::EMERGENCY_BUTTON;
use crate::i18n::{format, tr};
use crate::live::View;
use crate::page::{Cx, Page};
use crate::prefs::FirstRun;
use crate::widgets::{heading, note};
use dragon_bridge_ui::Palette;

/// In the order they are done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Desk,
    Game,
    Vehicle,
    Levers,
    Buttons,
}

const STEPS: usize = 5;

struct Input {
    /// Frames come in from the desk, over USB or Wi-Fi.
    receiving: bool,
    game: bool,
    levers: Levers,
    /// A button was pressed at least once.
    buttons_pressed: bool,
}

/// The levers of the chosen vehicle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Levers {
    NoVehicle,
    /// The first one that has no position yet.
    Uncalibrated(u8),
    Ready,
}

/// The first step that is not done, None when the desk is ready to drive.
fn next_step(s: &Input) -> Option<Step> {
    if !s.receiving {
        Some(Step::Desk)
    } else if !s.game {
        Some(Step::Game)
    } else {
        match s.levers {
            Levers::NoVehicle => Some(Step::Vehicle),
            Levers::Uncalibrated(_) => Some(Step::Levers),
            Levers::Ready => (!s.buttons_pressed).then_some(Step::Buttons),
        }
    }
}

/// The first of the levers without a position (-1).
fn first_uncalibrated(axes: impl IntoIterator<Item = u8>, positions: &[i32]) -> Option<u8> {
    let mut axes = axes.into_iter();
    axes.find(|&i| positions.get(usize::from(i)).is_none_or(|p| *p < 0))
}

fn any_button_pressed(buttons: u64, ignore: u8) -> bool {
    buttons & !(1 << ignore) != 0
}

fn input(v: &View, flags: FirstRun) -> Input {
    let axes = v.profile.iter().flat_map(|p| &p.axes).map(|a| a.index);
    Input {
        receiving: v.receiving(),
        game: v.game,
        levers: match first_uncalibrated(axes.filter(|i| *i != KNOB_AXIS), &v.controller.axes) {
            _ if v.profile.is_none() => Levers::NoVehicle,
            Some(axis) => Levers::Uncalibrated(axis),
            None => Levers::Ready,
        },
        buttons_pressed: flags.buttons,
    }
}

/// Runs every frame: a press on the Buttons page, or the last step, must not be lost.
pub fn track(v: &View, flags: &mut FirstRun) {
    if v.receiving() && any_button_pressed(v.controller.buttons, EMERGENCY_BUTTON) {
        flags.buttons = true;
    }
    // After the first complete run the guide never returns, whatever is unplugged later.
    if next_step(&input(v, *flags)).is_none() {
        flags.done = true;
    }
}

struct Texts {
    title: &'static str,
    hint: &'static str,
}

fn texts(step: Step) -> Texts {
    let texts = |title, hint| Texts { title, hint };
    match step {
        Step::Desk => texts(
            /* tr */ "Connect the desk",
            /* tr */
            "Plug the charger into POWER and the computer into DATA. The screen of the desk lights up. After the first time it also works over Wi-Fi: choose it in the settings.",
        ),
        Step::Game => texts(
            /* tr */ "Connect SimRail",
            /* tr */
            "Start SimRail and turn on External input in its control options. It connects once you sit in the cab. Turned on during a ride, it works from the next session.",
        ),
        Step::Vehicle => texts(
            /* tr */ "Choose the vehicle",
            /* tr */ "Choose the vehicle you will drive in Vehicles.",
        ),
        Step::Levers => texts(
            /* tr */ "Calibrate the levers",
            /* tr */
            "Move each lever through its whole range once, so the desk knows its ends.",
        ),
        Step::Buttons => texts(
            /* tr */ "Check the buttons",
            /* tr */
            "Press any button of the desk. The buttons page shows what the desk sends.",
        ),
    }
}

/// The next step. Gone when all is done, never in the way.
pub fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let flags = cx.prefs.values.first_run;
    let input = input(cx.v, flags);
    let Some(step) = next_step(&input).filter(|_| !flags.hidden && !flags.done) else {
        return;
    };
    let p = Palette::get();
    let sending = || get_bridge_mode(cx.link.bridge()) != BridgeMode::Disabled;
    let action = match step {
        Step::Vehicle => Some(/* tr */ "Vehicles"),
        Step::Desk => Some(/* tr */ "Open settings"),
        Step::Game => (!sending()).then_some(/* tr */ "Turn on"),
        Step::Levers => Some(/* tr */ "Calibrate"),
        Step::Buttons => Some(/* tr */ "Buttons"),
    };
    ui.add_space(20.0);
    let card = Frame::new()
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(8)
        .inner_margin(16);
    card.show(ui, |ui| {
        ui.set_width(ui.available_width());
        let (n, total) = ((step as usize + 1).to_string(), STEPS.to_string());
        let count = format(
            "Step {n} of {total}",
            &[Value::new("n", &n), Value::new("total", &total)],
        );
        note(ui, std::format!("{} · {count}", tr("First drive")));
        if step == Step::Desk && cx.v.port.is_none() {
            note(
                ui,
                tr("After the first USB connection, you can also set up Wi-Fi."),
            );
        } else {
            let Texts { title, hint } = texts(step);
            let title = RichText::new(tr(title)).font(heading(16.0)).color(p.ink);
            ui.label(title);
            note(ui, tr(hint));
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if let Some(label) = action
                && kit::button(ui, tr(label), kit::Button::Primary).clicked()
            {
                match step {
                    Step::Vehicle => cx.nav.go(Page::Vehicles),
                    Step::Desk => cx.nav.go(Page::Settings),
                    Step::Game => cx.link.send_to_game(),
                    Step::Levers => {
                        let axis = match input.levers {
                            Levers::Uncalibrated(axis) => axis,
                            Levers::NoVehicle | Levers::Ready => 0,
                        };
                        cx.nav.calibrate(axis.into());
                    }
                    Step::Buttons => cx.nav.go(Page::Buttons),
                }
            }
            if kit::button(ui, tr("Hide"), kit::Button::Ghost).clicked() {
                cx.prefs.values.first_run.hidden = true;
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable as _;

    use super::*;
    use crate::testing::{Language, picture, window};

    #[test]
    fn the_guide_shows_the_first_missing_step_and_ends_when_all_is_done() {
        let ready = || Input {
            receiving: true,
            game: true,
            levers: Levers::Ready,
            buttons_pressed: true,
        };
        assert_eq!(next_step(&ready()), None);
        let mut s = ready();
        s.buttons_pressed = false;
        assert_eq!(next_step(&s), Some(Step::Buttons));
        s.levers = Levers::Uncalibrated(0);
        assert_eq!(next_step(&s), Some(Step::Levers));
        s.levers = Levers::NoVehicle;
        assert_eq!(next_step(&s), Some(Step::Vehicle));
        s.game = false;
        assert_eq!(next_step(&s), Some(Step::Game));
        s.receiving = false;
        assert_eq!(next_step(&s), Some(Step::Desk));
    }

    #[test]
    fn the_lever_without_a_position_is_found_by_its_axis_index() {
        assert_eq!(
            first_uncalibrated([2, 5], &[-1, -1, 100, 0, 0, -1]),
            Some(5)
        );
        assert_eq!(first_uncalibrated([2, 5], &[-1, -1, 100, 0, 0, 7]), None);
        assert_eq!(first_uncalibrated([2, 5], &[-1, -1, -1]), Some(2));
    }

    #[test]
    fn a_lever_end_zone_is_not_a_button_press() {
        assert!(!any_button_pressed(0, 9));
        assert!(!any_button_pressed(0x200, 9));
        for pressed in [0x201, 0x2200, 0x4] {
            assert!(any_button_pressed(pressed, 9));
        }
    }

    #[test]
    fn the_guide_can_be_hidden_and_a_press_ends_it() {
        let mut window = window(Language::Polish, Page::Desk);
        window.get_by_label("Pierwsza jazda · Krok 5 z 5");
        picture(&mut window, "first-run");
        window.get_by_label("Ukryj").click();
        window.run();
        assert!(window.state().prefs.values.first_run.hidden);
        assert!(window.query_by_label("Ukryj").is_none());
        window.state().link.change(|v| v.controller.buttons = 1);
        window.run();
        let flags = window.state().prefs.values.first_run;
        assert!(flags.buttons && flags.done);
    }
}
