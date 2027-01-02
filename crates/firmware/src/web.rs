//! The settings page and the interface of the CabBridge app, over HTTP.

use crate::buttons::{Buttons, MAX_LAMPS};
use crate::config::{Config, LEVERS, Language, Layout, Theme};
use crate::curve::{CurveSettings, ForceCurve};
use crate::desk::{CalibrationError, Desk, Start};
use crate::feels::Feel;
use crate::haptic::Temperature;
use crate::http::{self, Body, Ends, Method, Request, Response, Status};
use crate::lever::{CalPoint, Emergency, Haptics, LeverConfig, LeverKind, Position, Source, Zone};
use crate::motor::{MotorFault, MotorState};
use crate::network::{CABLE_ADDRESS, HOST, SETUP_ADDRESS};
use crate::page::{Draft, List, Look, Page, PageInfo, Tab, password_field};
use crate::platform::{Platform, RadioLink};
use crate::screen::Screen;
use crate::shared::{LampTest, Shared};
use crate::state::{InputState, LeverStatus};
use crate::texts::translate;
use crate::units::Percent;
use crate::whole;
use crate::wifi::{WifiState, same_key};
use alloc::borrow::Cow;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use core::net::Ipv4Addr;
use maud::Html;

mod api;

const HEAD: &str = include_str!("../assets/head.html");
/// The drawings and fonts, then the rules.
const STYLES: [&str; 2] = [
    include_str!("../assets/page.css"),
    include_str!("../assets/desk.css"),
];
const HTMX: &str = include_str!("../assets/htmx.js");

const PLAYING: &str = "Close the game first: this changes what the lever does.";
const FIRST_SAVE: &str = "Save the change first, then calibrate the lever.";
const NOT_STORED: &str = "The settings could not be stored. Try again.";
const NO_LAMPS: &str = "Close the game first: its lamps are in use.";
const NO_ZONE: &str = "The neutral zone is 0 to 15 %";
const NO_EMERGENCY: &str = "The emergency brake zone is 0 to 25 %";

/// The desk refuses, with the reason for the user.
struct Refused {
    status: Status,
    text: &'static str,
}

const fn bad(text: &'static str) -> Refused {
    Refused {
        status: Status::BadRequest,
        text,
    }
}

const fn conflict(text: &'static str) -> Refused {
    Refused {
        status: Status::Conflict,
        text,
    }
}

fn done(result: &Result<(), Refused>) -> Response {
    match result {
        Ok(()) => Response::text(Status::Ok, "OK"),
        Err(Refused { status, text }) => Response::text(*status, *text),
    }
}

/// The request, and all that can answer it.
struct Visit<'a, P> {
    desk: &'a mut Desk<P>,
    screen: Option<&'a mut Screen>,
    request: &'a Request,
}

/// Answers a request. Every address of the server is behind the password, a new one too.
pub fn answer<P: Platform>(
    desk: &mut Desk<P>,
    screen: Option<&mut Screen>,
    request: &Request,
    ends: Ends,
) -> Response {
    if !is_our_name(desk, request) {
        return Response::text(Status::Forbidden, "Open the desk by its own address");
    }
    if !desk.trusts(ends.local, ends.remote) && !knows_key(desk, request) {
        let text =
            "The name is cabbridge. The password is on the screen of the desk, on the page Status.";
        let text = translate(text, desk.config.language);
        return Response::text(Status::Unauthorized, text)
            .with("WWW-Authenticate: Basic realm=\"CabBridge\"");
    }
    // Another site open in the browser can post a form here, but it cannot add this header.
    if request.method() == Method::Post && request.header("X-CabBridge") != Some("1") {
        // Without the first line this text would take the place of the page.
        return Response::text(Status::Forbidden, "Use the configurator page")
            .with("HX-Reswap: none");
    }
    let mut visit = Visit {
        desk,
        screen,
        request,
    };
    match request.method() {
        Method::Get => visit.get(),
        Method::Post => visit.post(),
    }
}

/// Whether the browser asked for the desk by a name of its own. Another site can point its name at this address, and would
/// then count as the same site.
fn is_our_name<P: Platform>(desk: &Desk<P>, request: &Request) -> bool {
    let host = request.header("Host").unwrap_or_default();
    let host = host.split_once(':').map_or(host, |(host, _)| host);
    if let Ok(address) = host.parse::<Ipv4Addr>() {
        let home = desk.platform.radio_link() == RadioLink::Up(address);
        return home || address == CABLE_ADDRESS || address == SETUP_ADDRESS;
    }
    let name = host.split_once('.');
    name.is_some_and(|(name, rest)| {
        name.eq_ignore_ascii_case(HOST) && rest.eq_ignore_ascii_case("local")
    })
}

