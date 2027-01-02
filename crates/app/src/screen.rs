//! The functions on the screen of the desk: their order and which of them are shown.

use cab_bridge::models::{ControlType, ScreenControl};
use cab_bridge_ui as kit;
use egui::{Rect, Sense, Stroke, Ui, UiBuilder, pos2, vec2};
use egui_lucide::Lucide;

use crate::i18n::tr;
use crate::lcd::{self, Lcd, Monitor, Vehicle};
use crate::page::{Content, Cx};
use crate::twin;
use cab_bridge_ui::Palette;

#[derive(Default)]
pub struct Screen {
    /// The screen of a controller that is not the desk.
    monitor: Monitor,
}

/// `source` with one item carried to another place. None when nothing would change.
fn move_item<T: Clone>(source: &[T], from: usize, to: usize) -> Option<Vec<T>> {
    if from == to || from >= source.len() || to >= source.len() {
        return None;
    }
    let mut next = source.to_vec();
    let item = next.remove(from);
    next.insert(to, item);
    Some(next)
}

/// Where `move_item` puts a row that is dropped on the row `to`: below it on the way down, above it on the way up.
fn landing(row: Rect, from: usize, to: usize) -> f32 {
    if from < to {
        // Inside of the row: the next one is painted over what is below.
        row.bottom() - 1.0
    } else {
        row.top()
    }
}

/// What the desk would show for the vehicle as it is being edited.
pub fn preview(cx: &Cx<'_>) -> Vehicle {
    let profile = cx.draft.profile(cx.v);
    let all = profile.map_or(&[][..], |p| &p.screen_controls);
    let shown = |c: &&ScreenControl| !c.hidden;
    let row = cx.nav.screen_row;
    let chosen = all.get(row).filter(shown);
    Vehicle {
        controls: all.iter().filter(shown).map(lcd::control).collect(),
        chosen: chosen.map(|_| all.iter().take(row).filter(shown).count()),
        question: None,
        theme: twin::theme(cx.v),
    }
}

fn describe(c: &ScreenControl) -> String {
    let how = match c.control_type {
        ControlType::Choice => {
            let labels: Vec<_> = c.options.iter().map(|o| o.label.as_str()).collect();
            labels.join(", ")
        }
        ControlType::Toggle => tr("On and off").into(),
        ControlType::Momentary => tr("One press").into(),
    };
    if c.confirm {
        format!("{how}. {}", tr("Asks first."))
    } else {
        how
    }
}

/// An arrow button of a row.
fn arrow(ui: &mut Ui, rect: Rect, picture: Lucide, name: &str, enabled: bool) -> bool {
    let ink = Palette::get().ink;
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ui.add_enabled_ui(enabled, |ui| kit::icon_button(ui, picture, name, ink))
            .inner
            .clicked()
    })
    .inner
}

/// What the driver did with a row.
enum Change {
    Select(usize),
    Show { at: usize, on: bool },
    Carry { from: usize, to: usize },
}

fn row(ui: &mut Ui, at: usize, count: usize, c: &ScreenControl, chosen: bool) -> Option<Change> {
    let mut change = None;
    let p = Palette::get();
    let how = describe(c);
    let placed = kit::Row {
        picture: Some(Lucide::GripVertical),
        detail: Some(&how),
        lines: 1,
        end: 108.0,
        chosen,
        sense: Some(Sense::click_and_drag()),
        ..kit::Row::new(&c.label)
    }
    .show(ui);
    let (area, end) = (placed.response, placed.end);
    if area.clicked() {
        change = Some(Change::Select(at));
    }
    area.dnd_set_drag_payload(at);
    if let Some(from) = area.dnd_release_payload::<usize>() {
        change = Some(Change::Carry {
            from: *from,
            to: at,
        });
    }
    if let Some(from) = area.dnd_hover_payload::<usize>() {
        let edge = Stroke::new(2.0, p.primary);
        let y = landing(area.rect, *from, at);
        ui.painter().hline(area.rect.x_range(), y, edge);
    }
    let (y, right) = (end.center().y, end.right());
    let pill = vec2(36.0, 20.0);
    let switch = Rect::from_min_size(pos2(right - pill.x, y - pill.y / 2.0), pill);
    let button = |x: f32| Rect::from_center_size(pos2(x, y), vec2(28.0, 28.0));
    let down = button(switch.left() - 22.0);
    let up = button(down.left() - 18.0);
    let named = |key: &str| format!("{key} {}", c.label);
    if arrow(ui, up, Lucide::ArrowUp, &named(tr("Move up")), at > 0) {
        change = Some(Change::Carry {
            from: at,
            to: at - 1,
        });
    }
    if arrow(
        ui,
        down,
        Lucide::ArrowDown,
        &named(tr("Move down")),
        at + 1 < count,
    ) {
        change = Some(Change::Carry {
            from: at,
            to: at + 1,
        });
    }
    let mut on = !c.hidden;
    let place = UiBuilder::new().max_rect(switch);
    let shown = ui.scope_builder(place, |ui| kit::switch(ui, &c.label, &mut on));
    if shown.inner.changed() {
        change = Some(Change::Show { at, on });
    }
    change
}

