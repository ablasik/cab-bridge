//! Diagnostics and settings on the 3.5 inch screen of the modular desk. Runs on core 0.

use crate::alerts::{Searching, emergency_lost, fault_kinds};
use crate::assets::{ADJUST_24, ALERT_24, CAB_24, GRID_24, HOME_24, LEVER_24, LIGHT_24, PULSE_24};
use crate::buttons::Buttons;
use crate::config::{Language, Theme};
use crate::desk::Desk;
use crate::drawing::{BLACK, Canvas, Color, Mask, Size, WHITE, area, label};
use crate::lever::Position;
use crate::picture::{ChangedTiles, HEIGHT, WIDTH};
use crate::platform::{Platform, Tone};
use crate::shared::KnobAction;
use crate::sound::{FaultWatch, Player, Safety, Tune};
use crate::state::{Axes, InputState};
use crate::text::{Glyphs, glyphs};
use crate::time::{Duration, Instant, Rhythm, millis, seconds, since};
use crate::units::Percent;
use alloc::string::String;
use alloc::vec::Vec;

mod home;
mod parts;
mod readings;
mod settings;
mod vehicle;
mod warnings;

use parts::{Action, Signs};

pub use home::{Home, HomeLever, HomeState};
pub use readings::{Travel, percent};
pub use vehicle::{Functions, Question, VehicleRow, VehicleRows, waiting};

const W: i32 = 480;
const H: i32 = 320;
/// The bar with the pages on the left, and what stands beside it.
const RAIL: i32 = 58;
const LEFT: i32 = RAIL + 10;
const WIDE: i32 = 398;
const RIGHT: i32 = LEFT + WIDE;
/// Below the title, and the line with the hints.
const TOP: i32 = 50;
const FOOT: i32 = 290;
/// A card of a list, and the space below it.
const CARD: i32 = 44;
const GAP: i32 = 6;
/// Between the first card and the title, and below the last one.
const EDGE: i32 = 2;
const RADIUS: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Home,
    Vehicle,
    Status,
    Levers,
    Buttons,
    Settings,
}

impl Page {
    const ALL: [Self; 6] = [
        Self::Home,
        Self::Vehicle,
        Self::Status,
        Self::Levers,
        Self::Buttons,
        Self::Settings,
    ];

    const fn title(self, language: Language) -> &'static str {
        let [polish, english] = match self {
            Self::Home => ["CabBridge", "CabBridge"],
            Self::Vehicle => ["Funkcje", "Controls"],
            Self::Status => ["Stan", "Status"],
            Self::Levers => ["Dźwignie", "Levers"],
            Self::Buttons => ["Przyciski", "Buttons"],
            Self::Settings => ["Ustawienia", "Settings"],
        };
        match language {
            Language::Polish => polish,
            Language::English => english,
        }
    }

    const fn icon(self) -> &'static Mask {
        match self {
            Self::Home => &HOME_24,
            Self::Vehicle => &CAB_24,
            Self::Status => &PULSE_24,
            Self::Levers => &LEVER_24,
            Self::Buttons => &GRID_24,
            Self::Settings => &ADJUST_24,
        }
    }

    /// Moves `steps` further, but not past the ends.
    fn turned(self, steps: i32) -> Self {
        let here = Self::ALL.iter().position(|page| *page == self);
        let to = moved(here.unwrap_or(0), steps, Self::ALL.len());
        Self::ALL.get(to).copied().unwrap_or(self)
    }
}

/// The place `steps` further on in a list of `count` items, but not past its ends.
fn moved(from: usize, steps: i32, count: usize) -> usize {
    let steps = isize::try_from(steps).unwrap_or(0);
    from.saturating_add_signed(steps)
        .min(count.saturating_sub(1))
}

/// A settings value that is saved a while after it last changed, so that whoever changes it often does not wear out the
/// flash.
#[derive(Debug, Clone, Copy, Default)]
struct Unsaved(Option<Instant>);

impl Unsaved {
    fn due(&mut self, now: Instant, wait: Duration) -> bool {
        let due = self.0.is_some_and(|then| since(now, then) > wait);
        if due {
            self.0 = None;
        }
        due
    }
}

