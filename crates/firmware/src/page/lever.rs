//! What a lever does now, and its settings next to it.

use super::{Page, Way, choice, output, sources, tenths};
use crate::config::{Config, Language, Layout, usual_kind};
use crate::feels::Feel;
use crate::lever::{
    CalPoint, Emergency, LeverConfig, LeverKind, MODULE_TURN, Position, Source, Zone,
};
use crate::motor::{MotorFault, MotorState};
use crate::screen::percent;
use crate::state::{LeverState, LeverStatus};
use alloc::borrow::ToOwned as _;
use alloc::format;
use alloc::string::String;
use maud::{Html, html};

/// Class and text of a state without a position.
struct Trouble {
    text: &'static str,
    class: &'static str,
}

const fn trouble(status: LeverStatus) -> Trouble {
    let (text, class) = match status {
        LeverStatus::Off => ("Choose a sensor to add this lever.", "hint"),
        LeverStatus::NoSensor => ("Sensor not found, see Diagnosis", "bad"),
        LeverStatus::NoMagnet => ("Magnet not found, see Diagnosis", "bad"),
        LeverStatus::Ok | LeverStatus::NotCalibrated => ("Needs calibration", "warn"),
        LeverStatus::Searching => ("Looks for its zero, let go of it", "warn"),
        LeverStatus::NoPower => ("No 20 V for its motor", "bad"),
    };
    Trouble { text, class }
}

/// A slider in tenths of a percent, with its number.
struct Slider {
    title: &'static str,
    help: &'static str,
    name: String,
    value: u8,
    most: u8,
    class: &'static str,
}

/// Place of a raw value between the stored ends in tenths of a percent, nothing without them.
fn place(lever: &LeverConfig, raw: crate::lever::Raw) -> Option<i32> {
    let ends = lever.ends().filter(|_| lever.calibrated())?;
    let span = lever.source.steps(ends.low, ends.high);
    let at = lever.source.steps(ends.low, raw) * 1000 / span;
    Some(at.clamp(0, 1000))
}

/// The part of the travel with this look, in tenths of a percent.
fn part(look: &str, left: i32, width: i32) -> Html {
    let style = format!("left:{}%;width:{}%", tenths(left.max(0)), tenths(width));
    html! { i class=(look) style=(style) {} }
}