/// The app sends the password in a header of its own, a browser asks the user.
fn knows_key<P>(desk: &Desk<P>, request: &Request) -> bool {
    let key = desk.config.network.key.as_bytes();
    let given = request.header("X-CabBridge-Key").unwrap_or_default();
    if same_key(key, given.as_bytes()) {
        return true;
    }
    let login = request.header("Authorization").unwrap_or_default();
    let login = login.strip_prefix("Basic ").unwrap_or_default();
    let login = BASE64.decode(login.trim()).unwrap_or_default();
    let given = login
        .strip_prefix(HOST.as_bytes())
        .and_then(|rest| rest.strip_prefix(b":"));
    given.is_some_and(|given| same_key(key, given))
}

fn page_answer(status: Status, body: Body) -> Response {
    Response::new(status, http::HTML, body).with("Cache-Control: no-store")
}

/// Without the room it needed to grow.
fn owned(page: Html) -> Cow<'static, str> {
    let mut text = page.into_string();
    text.shrink_to_fit();
    Cow::Owned(text)
}

fn html(page: Html) -> Response {
    page_answer(Status::Ok, Vec::from([owned(page)]))
}

/// The settings with the choices of the form.
struct Form {
    config: Config,
    problem: Option<&'static str>,
}

impl<P: Platform> Visit<'_, P> {
    fn get(&mut self) -> Response {
        match self.request.path() {
            "/" => {
                let config = self.desk.config.clone();
                let page = self.page(&config, Draft::None);
                let body = [Cow::Borrowed(HEAD), owned(page)];
                page_answer(Status::Ok, Vec::from(body))
            }
            "/desk.css" => {
                let styles = STYLES.map(Cow::Borrowed);
                Response::new(Status::Ok, http::CSS, Vec::from(styles))
                    .with("Cache-Control: no-cache")
            }
            "/htmx-4.0.2.js" => {
                let script = Vec::from([Cow::Borrowed(HTMX)]);
                Response::new(Status::Ok, http::SCRIPT, script)
                    .with("Cache-Control: public, max-age=31536000, immutable")
            }
            "/page" => {
                let config = self.desk.config.clone();
                html(self.page(&config, Draft::None))
            }
            "/live" => self.live(),
            "/diagnosis" => {
                let (health, system) = (self.desk.shared(|s| s.health()), self.desk.health());
                // Also asks the buses again, so that the next answer shows a repair.
                self.desk.shared(Shared::scan_bus);
                self.show(false, |page| page.diagnosis(&health, &system))
            }
            "/wifi" => {
                let always = self.request.is_on("choose");
                let list = if always {
                    List::Always
                } else {
                    List::WhenNeeded
                };
                let found = |view: crate::wifi::WifiView| !view.found.is_empty();
                if always && !self.desk.wifi_view(true).is_some_and(found) {
                    self.desk.search_wifi();
                }
                self.show(true, |page| page.wifi(list, false))
            }
            "/wifi/password" => {
                let shown = self.request.is_on("show");
                let kind = if shown { "text" } else { "password" };
                html(password_field(self.request.is_on("needed"), kind))
            }
            "/api/config" => api::config(self.desk),
            "/api/state" => api::state(self.desk, self.screen.as_deref()),
            _ => Response::text(Status::NotFound, "Not found"),
        }
    }

    fn post(&mut self) -> Response {
        match self.request.path() {
            "/draft" => {
                let form = self.form().config;
                let same = self.request.number("spoken") == Some(form.language as usize);
                let draft = if same {
                    Draft::ChangedElsewhere
                } else {
                    Draft::Changed
                };
                // A form from older settings stays one, or its save would undo what was changed since.
                let revision = self.request.number("revision");
                let revision = revision.and_then(|number| u32::try_from(number).ok());
                html(self.page_as(&form, draft, revision))
            }
            "/changed" => html(Page::changed(|name| self.request.field(name))),
            "/save" => self.save(),
            "/point" => self.store_point(),
            "/wifi/scan" => {
                self.desk.search_wifi();
                self.show(true, |page| page.wifi(List::Always, false))
            }
            "/wifi/join" => self.join_wifi(),
            "/wifi/forget" => {
                if !self.desk.forget_wifi() {
                    return self.message(NOT_STORED, Look::Bad);
                }
                self.desk.search_wifi();
                self.show(true, |page| page.wifi(List::WhenNeeded, false))
            }
            "/wifi/key" => {
                if !self.desk.renew_key() {
                    return self.message(NOT_STORED, Look::Bad);
                }
                self.show(true, |page| page.wifi(List::WhenNeeded, false))
            }
            "/lamps" => {
                let only = self.request.number("only").filter(|bit| *bit < 64);
                let count = self.request.number("count").filter(|count| *count > 0);
                let test = only.map_or_else(
                    || count.map(|count| LampTest::First(count.min(MAX_LAMPS))),
                    |bit| Some(LampTest::One(Buttons::from_bits_retain(1 << bit))),
                );
                if test.is_some() && self.desk.game_runs() {
                    return self.message(NO_LAMPS, Look::Bad);
                }
                self.test_lamps(test);
                self.message("", Look::Plain)
            }
            "/picture" => {
                if let Some(screen) = &mut self.screen {
                    screen.show_test_picture();
                }
                let text = "The desk shows the picture for a minute, or until you use a knob.";
                self.message(text, Look::Good)
            }
            "/boot" => {
                self.desk.restart_soon(Start::UsbDrive);
                self.message("The Pico is now a USB drive", Look::Good)
            }
            "/api/curve" => done(&self.set_curve()),
            "/api/haptics" => done(&self.set_haptics()),
            "/api/test-lamps" => done(&self.api_test_lamps()),
            "/api/lever" => done(&self.set_lever()),
            "/api/calibrate" => done(&self.calibrate().map_err(bad)),
            _ => Response::text(Status::NotFound, "Not found"),
        }
    }

    // ---- The page. htmx asks for parts of it and swaps them in.

    /// The settings in use, in the language the page is shown in: a chosen one is not saved yet.
    fn in_use(&self) -> Config {
        let mut config = self.desk.config.clone();
        if self.request.has("language") {
            config.language = self.language();
        }
        config
    }

    fn language(&self) -> Language {
        if self.request.is_on("language") {
            Language::English
        } else {
            Language::Polish
        }
    }

    fn info(&mut self, networks: bool) -> PageInfo {
        let wifi = self.desk.wifi_view(networks);
        // Who comes over the setup network wants the Wi-Fi page.
        let setup = wifi.as_ref().is_some_and(|view| view.setup);
        let tab = self.request.number("tab").map(Tab::from_number);
        PageInfo {
            board: P::NAME,
            app: self.desk.links().any(),
            wifi,
            revision: self.desk.revision(),
            tab: tab.unwrap_or(if setup { Tab::Wifi } else { Tab::Levers }),
            view: self.request.number("view").unwrap_or(0),
        }
    }

    /// A part of the page with the settings in use.
    fn show(&mut self, networks: bool, part: impl FnOnce(&Page<'_>) -> Html) -> Response {
        let config = self.in_use();
        let info = self.info(networks);
        let page = Page {
            shown: &config,
            saved: &config,
            state: &self.desk.state(),
            info: &info,
        };
        html(part(&page))
    }

    /// One answer next to the save button.
    fn message(&mut self, text: &str, look: Look) -> Response {
        let answer = self.show(false, |page| page.message(text, look));
        if look == Look::Bad {
            answer.as_status(Status::BadRequest)
        } else {
            answer
        }
    }

    /// Why nothing was stored. The attempt moved the revision on, so a form that was `current` gets the new one to try again.
    fn refused(&mut self, problem: &str, current: bool) -> Response {
        let answer = self.show(false, |page| {
            maud::html! {
                @if current { (page.new_revision()) }
                (page.message(problem, Look::Bad))
            }
        });
        answer.as_status(Status::BadRequest)
    }

    fn page(&mut self, shown: &Config, draft: Draft) -> Html {
        self.page_as(shown, draft, None)
    }

    /// `revision` is that of the settings the form was made from, None for those in use.
    fn page_as(&mut self, shown: &Config, draft: Draft, revision: Option<u32>) -> Html {
        // Networks are looked for by themselves, unless there is a connection.
        let needed = self.desk.wifi_view(true).is_some_and(|view| {
            view.found.is_empty() && !matches!(view.state, WifiState::Connected { .. })
        });
        if needed && draft == Draft::None {
            self.desk.search_wifi();
        }
        let mut info = self.info(true);
        info.revision = revision.unwrap_or(info.revision);
        let page = Page {
            shown,
            saved: &self.desk.config,
            state: &self.desk.state(),
            info: &info,
        };
        page.all(draft)
    }

    fn live(&mut self) -> Response {
        let answer = self.show(false, |page| maud::html! { (page.live()) });
        // Changed on the screen or in CabBridge: the page draws itself again, unless something in it is not saved yet.
        if self.is_current() {
            answer
        } else {
            answer.with("HX-Trigger: changed")
        }
    }

    /// The request was made from the settings as they are now.
    fn is_current(&self) -> bool {
        self.request.number("revision") == usize::try_from(self.desk.revision()).ok()
    }

    fn join_wifi(&mut self) -> Response {
        let name = self.request.field("ssid").unwrap_or_default();
        let password = self.request.field("pass").unwrap_or_default();
        let known = heapless::Vec::from_slice(name.as_bytes()).ok();
        let Some(name) = known.filter(|name| !name.is_empty()) else {
            return self.message("The network name has 1 to 32 characters", Look::Bad);
        };
        let long = password.is_empty() || password.len() >= 8;
        let Some(password) = password.try_into().ok().filter(|_| long) else {
            return self.message("A Wi-Fi password has 8 to 63 characters", Look::Bad);
        };
        self.desk.join_wifi(name, password);
        // The live part shows how it goes.
        self.message("", Look::Plain)
    }

    fn test_lamps(&self, test: Option<LampTest>) {
        let now = self.desk.now();
        self.desk.shared(|shared| shared.test_lamps(test, now));
    }

    fn percent(&self, name: &str) -> Option<Percent> {
        let value = u8::try_from(self.request.number(name)?).ok()?;
        Percent::new(value)
    }

    /// A percentage of the form in tenths.
    fn tenths(&self, name: &str) -> Option<u8> {
        let value: f32 = self.request.field(name)?.trim().parse().ok()?;
        u8::try_from(whole(libm::roundf(value * 10.0))).ok()
    }

    fn source(&self, name: &str) -> Option<Source> {
        let number = u8::try_from(self.request.number(name)?).ok()?;
        Source::from_number(number)
    }

    fn kind(&self, name: &str) -> LeverKind {
        if self.request.is_on(name) {
            LeverKind::Brake
        } else {
            LeverKind::Drive
        }
    }

    fn feel(&self, name: &str) -> Option<Feel> {
        let number = u8::try_from(self.request.number(name)?).ok()?;
        Feel::from_number(number)
    }

    fn form(&self) -> Form {
        let mut form = Form {
            config: self.desk.config.clone(),
            problem: None,
        };
        let next = &mut form.config;
        next.layout = if self.request.is_on("layout") {
            Layout::Platform
        } else {
            Layout::Panel
        };
        next.gamepad = self.request.is_on("gamepad");
        next.language = self.language();
        for (value, name) in [
            (&mut next.brightness, "brightness"),
            (&mut next.volume, "volume"),
        ] {
            if self.request.has(name) {
                let new = self.percent(name);
                *value = new.unwrap_or(*value);
                if new.is_none() {
                    form.problem = Some("Brightness and volume are 0 to 100");
                }
            }
        }
        if self.request.has("lightTheme") {
            next.theme = if self.request.is_on("lightTheme") {
                Theme::Light
            } else {
                Theme::Dark
            };
        }
        if self.request.has("dimLamps") {
            next.lamps.dim = self.request.is_on("dimLamps");
        }
        let desk = next.layout == Layout::Platform;
        if desk {
            next.lamps.glow = self.request.is_on("glow");
        }
        // The two layouts have different sensors: start from what each one has.
        if self.request.number("was") == Some(next.layout as usize) {
            for number in 0..LEVERS {
                self.form_lever(&mut form, number);
            }
            let direction = self.source("direction").and_then(Source::module);
            form.config.direction = direction.filter(|_| desk);
        } else {
            let fresh = Config::new(next.layout);
            next.levers = fresh.levers;
            next.direction = fresh.direction;
        }
        form
    }

    fn form_lever(&self, form: &mut Form, i: usize) {
        let before = self.desk.config.lever(i).copied();
        // A lever that is not in the form is not used.
        let source = self.source(&format!("source{i}"));
        if source != before.map(|lever| lever.source) {
            form.config.set_source(i, source);
        }
        let desk = form.config.layout == Layout::Platform;
        let Some(Some(lever)) = form.config.levers.get_mut(i) else {
            return;
        };
        // A lever that was just added is not in the form with its kind yet.
        let kind = self.kind(&format!("brake{i}"));
        if before.is_some() && kind != lever.kind {
            *lever = lever.replaced(lever.source, kind);
        }
        // Another lever gets the feel it usually has, not the one the form still shows.
        let same =
            before.is_some_and(|before| before.source == lever.source && before.kind == lever.kind);
        let feel = format!("feel{i}");
        if same && self.request.has(&feel) {
            lever.change_feel(self.feel(&feel));
        }
        let mut problem = None;
        let zone = format!("zone{i}");
        if self.request.has(&zone) {
            let new = self.tenths(&zone).and_then(Zone::new);
            lever.zone = new.unwrap_or(lever.zone);
            problem = new.is_none().then_some(NO_ZONE);
        }
        // The form still shows the zone of the feel before: only one that the user moved counts.
        let name = format!("emergency{i}");
        let shown = before.map(|before| before.emergency);
        if self.request.has(&name) {
            let new = self.tenths(&name).and_then(Emergency::new);
            if new != shown {
                lever.emergency = new.unwrap_or(lever.emergency);
            }
            if new.is_none() {
                problem = Some(NO_EMERGENCY);
            }
        }
        // Only the desk has a fixed emergency button for the end of a lever.
        if !desk || lever.cruise_from_stop() {
            lever.emergency = Emergency::ZERO;
        }
        form.problem = form.problem.or(problem);
    }

    fn save(&mut self) -> Response {
        // Saving restarts the desk, and then its levers move by themselves.
        if self.desk.game_runs() {
            let text = "Close the game first: the desk restarts after saving, and its levers look for their zero.";
            return self.message(text, Look::Bad);
        }
        if !self.is_current() {
            let text = "The settings were changed on the screen or in CabBridge. Reload the page and try again.";
            return self.message(text, Look::Bad);
        }
        let Form {
            config: mut next,
            problem,
        } = self.form();
        // The wrong wiring drives pins that are connected to ground.
        let desk = self.desk.state().board.desk;
        let moved = next.layout != self.desk.config.layout;
        let wrong = moved && desk != (next.layout == Layout::Platform);
        let wiring = wrong.then_some(if desk {
            "This is the main board of the modular desk, its wiring cannot be changed"
        } else {
            "The main board of the modular desk does not answer"
        });
        if let Some(problem) = problem.or_else(|| next.problem()).or(wiring) {
            return self.message(problem, Look::Bad);
        }
        next.assigned = true;
        let before = core::mem::replace(&mut self.desk.config, next);
        if !self.desk.save_or(before) {
            return self.refused(NOT_STORED, true);
        }
        self.desk.restart_soon(Start::Firmware);
        self.message("Saved. The controller restarts.", Look::Restarting)
    }

    fn store_point(&mut self) -> Response {
        let number = self.request.number("lever").unwrap_or(0).min(LEVERS - 1);
        let lever = self.desk.config.lever(number);
        // The button sends the whole form: a new sensor or type has no calibration yet.
        let feel = format!("feel{number}");
        let same = lever.is_some_and(|lever| {
            self.source(&format!("source{number}")) == Some(lever.source)
                && self.kind(&format!("brake{number}")) == lever.kind
                && (!self.request.has(&feel) || self.feel(&feel) == lever.haptics.feel)
        });
        if !same {
            return self.message(FIRST_SAVE, Look::Bad);
        }
        let current = self.is_current();
        if let Err(problem) = self.calibrate() {
            return self.refused(problem, current);
        }
        // The rest of the form stays as it is, only its revision moves on. Not when it was old already: its save would undo
        // what was changed since.
        self.show(false, |page| {
            maud::html! {
                (page.stored_points(number))
                @if current { (page.new_revision()) }
                (page.message("Stored", Look::Good))
            }
        })
    }

    // ---- For the page and the app, crates/bridge/src/commands/controller.rs

    fn calibrate(&mut self) -> Result<(), &'static str> {
        let number = self.request.number("lever");
        let number = number.filter(|number| *number < LEVERS);
        let number = number.ok_or("Unknown lever")?;
        if self.desk.game_runs() {
            return Err(PLAYING);
        }
        let point = match self.request.field("point") {
            Some("reset") => {
                let stored = self.desk.reset_lever(number);
                return stored.then_some(()).ok_or(NOT_STORED);
            }
            Some("low") => CalPoint::Low,
            Some("high") => CalPoint::High,
            Some("neutral") => CalPoint::Neutral,
            _ => return Err("Unknown calibration point"),
        };
        let stored = self.desk.calibrate(number, point);
        stored.map_err(|error| match error {
            CalibrationError::NoManualNeutral => "This lever does not use a manual neutral point.",
            CalibrationError::MissingStops => "Store both end stops before neutral.",
            CalibrationError::NeutralAtStop => "Neutral is too close to an end stop.",
            CalibrationError::Travel => "Check the sensor and store both hard stops again.",
            CalibrationError::Sensor => "The lever sensor does not answer",
            CalibrationError::NotStored => NOT_STORED,
        })
    }

    /// The lever of a request, for the modular desk only.
    fn desk_lever(&self, unknown: &'static str) -> Result<UsedNumber, Refused> {
        let number = self.request.number("lever");
        let lever = number.and_then(|number| self.desk.config.lever(number));
        let desk = self.desk.config.layout == Layout::Platform;
        match (number, lever) {
            (Some(number), Some(lever)) if desk => Ok(UsedNumber {
                number,
                lever: *lever,
            }),
            _ => Err(bad(unknown)),
        }
    }

    /// Zones and type of one lever, applied at once. Everything else needs a restart, see `save`.
    fn set_lever(&mut self) -> Result<(), Refused> {
        let number = self.request.number("lever");
        let number = number.filter(|number| *number < LEVERS);
        let number = number.ok_or(bad("Unknown lever"))?;
        // The form has the whole lever, so an old one would undo what was changed since. An older app does not say which it
        // read.
        if self.request.has("revision") && !self.is_current() {
            let text = "The settings of the desk have just changed. Try again.";
            return Err(conflict(text));
        }
        let Some(before) = self.desk.config.lever(number).copied() else {
            return Err(bad("Unknown lever"));
        };
        let mut lever = before;
        let zone = self.tenths("zone").and_then(Zone::new);
        lever.zone = zone.ok_or(bad(NO_ZONE))?;
        if self.desk.config.layout == Layout::Platform {
            let emergency = self.tenths("emergency").and_then(Emergency::new);
            lever.emergency = emergency.ok_or(bad(NO_EMERGENCY))?;
        }
        let kind = self.kind("brake");
        if kind != lever.kind {
            lever = lever.replaced(lever.source, kind);
        }
        if lever.cruise_from_stop() {
            lever.emergency = Emergency::ZERO;
        }
        // Another type starts without a calibration, and without its zone a lever has no emergency brake.
        let has_zone = |lever: &LeverConfig| lever.emergency != Emergency::ZERO;
        let changes = lever.kind != before.kind || has_zone(&lever) != has_zone(&before);
        if self.desk.game_runs() && changes {
            return Err(bad(PLAYING));
        }
        let stored = self.desk.store_lever(number, Some(lever));
        stored.then_some(()).ok_or(bad(NOT_STORED))
    }

    /// Only chooses a built-in curve. No request can command a position or go around a limit of the drive.
    fn set_haptics(&mut self) -> Result<(), Refused> {
        if !self.is_current() {
            return Err(conflict("Reload settings"));
        }
        let UsedNumber { number, mut lever } = self.desk_lever("Invalid haptics")?;
        let feel = self.request.number("feel");
        let known = feel.filter(|feel| *feel <= Feel::ALL.len());
        let strength = self.percent("strength");
        let strength = strength.filter(|share| share.get() >= Haptics::MIN_STRENGTH);
        let (Some(_), Some(strength), Some(damping)) = (known, strength, self.percent("damping"))
        else {
            return Err(bad("Invalid haptics"));
        };
        if self.desk.game_runs() || self.desk.sweeping() {
            return Err(conflict(PLAYING));
        }
        let feel = self.feel("feel");
        if !lever.source.is_module() || !lever.fits(feel) {
            return Err(bad("Wrong lever"));
        }
        let state = self.desk.state();
        let status = state.levers.get(number).map(|lever| lever.status);
        // A missing manual neutral blocks the axis, but the motor still needs its curve to locate the detent.
        let needs_zero = lever.kind == LeverKind::Drive
            && lever.neutral.is_none()
            && status == Some(LeverStatus::NotCalibrated);
        let known = status == Some(LeverStatus::Ok) || needs_zero;
        if feel.is_some() && !(known && drive_ready(&state, &lever)) {
            return Err(conflict("Drive not ready"));
        }
        lever.change_feel(feel);
        lever.haptics.strength = strength;
        lever.haptics.damping = damping;
        let stored = self.desk.store_lever(number, Some(lever));
        stored.then_some(()).ok_or(bad(NOT_STORED))
    }

    /// A curve of the haptics editor never gets into the flash and never changes the calibration.
    fn set_curve(&mut self) -> Result<(), Refused> {
        let UsedNumber { number, lever } = self.desk_lever("Wrong lever")?;
        let now = self.desk.now();
        let trial = match self.request.field("mode") {
            Some("stop") => {
                self.desk
                    .shared(|shared| shared.set_curve(number, None, now));
                // Ends any request that was prepared before this one.
                self.desk.revise();
                return Ok(());
            }
            Some("trial") => Some(true),
            Some("apply") => Some(false),
            _ => None,
        };
        if !self.is_current() {
            return Err(conflict("Reload settings"));
        }
        let trial = trial.ok_or(bad("Invalid curve"))?;
        let idle = !self.desk.game_runs() && !self.desk.sweeping() && !self.desk.config.gamepad;
        if !idle || !self.desk.links().any() {
            return Err(conflict("Drive not ready"));
        }
        let curve = self.curve(trial).filter(|curve| curve.fits(&lever));
        let curve = curve.ok_or(bad("Invalid curve"))?;
        let state = self.desk.state();
        let tried =
            |lever: &crate::state::LeverState| lever.curve == Some(crate::state::CurveUse::Trial);
        let status = state.levers.get(number).map(|lever| lever.status);
        let rest = if lever.kind == LeverKind::Brake || lever.cruise_from_stop() {
            Position::MIN
        } else {
            Position::NEUTRAL
        };
        let rests = state.axes.get(number).copied().flatten() == Some(rest);
        let ready = status == Some(LeverStatus::Ok) && drive_ready(&state, &lever);
        if state.levers.iter().any(tried) || !ready || !rests {
            return Err(conflict("Drive not ready"));
        }
        self.desk
            .shared(|shared| shared.set_curve(number, Some(curve), now));
        self.desk.revise();
        Ok(())
    }

    fn curve(&self, trial: bool) -> Option<ForceCurve> {
        const LONGEST: usize = 1520;
        let settings = CurveSettings {
            base: self.feel("base")?,
            strength: self.percent("strength")?,
            damping: self.percent("damping")?,
            trial,
        };
        let points = self.request.field("points")?;
        ForceCurve::parse(points, settings).filter(|_| points.len() <= LONGEST)
    }

    fn api_test_lamps(&self) -> Result<(), Refused> {
        let test = match self.request.field("enabled") {
            Some("1") => Some(LampTest::First(MAX_LAMPS)),
            Some("0") => None,
            _ => return Err(bad("Invalid test")),
        };
        let supply = self.desk.state().supply;
        let sound = supply.lamps && !supply.faults.lamp_short && !supply.faults.weak_five;
        let desk = self.desk.config.layout == Layout::Platform;
        let busy = self.desk.game_runs() || self.desk.sweeping();
        if test.is_some() && (busy || !sound || !desk) {
            return Err(conflict("Lamp test unavailable"));
        }
        self.test_lamps(test);
        Ok(())
    }
}

struct UsedNumber {
    number: usize,
    lever: LeverConfig,
}

/// The motor of this lever may get another force now.
fn drive_ready(state: &InputState, lever: &LeverConfig) -> bool {
    let supply = state.supply;
    let motor = lever.source.module().map(|module| state.motors.of(module));
    let runs = motor.is_some_and(|motor| {
        motor.fault == MotorFault::None
            && motor.state == MotorState::Running
            && motor.temperature.is_some_and(|now| now < Temperature::FADE)
    });
    let travel = lever.ends().is_some_and(crate::lever::Ends::good_travel);
    let sound = supply.lamps && !supply.faults.lamp_short && !supply.faults.weak_five;
    runs && travel && sound && state.board.power
}

/// Polish letters are one byte on the screen, and more everywhere else.
fn letters(glyphs: &[u8]) -> String {
    glyphs
        .iter()
        .map(|glyph| crate::text::letter(*glyph))
        .collect()
}