/// The line on top as it was drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TopLine {
    text: Glyphs<38>,
    look: TopLook,
    page: Page,
    in_menu: bool,
    signs: Signs,
    theme: Theme,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TopLook {
    Title,
    Notice,
    Warning,
}

#[derive(Debug, Clone)]
struct Message {
    text: Glyphs<38>,
    since: Instant,
}

/// Dark after ten minutes without a game and without a hand on the desk.
#[derive(Debug, Clone, Copy)]
struct Rest {
    used: Instant,
    dark: bool,
    buttons: Buttons,
    axes: Axes,
}

impl Rest {
    const AFTER: Duration = seconds(600);
    const MOVED: u16 = Position::MAX.get() / 50;

    fn notice(&mut self, state: &InputState, playing: bool, now: Instant) {
        let mut used = playing || state.buttons != self.buttons;
        self.buttons = state.buttons;
        for (old, new) in self.axes.iter_mut().zip(state.axes) {
            let far = match (*old, new) {
                (Some(old), Some(new)) => old.get().abs_diff(new.get()) > Self::MOVED,
                (old, new) => old != new,
            };
            if far {
                *old = new;
                used = true;
            }
        }
        if used {
            self.used = now;
        }
    }
}

/// The test picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Test {
    Off,
    Wanted,
    Shown(Instant),
}

pub struct Screen {
    canvas: Canvas,
    tiles: ChangedTiles,
    /// The areas of the picture are being sent.
    sending: bool,
    page: Page,
    /// The knob moves through the items of a page, not through the pages.
    in_menu: bool,
    vehicle: vehicle::Menu,
    settings: settings::Menu,
    top: Option<TopLine>,
    message: Option<Message>,
    rest: Rest,
    drawn: Rhythm,
    test: Test,
    language: Unsaved,
    language_saved: Option<Instant>,
    brightness: Unsaved,
    /// The own network was closed. The home network needs a restart, which waits for the end of the game.
    setup_left: bool,
}

/// The buzzer. It works without the picture, and with a desk that is busy.
#[derive(Debug, Clone, Copy)]
pub struct Sounder {
    player: Player,
    faults: FaultWatch,
    looks: Rhythm,
    now: Option<Tone>,
}

impl Default for Sounder {
    fn default() -> Self {
        Self {
            player: Player::default(),
            faults: FaultWatch::default(),
            looks: Rhythm::new(REFRESH),
            now: None,
        }
    }
}

const REFRESH: Duration = millis(33);

impl Sounder {
    pub fn poll<P: Platform>(&mut self, desk: &mut Desk<P>) {
        let now = desk.now();
        if self.looks.due(now) {
            let faults = fault_kinds(&desk.state(), &desk.config);
            if self.faults.update(faults, now) {
                self.player.play(Tune::Fault, now);
            }
        }
        let on = |slot| desk.telemetry.lamp(slot).is_some_and(|lamp| lamp.on);
        let safety = Safety {
            shp: on(0),
            ca: on(1),
        };
        let volume = desk.config.volume;
        let pitch = self.player.pitch(now, safety);
        let tone = pitch.map(|hz| Tone { hz, volume });
        if tone != self.now {
            self.now = tone;
            desk.platform.tone(tone);
        }
    }
}

impl Screen {
    /// Nothing without memory for the picture.
    pub fn new<P: Platform>(desk: &mut Desk<P>) -> Option<Self> {
        let mut screen = Self {
            canvas: Canvas::new()?,
            tiles: ChangedTiles::default(),
            sending: false,
            page: Page::default(),
            in_menu: false,
            vehicle: vehicle::Menu::default(),
            settings: settings::Menu::default(),
            top: None,
            message: None,
            rest: Rest {
                used: desk.now(),
                dark: false,
                buttons: Buttons::empty(),
                axes: Axes::default(),
            },
            drawn: Rhythm::new(REFRESH),
            test: Test::Off,
            language: Unsaved::default(),
            language_saved: None,
            brightness: Unsaved::default(),
            setup_left: false,
        };
        screen.draw_top(desk);
        // No old picture when the light goes on.
        while !screen.flush(&mut desk.platform) {}
        desk.platform.screen_light(desk.config.brightness);
        Some(screen)
    }