impl Page<'_> {
    fn reading(&self, i: usize) -> LeverState {
        self.state.levers.get(i).copied().unwrap_or_default()
    }

    /// Where the lever is, while that is known.
    fn at(&self, i: usize) -> Option<i32> {
        let now = self.reading(i);
        let lever = self.saved.lever(i)?;
        (now.status == LeverStatus::Ok)
            .then(|| place(lever, now.raw))
            .flatten()
    }

    /// Whether the form shows the lever as the desk uses it.
    fn is_used(&self, i: usize) -> bool {
        let same = |config: &Config| config.lever(i).map(|lever| (lever.source, lever.kind));
        same(self.saved).is_some() && same(self.saved) == same(self.shown)
    }

    pub(super) fn live_lever(&self, i: usize) -> Html {
        html! {
            (self.picture(i, Way::Morph))
            (self.value(i, Way::Morph))
            (self.track(i, Way::Morph))
            (self.motor(i, Way::Morph))
            (stale(i, Way::Fresh))
        }
    }

    pub(super) fn lever(&self, i: usize, all: &[usize]) -> Html {
        let used = self.is_used(i);
        html! {
            div class={ "lever lever" (i) } {
                div .views {
                    @for other in all {
                        label .view for={ "view" (other) } {
                            @if self.shown.lever(*other).is_some() { (self.shown.lever_name(*other)) } @else { "+ " (self.t("Add")) }
                        }
                    }
                }
                section .stage {
                    (self.picture(i, Way::Whole))
                    (self.value(i, Way::Whole))
                    @if used { (self.range(i)) }
                    (stale(i, Way::Whole))
                }
                aside {
                    @if used { (self.calibration(i)) } @else if self.shown.lever(i).is_some() { div .setting { (self.points(i, Way::Whole)) } }
                    (self.response(i, used))
                    @if used { (self.motor(i, Way::Whole)) (self.clearing(i)) }
                }
            }
        }
    }

    fn range(&self, i: usize) -> Html {
        let ends = match self.shown.lever(i) {
            Some(lever) if lever.cruise_from_stop() => ["OFF", "Maximum"],
            Some(lever) if lever.kind == LeverKind::Brake => ["Brake released", "Emergency brake"],
            _ => ["Braking", "Driving"],
        };
        html! {
            div .range {
                (self.track(i, Way::Whole))
                div .ends { @for end in ends { span { (self.t(end)) } } }
            }
        }
    }

    fn calibration(&self, i: usize) -> Html {
        const ICON: &str = r#"<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3"/><path d="M12 1v4m0 14v4M1 12h4m14 0h4"/>"#;
        let help = match self.shown.lever(i) {
            Some(lever) if lever.cruise_from_stop() => {
                "Store OFF at the low stop, then maximum at the opposite stop."
            }
            Some(lever) if lever.kind == LeverKind::Brake => {
                "Move to each stop in order. Each press saves a point immediately."
            }
            Some(lever) if lever.centered_drive() => {
                "Store both hard stops. Neutral is calculated halfway between them. Each press saves immediately."
            }
            _ => {
                "Store both ends first. Then store the actual neutral detent. Each press saves immediately."
            }
        };
        html! {
            section .calibration {
                h2 { svg aria-hidden="true" viewBox="0 0 24 24" { (Html::from_already_escaped_const(ICON)) } (self.t("Calibration")) }
                (self.hint(help))
                (self.points(i, Way::Whole))
            }
        }
    }

    pub fn stored_points(&self, i: usize) -> Html {
        self.points(i, Way::Morph)
    }

    fn points(&self, i: usize, way: Way) -> Html {
        html! {
            div .points id={ "points" (i) } hx-swap-oob=[way.swap()] {
                @if !self.is_used(i) && (self.saved.lever(i).is_some() || self.shown.lever(i).is_some()) {
                    span .warn { (self.t("Save the change first, then calibrate the lever.")) }
                } @else if let Some(lever) = self.saved.lever(i) { (self.stored(i, lever)) }
            }
        }
    }

    fn stored(&self, i: usize, lever: &LeverConfig) -> Html {
        let names = if lever.cruise_from_stop() {
            ["OFF", "Maximum", ""]
        } else if lever.kind == LeverKind::Brake {
            ["Brake released", "Emergency brake", ""]
        } else {
            ["Braking", "Driving", "Neutral"]
        };
        let manual = lever.needs_neutral_point();
        let points = [
            (CalPoint::Low, "low", lever.low),
            (CalPoint::High, "high", lever.high),
            (CalPoint::Neutral, "neutral", lever.neutral),
        ];
        let wanted = if manual { 3 } else { 2 };
        let done = points.iter().take(wanted).filter(|point| point.2.is_some());
        let middle = lever.ends().map(crate::lever::Ends::middle);
        let bad = lever.ends().is_some_and(|ends| !ends.good_travel());
        html! {
            span .progress.num { (done.count()) " / " (wanted) }
            @for (number, ((point, id, stored), name)) in points.into_iter().zip(names).take(wanted).enumerate() {
                @let order = format!("{{\"lever\":{i},\"point\":\"{id}\"}}");
                button type="button" hx-post="/point" hx-swap="none" hx-vals=(order) data-neutral[point == CalPoint::Neutral] class=[stored.map(|_| "set")] {
                    span .num { (number + 1) }
                    (self.t(name))
                    span { (self.t(if stored.is_some() { "Saved" } else { "Store point" })) }
                }
            }
            @if lever.centered_drive() {
                @if bad {
                    p .warn { (self.t("Check the sensor and store both hard stops again.")) }
                } @else if let Some(neutral) = lever.neutral {
                    p .set.zero data-neutral {
                        (self.t(if middle == Some(neutral) { "Automatic zero" } else { "Stored neutral" }))
                        b { (neutral.0) }
                    }
                }
            }
        }
    }

    fn clearing(&self, i: usize) -> Html {
        let order = format!("{{\"lever\":{i},\"point\":\"reset\"}}");
        html! {
            div .setting {
                button .bad type="button" hx-post="/point" hx-swap="none" hx-confirm=(self.t("Clear all stored points for this lever?")) hx-vals=(order) { (self.t("Clear the range")) }
            }
        }
    }

    /// Module, type and response.
    fn response(&self, i: usize, used: bool) -> Html {
        const ICON: &str = r#"<path d="M3 7h3m5 0h10M3 17h10m5 0h3"/><circle cx="8.5" cy="7" r="2.5"/><circle cx="15.5" cy="17" r="2.5"/>"#;
        let lever = self.shown.lever(i);
        let desk = self.shown.layout == Layout::Platform;
        let kind = lever.map_or_else(|| usual_kind(i), |lever| lever.kind);
        // Only a stored neutral position has a zone around it. The other values stay in the form, or saving would lose them.
        let zone = Slider {
            title: "Neutral zone",
            help: "As wide as the notch, so that power starts at its edge.",
            name: format!("zone{i}"),
            value: lever.map_or(0, |lever| lever.zone.get()),
            most: Zone::MOST,
            class: "setting neutral-only",
        };
        let emergency = Slider {
            title: "Travel past full braking",
            help: "The emergency brake acts in the last 60 % of it. 0 is without an emergency brake.",
            name: format!("emergency{i}"),
            value: lever.map_or(0, |lever| lever.emergency.get()),
            most: Emergency::MOST,
            class: if desk {
                "setting neutral-only"
            } else {
                "setting panel-hidden"
            },
        };
        let drives = if lever.is_some_and(LeverConfig::cruise_from_stop) {
            "Cruise control"
        } else {
            "Driving, with a neutral position"
        };
        let kinds = html! {
            (choice(0, kind as u8, self.t(drives)))
            (choice(1, kind as u8, self.t("Train brake or other, two ends")))
        };
        let source = lever.map_or(0, |lever| lever.source.number());
        let allowed = |source: &Source| Config::source_allowed(self.shown.layout, *source);
        let sources = html! {
            (choice(0, source, self.t("Not used")))
            @for other in sources().filter(allowed) { (choice(other.number(), source, &self.source_name(other))) }
        };
        html! {
            details .adjust open[!used] {
                summary { svg aria-hidden="true" viewBox="0 0 24 24" { (Html::from_already_escaped_const(ICON)) } (self.t("Module, type and response")) }
                (self.slider(&zone))
                (self.slider(&emergency))
                label .setting hidden[lever.is_none()] {
                    h3 { (self.t("Type")) }
                    (self.hint("Changing it clears the stored range. A lever with neutral gives no power when its sensor fails, any other stays where it was."))
                    (Self::select(&format!("brake{i}"), &kinds))
                }
                @if let Some(lever) = lever.filter(|lever| lever.source.is_module()) { (self.feel(i, lever)) }
                label .setting {
                    h3 { (self.t(if desk { "Lever module" } else { "Sensor" })) }
                    (Self::redrawing(&format!("source{i}"), &sources))
                }
            }
        }
    }

    fn feel(&self, i: usize, lever: &LeverConfig) -> Html {
        let chosen = lever.haptics.feel.map_or(0, Feel::number);
        let feels = Feel::ALL.into_iter().filter(|feel| lever.fits(Some(*feel)));
        let feels = html! {
            (choice(0, chosen, self.t("No force")))
            @for feel in feels {
                @let table = feel.table();
                @let name = match self.shown.language { Language::Polish => table.polish, Language::English => table.english };
                (choice(feel.number(), chosen, name))
            }
        };
        html! {
            label .setting {
                h3 { (self.t("Feel of the lever")) }
                (self.hint("Its motor imitates this lever. It needs the range between the two hard stops. Another feel also sets the travel past full braking."))
                (Self::select(&format!("feel{i}"), &feels))
            }
        }
    }

    fn slider(&self, slider: &Slider) -> Html {
        let value = tenths(slider.value.into());
        html! {
            label class=(slider.class) {
                span .head {
                    h3 { (self.t(slider.title)) }
                    b { (output(&slider.name, &value, Way::Whole)) " %" }
                }
                (self.hint(slider.help))
                input type="range" name=(slider.name) min="0.0" max=(tenths(slider.most.into())) step="0.1" value=(value) aria-label=(self.t(slider.title));
            }
        }
    }

    /// The lever from the side. It leans like the real one: only the angle is sent again.
    fn picture(&self, i: usize, way: Way) -> Html {
        let at = self.at(i);
        let brake = self
            .saved
            .lever(i)
            .is_some_and(|lever| lever.kind == LeverKind::Brake);
        // The brake's released end is away from the driver, opposite to a drive lever's low end.
        let travel = if brake { -88 } else { 88 };
        let angle = at.map_or(0, |at| (at - 500) * travel / 1000);
        html! {
            div id={ "angle" (i) } hx-swap-oob=[way.swap()] class=(if at.is_some() { "angle" } else { "angle away" }) aria-hidden="true" style={ "--angle:" (angle) "deg" } {}
        }
    }

    /// The same words as in the app: how much, and what that means.
    fn value(&self, i: usize, way: Way) -> Html {
        let now = self.reading(i);
        let lever = self.saved.lever(i).filter(|_| self.at(i).is_some());
        html! {
            div .value id={ "value" (i) } hx-swap-oob=[way.swap()] {
                @if let Some(lever) = lever { (self.position(i, lever, now)) } @else {
                    @let trouble = trouble(now.status);
                    b { "–" }
                    span class=(trouble.class) { (self.t(trouble.text)) }
                    @if now.status == LeverStatus::NotCalibrated { p .hint.num { (self.t("Sensor")) " " (now.raw.0) } }
                }
            }
        }
    }

    fn position(&self, i: usize, lever: &LeverConfig, now: LeverState) -> Html {
        let at = self.state.axes.get(i).copied().flatten();
        let at = at.unwrap_or(Position::NEUTRAL);
        let cruise = lever.cruise_from_stop();
        if cruise && at <= Position::NEUTRAL {
            return html! { b { "OFF" } span { (self.t("Cruise control")) } };
        }
        let share = percent(lever, at).abs();
        let centered = !cruise && lever.neutral.is_some();
        let (share, text) = if cruise {
            (share, "Cruise control")
        } else if lever.at_emergency(now.raw, false) {
            (100, "Emergency braking")
        } else if !centered {
            (share, "")
        } else if at.get().abs_diff(Position::NEUTRAL.get()) <= 1 {
            (share, "Neutral zone")
        } else if at > Position::NEUTRAL {
            (share, "Driving")
        } else {
            (share, "Braking")
        };
        html! {
            b { (share) " %" }
            span { @if !text.is_empty() { (self.t(text)) } }
            @if lever.kind == LeverKind::Drive && centered { p .offset { (self.offset(lever, now)) } }
            p .hint.num {
                (self.t("Sensor")) " " (now.raw.0)
                @if now.agc > 0 { ", " (self.t("magnet gain")) " " (now.agc) }
            }
        }
    }

    /// How far from neutral, for setting a lever up.
    fn offset(&self, lever: &LeverConfig, now: LeverState) -> String {
        let (Some(neutral), Some(ends)) = (lever.neutral, lever.ends()) else {
            return String::new();
        };
        let way = lever.source.steps(ends.low, ends.high).signum();
        let delta = lever.source.steps(neutral, now.raw) * way;
        if delta == 0 {
            return self.t("Exactly at zero").to_owned();
        }
        let gap = delta.abs();
        let angle = (gap * 3600 + MODULE_TURN / 2) / MODULE_TURN;
        let gap = if lever.source.is_module() && angle > 0 {
            let comma = match self.shown.language {
                Language::Polish => ',',
                Language::English => '.',
            };
            format!("{}{comma}{}°", angle / 10, angle % 10)
        } else {
            format!("{gap} {}", self.t("counts"))
        };
        let back = if delta > 0 {
            "toward braking"
        } else {
            "toward drive"
        };
        format!("{} {gap} · {}", self.t("To zero"), self.t(back))
    }

    /// What the motor of a lever does, and what to do about it.
    fn motor(&self, i: usize, way: Way) -> Html {
        let module = self.saved.lever(i).and_then(|lever| lever.source.module());
        let Some(module) = module else {
            return html! {};
        };
        let motor = self.state.motors.of(module);
        let text = motor.fault.text();
        let runs = motor.state == MotorState::Running;
        html! {
            div .setting id={ "motor" (i) } hx-swap-oob=[way.swap()] {
                h3 { (self.t("Motor")) }
                @if motor.fault == MotorFault::None {
                    p {
                        (self.t(if runs { text.text } else { "The motor is off." }))
                        @if let Some(heat) = motor.temperature { " " span .num { (heat.celsius()) " °C" } }
                    }
                } @else {
                    p .bad { (self.t(text.text)) @if let Some(refused) = motor.refused { " (" (refused) ")" } }
                    @if !text.fix.is_empty() { (self.hint(text.fix)) }
                }
            }
        }
    }

    /// The travel with its zones and the lever in it.
    fn track(&self, i: usize, way: Way) -> Html {
        let at = self.at(i);
        let lever = self.saved.lever(i);
        let neutral = lever
            .filter(|lever| !lever.cruise_from_stop())
            .and_then(|lever| place(lever, lever.neutral?));
        let start = neutral.unwrap_or(0);
        html! {
            div .track id={ "track" (i) } hx-swap-oob=[way.swap()] aria-hidden="true" {
                @if let (Some(neutral), Some(lever)) = (neutral, lever) {
                    @let zone = i32::from(lever.zone.get());
                    (part("zone", neutral - zone, 2 * zone))
                    (part("zero-mark", neutral, 0))
                }
                @if let Some(at) = at { (part("live", at.min(start), (at - start).abs())) }
                @if let (Some(_), Some(lever)) = (neutral, lever) {
                    @if lever.emergency != Emergency::ZERO { (part("stop", 0, i32::from(lever.emergency.get()) * 60 / 100)) }
                }
                @if let Some(at) = at { i .now style={ "left:" (tenths(at)) "%" } {} }
            }
        }
    }
}

/// Dims the lever when no answer comes any more.
fn stale(i: usize, way: Way) -> Html {
    html! { i .stale.lost id={ "stale" (i) } hx-swap-oob=[way.swap()] {} }
}
