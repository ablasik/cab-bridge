//! Settings on the screen, for a desk without a phone or a computer beside it.

use super::parts::{Action, End, Focus, PlaceInList, Row, Scrolled, is_seen};
use super::{CARD, FOOT, GAP, LEFT, Screen, Sounder, TOP, WIDE, moved};
use crate::assets::{
    ADJUST_24, GAMEPAD_24, GLOBE_24, LEVER_24, LEVER0, LEVER0_DAY, LEVER1, LEVER1_DAY, LEVER2,
    LEVER2_DAY, LIGHT_24, MODULE_24, POWER_24, SOUND_24, THEME_24, TURN_24, WIFI_24,
};
use crate::config::{Config, LEVERS, Language, Theme};
use crate::desk::{CalibrationError, Desk, Start};
use crate::drawing::{Mask, Size, area, label};
use crate::feels::Feel;
use crate::lever::{CalPoint, LeverConfig, LeverKind, Source};
use crate::module::{ModuleId, ModuleSet, Place, Side};
use crate::platform::Platform;
use crate::shared::KnobAction;
use crate::sound::Tune;
use crate::text::{Glyphs, glyphs};
use crate::time::Instant;
use crate::units::Percent;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// A line of the settings. The first four exist once per lever, and stand together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Calibrate(usize),
    Module(usize),
    Kind(usize),
    Feel(usize),
    Direction,
    Language,
    Theme,
    Brightness,
    Volume,
    Lamps,
    Glow,
    Gamepad,
    Wifi,
    Song(Tune),
    Restart,
}

/// What belongs together in the list. The page title names it while the knob is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Lever(usize),
    Screen,
    Sound,
    Buttons,
    Desk,
}

impl Section {
    fn title<P: Platform>(self, desk: &Desk<P>) -> String {
        match self {
            Self::Lever(number) => desk.config.lever_name(number),
            Self::Screen => desk.say("Ekran", "Screen").into(),
            Self::Sound => desk.say("Dźwięk", "Sound").into(),
            Self::Buttons => desk.say("Przyciski", "Buttons").into(),
            Self::Desk => desk.say("Pulpit", "Desk").into(),
        }
    }
}

/// Lines for the levers in use and one more, so another lever can be added.
fn items(config: &Config) -> Vec<Item> {
    let spare = config.levers.iter().position(Option::is_none);
    let mut all = Vec::new();
    for number in 0..LEVERS {
        if config.lever(number).is_some() {
            all.extend([
                Item::Calibrate(number),
                Item::Module(number),
                Item::Kind(number),
                Item::Feel(number),
            ]);
        } else if Some(number) == spare {
            all.push(Item::Module(number));
        }
    }
    all.extend([Item::Language, Item::Theme, Item::Brightness, Item::Volume]);
    all.extend(Tune::SONGS.map(Item::Song));
    all.extend([
        Item::Direction,
        Item::Lamps,
        Item::Glow,
        Item::Wifi,
        Item::Gamepad,
        Item::Restart,
    ]);
    all
}

impl Item {
    const fn section(self) -> Section {
        match self {
            Self::Calibrate(number)
            | Self::Module(number)
            | Self::Kind(number)
            | Self::Feel(number) => Section::Lever(number),
            Self::Language | Self::Theme | Self::Brightness => Section::Screen,
            Self::Volume | Self::Song(_) => Section::Sound,
            Self::Direction | Self::Lamps | Self::Glow => Section::Buttons,
            Self::Wifi | Self::Gamepad | Self::Restart => Section::Desk,
        }
    }

