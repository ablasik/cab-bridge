//! Diagnostics and settings on the 3.5 inch screen of the modular desk. Runs on core 0.

use crate::alerts::{Searching, emergency_lost, fault_kinds};
use crate::assets::{ALERT_24, LIGHT_24, NIGHT};
use crate::buttons::Buttons;
use crate::config::Language;
use crate::desk::Desk;
use crate::drawing::{
    ACCENT, Area, BLACK, BORDER, Canvas, Color, DANGER, FOCUS, INK, PAPER, QUIET, SECONDARY,
    SURFACE, Size, WARNING, WHITE, area, label,
};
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

mod readings;
mod settings;
mod vehicle;
mod warnings;

pub use readings::percent;
pub use vehicle::{VehicleRow, VehicleRows};

/// Below the line on top, and the line at the bottom.
const TOP: i32 = 62;
const FOOT: i32 = 282;
const W: i32 = 480;
const H: i32 = 320;
/// Distance of the lines of a page.
const ROW: i32 = 43;
/// A card of a list, and how far it is to the next one.
const CARD: i32 = 46;
const STEP: i32 = CARD + 6;
/// Between the first card and the line on top, and below the last one.
const EDGE: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Vehicle,
    Status,
    Levers,
    Buttons,
    Settings,
}

impl Page {
    const ALL: [Self; 5] = [
        Self::Vehicle,
        Self::Status,
        Self::Levers,
        Self::Buttons,
        Self::Settings,
    ];

    const fn title(self, language: Language) -> &'static str {
        let [polish, english] = match self {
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

    /// `steps` further, but not past the ends.
    fn turned(self, steps: i32) -> Self {
        let here = Self::ALL.iter().position(|page| *page == self);
        let to = moved(here.unwrap_or(0), steps, Self::ALL.len());
        Self::ALL.get(to).copied().unwrap_or(self)
    }
}

/// A place in a list of `count`, `steps` further.
fn moved(from: usize, steps: i32, count: usize) -> usize {
    let steps = isize::try_from(steps).unwrap_or(0);
    from.saturating_add_signed(steps)
        .min(count.saturating_sub(1))
}

/// A part of a list on the screen: the chosen card stands in the middle, as far as the ends of the list allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Scrolled {
    /// How far the list is moved up.
    by: i32,
    count: usize,
}

impl Scrolled {
    const ROOM: i32 = FOOT - TOP;

    fn new(chosen: usize, count: usize) -> Self {
        let step = |n: usize| i32::try_from(n).unwrap_or(0) * STEP;
        let most = (Self::long(count) - Self::ROOM).max(0);
        let by = (EDGE + step(chosen) + CARD / 2 - Self::ROOM / 2).clamp(0, most);
        Self { by, count }
    }

    fn long(count: usize) -> i32 {
        i32::try_from(count).unwrap_or(0) * STEP - (STEP - CARD) + 2 * EDGE
    }

    /// The upper edge of a card on the screen, None when nothing of it can be seen.
    fn top(self, row: usize) -> Option<i32> {
        let y = TOP + EDGE + i32::try_from(row).unwrap_or(0) * STEP - self.by;
        (y + CARD > TOP && y < FOOT).then_some(y)
    }
}

