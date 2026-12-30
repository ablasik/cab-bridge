//! What is wrong with the hardware, faults first, then every check in the order of the first power-up.

use super::{Page, svg};
use crate::buttons::Buttons;
use crate::config::{Language, Layout};
use crate::diagnosis::{Check, Diagnosis, Part, Verdict};
use crate::health::{Health, SystemHealth};
use crate::module::{ModuleId, Place, Side};
use crate::texts::translate;
use alloc::format;
use alloc::string::String;
use maud::{Html, html};

/// Side and number, as they are printed on the desk.
pub fn module_name(id: ModuleId, language: Language) -> String {
    let side = match id.side {
        Side::Left => "Left side, module",
        Side::Right => "Right side, module",
    };
    let number = match id.place {
        Place::First => 1,
        Place::Second => 2,
    };
    format!("{} {number}", translate(side, language))
}

impl Verdict {
    const fn class(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Try => "try",
            Self::Warn => "warn",
            Self::Bad => "bad",
        }
    }

    const fn icon(self) -> &'static str {
        match self {
            Self::Ok => r#"<circle cx="12" cy="12" r="9"/><path d="m8 12 3 3 5-6"/>"#,
            Self::Try => r#"<circle cx="12" cy="12" r="9" stroke-dasharray="3 4"/>"#,
            Self::Warn => r#"<path d="M12 3 2 20h20zM12 10v4M12 17h.01"/>"#,
            Self::Bad => r#"<circle cx="12" cy="12" r="9"/><path d="m9 9 6 6M15 9l-6 6"/>"#,
        }
    }

    const fn is_fault(self) -> bool {
        matches!(self, Self::Warn | Self::Bad)
    }
}

impl Page<'_> {
    pub fn diagnosis(&self, health: &Health, system: &SystemHealth) -> Html {
        let found = Diagnosis::new(self.shown, self.state, health, system);
        let faults = found.count(Verdict::Bad) + found.count(Verdict::Warn);
        let advice = if found.count(Verdict::Bad) > 0 {
            "Repair the first fault, then look again: it can be the reason for the others. Unplug the desk before you touch a board."
        } else if faults > 0 || found.count(Verdict::Try) > 0 {
            "No fault found so far. Try what is still open: the desk notices it by itself."
        } else {
            "Everything the desk can check is good."
        };
        let with = |verdict| {
            found
                .checks()
                .iter()
                .filter(move |check| check.verdict == verdict)
        };
        html! {
            h2 { (self.t("Diagnosis")) }
            p .checks role="status" {
                @for (verdict, name) in [(Verdict::Bad, "faults"), (Verdict::Warn, "warnings"), (Verdict::Try, "to try"), (Verdict::Ok, "good")] {
                    span class=(verdict.class()) { (svg(verdict.icon())) (self.t(name)) ": " b .num { (found.count(verdict)) } }
                }
            }
            (self.hint(advice))
            @if faults > 0 {
                h3 .part { (self.t("Repair first")) }
                @for check in with(Verdict::Bad).chain(with(Verdict::Warn)) { (self.check(check, health.lamp)) }
            }
            @for part in Part::ALL { (self.part(part, &found, health.lamp)) }
        }
    }

    fn part(&self, part: Part, found: &Diagnosis<'_>, lit: Option<Buttons>) -> Html {
        let here = |check: &&Check| check.part == part && !check.verdict.is_fault();
        let mut checks = found.checks().iter().filter(here).peekable();
        let any = checks.peek().is_some();
        let lamps = part == Part::Buttons && self.shown.layout == Layout::Platform;
        html! {
            @if any {
                h3 .part { (self.t(part.title())) }
                @if lamps { (self.hint("Press every button once. “Lamp” lights only the lamp of that button, for two minutes: the desk cannot see whether it is lit. If it stays dark, turn the button so that its + pin is at the printed +.")) }
            }
            @for check in checks { (self.check(check, lit)) }
        }
    }

    /// One check: the part, what was measured, what that means and what to do.
    fn check(&self, check: &Check, lit: Option<Buttons>) -> Html {
        html! {
            div class={ "check-row " (check.verdict.class()) } {
                (svg(check.verdict.icon()))
                div {
                    b { (check.name) } " " span .hint.num { (check.value) }
                    p { (check.text) }
                    @if !check.fix.is_empty() { p .hint { (check.fix) } }
                    @if check.part == Part::Screen { button type="button" hx-post="/picture" hx-swap="none" { (self.t("Test picture")) } }
                }
                @if let Some(lamp) = check.lamp {
                    @let on = lit == Some(lamp);
                    @let order = if on { String::from("{\"count\":0}") } else { format!("{{\"only\":{}}}", lamp.bits().trailing_zeros()) };
                    button type="button" aria-pressed=(on) aria-label={ (self.t("Lamp")) ", " (check.name) ", " (check.value) } hx-post="/lamps" hx-swap="none" hx-vals=(order) { (self.t("Lamp")) }
                }
            }
        }
    }
}
