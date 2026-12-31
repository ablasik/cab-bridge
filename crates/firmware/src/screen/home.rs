//! The first page: whether the desk is ready, where its levers stand, and what it is connected to.

use super::parts::{Action, Signs};
use super::readings::{Tile, Travel, value_text};
use super::vehicle::waiting;
use super::{EDGE, GAP, LEFT, Page, RADIUS, Screen, TOP, WIDE, warnings};
use crate::assets::{ALERT_24, CAB_24, CHECK_24, LEVER_24, LINK_24};
use crate::config::{Language, Theme, UsedLever};
use crate::desk::Desk;
use crate::drawing::{Area, Canvas, Color, Mask, Size, area, label};
use crate::platform::Platform;
use crate::state::{InputState, LeverStatus};
use crate::telemetry::Waiting;
use crate::text::glyphs;
use crate::time::{Duration, seconds};
use alloc::string::String;
use alloc::vec::Vec;

const STATE: Area = area(LEFT, TOP + EDGE, WIDE, 56);
const LEVERS: Area = area(LEFT, STATE.y + STATE.h + GAP, WIDE, 104);
const TILES: Area = area(LEFT, LEVERS.y + LEVERS.h + GAP, WIDE, 62);
/// Space between cards that sit side by side.
const SPACE: i32 = 8;
/// More levers do not fit side by side. Their own page has them all.
const MOST: usize = 4;

/// Whether the train can go, and if not, why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeState {
    Fault {
        text: String,
        help: &'static str,
    },
    Calibrate,
    Starting,
    /// For `CabBridge` or for the game.
    Waiting,
    Ready,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeLever {
    pub name: String,
    pub value: String,
    /// Nothing without a reading.
    pub travel: Option<Travel>,
    /// Its sensor does not answer.
    pub broken: bool,
}

/// All that the page shows. The app draws its copy of the desk with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    pub language: Language,
    pub theme: Theme,
    pub state: HomeState,
    pub levers: Vec<HomeLever>,
    /// Shown while the state is [`HomeState::Waiting`].
    pub waiting: Waiting,
    /// How `CabBridge` is connected.
    pub link: Option<&'static str>,
    pub game: bool,
}

/// The card on top.
struct Summary<'a> {
    icon: &'static Mask,
    color: Color,
    title: &'a str,
    help: &'a str,
    fault: bool,
}

impl Home {
    fn of<P: Platform>(desk: &Desk<P>, state: &InputState) -> Self {
        let lever = |used: UsedLever<'_>| {
            let status = state.levers.get(used.number).map(|lever| lever.status);
            // A brake without its sensor keeps its last value for the game. Here that would look as if it worked.
            let at = state.axes.get(used.number).copied().flatten();
            let at = at.filter(|_| status == Some(LeverStatus::Ok));
            HomeLever {
                name: desk.config.lever_name(used.number),
                value: value_text(used.lever, at),
                travel: at.map(|at| Travel::of(used.lever, at)),
                broken: matches!(status, Some(LeverStatus::NoSensor | LeverStatus::NoMagnet)),
            }
        };
        Self {
            language: desk.config.language,
            theme: desk.config.theme,
            state: home_state(desk, state),
            levers: desk.config.used().map(lever).collect(),
            waiting: waiting(
                desk.config.language,
                desk.links().any(),
                desk.telemetry.waiting(desk.now()),
            ),
            link: desk.links().name(),
            game: desk.game_runs(),
        }
    }

    /// The whole screen of a desk with this vehicle. Nothing without memory for it.
    pub fn picture(&self, vehicle: &str) -> Option<Canvas> {
        let mut canvas = Canvas::new()?;
        canvas.use_theme(self.theme);
        canvas.rail(Page::Home, false);
        let signs = Signs {
            link: self.link.is_some(),
            wifi: false,
        };
        canvas.title(&glyphs::<38>(vehicle), signs);
        canvas.clear_body();
        self.draw(&mut canvas);
        Some(canvas)
    }

    fn draw(&self, ui: &mut Canvas) {
        self.draw_state(ui);
        self.draw_levers(ui);
        self.draw_links(ui);
        self.draw_actions(ui);
    }

    const fn say(&self, polish: &'static str, english: &'static str) -> &'static str {
        self.language.say(polish, english)
    }

    fn draw_state(&self, ui: &mut Canvas) {
        let look = ui.look();
        let wait = |icon, title, help| Summary {
            icon,
            color: look.secondary,
            title,
            help,
            fault: false,
        };
        let summary = match &self.state {
            HomeState::Fault { text, help } => Summary {
                icon: &ALERT_24,
                color: look.danger,
                title: text,
                help,
                fault: true,
            },
            HomeState::Calibrate => wait(
                &LEVER_24,
                self.say("Skalibruj dźwignie", "Calibrate the levers"),
                warnings::calibration_help(self.language),
            ),
            HomeState::Starting => {
                let title = self.say("Uruchamiam dźwignie", "Starting the levers");
                wait(&LEVER_24, title, "")
            }
            HomeState::Waiting => wait(&LINK_24, &self.waiting.title, &self.waiting.help),
            HomeState::Ready => Summary {
                icon: &CHECK_24,
                color: look.success,
                title: self.say("Gotowy do jazdy", "Ready to drive"),
                help: "",
                fault: false,
            },
        };
        let Area { x, y, w, h } = STATE;
        ui.card(STATE, false);
        if summary.fault {
            ui.round(STATE, RADIUS, look.danger);
            let inside = area(x + 2, y + 2, w - 4, h - 4);
            ui.round(inside, RADIUS - 2, look.surface);
        }
        ui.draw(summary.icon, x + 14, y + 16, summary.color);
        let line = |y, size, color| label(x + 50, y, w - 62, size, color);
        if summary.help.is_empty() {
            ui.text(summary.title, &line(y + h / 2, Size::S22, look.ink));
        } else {
            ui.text(summary.title, &line(y + 19, Size::S19, look.ink));
            ui.text(summary.help, &line(y + 40, Size::S16, look.secondary));
        }
    }

    fn draw_levers(&self, ui: &mut Canvas) {
        let count = i32::try_from(self.levers.len().min(MOST)).unwrap_or(0);
        if count == 0 {
            let look = ui.look();
            ui.card(LEVERS, false);
            let middle = LEVERS.y + LEVERS.h / 2;
            let none = label(LEFT, middle, WIDE, Size::S22, look.secondary).middle();
            return ui.text(self.say("Brak dźwigni", "No levers"), &none);
        }
        let across = (WIDE - (count - 1) * SPACE) / count;
        for (n, lever) in (0..count).zip(&self.levers) {
            let place = Area {
                x: LEFT + n * (across + SPACE),
                w: across,
                ..LEVERS
            };
            lever.draw(ui, place);
        }
    }

    fn draw_links(&self, ui: &mut Canvas) {
        let look = ui.look();
        let good = |fine| if fine { look.success } else { look.secondary };
        let none = self.say("brak", "none");
        let tiles = [
            Tile {
                icon: &LINK_24,
                title: "CabBridge",
                value: self.link.unwrap_or(none),
                color: good(self.link.is_some()),
            },
            Tile {
                icon: &CAB_24,
                title: self.say("Gra", "Game"),
                value: if self.game {
                    self.say("połączona", "connected")
                } else {
                    none
                },
                color: good(self.game),
            },
        ];
        let across = (WIDE - SPACE) / 2;
        for (n, tile) in (0..).zip(&tiles) {
            let place = Area {
                x: LEFT + n * (across + SPACE),
                w: across,
                ..TILES
            };
            ui.tile(place, tile);
        }
    }

    fn draw_actions(&self, ui: &mut Canvas) {
        let open = Action::press(self.say("Funkcje", "Controls"));
        let turn = Action::turn(self.say("Zmień stronę", "Change page"));
        ui.actions(&[open, turn], None);
    }
}