    const fn icon(self) -> &'static Mask {
        match self {
            Self::Calibrate(_) | Self::Kind(_) => &LEVER_24,
            Self::Module(_) => &MODULE_24,
            Self::Feel(_) => &ADJUST_24,
            Self::Direction => &TURN_24,
            Self::Language => &GLOBE_24,
            Self::Gamepad => &GAMEPAD_24,
            Self::Theme => &THEME_24,
            Self::Brightness | Self::Lamps | Self::Glow => &LIGHT_24,
            Self::Volume | Self::Song(_) => &SOUND_24,
            Self::Wifi => &WIFI_24,
            Self::Restart => &POWER_24,
        }
    }

    /// It moves or stops a lever, or starts the desk again.
    const fn needs_stop(self) -> bool {
        match self {
            Self::Calibrate(_)
            | Self::Module(_)
            | Self::Kind(_)
            | Self::Feel(_)
            | Self::Direction
            | Self::Gamepad
            | Self::Wifi
            | Self::Restart => true,
            Self::Language
            | Self::Theme
            | Self::Brightness
            | Self::Volume
            | Self::Lamps
            | Self::Glow
            | Self::Song(_) => false,
        }
    }
}

/// The value the knob changes. It counts when the driver presses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    Module(Option<ModuleId>),
    Kind(LeverKind),
    Feel(Option<Feel>),
    /// Brightness and volume, which are heard and seen at once.
    Live,
}

#[derive(Debug, Clone, Copy)]
struct Calibration {
    number: usize,
    step: usize,
    /// The lever as it was, for cancelling.
    before: LeverConfig,
}

