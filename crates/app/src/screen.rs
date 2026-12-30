//! The functions on the screen of the desk: their order and which of them are shown.

use cab_bridge::models::{ControlType, ScreenControl};
use cab_bridge_brand::DARK;
use cab_bridge_ui as kit;
use egui::{Rect, Sense, Stroke, Ui, UiBuilder, pos2, vec2};
use egui_lucide::Lucide;

use crate::controller::{VehicleMode, VehiclePage, VehicleRow};
use crate::i18n::tr;
use crate::lcd::{Lcd, Monitor};
use crate::page::{Content, Cx};
use crate::twin;
use cab_bridge_ui::Palette;

#[derive(Default)]
pub struct Screen {
    /// The preview for a controller that is not the desk.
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

/// The rows that the screen of the desk shows at once.
struct Window<'a> {
    rows: Vec<&'a ScreenControl>,
    /// The chosen one among `rows`.
    chosen: Option<usize>,
}

/// Five rows around the chosen one: the list scrolls with it row by row.
fn screen_window(controls: &[ScreenControl], selected: usize) -> Window<'_> {
    let shown = |c: &&ScreenControl| !c.hidden;
    let visible: Vec<_> = controls.iter().filter(shown).collect();
    let at = controls
        .get(selected)
        .filter(|c| !c.hidden)
        .map(|_| controls.iter().take(selected).filter(shown).count());
    let first = at
        .unwrap_or(0)
        .saturating_sub(2)
        .min(visible.len().saturating_sub(5));
    Window {
        rows: visible.into_iter().skip(first).take(5).collect(),
        chosen: at.map(|at| at - first),
    }
}

/// What the desk would show for the vehicle as it is being edited.
pub fn preview(cx: &Cx<'_>) -> VehiclePage {
    let controls = cx
        .draft
        .profile(cx.v)
        .map_or(&[][..], |p| &p.screen_controls);
    let window = screen_window(controls, cx.nav.screen_row);
    let rows = window.rows.into_iter().map(|c| {
        let value = match c.control_type {
            ControlType::Momentary => "",
            ControlType::Choice => tr("Set value"),
            ControlType::Toggle => tr("Toggle action"),
        };
        VehicleRow {
            name: c.label.clone(),
            value: value.to_owned(),
        }
    });
    VehiclePage {
        selected: window.chosen.and_then(|s| s.try_into().ok()).unwrap_or(-1),
        mode: VehicleMode::List,
        rows: rows.collect(),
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
    if area.dnd_hover_payload::<usize>().is_some() {
        let edge = Stroke::new(2.0, p.primary);
        ui.painter()
            .hline(area.rect.x_range(), area.rect.top(), edge);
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
            "This vehicle has no functions for the screen. Add them in the profile editor, under Settings."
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
        let stage = ui.max_rect();
        let width = (stage.width() * 0.85)
            .min((stage.height() - 180.0) * 1.23)
            .min(608.0);
        let case = Rect::from_center_size(stage.center(), vec2(width, (width - 32.0) / 1.5 + 32.0));
        ui.painter().rect_filled(case, 16.0, kit::rgb(DARK.page));
        let lcd = Lcd::vehicle(preview(cx));
        ui.scope_builder(UiBuilder::new().max_rect(case.shrink(16.0)), |ui| {
            self.monitor.show(ui, lcd, width - 32.0);
        });
        None
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable as _;

    use super::*;
    use crate::page::Page;
    use crate::testing::{Language, picture, window};

    fn control(label: &str, hidden: bool) -> ScreenControl {
        ScreenControl {
            label: label.into(),
            control_type: ControlType::Momentary,
            mqtt_topic: String::new(),
            options: Vec::new(),
            confirm: false,
            hidden,
        }
    }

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
    fn five_shown_commands_in_firmware_order_keep_the_last_page_full() {
        let all: Vec<_> = (0..9).map(|i| control(&i.to_string(), i == 2)).collect();
        let shows = |at, labels: &str, chosen| {
            let window = screen_window(&all, at);
            let shown: String = window.rows.iter().map(|c| c.label.as_str()).collect();
            assert_eq!(shown, labels);
            assert_eq!(window.chosen, chosen);
        };
        shows(1, "01345", Some(1));
        shows(8, "45678", Some(4));
        assert_eq!(screen_window(&all, 2).chosen, None);
        let empty = screen_window(&[], 0);
        assert!(empty.rows.is_empty() && empty.chosen.is_none());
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