    /// What is written on the screen, for the tests.
    pub const fn canvas(&mut self) -> &mut Canvas {
        &mut self.canvas
    }

    /// Show a picture that makes cable faults visible, for a minute or until a knob is used.
    pub const fn show_test_picture(&mut self) {
        self.test = Test::Wanted;
    }

    /// Sends the parts that changed, in the background. True when the panel shows the whole picture.
    fn flush(&mut self, platform: &mut impl Platform) -> bool {
        let Some(part) = platform.picture_part() else {
            return false;
        };
        if !self.sending {
            self.tiles.scan(self.canvas.pixels());
        }
        let area = self.tiles.next(self.canvas.pixels(), part);
        self.sending = area.is_some();
        if let Some(area) = area {
            platform.send_part(area);
        }
        !self.sending
    }

    pub fn poll<P: Platform>(&mut self, desk: &mut Desk<P>, sounder: &mut Sounder) {
        if self.setup_left && !desk.game_runs() {
            self.setup_left = false;
            desk.restart_soon(crate::desk::Start::Firmware);
        }
        // The picture must not change while it is on its way: everything that draws comes after this line.
        if !self.flush(&mut desk.platform) {
            return;
        }
        let now = desk.now();
        self.take_language(desk, now);
        if self.brightness.due(now, seconds(5)) {
            desk.save();
        }
        if let Some(text) = desk.telemetry.take_notice() {
            self.message = Some(Message { text, since: now });
        }
        if self.tests(desk, now) {
            return;
        }
        let action = desk.shared(|shared| shared.take_knob(now));
        if let Some(action) = action {
            self.rest.used = now;
            // The first use of the knob only lights the screen.
            if !self.rest.dark {
                self.act(desk, sounder, action, now);
            }
        }
        if !self.drawn.due(now) {
            return;
        }
        let state = desk.state();
        self.rest.notice(&state, desk.game_runs(), now);
        self.set_light(desk, now);
        self.draw_top(desk);
        match self.page {
            Page::Home => self.draw_home(desk, &state),
            Page::Vehicle => self.draw_vehicle(desk),
            Page::Status => self.draw_status(desk, &state),
            Page::Levers => self.draw_levers(desk, &state),
            Page::Buttons => self.draw_buttons(desk, &state),
            Page::Settings => self.draw_settings(desk, sounder),
        }
    }

    fn set_light<P: Platform>(&mut self, desk: &mut Desk<P>, now: Instant) {
        let dark = since(now, self.rest.used) > Rest::AFTER;
        if dark != self.rest.dark {
            self.rest.dark = dark;
            let light = if dark {
                Percent::ZERO
            } else {
                desk.config.brightness
            };
            desk.platform.screen_light(light);
        }
    }

    fn take_language<P: Platform>(&mut self, desk: &mut Desk<P>, now: Instant) {
        const WAIT: Duration = seconds(60);
        if let Some(language) = desk.telemetry.take_language()
            && language != desk.config.language
        {
            desk.config.language = language;
            // The first change is saved at once, the next ones at most once a minute.
            self.language = Unsaved(Some(self.language_saved.unwrap_or(now)));
        }
        let first = self.language.0.is_some() && self.language_saved.is_none();
        if first || self.language.due(now, WAIT) {
            self.language = Unsaved::default();
            self.language_saved = Some(now);
            desk.save();
        }
    }

    /// True while the test picture is shown.
    fn tests<P: Platform>(&mut self, desk: &mut Desk<P>, now: Instant) -> bool {
        const LENGTH: Duration = seconds(60);
        let used = |desk: &Desk<P>| desk.shared(|shared| shared.take_knob(now)).is_some();
        match self.test {
            Test::Off => return false,
            Test::Wanted => {
                self.rest.used = now;
                self.set_light(desk, now);
                while used(desk) {}
                self.draw_test_picture(desk.config.language);
                self.test = Test::Shown(now);
                return true;
            }
            // The first use of a knob only ends the picture.
            Test::Shown(began) if since(now, began) < LENGTH && !used(desk) => return true,
            Test::Shown(_) => {}
        }
        self.test = Test::Off;
        self.top = None;
        false
    }