#[derive(Debug, Clone, Copy, Default)]
enum Mode {
    #[default]
    Browse,
    Edit(Choice),
    Calibrate(Calibration),
    /// How to enter the home network from a phone.
    Setup,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Menu {
    /// Not its place: the list grows when the desk finds its modules.
    selected: Option<Item>,
    mode: Mode,
    /// In both languages.
    notice: Option<[&'static str; 2]>,
}

const CLOSE_GAME: [&str; 2] = ["Najpierw zamknij grę", "Close the game first"];

/// Both stops come first. Only then can a motor produce its detents.
const POINTS: [CalPoint; 3] = [CalPoint::Low, CalPoint::High, CalPoint::Neutral];

fn steps_of(lever: &LeverConfig) -> usize {
    if lever.needs_neutral_point() { 3 } else { 2 }
}

/// The module that an item sets.
fn module_of(config: &Config, item: Item) -> Option<ModuleId> {
    if let Item::Module(number) = item {
        config.lever(number)?.source.module()
    } else {
        config.direction
    }
}

/// Moves `steps` further in the list: none, those found at the start, and the one that is set.
fn step_module(
    from: Option<ModuleId>,
    steps: i32,
    found: ModuleSet,
    saved: Option<ModuleId>,
) -> Option<ModuleId> {
    let known = |module: &ModuleId| found.has(*module) || saved == Some(*module);
    let modules = ModuleId::ALL.into_iter().filter(known).map(Some);
    let list: Vec<_> = core::iter::once(None).chain(modules).collect();
    let at = list.iter().position(|module| *module == from).unwrap_or(0);
    list.get(moved(at, steps, list.len())).copied().flatten()
}

/// Moves `steps` further among those that fit the lever.
fn step_feel(lever: &LeverConfig, from: Option<Feel>, steps: i32) -> Option<Feel> {
    let feels = Feel::ALL.into_iter().map(Some);
    let list: Vec<_> = core::iter::once(None)
        .chain(feels)
        .filter(|feel| lever.fits(*feel))
        .collect();
    let at = list.iter().position(|feel| *feel == from).unwrap_or(0);
    list.get(moved(at, steps, list.len())).copied().flatten()
}

impl Menu {
    /// The place of the selected line, the first one when there is none.
    fn place(&self, items: &[Item]) -> usize {
        let at = |item: &Item| Some(*item) == self.selected;
        items.iter().position(at).unwrap_or(0)
    }
}

impl Screen {
    fn item(&self, config: &Config) -> Item {
        let items = items(config);
        let item = items.get(self.settings.place(&items));
        item.copied().unwrap_or(Item::Restart)
    }

    pub(super) fn use_settings<P: Platform>(
        &mut self,
        desk: &mut Desk<P>,
        sounder: &mut Sounder,
        action: KnobAction,
        now: Instant,
    ) {
        if let Mode::Calibrate(calibration) = self.settings.mode {
            return self.calibrate(desk, calibration, action);
        }
        self.settings.notice = None;
        let item = self.item(&desk.config);
        match (self.settings.mode, action) {
            (Mode::Setup, KnobAction::Pressed | KnobAction::Held) => {
                self.settings.mode = Mode::Browse;
                self.setup_left = !desk.config.network.name.is_empty();
            }
            (Mode::Browse, KnobAction::Turned(steps)) => {
                let items = items(&desk.config);
                let at = moved(self.settings.place(&items), steps, items.len());
                self.settings.selected = items.get(at).copied();
            }
            (Mode::Browse, KnobAction::Held) => self.in_menu = false,
            (Mode::Edit(choice), KnobAction::Turned(steps)) => {
                let next = turn(desk, sounder, item, choice, steps);
                self.settings.mode = Mode::Edit(next);
            }
            (Mode::Edit(choice), KnobAction::Held) => {
                self.settings.mode = Mode::Browse;
                if choice == Choice::Live {
                    self.settings.notice = (!desk.save()).then_some(NOT_SAVED);
                }
            }
            (Mode::Browse | Mode::Edit(_), KnobAction::Pressed)
                if item.needs_stop() && desk.game_runs() =>
            {
                self.settings.mode = Mode::Browse;
                self.settings.notice = Some(CLOSE_GAME);
            }
            (Mode::Browse, KnobAction::Pressed) => self.open(desk, sounder, item, now),
            (Mode::Edit(choice), KnobAction::Pressed) => {
                self.settings.mode = Mode::Browse;
                self.settings.notice = store(desk, item, choice);
            }
            (_, KnobAction::PushedAndTurned(_)) | (Mode::Setup | Mode::Calibrate(_), _) => {}
        }
    }

    fn open<P: Platform>(
        &mut self,
        desk: &mut Desk<P>,
        sounder: &mut Sounder,
        item: Item,
        now: Instant,
    ) {
        let before = desk.config.clone();
        let config = &mut desk.config;
        let edit = match item {
            Item::Calibrate(number) => {
                let lever = config.lever(number).copied();
                self.settings.mode = lever.map_or(Mode::Browse, |before| {
                    Mode::Calibrate(Calibration {
                        number,
                        step: 0,
                        before,
                    })
                });
                return;
            }
            Item::Module(_) | Item::Direction => Some(Choice::Module(module_of(config, item))),
            Item::Kind(number) => config.lever(number).map(|lever| Choice::Kind(lever.kind)),
            Item::Feel(number) => {
                let lever = config.lever(number);
                lever.map(|lever| Choice::Feel(lever.haptics.feel))
            }
            Item::Brightness | Item::Volume => Some(Choice::Live),
            Item::Song(song) => {
                if sounder.player.playing(song) {
                    sounder.player.stop();
                } else {
                    sounder.player.play(song, now);
                }
                return;
            }
            Item::Wifi => {
                if desk.start_setup() {
                    self.settings.mode = Mode::Setup;
                } else {
                    self.settings.notice =
                        Some(["Ta płytka nie ma Wi-Fi", "No Wi-Fi on this board"]);
                }
                return;
            }
            Item::Restart => return desk.restart_soon(Start::Firmware),
            Item::Language => {
                config.language = match config.language {
                    Language::Polish => Language::English,
                    Language::English => Language::Polish,
                };
                None
            }
            Item::Theme => {
                config.theme = match config.theme {
                    Theme::Dark => Theme::Light,
                    Theme::Light => Theme::Dark,
                };
                None
            }
            Item::Lamps => {
                config.lamps.dim = !config.lamps.dim;
                None
            }
            Item::Glow => {
                config.lamps.glow = !config.lamps.glow;
                None
            }
            Item::Gamepad => {
                config.gamepad = !config.gamepad;
                None
            }
        };
        if let Some(choice) = edit {
            self.settings.mode = Mode::Edit(choice);
        } else if !desk.save_or(before) {
            self.settings.notice = Some(NOT_SAVED);
        } else if item == Item::Gamepad {
            desk.restart_soon(Start::Firmware);
        }
    }

    fn calibrate<P: Platform>(
        &mut self,
        desk: &mut Desk<P>,
        calibration: Calibration,
        action: KnobAction,
    ) {
        let Calibration {
            number,
            step,
            before,
        } = calibration;
        let end = |screen: &mut Self, notice| {
            screen.settings.mode = Mode::Browse;
            screen.settings.notice = notice;
        };
        // Never finish the previous procedure against a different module or force curve.
        let same = desk.config.lever(number).is_some_and(|now| {
            now.kind == before.kind
                && now.source == before.source
                && now.haptics.feel == before.haptics.feel
        });
        if !same {
            let changed = [
                "Ustawienia zmienione. Zacznij od nowa",
                "Settings changed. Start again",
            ];
            return end(self, Some(changed));
        }
        // Every step was stored at once: put the lever back as it was.
        let cancelled = |desk: &mut Desk<P>| desk.store_lever(number, Some(before));
        match action {
            KnobAction::Held => {
                // Refused, the lever still has the steps: hold again.
                if cancelled(desk) {
                    end(self, None);
                } else {
                    self.settings.notice = Some(NOT_SAVED);
                }
                return;
            }
            KnobAction::Pressed if desk.game_runs() => {
                if cancelled(desk) {
                    end(self, Some(CLOSE_GAME));
                } else {
                    self.settings.notice = Some(NOT_SAVED);
                }
                return;
            }
            KnobAction::Pressed => {}
            KnobAction::Turned(_) | KnobAction::PushedAndTurned(_) => return,
        }
        let point = POINTS.get(step).copied().unwrap_or(CalPoint::Neutral);
        self.settings.notice = None;
        match desk.calibrate(number, point) {
            Err(CalibrationError::NeutralAtStop) => {
                self.settings.notice = Some([
                    "Zero zbyt blisko ogranicznika",
                    "Neutral too close to an end stop",
                ]);
            }
            Err(CalibrationError::NotStored) => self.settings.notice = Some(NOT_SAVED),
            Err(_) => {
                let check = ["Sprawdź czujnik i oba końce", "Check sensor and both stops"];
                if cancelled(desk) {
                    end(self, Some(check));
                } else {
                    self.settings.notice = Some(NOT_SAVED);
                }
            }
            Ok(()) if step + 1 == steps_of(&before) => {
                let good = desk
                    .config
                    .lever(number)
                    .is_some_and(LeverConfig::calibrated);
                let notice = if good {
                    ["Kalibracja zapisana", "Calibration saved"]
                } else {
                    ["Sprawdź zakres dźwigni", "Check lever travel"]
                };
                end(self, Some(notice));
            }
            Ok(()) => {
                let step = step + 1;
                self.settings.mode = Mode::Calibrate(Calibration {
                    step,
                    ..calibration
                });
            }
        }
    }

    pub(super) fn draw_settings<P: Platform>(&mut self, desk: &Desk<P>, sounder: &Sounder) {
        self.canvas.clear_body();
        let look = self.canvas.look();
        match self.settings.mode {
            Mode::Calibrate(calibration) => return self.draw_calibration(desk, calibration),
            Mode::Setup => {
                self.draw_setup(desk, 108);
                let hint = desk.say("Wciśnij gałkę, by wrócić", "Press the knob to go back");
                return self.canvas.footer(hint, look.secondary);
            }
            Mode::Browse | Mode::Edit(_) => {}
        }
        let edited = match self.settings.mode {
            Mode::Edit(choice) => Some(choice),
            Mode::Browse | Mode::Calibrate(_) | Mode::Setup => None,
        };
        let place = self.draw_items(desk, sounder, edited);
        let (first, second) = if let Some([polish, english]) = self.settings.notice {
            return self.canvas.footer(desk.say(polish, english), look.warning);
        } else if edited.is_some() {
            (
                Action::turn(desk.say("Zmień", "Change")),
                Action::press(desk.say("Zapisz", "Save")),
            )
        } else if self.in_menu {
            (
                Action::press(desk.say("Wybierz", "Select")),
                Action::hold(desk.say("Wróć", "Back")),
            )
        } else {
            let enter = Action::press(desk.say("Wejdź", "Enter"));
            let turn = Action::turn(desk.say("Zmień stronę", "Change page"));
            return self.canvas.actions(&[enter, turn], None);
        };
        self.canvas.actions(&[first, second], Some(place));
    }

    fn draw_items<P: Platform>(
        &mut self,
        desk: &Desk<P>,
        sounder: &Sounder,
        edited: Option<Choice>,
    ) -> PlaceInList {
        /// The name of a section above its first line.
        const HEADING: i32 = 28;
        let items = items(&desk.config);
        let at = self.settings.place(&items);
        let begins = |row: usize| {
            let before = row.checked_sub(1).and_then(|before| items.get(before));
            let section = items.get(row).map(|item| item.section());
            section.filter(|section| before.is_none_or(|before| before.section() != *section))
        };
        let heights: Vec<i32> = (0..items.len())
            .map(|row| CARD + GAP + if begins(row).is_some() { HEADING } else { 0 })
            .collect();
        let list = Scrolled::new(&heights, at);
        let mut y = list.start();
        // The name of a section stays above its lines, until the next one is near.
        let mut top_section = None;
        self.canvas.between(TOP, FOOT);
        for (row, (item, height)) in items.iter().zip(&heights).enumerate() {
            let top = y + height - CARD - GAP;
            if let Some(section) = begins(row) {
                if y < TOP {
                    top_section = Some(section);
                } else {
                    if y < TOP + HEADING + CARD / 2 {
                        top_section = None;
                    }
                    if y + HEADING <= FOOT {
                        self.heading(y, &section.title(desk));
                    }
                }
            }
            y += height;
            if !is_seen(top, CARD) {
                continue;
            }
            let here = self.in_menu && row == at;
            let choice = edited.filter(|_| here);
            let focus = match (here, choice) {
                (false, _) => Focus::Away,
                (true, None) => Focus::Here,
                (true, Some(_)) => Focus::Editing,
            };
            let [polish, english] = item_title(*item);
            let title: Glyphs<48> = glyphs(desk.say(polish, english));
            let value: Glyphs<48> = glyphs(&item_value(desk, sounder, *item, choice));
            let row = Row {
                icon: item.icon(),
                title: &title,
                value: &value,
                live: false,
                end: item_end(&desk.config, *item),
            };
            self.canvas.row(top, &row, focus);
        }
        if let Some(section) = top_section {
            let paper = self.canvas.look().paper;
            self.canvas.fill(area(LEFT, TOP, WIDE, HEADING), paper);
            self.heading(TOP, &section.title(desk));
        }
        self.canvas.everywhere();
        self.canvas.scroll_thumb(list);
        PlaceInList {
            at,
            count: items.len(),
        }
    }

    fn heading(&mut self, y: i32, text: &str) {
        let color = self.canvas.look().secondary;
        self.canvas
            .text(text, &label(LEFT + 4, y + 14, WIDE, Size::S16, color));
    }

    fn draw_calibration<P: Platform>(&mut self, desk: &Desk<P>, calibration: Calibration) {
        const PICTURE: usize = 74;
        const TEXT: i32 = LEFT + 186;
        const SPACE: i32 = WIDE - 186;
        let Calibration { number, step, .. } = calibration;
        let Some(lever) = desk.config.lever(number) else {
            return;
        };
        let total = steps_of(&calibration.before);
        let brake = lever.kind == LeverKind::Brake;
        // The released end of a brake is away from the driver, opposite to the braking end of a drive lever.
        let [dark, light] = match (step, brake) {
            (0, false) | (1, true) => [&LEVER0, &LEVER0_DAY],
            (0, true) | (1, false) => [&LEVER2, &LEVER2_DAY],
            _ => [&LEVER1, &LEVER1_DAY],
        };
        let picture = match desk.config.theme {
            Theme::Dark => dark,
            Theme::Light => light,
        };
        let name = desk.config.lever_name(number);
        let title = format!(
            "{name}    {} {}/{total}",
            desk.say("Krok", "Step"),
            step + 1
        );
        let ui = &mut self.canvas;
        let look = ui.look();
        ui.picture(picture, PICTURE, 94);
        ui.text(&title, &label(TEXT, 106, SPACE, Size::S19, look.secondary));
        let width = SPACE / i32::try_from(total).unwrap_or(3);
        for (part, x) in (0..total).zip((TEXT..).step_by(usize::try_from(width).unwrap_or(1))) {
            let color = match part.cmp(&step) {
                core::cmp::Ordering::Less => look.success,
                core::cmp::Ordering::Equal => look.accent,
                core::cmp::Ordering::Greater => look.border,
            };
            ui.round(area(x, 133, width - 5, 6), 3, color);
        }
        let instruction = match (step, brake) {
            (0, _) if lever.cruise_from_stop() => desk.say("Ustaw OFF", "Set OFF"),
            (_, _) if lever.cruise_from_stop() => desk.say("Ustaw maksimum", "Set maximum"),
            (0, true) => desk.say("Zwolnij hamulec do oporu", "Release the brake fully"),
            (_, true) => desk.say("Ustaw hamowanie nagłe", "Apply the emergency brake"),
            (0, false) => desk.say("Hamuj do oporu", "Brake all the way"),
            (1, false) => desk.say("Ustaw pełną jazdę", "Apply full throttle"),
            (_, false) => desk.say("Ustaw położenie neutralne", "Move to neutral"),
        };
        ui.text(instruction, &label(TEXT, 175, SPACE, Size::S26, look.ink));
        let help = if lever.centered_drive() {
            desk.say("Zero z obu ograniczników", "Auto zero from both stops")
        } else if step == 2 {
            desk.say("Ustaw w zatrzasku zera", "Use the neutral detent")
        } else {
            desk.say(
                "Ustaw dźwignię i wciśnij MENU",
                "Move the lever and press MENU",
            )
        };
        let notice = self.settings.notice;
        let color = if notice.is_some() {
            look.warning
        } else {
            look.secondary
        };
        let help = notice.map_or(help, |[polish, english]| desk.say(polish, english));
        ui.text(help, &label(TEXT, 214, SPACE, Size::S19, color));
        let store = Action::press(desk.say("Zapisz punkt", "Store point"));
        let cancel = Action::hold(desk.say("Anuluj", "Cancel"));
        self.canvas.actions(&[store, cancel], None);
    }
}

/// The value `steps` further on.
fn turn<P: Platform>(
    desk: &mut Desk<P>,
    sounder: &mut Sounder,
    item: Item,
    choice: Choice,
    steps: i32,
) -> Choice {
    let now = desk.now();
    match (choice, item) {
        (Choice::Live, Item::Volume) => {
            let volume = i32::from(desk.config.volume.get()) + steps * 10;
            let volume = u8::try_from(volume.clamp(0, 100)).unwrap_or(0);
            desk.config.volume = Percent::new(volume).unwrap_or(Percent::ZERO);
            sounder.player.play(Tune::Sample, now);
            Choice::Live
        }
        (Choice::Live, _) => {
            super::change_brightness(desk, steps);
            Choice::Live
        }
        (Choice::Kind(kind), _) => Choice::Kind(match kind {
            _ if steps % 2 == 0 => kind,
            LeverKind::Drive => LeverKind::Brake,
            LeverKind::Brake => LeverKind::Drive,
        }),
        (Choice::Feel(feel), Item::Feel(number)) => {
            let lever = desk.config.lever(number);
            Choice::Feel(lever.and_then(|lever| step_feel(lever, feel, steps)))
        }
        (Choice::Feel(_), _) => choice,
        (Choice::Module(module), _) => {
            let saved = module_of(&desk.config, item);
            let found = desk.state().modules;
            Choice::Module(step_module(module, steps, found, saved))
        }
    }
}

/// The flash refused it, and everything is as it was.
const NOT_SAVED: [&str; 2] = ["Nie zapisano, spróbuj ponownie", "Not saved, try again"];

/// Returns what the driver has to know about it.
fn store<P: Platform>(desk: &mut Desk<P>, item: Item, choice: Choice) -> Option<[&'static str; 2]> {
    match (choice, item) {
        (Choice::Module(module), _) => return store_module(desk, item, module),
        (Choice::Kind(kind), Item::Kind(number)) => {
            let lever = desk.config.lever(number).copied()?;
            if kind != lever.kind {
                let lever = lever.replaced(lever.source, kind);
                let stored = desk.store_lever(number, Some(lever));
                return (!stored).then_some(NOT_SAVED);
            }
        }
        (Choice::Feel(feel), Item::Feel(number)) => {
            let mut lever = desk.config.lever(number).copied()?;
            if feel != lever.haptics.feel {
                lever.change_feel(feel);
                if !desk.store_lever(number, Some(lever)) {
                    return Some(NOT_SAVED);
                }
                let ready = lever.kind == LeverKind::Brake || lever.calibrated();
                return (!ready).then_some(["Skalibruj dźwignię", "Calibrate the lever"]);
            }
        }
        (Choice::Live, _) => return (!desk.save()).then_some(NOT_SAVED),
        (Choice::Kind(_) | Choice::Feel(_), _) => {}
    }
    None
}

/// Another module is another sensor, so its lever has to be calibrated again.
fn store_module<P: Platform>(
    desk: &mut Desk<P>,
    item: Item,
    module: Option<ModuleId>,
) -> Option<[&'static str; 2]> {
    if module == module_of(&desk.config, item) {
        return None;
    }
    let mut next = desk.config.clone();
    if let Item::Module(number) = item {
        next.set_source(number, module.map(Source::Module));
    } else {
        next.direction = module;
    }
    next.assigned = true;
    if next.problem().is_some() {
        return Some(["Ten moduł jest zajęty", "That module is in use"]);
    }
    let before = core::mem::replace(&mut desk.config, next);
    if !desk.save_or(before) {
        return Some(NOT_SAVED);
    }
    desk.restart_soon(Start::Firmware);
    None
}

/// Side and number on the module's DIP switch, counted from the control module.
fn module_name<P: Platform>(desk: &Desk<P>, module: Option<ModuleId>) -> String {
    let Some(module) = module else {
        return desk.say("brak", "none").into();
    };
    let side = match module.side {
        Side::Left => desk.say("lewy", "left"),
        Side::Right => desk.say("prawy", "right"),
    };
    let number = match module.place {
        Place::First => 1,
        Place::Second => 2,
    };
    format!("{side} {number}")
}

fn kind_text<P: Platform>(desk: &Desk<P>, number: usize, choice: Option<Choice>) -> &'static str {
    let lever = desk.config.lever(number);
    let kind = if let Some(Choice::Kind(kind)) = choice {
        Some(kind)
    } else {
        lever.map(|lever| lever.kind)
    };
    if kind == Some(LeverKind::Brake) {
        desk.say("hamulec", "brake")
    } else if lever.is_some_and(LeverConfig::cruise_from_stop) {
        desk.say("tempomat", "cruise")
    } else {
        desk.say("jazda", "drive")
    }
}

fn feel_text<P: Platform>(desk: &Desk<P>, number: usize, choice: Option<Choice>) -> &'static str {
    let feel = if let Some(Choice::Feel(feel)) = choice {
        feel
    } else {
        let lever = desk.config.lever(number);
        lever.and_then(|lever| lever.haptics.feel)
    };
    feel.map_or_else(
        || desk.say("bez siły", "none"),
        |feel| desk.say(feel.table().polish, feel.table().english),
    )
}

