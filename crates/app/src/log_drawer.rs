//! What the desk sends, from the moment the log is opened, over the lower part of the page.

use std::collections::VecDeque;

use egui::{Align, Key, Layout, Modifiers, Rect, RichText, Sense, Stroke, Ui, vec2};
use egui_lucide::Lucide;

use crate::i18n::tr;
use crate::live::LogLine;
use crate::page::Cx;
use cab_bridge_ui::{self as kit, Palette};

const LINES: usize = 400;
const HEIGHT: f32 = 208.0;
const LOWEST: f32 = 80.0;
const STEP: f32 = 16.0;

#[derive(Default)]
pub struct LogDrawer {
    height: f32,
    lines: VecDeque<LogLine>,
    paused: bool,
    /// Lines of the view that were taken or thrown away.
    seen: u64,
    /// The last frame that drew the drawer, to tell that it was closed in between.
    pass: u64,
}

impl LogDrawer {
    pub fn show(&mut self, ui: &Ui, cx: &mut Cx<'_>) {
        let pass = ui.ctx().cumulative_pass_nr();
        if self.height == 0.0 || pass > self.pass + 1 {
            *self = Self {
                height: HEIGHT,
                seen: cx.v.logged,
                ..Self::default()
            };
        }
        self.pass = pass;
        if !self.paused {
            self.take(&cx.v.log, cx.v.logged);
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            cx.nav.log_open = false;
        }
        let whole = ui.max_rect();
        let highest = (ui.ctx().content_rect().height() * 0.7).min(whole.height());
        self.height = self.height.min(highest).max(LOWEST);
        let rect = whole.with_min_y(whole.bottom() - self.height);
        // A layer of its own: the page below must not get its clicks and scrolling.
        egui::Area::new(egui::Id::unique("log drawer"))
            .fixed_pos(rect.min)
            .show(ui.ctx(), |ui| {
                ui.set_clip_rect(rect);
                ui.expand_to_include_rect(rect);
                ui.interact(rect, ui.scope_id().with("back"), Sense::click_and_drag());
                let p = Palette::get();
                ui.painter().rect_filled(rect, 0.0, p.card);
                let line = Stroke::new(1.0, p.line);
                ui.painter().hline(rect.x_range(), rect.top(), line);
                let inside = egui::UiBuilder::new().max_rect(rect);
                ui.scope_builder(inside, |ui| {
                    cx.nav.log_open &= !self.contents(ui, highest, cx.v.logged);
                });
            });
    }

    fn take(&mut self, lines: &VecDeque<LogLine>, logged: u64) {
        let mut new = logged - self.seen;
        let mut fresh = VecDeque::new();
        for line in lines.iter().rev() {
            if new == 0 {
                break;
            }
            // Of a line that repeats only what came since the last look.
            let times = line.times.min(new);
            new -= times;
            fresh.push_front(LogLine {
                times,
                ..line.clone()
            });
        }
        for line in fresh {
            match self.lines.back_mut().filter(|last| last.text == line.text) {
                Some(last) => last.times += line.times,
                None => self.lines.push_back(line),
            }
        }
        let old = self.lines.len().saturating_sub(LINES);
        self.lines.drain(..old);
        self.seen = logged;
    }