    fn act<P: Platform>(
        &mut self,
        desk: &mut Desk<P>,
        sounder: &mut Sounder,
        action: KnobAction,
        now: Instant,
    ) {
        if let KnobAction::PushedAndTurned(steps) = action {
            let level = change_brightness(desk, steps);
            self.brightness = Unsaved(Some(now));
            let text = desk.say("Jasność ekranu", "Screen brightness");
            self.message = Some(Message {
                text: glyphs(&alloc::format!("{text} {level}%")),
                since: now,
            });
            return;
        }
        if self.in_menu {
            match self.page {
                Page::Vehicle => self.use_vehicle(desk, action),
                Page::Settings => self.use_settings(desk, sounder, action, now),
                Page::Home | Page::Status | Page::Levers | Page::Buttons => self.in_menu = false,
            }
            return;
        }
        match action {
            KnobAction::Turned(steps) => self.page = self.page.turned(steps),
            KnobAction::Held => self.page = Page::Home,
            KnobAction::Pressed => {
                let controls = desk.telemetry.controls().next().is_some();
                if self.page == Page::Home {
                    self.page = Page::Vehicle;
                }
                self.in_menu = match self.page {
                    Page::Settings => true,
                    Page::Vehicle => controls,
                    Page::Home | Page::Status | Page::Levers | Page::Buttons => false,
                };
            }
            KnobAction::PushedAndTurned(_) => {}
        }
    }

    /// The line on top: the page, or what is more important now. The rest of the screen stays live.
    fn draw_top<P: Platform>(&mut self, desk: &Desk<P>) {
        const SHOW: Duration = seconds(2);
        let now = desk.now();
        let old = |message: &Message| since(now, message.since) > SHOW;
        if self.message.as_ref().is_some_and(old) {
            self.message = None;
        }
        // Each warning takes its turn with the title of the page. Cab indications stay on the monitor: this line is for the
        // desk itself. The first page has a card for them.
        let warnings = if self.page == Page::Home {
            Vec::new()
        } else {
            warnings::lines(desk, &desk.state())
        };
        let turn = now.as_ticks() / SHOW.as_ticks() % (warnings.len() as u64 + 1);
        let turn = usize::try_from(turn).unwrap_or(0);
        let warning = turn.checked_sub(1).and_then(|turn| warnings.get(turn));
        let (text, look) = if let Some(message) = &self.message {
            (message.text.clone(), TopLook::Notice)
        } else if let Some(warning) = warning {
            (glyphs(warning), TopLook::Warning)
        } else {
            let vehicle = desk.telemetry.vehicle(now);
            let vehicle = vehicle.filter(|name| self.page == Page::Home && !name.is_empty());
            let title = vehicle.map_or_else(
                || glyphs(self.page.title(desk.config.language)),
                |name| name.iter().copied().collect(),
            );
            (title, TopLook::Title)
        };
        let line = TopLine {
            text,
            look,
            page: self.page,
            in_menu: self.in_menu,
            signs: Signs {
                link: desk.links().any(),
                wifi: desk.home_address().is_some(),
            },
            theme: desk.config.theme,
        };
        if self.top.as_ref() == Some(&line) {
            return;
        }
        self.canvas.use_theme(line.theme);
        self.canvas.rail(line.page, line.in_menu);
        let ui = &mut self.canvas;
        let look = ui.look();
        ui.fill(area(RAIL, 0, W - RAIL, TOP), look.paper);
        let (icon, back, ink) = match line.look {
            TopLook::Title => {
                ui.title(&line.text, line.signs);
                self.top = Some(line);
                return;
            }
            TopLook::Notice => (&LIGHT_24, look.focus, look.ink),
            TopLook::Warning => (&ALERT_24, look.danger, look.on_danger),
        };
        ui.round(area(LEFT, 6, WIDE, 38), RADIUS, back);
        ui.draw(icon, LEFT + 10, 13, ink);
        ui.glyphs(&line.text, &label(LEFT + 42, 26, WIDE - 52, Size::S19, ink));
        self.top = Some(line);
    }

