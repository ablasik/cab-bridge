//! What all pages are made of. The app draws its copy of the vehicle page with the same parts.

use super::{CARD, EDGE, FOOT, GAP, H, LEFT, Page, RADIUS, RAIL, RIGHT, TOP, W, WIDE};
use crate::assets::{ARROW_20, LINK_24, WIFI_24};
use crate::drawing::{Area, Canvas, Color, Mask, Size, area, label};

/// Signs shown beside the title of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Signs {
    /// CabBridge is connected.
    pub(super) link: bool,
    /// The home network is connected.
    pub(super) wifi: bool,
}

/// A list on the screen: the chosen line stands in the middle, as far as the ends of the list allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Scrolled {
    /// How far the list is moved up.
    by: i32,
    long: i32,
}

impl Scrolled {
    const ROOM: i32 = FOOT - TOP;

    /// The heights of the lines with the space below them.
    pub(super) fn new(heights: &[i32], chosen: usize) -> Self {
        let before: i32 = heights.iter().take(chosen).sum();
        let own = heights.get(chosen).copied().unwrap_or(0) - GAP;
        let long = heights.iter().sum::<i32>() - GAP + 2 * EDGE;
        let most = (long - Self::ROOM).max(0);
        let by = (EDGE + before + own / 2 - Self::ROOM / 2).clamp(0, most);
        Self { by, long }
    }

    /// The upper edge of the first line.
    pub(super) const fn start(self) -> i32 {
        TOP + EDGE - self.by
    }
}

/// Whether something of a line can be seen.
pub(super) const fn is_seen(y: i32, height: i32) -> bool {
    y + height > TOP && y < FOOT
}

/// What stands at the right end of a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    Nothing,
    /// It opens something.
    Arrow,
    /// It opens something that asks first.
    Care,
    Switch(bool),
}

/// A card of a list: what it is on the left, its value on the right.
pub(super) struct Row<'a> {
    pub(super) icon: &'static Mask,
    /// Letters of the screen, see [`glyphs`].
    pub(super) title: &'a [u8],
    pub(super) value: &'a [u8],
    /// A value of the desk or the vehicle, not a hint.
    pub(super) live: bool,
    pub(super) end: End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Focus {
    Away,
    Here,
    /// The knob changes the value.
    Editing,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct PlaceInList {
    pub(super) at: usize,
    pub(super) count: usize,
}

/// What a use of the knob does here.
#[derive(Clone, Copy)]
pub(super) struct Action<'a> {
    icon: &'static Mask,
    text: &'a str,
}

impl<'a> Action<'a> {
    pub(super) const fn turn(text: &'a str) -> Self {
        let icon = &crate::assets::TURN_20;
        Self { icon, text }
    }

    pub(super) const fn press(text: &'a str) -> Self {
        let icon = &crate::assets::PRESS_20;
        Self { icon, text }
    }

    pub(super) const fn hold(text: &'a str) -> Self {
        let icon = &crate::assets::HOLD_20;
        Self { icon, text }
    }
}

pub(super) const FOOTER: Area = area(RAIL, FOOT, W - RAIL, H - FOOT);
/// The middle of the hints.
pub(super) const HINT: i32 = 305;

impl Canvas {
    /// The pages from top to bottom, the way the knob goes through them.
    pub(super) fn rail(&mut self, chosen: Page, in_menu: bool) {
        const CELL: i32 = H / 6;
        let ui = self;
        let look = ui.look();
        ui.fill(area(0, 0, RAIL, H), look.surface);
        for (y, page) in (0..).step_by(CELL.unsigned_abs() as usize).zip(Page::ALL) {
            let here = page == chosen;
            // Full amber while the knob is on the bar, only the icon when it is in the page.
            let color = match (here, in_menu) {
                (true, false) => look.on_accent,
                (true, true) => look.live,
                (false, _) => look.secondary,
            };
            if here {
                let back = if in_menu { look.focus } else { look.accent };
                ui.round(area(6, y + 5, RAIL - 12, CELL - 10), RADIUS, back);
            }
            ui.draw(page.icon(), (RAIL - 24) / 2, y + (CELL - 24) / 2, color);
        }
    }

    /// The title of the page with the state of the links.
    pub(super) fn title(&mut self, text: &[u8], signs: Signs) {
        let ui = self;
        let look = ui.look();
        ui.fill(area(RAIL, 0, W - RAIL, TOP), look.paper);
        ui.glyphs(text, &label(LEFT, 26, 320, Size::S26, look.ink));
        let shade = |on| if on { look.success } else { look.quiet };
        ui.draw(&LINK_24, RIGHT - 24, 14, shade(signs.link));
        ui.draw(&WIFI_24, RIGHT - 58, 14, shade(signs.wifi));
    }