fn row_y(row: usize) -> i32 {
    i32::try_from(row).unwrap_or(0) * ROW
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TopLook {
    Title(Page),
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
    /// The own network was closed: the home network needs a restart, which waits for the end of the game.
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

    /// Show a picture that makes faults of the cable visible, for a minute or until a knob is used.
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
                Page::Status | Page::Levers | Page::Buttons => self.in_menu = false,
            }
            return;
        }
        match action {
            KnobAction::Turned(steps) => self.page = self.page.turned(steps),
            KnobAction::Held => self.page = Page::Vehicle,
            KnobAction::Pressed => {
                let controls = desk.telemetry.controls().next().is_some();
                self.in_menu = match self.page {
                    Page::Settings => true,
                    Page::Vehicle => controls,
                    Page::Status | Page::Levers | Page::Buttons => false,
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
        // desk itself.
        let warnings = warnings::all(desk, &desk.state());
        let turn = now.as_ticks() / SHOW.as_ticks() % (warnings.len() as u64 + 1);
        let turn = usize::try_from(turn).unwrap_or(0);
        let warning = turn.checked_sub(1).and_then(|turn| warnings.get(turn));
        let line = if let Some(message) = &self.message {
            TopLine {
                text: message.text.clone(),
                look: TopLook::Notice,
            }
        } else if let Some(warning) = warning {
            TopLine {
                text: glyphs(warning),
                look: TopLook::Warning,
            }
        } else {
            TopLine {
                text: glyphs(self.page.title(desk.config.language)),
                look: TopLook::Title(self.page),
            }
        };
        if self.top.as_ref() == Some(&line) {
            return;
        }
        let ui = &mut self.canvas;
        ui.fill(area(0, 0, W, TOP), PAPER);
        let (icon, color, ink) = match line.look {
            TopLook::Title(page) => {
                ui.picture(&NIGHT, 0, 0);
                ui.glyphs(&line.text, &label(18, 23, 222, Size::S26, INK));
                for (x, other) in (19..).step_by(22).zip(Page::ALL) {
                    let color = if other == page { ACCENT } else { QUIET };
                    ui.round(area(x, 46, 16, 4), 2, color);
                }
                self.top = Some(line);
                return;
            }
            TopLook::Notice => (&LIGHT_24, ACCENT, INK),
            TopLook::Warning => (&ALERT_24, DANGER, DANGER),
        };
        ui.draw(icon, 16, 18, color);
        ui.glyphs(&line.text, &label(52, 30, 416, Size::S19, ink));
        ui.fill(area(0, 60, W, 2), color);
        self.top = Some(line);
    }

    /// Colours in a known order, a line along each edge, and fine patterns that show errors on the cable.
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
            ui.fill(edge, WARNING);
        }
    }

    // ---- Parts that several pages have

    fn clear_body(&mut self) {
        self.canvas.fill(area(0, TOP, W, H - TOP), PAPER);
    }

    fn footer(&mut self, hint: &str, color: Color) {
        self.canvas.fill(FOOTER, SURFACE);
        let line = label(18, 301, 444, Size::S16, color);
        self.canvas.text(hint, &line);
    }

    fn actions(&mut self, first: Action<'_>, second: Action<'_>, place: Option<PlaceInList>) {
        let ui = &mut self.canvas;
        ui.fill(FOOTER, SURFACE);
        ui.draw(first.icon, 15, 291, ACCENT);
        ui.text(first.text, &label(43, 301, 142, Size::S16, INK));
        ui.draw(second.icon, 192, 291, ACCENT);
        ui.text(second.text, &label(220, 301, 166, Size::S16, INK));
        if let Some(PlaceInList { at, count }) = place {
            let text = alloc::format!("{} / {count}", at + 1);
            ui.text(&text, &label(386, 301, 76, Size::S16, SECONDARY).right());
        }
    }

    /// How to leave a page without a menu.
    fn navigation<P: Platform>(&mut self, desk: &Desk<P>) {
        let turn = Action::turn(desk.say("Zmień stronę", "Change page"));
        let hold = Action::hold(desk.say("Funkcje", "Controls"));
        self.actions(turn, hold, None);
    }

    /// A card of a list. The one the knob is on has an edge.
    fn card(&mut self, y: i32, chosen: bool) {
        let ui = &mut self.canvas;
        if chosen {
            ui.round(area(10, y, 456, CARD), 9, ACCENT);
            ui.round(area(12, y + 2, 452, CARD - 4), 7, FOCUS);
        } else {
            ui.round(area(10, y, 456, CARD), 9, SURFACE);
        }
    }

    /// Where the part on the screen lies in a list that is longer.
    fn scroll_thumb(&mut self, list: Scrolled) {
        const TRACK: i32 = Scrolled::ROOM - 2 * EDGE;
        let long = Scrolled::long(list.count);
        if long <= Scrolled::ROOM {
            return;
        }
        let of = |length: i32| TRACK * length / long;
        let ui = &mut self.canvas;
        ui.fill(area(472, TOP + EDGE, 4, TRACK), BORDER);
        ui.fill(
            area(472, TOP + EDGE + of(list.by), 4, of(Scrolled::ROOM)),
            SECONDARY,
        );
    }

    /// How a phone reaches the own network of the desk.
    fn draw_setup<P: Platform>(&mut self, desk: &Desk<P>, y: i32) {
        let Some(password) = desk.setup_password() else {
            return;
        };
        let address: String = alloc::format!("{}", crate::network::SETUP_ADDRESS);
        let title = desk.say("Ustaw Wi-Fi telefonem", "Set up Wi-Fi by phone");
        let ui = &mut self.canvas;
        ui.text(title, &label(22, y, 440, Size::S19, ACCENT));
        let name = label(22, y + 29, 430, Size::S22, INK);
        ui.text(crate::network::SETUP_NAME, &name);
        for (y, name, value) in [
            (y + 58, desk.say("Hasło", "Password"), password),
            (y + 87, desk.say("Adres", "Address"), address.as_str()),
        ] {
            ui.text(name, &label(22, y, 140, Size::S19, SECONDARY));
            ui.text(value, &label(162, y, 290, Size::S19, INK));
        }
    }
}

const FOOTER: Area = area(0, FOOT, W, H - FOOT);
const _: () = assert!(W as usize == WIDTH && H as usize == HEIGHT);

#[derive(Debug, Clone, Copy)]
struct PlaceInList {
    at: usize,
    count: usize,
}

/// What a use of the knob does here.
#[derive(Clone, Copy)]
struct Action<'a> {
    icon: &'static crate::drawing::Mask,
    text: &'a str,
}

impl<'a> Action<'a> {
    const fn turn(text: &'a str) -> Self {
        let icon = &crate::assets::TURN_20;
        Self { icon, text }
    }

    const fn press(text: &'a str) -> Self {
        let icon = &crate::assets::PRESS_20;
        Self { icon, text }
    }

    const fn hold(text: &'a str) -> Self {
        let icon = &crate::assets::HOLD_20;
        Self { icon, text }
    }
}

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
