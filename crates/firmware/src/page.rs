//! The settings page as HTML, made here and swapped into the browser by htmx.

use crate::config::{Config, LEVERS, Language, Layout, PANEL_LEVERS, Theme};
use crate::desk::VERSION;
use crate::lever::Source;
use crate::module::ModuleId;
use crate::state::InputState;
use crate::texts::translate;
use crate::units::Percent;
use crate::wifi::WifiView;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use cab_bridge_brand::{MARK, WORDMARK};
use maud::{Html, html};

mod checks;
mod lever;
#[cfg(test)]
mod tests;
mod wireless;

pub use wireless::{List, password_field};

/// What the page shows besides the settings and the inputs.
#[derive(Debug, Clone)]
pub struct PageInfo {
    pub board: &'static str,
    /// `CabBridge` is connected.
    pub app: bool,
    /// No Wi-Fi view on a board without a radio.
    pub wifi: Option<WifiView>,
    pub revision: u32,
    pub tab: Tab,
    /// The lever that is open.
    pub view: usize,
}

/// The tab numbers are used in the style sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Levers,
    Buttons,
    Wifi,
    Settings,
    Tests,
}

impl Tab {
    const ALL: [Self; 5] = [
        Self::Levers,
        Self::Buttons,
        Self::Wifi,
        Self::Settings,
        Self::Tests,
    ];

    pub fn from_number(number: usize) -> Self {
        Self::ALL.get(number).copied().unwrap_or_default()
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Levers => "Levers",
            Self::Buttons => "Buttons",
            Self::Wifi => "Wi-Fi",
            Self::Settings => "Settings",
            Self::Tests => "Tests",
        }
    }

    const fn icon(self) -> &'static str {
        match self {
            Self::Levers => {
                r#"<circle cx="12" cy="5" r="3"/><path d="M12 8v9M5 21v-2a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v2z"/>"#
            }
            Self::Buttons => {
                r#"<circle cx="7" cy="7" r="3"/><circle cx="17" cy="7" r="3"/><circle cx="7" cy="17" r="3"/><circle cx="17" cy="17" r="3"/>"#
            }
            Self::Wifi => {
                r#"<path d="M2 9a15 15 0 0 1 20 0M5.5 13a10 10 0 0 1 13 0M9 16.5a5 5 0 0 1 6 0M12 20h.01"/>"#
            }
            Self::Settings => {
                r#"<path d="M4 7h10M18 7h2M4 17h2M10 17h10"/><circle cx="16" cy="7" r="2"/><circle cx="8" cy="17" r="2"/>"#
            }
            Self::Tests => r#"<path d="M3 12h4l3 8 4-16 3 8h4"/>"#,
        }
    }
}

/// How a part gets into the browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// Within the page.
    Whole,
    /// By itself: it takes the place of the one with the same id, and what stays the same is not touched.
    Morph,
    /// The same, but as a new element, so that its animation starts again.
    Fresh,
}

impl Way {
    const fn swap(self) -> Option<&'static str> {
        match self {
            Self::Whole => None,
            Self::Morph => Some("outerMorph"),
            Self::Fresh => Some("true"),
        }
    }
}

/// How an answer next to the save button looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Plain,
    Good,
    Bad,
    /// The desk restarts: the page asks until it is back.
    Restarting,
}

/// The state of what is not saved yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Draft {
    None,
    Changed,
    /// The language stays, so the Wi-Fi section in the browser can stay too, with a password that is being typed.
    ChangedElsewhere,
}

/// A slider with its number.
struct Level<'a> {
    title: &'static str,
    help: Option<&'static str>,
    name: &'a str,
    value: Percent,
    low: u8,
    step: u8,
}

fn svg(paths: &'static str) -> Html {
    html! { svg viewBox="0 0 24 24" aria-hidden="true" { (Html::from_already_escaped_const(paths)) } }
}

fn tenths(value: i32) -> String {
    format!("{}.{}", value / 10, value % 10)
}

fn output(name: &str, value: &str, way: Way) -> Html {
    html! { output id={ "out-" (name) } hx-swap-oob=[way.swap()] class="num" { (value) } }
}

/// The marker that shows while something is not saved. It sits before the save bar.
fn dirty(is: bool, way: Way) -> Html {
    html! { i id="dirty" hx-swap-oob=[way.swap()] class=[is.then_some("dirty")] {} }
}

fn choice(value: u8, chosen: u8, name: &str) -> Html {
    html! { option value=(value) selected[value == chosen] { (name) } }
}

/// Sources in the order of their numbers.
fn sources() -> impl Iterator<Item = Source> {
    (0..=u8::MAX).filter_map(Source::from_number)
}