impl Content for Screen {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        let controls = cx
            .draft
            .profile(cx.v)
            .map_or_else(Vec::new, |p| p.screen_controls.clone());
        let hint = tr(if controls.is_empty() {
            "This vehicle has no functions for the screen. Add them in the vehicle editor."
        } else {
            "Functions you operate with the knob on the screen of the desk."
        });
        kit::title(ui, tr("Screen"), Some(hint));
        let mut change = None;
        for (i, c) in controls.iter().enumerate() {
            let chosen = cx.nav.screen_row == i;
            let row = ui.push_id(i, |ui| row(ui, i, controls.len(), c, chosen));
            change = row.inner.or(change);
        }
        match change {
            None => {}
            Some(Change::Select(at)) => cx.nav.screen_row = at,
            Some(Change::Show { at, on }) => {
                cx.nav.screen_row = at;
                cx.draft.change(cx.v, |p| {
                    if let Some(c) = p.screen_controls.get_mut(at) {
                        c.hidden = !on;
                    }
                });
            }
            Some(Change::Carry { from, to }) => {
                if let Some(next) = move_item(&controls, from, to) {
                    cx.nav.screen_row = to;
                    cx.draft.change(cx.v, |p| p.screen_controls = next);
                }
            }
        }
    }

    fn picture(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) -> Option<Rect> {
        if twin::is_desk(cx.v) {
            return Some(ui.max_rect());
        }
        let lcd = Lcd::vehicle(preview(cx));
        self.monitor.glass(ui, lcd, 180.0);
        None
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable as _;

    use super::*;
    use crate::page::Page;
    use crate::testing::{Language, picture, window};

    #[test]
    fn reordering_keeps_every_control() {
        let before = ["a", "b", "c"];
        let after = move_item(&before, 0, 2).unwrap();
        assert_eq!(after, ["b", "c", "a"]);
        assert_eq!(move_item(&after, 2, 0).unwrap(), before);
        for to in [0, 3] {
            assert_eq!(move_item(&before, 0, to), None);
        }
    }

    #[test]
    fn the_line_is_where_the_row_lands() {
        let rows = [0.0, 10.0, 20.0];
        let rows = rows.map(|y| Rect::from_min_size(pos2(0.0, y), vec2(50.0, 10.0)));
        for (from, to) in [(0, 2), (0, 1), (2, 0), (1, 0)] {
            let line = landing(rows[to], from, to);
            let after = move_item(&["a", "b", "c"], from, to).unwrap();
            let moved = ["a", "b", "c"][from];
            let above = after.iter().take_while(|name| **name != moved).count();
            let others = (0..3).filter(|row| *row != from);
            let others = others.filter(|row| rows[*row].center().y < line);
            assert_eq!(above, others.count(), "{from} to {to}");
        }
    }

    fn shown(window: &crate::testing::Window) -> Vec<(String, bool)> {
        let app = window.state();
        let v = app.link.view();
        let profile = app.draft.profile(&v).unwrap();
        let all = &profile.screen_controls;
        all.iter().map(|c| (c.label.clone(), c.hidden)).collect()
    }

    #[test]
    fn a_function_moves_and_hides_in_the_draft() {
        let mut window = window(Language::English, Page::Screen);
        let before = shown(&window);
        picture(&mut window, "screen-light");
        let first = before[0].0.clone();
        window.get_by_label(&format!("Move down {first}")).click();
        window.run();
        assert_eq!(shown(&window)[1], before[0]);
        assert_eq!(window.state().nav.screen_row, 1);
        window
            .get_by_role_and_label(egui::accesskit::Role::CheckBox, &first)
            .click();
        window.run();
        assert_eq!(shown(&window)[1], (first, true));
        assert!(window.state().draft.dirty());
    }

    #[test]
    fn the_screen_page_reads_well_in_polish_and_dark() {
        let mut window = window(Language::Polish, Page::Screen);
        window.get_by_label("Ciemny").click();
        window.run();
        picture(&mut window, "screen-dark-pl");
    }
}
