//! The levers: their function in the game, zones, steps and calibration.

use std::collections::BTreeMap;

use crate::i18n::Value;
use crate::widgets::side_name;
use cab_bridge::models::{AXIS_CENTER, AXIS_MAX, AxisMapping, KNOB_AXIS, axis_at};
use cab_bridge_scene::Side;
use cab_bridge_ui as kit;
use cab_bridge_ui::Choice;
use egui::Ui;

use crate::controller::{LeverStatus, Problem, Source};
use crate::desk_buttons::EMERGENCY_BUTTON;
use crate::i18n::{self, tr};
use crate::lever::{TRAVEL, cruise_travel, is_calibrated, needs_manual_neutral};
use crate::levers_assignment::{Assigned, Input, Stepped, function, steps};
use crate::levers_calibration::{Calibration, Kind, Measured, kind, without_desk};
use crate::levers_haptics::{Tuned, Tuning};
use crate::number;
use crate::page::LeverView;
use crate::page::{Content, Cx};
use crate::readout::{Readout, read_lever};
use crate::twin;
use cab_bridge_ui::note;
use cab_bridge_ui::{fault, warning};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Tab {
    #[default]
    Assignment,
    Haptics,
    Calibration,
}

impl Tab {
    fn label(self) -> &'static str {
        match self {
            Self::Assignment => tr("Assignment"),
            Self::Haptics => tr("Haptics"),
            Self::Calibration => tr("Calibration"),
        }
    }
}

/// What unfinished input belongs to.
#[derive(PartialEq)]
struct Subject {
    vehicle: Option<String>,
    index: usize,
    source: Source,
    tab: Tab,
}

#[derive(Default)]
pub struct Levers {
    tab: Tab,
    /// The last pass that drew the panel: a gap means the page was left.
    drawn: u64,
    /// What the unfinished input below belongs to.
    of: Option<Subject>,
    input: Input,
    calibration: Calibration,
    /// By the number of the lever. What is not on the desk yet stays while other pages are open.
    tunings: BTreeMap<usize, Tuning>,
}

/// The chosen lever, as the page shows it.
struct Chosen {
    axes: Vec<AxisMapping>,
    indexes: Vec<usize>,
    index: usize,
    two_ends: bool,
    /// None for a lever that the desk does not have.
    side: Option<Side>,
    /// The reading for the bar.
    visual: i32,
    /// Where the desk lever stands from 0 to 1.
    position: Option<f32>,
    off: bool,
    readout: Readout,
}

impl Chosen {
    fn name(&self, index: usize) -> String {
        let axis = self.axes.iter().find(|a| usize::from(a.index) == index);
        axis.map_or_else(
            || i18n::format("Lever {n}", &[Value::new("n", &(index + 1).to_string())]),
            |a| a.name.clone(),
        )
    }

    fn value(&self) -> String {
        if self.off {
            tr("Off").to_owned()
        } else if let Some(word) = self.readout.word {
            tr(word).to_owned()
        } else {
            let value = self.readout.value.clone();
            value.unwrap_or_else(|| "—".into())
        }
    }

    fn axis(&self) -> Option<&AxisMapping> {
        let index = self.index;
        self.axes.iter().find(|a| usize::from(a.index) == index)
    }

    /// None for a vehicle and a desk without levers.
    fn of(cx: &Cx<'_>) -> Option<Self> {
        Self::at(cx, cx.nav.lever)
    }

    fn at(cx: &Cx<'_>, wanted: usize) -> Option<Self> {
        let v = cx.v;
        let mut axes = cx.draft.profile(v).map_or(Vec::new(), |p| p.axes.clone());
        axes.retain(|a| a.index != KNOB_AXIS);
        let config = v.config.as_ref();
        let connected = config.into_iter().flat_map(|c| {
            let used = c
                .levers
                .iter()
                .enumerate()
                .filter(|(_, l)| l.source != Source::Off);
            used.map(|(i, _)| i)
        });
        let mut indexes: Vec<usize> = axes.iter().map(|a| usize::from(a.index)).collect();
        indexes.extend(connected);
        indexes.sort_unstable();
        indexes.dedup();
        let index = *indexes
            .iter()
            .find(|i| **i == wanted)
            .or_else(|| indexes.first())?;
        let axis = axes.iter().find(|a| usize::from(a.index) == index);
        let lever = config.and_then(|c| c.levers.get(index));
        let two_ends = lever.map_or_else(
            || axis.is_some_and(|a| a.is_labelled() && a.neutral.is_none()),
            |l| l.brake,
        );
        // From a silent desk nobody knows where its levers are now.
        let heard = v.port.is_some() && v.receiving();
        let raw = v.controller.axes.get(index).filter(|_| heard);
        let raw = raw.copied().unwrap_or(-1);
        let desk = twin::is_desk(v);
        let mut sides = Side::ALL.into_iter();
        let side = sides.find(|side| twin::lever(v, *side) == Some(index));
        let position = side
            .filter(|_| desk && heard)
            .and_then(|_| twin::position(v, index));
        let cruise = lever.is_some_and(super::controller::Lever::cruise_from_stop);
        let visual = match (cruise, position) {
            (false, _) => raw,
            (true, Some(part)) => axis_at(part.into()),
            (true, None) => cruise_travel(raw),
        };
        let emergency = heard
            && desk
            && !two_ends
            && !cruise
            && v.controller.is_button_pressed(EMERGENCY_BUTTON);
        let language = crate::i18n::language();
        // The range is that of the vehicle in the game.
        let fitted = axis.cloned().map(|mut axis| {
            axis.fit(&v.simulator.gauges);
            axis
        });
        let readout = if heard {
            read_lever(fitted.as_ref(), raw, emergency, language)
        } else {
            Readout::default()
        };
        let off = axis.is_some_and(|a| a.off_below.is_some()) && (0..=AXIS_CENTER).contains(&raw);
        Some(Self {
            axes,
            indexes,
            index,
            two_ends,
            side,
            visual,
            position,
            off,
            readout,
        })
    }
}