fn direction_number(module: Option<ModuleId>) -> u8 {
    module.map_or(0, |module| Source::Module(module).number())
}

pub struct Page<'a> {
    /// What the form holds.
    pub shown: &'a Config,
    /// What the desk works with.
    pub saved: &'a Config,
    pub state: &'a InputState,
    pub info: &'a PageInfo,
}

impl Page<'_> {
    fn t<'t>(&self, english: &'t str) -> &'t str {
        translate(english, self.shown.language)
    }

    fn hint(&self, english: &str) -> Html {
        html! { p.hint { (self.t(english)) } }
    }

    fn desk(&self) -> bool {
        self.shown.layout == Layout::Platform
    }

    /// The levers in use and one more to add. The button panel has three.
    fn levers(&self) -> Vec<usize> {
        if !self.desk() {
            return (0..PANEL_LEVERS).collect();
        }
        let spare = self.shown.levers.iter().position(Option::is_none);
        let shown = |i: &usize| self.shown.lever(*i).is_some() || Some(*i) == spare;
        (0..LEVERS).filter(shown).collect()
    }

    pub fn all(&self, draft: Draft) -> Html {
        let levers = self.levers();
        let first = levers.first().copied().unwrap_or(0);
        let open = if levers.contains(&self.info.view) {
            self.info.view
        } else {
            first
        };
        let language = match self.shown.language {
            Language::Polish => "pl",
            Language::English => "en",
        };
        html! {
            div #page lang=(language) hx-get="/page" hx-trigger="changed[!document.querySelector('.dirty')] from:body" hx-target="#page" hx-swap="outerHTML" {
                (self.nav())
                main {
                    // Outside the form: another lever on the page is no change.
                    @for lever in &levers {
                        input .off type="radio" name="view" id={ "view" (lever) } value=(lever) checked[*lever == open] aria-label=(self.shown.lever_name(*lever));
                    }
                    form #form hx-post="/save" hx-swap="none" {
                        (self.revision())
                        input type="hidden" name="was" value=(self.shown.layout as u8);
                        input type="hidden" name="spoken" value=(self.shown.language as u8);
                        div .pane.pane0 { @for lever in &levers { (self.lever(*lever, &levers)) } }
                        (self.buttons_pane())
                        (self.settings_pane())
                        (dirty(draft != Draft::None, Way::Whole))
                        (self.save_bar())
                    }
                    @if self.info.wifi.is_some() {
                        div .pane.pane2.list { (self.wifi(wireless::List::WhenNeeded, draft == Draft::ChangedElsewhere)) }
                    }
                    // Asks for its content only while it is open: that is as much work as the rest of the page.
                    div .pane.pane4.list hx-get="/diagnosis" hx-trigger="every 1s [document.getElementById('tab4').checked]" hx-swap="innerMorph" {
                        h2 { (self.t("Diagnosis")) }
                        p .row { i .spin {} (self.t("Looking for the boards.")) }
                    }
                }
                p #message role="status" {}
            }
        }
    }

    fn save_bar(&self) -> Html {
        html! {
            div .savebar hx-post="/changed" hx-trigger="input from:#form throttle:100ms" hx-swap="none" hx-sync="this:queue last" {
                span role="status" { (self.t("Unsaved changes")) }
                button type="button" hx-get="/page" hx-target="#page" hx-swap="outerHTML" { (self.t("Undo")) }
                button .main { (self.t("Save and restart")) }
            }
        }
    }

    fn buttons_pane(&self) -> Html {
        html! {
            div .pane.pane1.list {
                h2 { (self.t("Buttons")) }
                (self.hint("Press a physical button to see its input number."))
                (self.modules(Way::Whole))
                (self.buttons(Way::Whole))
                @if self.desk() {
                    div .setting {
                        h3 { (self.t("Lamp test")) }
                        (self.hint("Works without the game and ends by itself after two minutes. It needs the charger with 20 V."))
                        div .row {
                            @for (count, name) in [(1, "One lamp"), (24, "All lamps"), (0, "End the test")] {
                                button type="button" hx-post="/lamps" hx-swap="none" hx-vals={ "{\"count\":" (count) "}" } { (self.t(name)) }
                            }
                        }
                    }
                }
            }
        }
    }

    /// A setting with its control on the right.
    fn item(&self, title: &str, help: Option<&str>, control: &Html) -> Html {
        html! {
            label .item {
                span {
                    h3 { (self.t(title)) }
                    @if let Some(help) = help { (self.hint(help)) }
                }
                (control)
            }
        }
    }

    fn level(&self, level: &Level<'_>) -> Html {
        let value = format!("{}", level.value.get());
        let control = html! {
            span .level {
                input type="range" name=(level.name) min=(level.low) max="100" step=(level.step) value=(value);
                (output(level.name, &value, Way::Whole)) " %"
            }
        };
        self.item(level.title, level.help, &control)
    }

    /// A choice that changes what else the page offers: the controller draws the form again. The id keeps the keyboard focus.
    fn redrawing(name: &str, options: &Html) -> Html {
        html! { select id=(name) name=(name) hx-post="/draft" hx-target="#page" hx-swap="outerHTML" { (options) } }
    }

    fn select(name: &str, options: &Html) -> Html {
        html! { select id=(name) name=(name) { (options) } }
    }

    fn switch(name: &str, on: bool) -> Html {
        html! { input .switch type="checkbox" name=(name) value="1" checked[on]; }
    }

    fn settings_pane(&self) -> Html {
        let config = self.shown;
        let languages = html! {
            (choice(0, config.language as u8, "Polski"))
            (choice(1, config.language as u8, "English"))
        };
        let layouts = html! {
            (choice(0, config.layout as u8, self.t("Direct button panel")))
            (choice(1, config.layout as u8, self.t("Modular desk")))
        };
        html! {
            div .pane.pane3.list {
                h2 { (self.t("Settings")) }
                (self.hint("These changes take effect after saving and restarting the desk."))
                p .board { (self.info.board) " · " (self.t("firmware")) " " (VERSION) }
                (self.item("Language", Some("CabBridge sets the language of the screen while it is connected."), &Self::redrawing("language", &languages)))
                (self.item("Wiring", None, &Self::redrawing("layout", &layouts)))
                @if self.desk() { (self.desk_settings()) }
                (self.item("USB gamepad", Some("For MaSzyna. Leave it off in SimRail: CabBridge already controls the train there, and the game would get every input twice."), &Self::switch("gamepad", config.gamepad)))
                details .adjust {
                    summary { (self.t("Firmware update")) }
                    div { (self.hint("The Pico restarts as a USB drive. Copy the new file onto it: cabbridge-pico2w.uf2 for a Pico 2 W, cabbridge-pico2.uf2 for a Pico 2. This needs a USB cable to a computer. To cancel, unplug the desk. If the desk stays dead because copying broke off: unplug the charger, leave the cable to the computer in DATA, open the desk, hold BOOTSEL on the Pico while you plug the charger into POWER, and copy the file again.")) }
                    button type="button" hx-post="/boot" hx-swap="none" hx-confirm=(self.t("Restart as a USB drive? The controls stop until the new firmware is copied.")) { (self.t("Restart")) }
                }
            }
        }
    }

    fn desk_settings(&self) -> Html {
        let config = self.shown;
        let chosen = direction_number(config.direction);
        let modules = html! {
            (choice(0, chosen, self.t("Not used")))
            @for module in ModuleId::ALL {
                @let source = Source::Module(module);
                (choice(source.number(), chosen, &self.source_name(source)))
            }
        };
        let lamps = html! {
            (choice(0, config.lamps.dim.into(), self.t("Bright")))
            (choice(1, config.lamps.dim.into(), self.t("Dim")))
        };
        let light = u8::from(config.theme == Theme::Light);
        let themes = html! {
            (choice(0, light, self.t("Dark")))
            (choice(1, light, self.t("Light")))
        };
        let brightness = Level {
            title: "Screen brightness",
            help: None,
            name: "brightness",
            value: config.brightness,
            low: 5,
            step: 5,
        };
        let volume = Level {
            title: "Volume of the buzzer",
            help: Some("It sounds with the lamps SHP and CA and at a new fault. 0 is silent."),
            name: "volume",
            value: config.volume,
            low: 0,
            step: 10,
        };
        html! {
            (self.item("Direction buttons", Some("Lever modules are counted from the control module, as set on their switch MODULE NO."), &Self::select("direction", &modules)))
            (self.item("Screen theme", None, &Self::select("lightTheme", &themes)))
            (self.level(&brightness))
            (self.level(&volume))
            (self.item("Button lamps", None, &Self::select("dimLamps", &lamps)))
            (self.item("Night glow", Some("Buttons whose lamp is off glow faintly, to find them in the dark."), &Self::switch("glow", config.lamps.glow)))
        }
    }

    /// The answer to a change in the form: the save bar, and the numbers next to the sliders. `field` reads the form.
    pub fn changed<'f>(field: impl Fn(&str) -> Option<&'f str>) -> Html {
        let percent = |name: &str| {
            let value = field(name)?.trim().parse::<u8>().unwrap_or(0);
            Some(output(name, &format!("{value}"), Way::Morph))
        };
        let tenth = |name: String| {
            let value = field(&name)?.trim().parse::<f32>().unwrap_or(0.0);
            let value = crate::whole((value.clamp(0.0, 100.0)) * 10.0 + 0.5);
            Some(output(&name, &tenths(value), Way::Morph))
        };
        html! {
            (dirty(true, Way::Morph))
            @for name in ["brightness", "volume"] { @if let Some(output) = percent(name) { (output) } }
            @for lever in 0..LEVERS {
                @for name in ["zone", "emergency"] { @if let Some(output) = tenth(format!("{name}{lever}")) { (output) } }
            }
        }
    }

    /// The parts that move, several times a second.
    pub fn live(&self) -> Html {
        html! {
            (self.link(Way::Fresh))
            (self.buttons(Way::Morph))
            (self.modules(Way::Morph))
            @if self.info.wifi.is_some() { (self.wifi_state(Way::Morph)) }
            @for used in self.saved.used() { (self.live_lever(used.number)) }
        }
    }

    /// An answer next to the save button.
    pub fn message(&self, text: &str, look: Look) -> Html {
        let class = match look {
            Look::Plain => "",
            Look::Good => "ok",
            Look::Bad => "bad",
            Look::Restarting => "ok stay",
        };
        let text = if text.is_empty() { "" } else { self.t(text) };
        let again = look == Look::Restarting;
        html! {
            p #message role="status" class=(class) hx-swap-oob="true" hx-get=[again.then_some("/page")] hx-trigger=[again.then_some("every 3s")] hx-target=[again.then_some("#page")] hx-swap=[again.then_some("outerHTML")] { (text) }
        }
    }

    /// The state of the settings the form was made from.
    fn revision(&self) -> Html {
        self.revision_as(Way::Whole)
    }

    pub fn new_revision(&self) -> Html {
        self.revision_as(Way::Morph)
    }

    fn revision_as(&self, way: Way) -> Html {
        html! { input type="hidden" name="revision" id="revision" hx-swap-oob=[way.swap()] value=(self.info.revision); }
    }

    /// Name, pages and what is connected.
    fn nav(&self) -> Html {
        let pages = Tab::ALL.into_iter().enumerate();
        let shown = pages.filter(|(_, tab)| *tab != Tab::Wifi || self.info.wifi.is_some());
        html! {
            header { h1 aria-label="CabBridge" { (Html::from_already_escaped_const(MARK)) (Html::from_already_escaped_const(WORDMARK)) } (self.link(Way::Whole)) }
            nav .tabs {
                @for (number, tab) in shown {
                    label .tab {
                        input type="radio" name="tab" id={ "tab" (number) } value=(number) checked[tab == self.info.tab];
                        (svg(tab.icon()))
                        (self.t(tab.name()))
                    }
                }
            }
        }
    }

    fn link(&self, way: Way) -> Html {
        let app = self.info.app;
        let text = if app {
            "App connected"
        } else {
            "App disconnected"
        };
        html! {
            span #link hx-swap-oob=[way.swap()] {
                span class=[app.then_some("ok")] { (self.t(text)) }
                span .bad.lost { (self.t("Controller does not answer")) }
            }
        }
    }

    fn source_name(&self, source: Source) -> String {
        let name = match source {
            Source::PotGp26 => "Potentiometer on GP26",
            Source::PotGp27 => "Potentiometer on GP27",
            Source::PotGp28 => "Potentiometer on GP28",
            Source::Angle => "AS5600 on GP20 and GP21",
            Source::Module(module) => {
                let name = checks::module_name(module, self.shown.language);
                if self.state.modules.has(module) {
                    return name;
                }
                return format!("{name} ({})", self.t("not found"));
            }
        };
        self.t(name).into()
    }

    fn buttons(&self, way: Way) -> Html {
        let pressed = self.state.buttons.bits();
        html! {
            div #buttons hx-swap-oob=[way.swap()] {
                @for number in 0..64 { span class=[(pressed >> number & 1 == 1).then_some("on")] { (number) } }
            }
        }
    }

    fn modules(&self, way: Way) -> Html {
        let (state, supply) = (self.state, self.state.supply);
        let expander = state.board.expander;
        let text = if self.saved.layout != Layout::Platform {
            if expander {
                "Button module found."
            } else {
                "No button module found."
            }
        } else if !expander {
            "The button panel does not answer, see Diagnosis."
        } else if !state.board.power {
            "The power chip of the main board does not answer. Unplug the USB-C cable and plug it in again."
        } else if supply.lamps {
            "The charger feeds lamps and motors."
        } else {
            "Lamps, motors and the buttons of the lever modules need a USB-C charger with 20 V and 1.5 A (30 W or more)."
        };
        let good = expander && (!state.board.desk || (supply.lamps && state.board.power));
        html! {
            p #modules hx-swap-oob=[way.swap()] class=(if good { "ok" } else { "warn" }) { (self.t(text)) }
        }
    }
}