    pub(super) fn clear_body(&mut self) {
        let paper = self.look().paper;
        self.fill(area(RAIL, TOP, W - RAIL, H - TOP), paper);
    }

    pub(super) fn footer(&mut self, hint: &str, color: Color) {
        self.fill(FOOTER, self.look().paper);
        let line = label(LEFT, HINT, WIDE, Size::S16, color);
        self.text(hint, &line);
    }

    pub(super) fn actions(&mut self, actions: &[Action<'_>], place: Option<PlaceInList>) {
        let ui = self;
        let look = ui.look();
        ui.fill(FOOTER, look.paper);
        let room = if place.is_some() { WIDE - 64 } else { WIDE };
        let each = room / i32::try_from(actions.len()).unwrap_or(1).max(1);
        for (x, action) in (LEFT..).step_by(each.unsigned_abs() as usize).zip(actions) {
            ui.draw(action.icon, x, HINT - 10, look.live);
            let text = label(x + 26, HINT, each - 32, Size::S16, look.secondary);
            ui.text(action.text, &text);
        }
        if let Some(PlaceInList { at, count }) = place {
            let text = alloc::format!("{} / {count}", at + 1);
            let place = label(RIGHT - 60, HINT, 60, Size::S16, look.secondary).right();
            ui.text(&text, &place);
        }
    }

    /// A card of a list. The one the knob is on has an edge.
    pub(super) fn card(&mut self, place: Area, chosen: bool) {
        let ui = self;
        let look = ui.look();
        if chosen {
            let Area { x, y, w, h } = place;
            ui.round(place, RADIUS, look.accent);
            ui.round(area(x + 2, y + 2, w - 4, h - 4), RADIUS - 2, look.focus);
        } else {
            ui.round(place, RADIUS, look.surface);
        }
    }

    /// All lists look like this.
    pub(super) fn row(&mut self, y: i32, row: &Row<'_>, focus: Focus) {
        let chosen = focus != Focus::Away;
        self.card(area(LEFT, y, WIDE, CARD), chosen);
        let ui = self;
        let look = ui.look();
        let middle = y + CARD / 2;
        let shade = if chosen { look.live } else { look.secondary };
        ui.draw(row.icon, LEFT + 12, middle - 12, shade);
        if chosen {
            ui.note(">", LEFT + 44, middle);
        }
        let end = match row.end {
            End::Nothing => RIGHT - 14,
            End::Arrow | End::Care => {
                let care = row.end == End::Care;
                let color = if care { look.warning } else { look.secondary };
                ui.draw(&ARROW_20, RIGHT - 28, middle - 10, color);
                RIGHT - 34
            }
            End::Switch(on) => {
                ui.switch(RIGHT - 54, middle, on);
                RIGHT - 62
            }
        };
        let long = Self::width(row.value, Size::S19).min(230);
        if !row.value.is_empty() {
            let editing = focus == Focus::Editing;
            if editing {
                let back = area(end - long - 20, y + 6, long + 20, CARD - 12);
                ui.round(back, 8, look.accent);
            }
            let color = match (editing, row.live) {
                (true, _) => look.on_accent,
                (false, true) => look.live,
                (false, false) => look.secondary,
            };
            let right = if editing { end - 10 } else { end };
            ui.note(" ", right - long - 1, middle);
            let value = label(right - long, middle, long, Size::S19, color);
            ui.glyphs(row.value, &value);
        }
        let room = end - long - 28 - (LEFT + 46);
        ui.glyphs(
            row.title,
            &label(LEFT + 46, middle, room, Size::S19, look.ink),
        );
    }

    /// Where the part on the screen lies in a list that is longer.
    pub(super) fn scroll_thumb(&mut self, list: Scrolled) {
        const TRACK: i32 = Scrolled::ROOM - 2 * EDGE;
        if list.long <= Scrolled::ROOM {
            return;
        }
        let of = |length: i32| TRACK * length / list.long;
        let ui = self;
        let look = ui.look();
        ui.fill(area(RIGHT + 6, TOP + EDGE, 3, TRACK), look.border);
        ui.fill(
            area(RIGHT + 6, TOP + EDGE + of(list.by), 3, of(Scrolled::ROOM)),
            look.secondary,
        );
    }
}