impl HomeLever {
    fn draw(&self, ui: &mut Canvas, place: Area) {
        const WITH_ICON: i32 = 150;
        let Area { x, y, w, .. } = place;
        let look = ui.look();
        ui.card(place, false);
        let name_x = if w >= WITH_ICON {
            ui.draw(&LEVER_24, x + 12, y + 10, look.secondary);
            x + 44
        } else {
            x + 12
        };
        let room = x + w - 8 - name_x;
        let name = label(name_x, y + 22, room, Size::S16, look.secondary);
        ui.text(&self.name, &name);
        let color = match self.travel {
            _ if self.broken => look.danger,
            None => look.secondary,
            Some(_) => look.ink,
        };
        let value = label(x + 14, y + 57, w - 22, Size::S32, color);
        ui.text(&self.value, &value);
        ui.travel(area(x + 14, y + 86, w - 28, 8), self.travel);
    }
}

impl Screen {
    pub(super) fn draw_home<P: Platform>(&mut self, desk: &Desk<P>, state: &InputState) {
        self.canvas.clear_body();
        let home = Home::of(desk, state);
        if home.link.is_some() || desk.setup_password().is_none() {
            return home.draw(&mut self.canvas);
        }
        // A new desk: the way into the network comes before what it cannot show yet.
        home.draw_state(&mut self.canvas);
        self.draw_setup(desk, LEVERS.y + 40);
        home.draw_actions(&mut self.canvas);
    }
}

/// Faults first, each in its turn. Then what is still missing before the train can go.
fn home_state<P: Platform>(desk: &Desk<P>, state: &InputState) -> HomeState {
    const SHOW: Duration = seconds(2);
    let mut faults = warnings::all(desk, state);
    if !faults.is_empty() {
        let turn = desk.now().as_ticks() / SHOW.as_ticks() % faults.len() as u64;
        let fault = faults.swap_remove(usize::try_from(turn).unwrap_or(0));
        return HomeState::Fault {
            text: fault.text,
            help: fault.help,
        };
    }
    let used = desk.config.used();
    let levers = used.filter_map(|used| Some(state.levers.get(used.number)?.status));
    HomeState::without_faults(levers, desk.game_runs())
}

impl HomeState {
    /// What a desk without a fault still needs.
    pub fn without_faults(levers: impl Iterator<Item = LeverStatus>, game: bool) -> Self {
        let mut state = if game { Self::Ready } else { Self::Waiting };
        for status in levers {
            match status {
                LeverStatus::Ok => {}
                LeverStatus::NotCalibrated => return Self::Calibrate,
                LeverStatus::Off
                | LeverStatus::NoSensor
                | LeverStatus::NoMagnet
                | LeverStatus::Searching
                | LeverStatus::NoPower => state = Self::Starting,
            }
        }
        state
    }
}