    /// True when it is closed.
    fn contents(&mut self, ui: &mut Ui, highest: f32, logged: u64) -> bool {
        let p = Palette::get();
        ui.spacing_mut().item_spacing.y = 0.0;
        self.handle(ui, highest);
        let mut close = false;
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 36.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.add_space(kit::INSET);
                close = kit::icon_button(ui, Lucide::X, tr("Close"), p.ink).clicked();
                if kit::icon_button(ui, Lucide::Trash, tr("Clear serial log"), p.ink).clicked() {
                    self.lines.clear();
                    // Also what came in while paused.
                    self.seen = logged;
                }
                let (picture, label) = if self.paused {
                    (Lucide::Play, tr("Resume serial log"))
                } else {
                    (Lucide::Pause, tr("Pause serial log"))
                };
                if kit::icon_button(ui, picture, label, p.ink).clicked() {
                    self.paused = !self.paused;
                }
                if self.paused {
                    ui.label(
                        RichText::new(tr("Paused"))
                            .size(cab_bridge_ui::size::SMALL)
                            .color(p.warning),
                    );
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add_space(kit::INSET);
                    kit::subtitle(ui, tr("Data from the desk"));
                });
            },
        );
        kit::line(ui);
        let body = ui
            .available_rect_before_wrap()
            .shrink2(vec2(kit::INSET, 4.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            if self.lines.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(tr("No serial data"))
                            .size(cab_bridge_ui::size::SMALL)
                            .color(p.dim),
                    );
                });
                return;
            }
            let area = egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .auto_shrink(false);
            kit::scroll_in(ui, area, |ui| {
                ui.spacing_mut().item_spacing = vec2(12.0, 4.0);
                for line in &self.lines {
                    ui.horizontal_top(|ui| {
                        ui.label(
                            RichText::new(&line.time)
                                .monospace()
                                .size(cab_bridge_ui::size::SMALL)
                                .color(p.dim),
                        );
                        let text = RichText::new(line.shown())
                            .monospace()
                            .size(cab_bridge_ui::size::SMALL)
                            .color(p.ink);
                        ui.add(egui::Label::new(text).wrap());
                    });
                }
            });
        });
        close
    }

    /// Drag, double click or the arrow keys change the height.
    fn handle(&mut self, ui: &mut Ui, highest: f32) {
        let p = Palette::get();
        let size = vec2(ui.available_width(), 8.0);
        let (rect, handle) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let name = tr("Resize serial log panel");
        let height = f64::from(self.height.round());
        handle.widget_info(|| egui::WidgetInfo::slider(true, height, name));
        if handle.hovered() || handle.has_focus() || handle.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            ui.painter().rect_filled(rect, 0.0, p.hover);
        }
        let grip = Rect::from_center_size(rect.center(), vec2(32.0, 2.0));
        ui.painter().rect_filled(grip, 1.0, p.line);
        if handle.clicked() {
            handle.request_focus();
        }
        self.height -= handle.drag_delta().y;
        if handle.double_clicked() {
            self.height = HEIGHT;
        }
        if handle.has_focus() {
            // The arrows would move the focus away.
            let filter = egui::EventFilter {
                vertical_arrows: true,
                horizontal_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(handle.id, filter));
            let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
            if pressed(Key::ArrowUp) || pressed(Key::ArrowRight) {
                self.height += STEP;
            }
            if pressed(Key::ArrowDown) || pressed(Key::ArrowLeft) {
                self.height -= STEP;
            }
            if pressed(Key::Home) {
                self.height = LOWEST;
            }
            if pressed(Key::End) {
                self.height = highest;
            }
        }
        self.height = self.height.min(highest).max(LOWEST);
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable as _;

    use super::*;
    use crate::page::Page;
    use crate::testing::{Language, Window, picture, window};

    fn send(window: &mut Window, line: &str) {
        window.state().link.change(|v| {
            v.log.push_back(LogLine {
                time: "12:00:00.000".into(),
                text: line.into(),
                times: 1,
            });
            v.logged += 1;
        });
        window.run();
    }

    #[test]
    fn the_log_follows_the_desk_pauses_clears_and_closes() {
        let mut window = window(Language::English, Page::Service);
        send(&mut window, "before");
        window.get_by_label("Data from the desk").click();
        window.run();
        window.get_by_label("No serial data");
        send(&mut window, "one");
        window.get_by_label("one");
        assert!(window.query_by_label("before").is_none());
        window.get_by_label("Pause serial log").click();
        window.run();
        send(&mut window, "two");
        assert!(window.query_by_label("two").is_none());
        window.get_by_label("Resume serial log").click();
        window.run();
        window.get_by_label("two");
        // The same line again only counts, also after a look in between.
        for _ in 0..3 {
            window.state().link.change(|v| {
                v.log.back_mut().unwrap().times += 1;
                v.logged += 1;
            });
            window.run();
        }
        window.get_by_label("two  ×4");
        picture(&mut window, "log");
        window.get_by_label("Clear serial log").click();
        window.run();
        window.get_by_label("No serial data");
        // What repeats starts to count anew.
        window.state().link.change(|v| {
            v.log.back_mut().unwrap().times += 1;
            v.logged += 1;
        });
        window.run();
        window.get_by_label("two");
        send(&mut window, "three");
        window.get_by_label("three");
        window.key_press(Key::Escape);
        window.run();
        assert!(!window.state().nav.log_open);
    }
}