    /// Colours in a known order, a line along each edge, and fine patterns that show cable faults.
    fn draw_test_picture(&mut self, language: Language) {
        const BARS: i32 = 120;
        const MIDDLE: i32 = 210;
        const RED: Color = Color::rgb(0xFF_0000);
        const GREEN: Color = Color::rgb(0x00_FF00);
        const BLUE: Color = Color::rgb(0x00_00FF);
        let names = match language {
            Language::Polish => ["CZERWONY", "ZIELONY", "NIEBIESKI", "BIAŁY"],
            Language::English => ["RED", "GREEN", "BLUE", "WHITE"],
        };
        let ui = &mut self.canvas;
        ui.fill(area(0, 0, W, H), BLACK);
        let colors = [RED, GREEN, BLUE, WHITE];
        for ((x, name), color) in (0..).step_by(120).zip(names).zip(colors) {
            ui.fill(area(x, 0, 120, BARS), color);
            let ink = if color == BLUE { WHITE } else { BLACK };
            ui.text(name, &label(x, BARS / 2, 120, Size::S19, ink).middle());
        }
        for x in 0..W {
            let grey = (x * 255 / (W - 1)).cast_unsigned();
            let color = Color::rgb(grey << 16 | grey << 8 | grey);
            ui.fill(area(x, BARS, 1, MIDDLE - BARS), color);
        }
        for y in MIDDLE..H {
            for x in 0..W {
                let dot = if x < W / 2 { x + y } else { x };
                if dot % 2 == 1 {
                    ui.dot(x, y, WHITE);
                }
            }
        }
        for edge in [
            area(0, 0, W, 1),
            area(0, H - 1, W, 1),
            area(0, 0, 1, H),
            area(W - 1, 0, 1, H),
        ] {
            ui.fill(edge, ui.look().warning);
        }
    }

    // ---- Parts that several pages have

    /// How to leave a page without a menu.
    fn navigation<P: Platform>(&mut self, desk: &Desk<P>) {
        let turn = Action::turn(desk.say("Zmień stronę", "Change page"));
        let hold = Action::hold(desk.say("Główna", "Home"));
        self.canvas.actions(&[turn, hold], None);
    }

    /// How a phone reaches the own network of the desk.
    fn draw_setup<P: Platform>(&mut self, desk: &Desk<P>, y: i32) {
        let Some(password) = desk.setup_password() else {
            return;
        };
        let address: String = alloc::format!("{}", crate::network::SETUP_ADDRESS);
        let title = desk.say("Ustaw Wi-Fi telefonem", "Set up Wi-Fi by phone");
        let ui = &mut self.canvas;
        let look = ui.look();
        ui.text(title, &label(LEFT, y, WIDE, Size::S19, look.live));
        let name = label(LEFT, y + 29, WIDE, Size::S22, look.ink);
        ui.text(crate::network::SETUP_NAME, &name);
        for (y, name, value) in [
            (y + 58, desk.say("Hasło", "Password"), password),
            (y + 87, desk.say("Adres", "Address"), address.as_str()),
        ] {
            ui.text(name, &label(LEFT, y, 120, Size::S19, look.secondary));
            ui.text(
                value,
                &label(LEFT + 126, y, WIDE - 126, Size::S19, look.ink),
            );
        }
    }
}

const _: () = assert!(W as usize == WIDTH && H as usize == HEIGHT);

/// Never so dark that nobody finds the way back. Returns the new one.
fn change_brightness<P: Platform>(desk: &mut Desk<P>, steps: i32) -> u8 {
    let level = i32::from(desk.config.brightness.get()) + steps * 5;
    let level = u8::try_from(level.clamp(5, 100)).unwrap_or(100);
    desk.config.brightness = Percent::new(level).unwrap_or(Percent::FULL);
    desk.platform.screen_light(desk.config.brightness);
    level
}

/// The emergency brake as the driver has to hear of it.
fn no_emergency_brake<P: Platform>(desk: &Desk<P>, state: &InputState) -> bool {
    emergency_lost(state, &desk.config, Searching::Fails)
}