/// What is wrong with a lever, by its status.
fn problem(status: LeverStatus) -> Option<&'static str> {
    Some(match status {
        LeverStatus::NoSensor => tr(
            "The desk gets no angle from this lever. The page of the desk names the reason under Diagnosis: Settings, Modules, Wi-Fi and updates.",
        ),
        LeverStatus::NoMagnet => tr(
            "The sensor does not see the magnet of this lever. Check that the cap with the magnet sits on the axle up to its stop.",
        ),
        LeverStatus::NotCalibrated => tr("Store both ends of the travel to use this lever."),
        LeverStatus::Searching => tr(
            "This lever looks for its zero and moves by itself. Keep your hands off it for some seconds.",
        ),
        LeverStatus::NoPower => {
            tr("This lever needs a USB-C charger with 20 V and 1.5 A (30 W or more).")
        }
        LeverStatus::Off | LeverStatus::Ready | LeverStatus::Unknown(_) => return None,
    })
}

/// Where a lever is, in the words of its page. None for a desk without it.
pub fn value(cx: &Cx<'_>, lever: usize) -> Option<String> {
    let chosen = Chosen::at(cx, lever).filter(|chosen| chosen.index == lever)?;
    Some(chosen.value())
}

impl Levers {
    fn position(ui: &mut Ui, chosen: &Chosen) {
        let r = &chosen.readout;
        let value = chosen.value();
        ui.add_space(16.0);
        let value = kit::strong(value);
        kit::ends(
            ui,
            |ui| {
                ui.label(tr("Position"));
            },
            |ui| ui.label(value),
        );
        kit::bar(ui, chosen.visual.max(0) as f32 / AXIS_MAX as f32);
        let detail = if chosen.visual < 0 {
            tr("No data from the desk").to_owned()
        } else if let Some(step) = r.step {
            let (n, total) = ((step.at + 1).to_string(), step.count.to_string());
            i18n::format(
                "Position {n} of {total}",
                &[Value::new("n", &n), Value::new("total", &total)],
            )
        } else {
            r.detail.map_or(String::new(), |d| tr(d).to_owned())
        };
        note(ui, detail);
    }

    fn settings(&mut self, ui: &mut Ui, cx: &mut Cx<'_>, chosen: &Chosen) {
        let calibration = self.tab == Tab::Calibration;
        let index = chosen.index;
        let config = cx.v.config.as_ref();
        let lever = config.and_then(|c| c.levers.get(index)).cloned();
        // What the desk said is kept only while its port is open.
        let live = cx.v.live.as_ref().and_then(|l| l.levers.get(index));
        let status = live.map(|l| l.status);
        let raw = live.map(|l| l.raw);
        if calibration && cx.v.port.is_none() {
            without_desk(ui);
        }
        if calibration && cx.v.problem() == Some(Problem::Unreachable) {
            warning(
                ui,
                tr("The settings of the desk are not reachable"),
                tr(
                    "The levers still work, but this cable carries no settings. Connect over Wi-Fi to change them.",
                ),
            );
        }
        let neutral_missing = status == Some(LeverStatus::NotCalibrated)
            && lever
                .as_ref()
                .is_some_and(|l| is_calibrated(l) && needs_manual_neutral(l));
        let wrong = if neutral_missing {
            Some(tr(
                "Both stops are stored. Set neutral at the detent to enable this lever.",
            ))
        } else {
            status.and_then(problem)
        };
        if let Some(wrong) = wrong {
            fault(ui, wrong);
        }
        let mut first = true;
        if calibration && let Some(lever) = lever.as_ref().filter(|l| l.source != Source::Off) {
            let measured = Measured { index, lever, raw };
            self.calibration.show(ui, cx, &measured);
            let kind_of = Kind {
                index,
                two_ends: chosen.two_ends,
                stored: lever.points != 0,
            };
            kind(ui, cx, &mut self.calibration, &kind_of);
        }
        if !calibration {
            let axis = chosen.axis();
            if let Some(axis) = axis.filter(|a| a.is_labelled()) {
                let step = chosen.readout.step.map(|s| s.at);
                let stepped = Stepped { axis, step, first };
                steps(ui, cx, &stepped, &mut self.input);
                first = false;
            }
            let assigned = Assigned {
                index: number::byte(index),
                axis,
                axes: &chosen.axes,
                first,
            };
            function(ui, cx, &assigned);
        }
    }
}