/// The name of a line in both languages.
const fn item_title(item: Item) -> [&'static str; 2] {
    match item {
        Item::Calibrate(_) => ["Kalibracja", "Calibration"],
        Item::Module(_) => ["Moduł", "Module"],
        Item::Kind(_) => ["Typ", "Type"],
        Item::Feel(_) => ["Siła", "Force"],
        Item::Direction => ["Kierunek", "Direction"],
        // Found in both languages.
        Item::Language => ["Język / Language"; 2],
        Item::Theme => ["Motyw", "Theme"],
        Item::Brightness => ["Jasność", "Brightness"],
        Item::Volume => ["Głośność", "Volume"],
        Item::Lamps => ["Lampki", "Lamps"],
        Item::Glow => ["Nocna poświata", "Night glow"],
        Item::Gamepad => ["Gamepad USB", "USB gamepad"],
        Item::Wifi => ["Ustaw Wi-Fi", "Set up Wi-Fi"],
        Item::Song(song) => [song.name(); 2],
        Item::Restart => ["Uruchom ponownie", "Restart"],
    }
}

fn item_end(config: &Config, item: Item) -> End {
    match item {
        Item::Calibrate(_) | Item::Wifi => End::Arrow,
        Item::Glow => End::Switch(config.lamps.glow),
        Item::Gamepad => End::Switch(config.gamepad),
        Item::Module(_)
        | Item::Kind(_)
        | Item::Feel(_)
        | Item::Direction
        | Item::Language
        | Item::Theme
        | Item::Brightness
        | Item::Volume
        | Item::Lamps
        | Item::Song(_)
        | Item::Restart => End::Nothing,
    }
}

fn item_value<P: Platform>(
    desk: &Desk<P>,
    sounder: &Sounder,
    item: Item,
    choice: Option<Choice>,
) -> String {
    let config = &desk.config;
    let percent = |value: Percent| format!("{}%", value.get());
    let value = match item {
        Item::Calibrate(number) => {
            if config.lever(number).is_some_and(LeverConfig::calibrated) {
                desk.say("gotowa", "done")
            } else {
                desk.say("potrzebna", "needed")
            }
        }
        Item::Module(_) | Item::Direction => {
            let module = if let Some(Choice::Module(module)) = choice {
                module
            } else {
                module_of(config, item)
            };
            return module_name(desk, module);
        }
        Item::Kind(number) => kind_text(desk, number, choice),
        Item::Feel(number) => feel_text(desk, number, choice),
        Item::Language => desk.say("polski", "English"),
        Item::Theme => match config.theme {
            Theme::Dark => desk.say("ciemny", "dark"),
            Theme::Light => desk.say("jasny", "light"),
        },
        Item::Brightness => return percent(config.brightness),
        Item::Volume if config.volume == Percent::ZERO => desk.say("cisza", "silent"),
        Item::Volume => return percent(config.volume),
        Item::Lamps if config.lamps.dim => desk.say("ciemne", "dim"),
        Item::Lamps => desk.say("jasne", "bright"),
        Item::Song(song) if sounder.player.playing(song) => desk.say("zatrzymaj", "stop"),
        Item::Song(_) => desk.say("zagraj", "play"),
        Item::Glow | Item::Gamepad | Item::Wifi | Item::Restart => "",
    };
    value.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Layout;

    /// A new desk finds its modules while somebody already reads the list.
    #[test]
    fn the_selected_line_stays_when_the_list_grows() {
        let mut config = Config::new(Layout::Platform);
        let menu = Menu {
            selected: Some(Item::Volume),
            ..Menu::default()
        };
        let before = menu.place(&items(&config));
        config.assign_modules(ModuleSet::all());
        let lines = items(&config);
        assert_ne!(menu.place(&lines), before);
        assert_eq!(lines[menu.place(&lines)], Item::Volume);
    }
}