/// A button for each lever of a controller with more than two.
fn choose_lever(ui: &mut Ui, cx: &mut Cx<'_>, chosen: &Chosen) {
    ui.horizontal_wrapped(|ui| {
        for &i in &chosen.indexes {
            let style = if i == chosen.index {
                kit::Button::SmallSelected
            } else {
                kit::Button::Small
            };
            let button = kit::button(ui, chosen.name(i), style);
            button.widget_info(|| {
                let on = i == chosen.index;
                egui::WidgetInfo::selected(egui::Role::Button, true, on, chosen.name(i))
            });
            if button.clicked() {
                let view = cx.nav.lever_view;
                cx.nav.open_lever(i);
                cx.nav.lever_view = view;
            }
        }
    });
}

impl Content for Levers {
    fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let pass = ui.ctx().cumulative_pass_nr();
        if pass > self.drawn + 1 || self.drawn == 0 {
            self.tab = match cx.nav.lever_view {
                LeverView::Calibration => Tab::Calibration,
                LeverView::Function => Tab::Assignment,
            };
            self.of = None;
        }
        self.drawn = pass;
        let Some(chosen) = Chosen::of(cx) else {
            let hint = tr("This vehicle has no levers. Add them in the vehicle editor.");
            kit::title(ui, tr("Levers"), Some(hint));
            return;
        };
        // The desk has its own names for its levers. What one does in the game is chosen below.
        let side = chosen.side.filter(|_| twin::is_desk(cx.v));
        let name = side.map_or_else(|| chosen.name(chosen.index), |s| side_name(s).to_owned());
        kit::title(ui, &name, None);
        if chosen.indexes.len() > 2 {
            choose_lever(ui, cx, &chosen);
            ui.add_space(12.0);
        }
        let tunable = chosen.side.filter(|_| twin::is_desk(cx.v));
        let mut tabs = vec![Tab::Assignment, Tab::Haptics, Tab::Calibration];
        tabs.retain(|t| *t != Tab::Haptics || tunable.is_some());
        if !tabs.contains(&self.tab) {
            self.tab = Tab::Assignment;
        }
        let tabs: Vec<_> = tabs
            .into_iter()
            .map(|t| Choice::new(t, t.label()))
            .collect();
        kit::segmented(ui, &mut self.tab, &tabs);
        let config = cx.v.config.as_ref();
        let lever = config.and_then(|c| c.levers.get(chosen.index));
        let of = Some(Subject {
            vehicle: cx.v.profile.as_ref().map(|p| p.name.clone()),
            index: chosen.index,
            source: lever.map_or_default(|l| l.source),
            tab: self.tab,
        });
        if self.of != of {
            self.of = of;
            self.input = Input::default();
            self.calibration.reset();
        }
        Self::position(ui, &chosen);
        match tunable {
            Some(side) if self.tab == Tab::Haptics => {
                let brake = lever.map_or(side == Side::Brake, |l| l.brake);
                let way = if brake { 1.0 } else { -1.0 };
                let angle = chosen.position.map_or(0.0, |p| way * (p - 0.5) * TRAVEL);
                // What the desk said before a change of the settings says nothing.
                let live = cx.v.live.as_ref().filter(|l| {
                    cx.v.port.is_some()
                        && cx.v.receiving()
                        && config.is_some_and(|c| c.revision == l.revision)
                });
                let shown = Tuned {
                    side,
                    index: chosen.index,
                    live,
                    angle,
                };
                let tuning = self.tunings.entry(chosen.index).or_default();
                if tuning.show(ui, cx, &shown) {
                    self.tab = Tab::Calibration;
                }
            }
            _ => self.settings(ui, cx, &chosen),
        }
    }
}

#[cfg(test)]
#[path = "levers_tests.rs"]
mod tests;
