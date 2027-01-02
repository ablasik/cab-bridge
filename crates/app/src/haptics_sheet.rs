//! The left side of the editor: the document, the chart, the points and the detents.

use cab_bridge_ui as kit;
use cab_bridge_ui::Choice;
use egui::{Align, Layout, RichText, Ui, vec2};
use egui_lucide::Lucide;

use super::{Compare, Haptics, Place, Question, compiled, vehicle};
use crate::feels;
use crate::haptics_controls::{Field, field};
use crate::haptics_curve::{
    self as curve, Compiled, Detent, END, Guard, Knot, MAX_DETENTS, MAX_POINTS, Profile, Spot, Way,
    Ways, binding, extra_rest, feel, force_at, from_preset, library,
};
use crate::haptics_graph::{Graph, Overlay};
use crate::i18n::tr;
use crate::live::View;
use crate::number::whole;
use crate::page::Cx;
use cab_bridge_ui::Palette;

/// What is done with the points once the fields are read.
enum Wish {
    Choose(usize),
    Insert,
    Remove,
}

impl Haptics {
    /// The name, the library and the link to the vehicle.
    fn documents(&mut self, ui: &mut Ui, cx: &mut Cx<'_>, now: f64) {
        let curves = library(&cx.prefs.values.curves);
        ui.columns_const(|[left, right]| {
            let ui = &mut *left;
            let caption = ui.label(RichText::new(tr("Curve name")).size(cab_bridge_ui::size::NOTE));
            let mut name = self.p.name.clone();
            let response = kit::text_field(ui, &mut name, "");
            if response.labelled_by(caption.id).changed() {
                let mut next = self.p.clone();
                next.name = name.chars().take(64).collect();
                self.change(next, now);
            }
            let ui = &mut *right;
            ui.label(RichText::new(tr("Library")).size(cab_bridge_ui::size::NOTE));
            let mut chosen = None;
            let load = tr("Load curve…");
            kit::dropdown_menu(ui, "curve-library", load, |ui| {
                ui.weak(tr("My curves"));
                for a in &curves {
                    if ui.selectable_label(false, &a.name).clicked() {
                        chosen = Some(a.clone());
                    }
                }
                ui.weak(tr("Factory presets"));
                for f in feels::factory() {
                    if ui.selectable_label(false, f.name()).clicked() {
                        chosen = Some(from_preset(f, f.name()));
                    }
                }
            })
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tr("Library")));
            if let Some(next) = chosen {
                self.ask_to_open(next, Place::Library);
            }
        });
        let link = binding(vehicle(cx.v), self.start.side);
        let assigned = cx.prefs.values.curve_links.get(&link).cloned();
        let linked = assigned.as_ref() == Some(&self.p.name);
        let stored = curves.contains(&self.p);
        // A factory curve can have the name of an own one: that is not the one on the page.
        let known = curves.contains(&self.saved);
        let clean = !self.dirty_curve();
        kit::controls(ui, |ui| {
            // The curve it starts from, when it has a name of its own.
            let base = self.p.feel().name();
            if base != self.p.name {
                ui.label(base);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let delete = tr("Delete");
                let bin =
                    ui.add_enabled_ui(clean && known, |ui| kit::form::remove_button(ui, delete));
                if bin.inner.clicked() {
                    self.question = Some(Question::Delete(self.saved.name.clone()));
                }
                let text = if linked {
                    tr("Unlink vehicle")
                } else {
                    tr("Assign to vehicle")
                };
                let can = clean && !vehicle(cx.v).is_empty() && stored;
                let assign = kit::action(ui, None, text, kit::Button::Normal, can)
                    .on_disabled_hover_text(tr("Save the curve and choose a vehicle first."));
                if assign.clicked() {
                    let links = &mut cx.prefs.values.curve_links;
                    if linked {
                        links.remove(&link);
                    } else {
                        links.insert(link.clone(), self.p.name.clone());
                        cx.nav.say(tr("Assignments load a preview only. Activation always requires confirmation."));
                    }
                }
            });
        });
        if let Some(name) = assigned {
            kit::note(ui, format!("{} · {name}", tr("Assigned to this vehicle")));
        }
    }

    fn comparison(&self, v: &View, curves: &[Profile]) -> Option<Overlay> {
        let original = match &self.compare {
            Compare::Nothing => return None,
            Compare::Base => from_preset(self.p.feel(), "Base"),
            Compare::Factory(id) => from_preset(feel(*id), "Base"),
            Compare::Saved(name) => curves.iter().find(|a| a.name == *name)?.clone(),
        };
        let result = compiled(&original, v, self.start.side).result;
        Some(Overlay {
            points: result.points,
            gain: f64::from(original.strength) / 100.0,
        })
    }

    /// Which directions an edit changes, and the curve drawn beside this one.
    fn compare_row(&mut self, ui: &mut Ui, curves: &[Profile]) {
        kit::controls(ui, |ui| {
            kit::checkbox(ui, tr("Edit both directions"), &mut self.both);
            let factory = |id| feel(id).name();
            let compare = tr("Compare");
            let base = format!("{compare} · S{}", self.p.base);
            let text = match &self.compare {
                Compare::Nothing => tr("No comparison").to_owned(),
                Compare::Base => base.clone(),
                Compare::Factory(id) => format!("{compare} · {}", factory(*id)),
                Compare::Saved(name) => format!("{compare} · {name}"),
            };
            let room = vec2(ui.available_width().min(420.0), 36.0);
            let mine = &mut self.compare;
            let others = feels::factory().iter().filter(|f| f.id != self.p.base);
            let list = |ui: &mut Ui| {
                kit::dropdown_menu(ui, "curve-compare", &text, |ui| {
                    ui.selectable_value(mine, Compare::Nothing, tr("No comparison"));
                    ui.selectable_value(mine, Compare::Base, base);
                    for f in others {
                        let label = format!("{compare} · {}", f.name());
                        ui.selectable_value(mine, Compare::Factory(f.id), label);
                    }
                    for a in curves {
                        let label = format!("{compare} · {}", a.name);
                        ui.selectable_value(mine, Compare::Saved(a.name.clone()), label);
                    }
                })
            };
            ui.allocate_ui(room, list)
                .inner
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, compare));
        });
    }

    /// The chart with what belongs to it. Returns the point that was pressed on it.
    fn paper(
        &mut self,
        ui: &mut Ui,
        cx: &Cx<'_>,
        guard: &Guard,
        result: &Compiled,
    ) -> Option<usize> {
        let mut pressed = None;
        let curves = library(&cx.prefs.values.curves);
        let now = ui.input(|i| i.time);
        kit::frame(ui, |ui| {
            kit::subtitle(ui, tr("Grip force"));
            let ways = [
                Choice::new(Way::Away, tr("Away from driver")),
                Choice::new(Way::Back, tr("Towards driver")),
            ];
            kit::segmented(ui, &mut self.way, &ways);
            let touched = Graph {
                profile: &self.p,
                points: &result.points,
                guard,
                compare: self.comparison(cx.v, &curves),
                way: self.way,
                ways: self.ways(),
                selected: self.selected,
                cursor: self.simulator.x(),
            }
            .show(ui);
            pressed = touched.select;
            if let Some(x) = touched.seek {
                self.simulator.seek(x);
            }
            if let Some(next) = touched.change {
                self.change(next, now);
            }
            self.compare_row(ui, &curves);
            kit::note(
                ui,
                tr(
                    "Drag a point or select an angle on the chart. The amber band protects the resting position.",
                ),
            );
        });
        pressed
    }

    fn point_fields(&mut self, ui: &mut Ui, guard: &Guard, now: f64) {
        let n = self.p.points.len();
        let i = self.selected.min(n - 1);
        let Some(&point) = self.p.points.get(i) else {
            return;
        };
        let fixed = guard.locked(point.x);
        let inner = i > 0 && i < n - 1;
        let before = i.checked_sub(1).and_then(|j| self.p.points.get(j));
        let before = before.map_or(-END, |k| k.x);
        let after = self.p.points.get(i + 1).map_or(END, |k| k.x);
        let mut angle = None;
        let mut away = None;
        let mut back = None;
        ui.columns_const(|[first, second, third]| {
            let label = format!("{} (°)", tr("Angle"));
            let range = before + 1..=after - 1;
            let free = !fixed && inner;
            angle = field(
                first,
                ("angle", i),
                Field {
                    label: &label,
                    value: point.x,
                    range,
                    enabled: free,
                },
            );
            let label = format!("{} (N)", tr("Away from driver"));
            let force = -600..=600;
            let range = force.clone();
            away = field(
                second,
                ("away", i),
                Field {
                    label: &label,
                    value: point.away,
                    range,
                    enabled: !fixed,
                },
            );
            let label = format!("{} (N)", tr("Towards driver"));
            back = field(
                third,
                ("back", i),
                Field {
                    label: &label,
                    value: point.back,
                    range: force,
                    enabled: !fixed,
                },
            );
        });
        let one_or_both = |way| {
            if self.both {
                Ways::Both
            } else {
                Ways::One(way)
            }
        };
        let (ways, to) = if let Some(x) = angle {
            // A new angle keeps the force of the chosen direction.
            let force = point.force(self.way);
            (Ways::One(self.way), Spot { x, force })
        } else if let Some(force) = away {
            (one_or_both(Way::Away), Spot { x: point.x, force })
        } else if let Some(force) = back {
            (one_or_both(Way::Back), Spot { x: point.x, force })
        } else {
            return;
        };
        if let Some(next) = curve::move_point(&self.p, i, ways, guard, to) {
            self.change(next, now);
        }
    }

    /// The title of the chosen point, with what inserts and removes one.
    fn point_buttons(&self, ui: &mut Ui, guard: &Guard) -> Option<Wish> {
        let mut wish = None;
        let n = self.p.points.len();
        let i = self.selected.min(n - 1);
        // A point that is not there cannot be removed.
        let fixed = self.p.points.get(i).is_none_or(|k| guard.locked(k.x));
        let inner = i > 0 && i < n - 1;
        kit::controls_wrapped(ui, |ui| {
            // Points that lie close together are easier to tell apart one by one, and without a mouse.
            let step = |ui: &mut Ui, picture, label, free| {
                let ink = Palette::get().ink;
                ui.add_enabled_ui(free, |ui| kit::icon_button(ui, picture, label, ink))
                    .inner
                    .clicked()
            };
            if step(ui, Lucide::ChevronLeft, tr("Previous point"), i > 0) {
                wish = Some(Wish::Choose(i - 1));
            }
            let title = format!("{} {} / {n}", tr("Point"), i + 1);
            kit::subtitle(ui, &title);
            if step(ui, Lucide::ChevronRight, tr("Next point"), i < n - 1) {
                wish = Some(Wish::Choose(i + 1));
            }
            let plus = Some(Lucide::Plus);
            let normal = kit::Button::Normal;
            if kit::action(ui, plus, tr("Insert point"), normal, n < MAX_POINTS).clicked() {
                wish = Some(Wish::Insert);
            }
            if kit::action(ui, None, tr("Remove point"), normal, !fixed && inner).clicked() {
                wish = Some(Wish::Remove);
            }
        });
        wish
    }

    /// The chosen point, which is neither the first nor the last.
    fn remove_point(&mut self, now: f64) {
        let mut next = self.p.clone();
        next.points.remove(self.selected);
        self.change(next, now);
        self.selected -= 1;
    }

    fn insert_point(&mut self, cx: &mut Cx<'_>, guard: &Guard, now: f64) {
        let x = whole(self.simulator.x() * 100.0);
        if guard.locked(x) || self.p.points.iter().any(|k| k.x == x) {
            cx.nav
                .complain(tr("Choose a free angle outside the protected segment."));
            return;
        }
        let force = |way| whole(force_at(&self.p.points, f64::from(x), way));
        let point = Knot {
            x,
            away: force(Way::Away),
            back: force(Way::Back),
        };
        let mut next = self.p.clone();
        let at = next.points.partition_point(|k| k.x < x);
        next.points.insert(at, point);
        self.change(next, now);
        self.selected = at;
    }

    fn detents(&mut self, ui: &mut Ui, now: f64) {
        kit::controls(ui, |ui| {
            let title = format!("{} · {}/{MAX_DETENTS}", tr("Detents"), self.p.detents.len());
            kit::subtitle(ui, &title);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let can = self.p.detents.len() < MAX_DETENTS;
                let plus = Some(Lucide::Plus);
                let normal = kit::Button::Normal;
                if kit::action(ui, plus, tr("Add detent"), normal, can).clicked() {
                    let mut next = self.p.clone();
                    next.detents.push(Detent {
                        x: whole(self.simulator.x() * 100.0).clamp(-4044, 4044),
                        width: 800,
                        force: 100,
                    });
                    self.change(next, now);
                }
            });
        });
        let mut next = self.p.clone();
        let mut removed = None;
        for (index, d) in self.p.detents.iter().copied().enumerate() {
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 70.0) / 3.0;
                let column = |ui: &mut Ui, key, label: &str, unit, value, range| {
                    ui.allocate_ui_with_layout(
                        vec2(width, 60.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(width);
                            let label = format!("{} ({unit})", tr(label));
                            field(
                                ui,
                                (key, index),
                                Field {
                                    label: &label,
                                    value,
                                    range,
                                    enabled: true,
                                },
                            )
                        },
                    )
                    .inner
                };
                let half = d.width / 2;
                let range = -END + half..=END - half;
                let x = column(ui, "centre", /* tr */ "Centre", "°", d.x, range);
                let wide = column(ui, "width", /* tr */ "Width", "°", d.width, 100..=3000);
                let force = column(
                    ui,
                    "force",
                    /* tr */ "Resistance",
                    "N",
                    d.force,
                    1..=400,
                );
                let remove = tr("Remove detent");
                // Beside the fields, not beside their names.
                let bin = ui.vertical(|ui| {
                    ui.add_space(24.0);
                    kit::form::remove_button(ui, remove)
                });
                if bin.inner.clicked() {
                    removed = Some(index);
                }
                if let Some(changed) = changed_detent(d, x, wide, force)
                    && let Some(detent) = next.detents.get_mut(index)
                {
                    *detent = changed;
                }
            });
        }
        self.change(next, now);
        if let Some(index) = removed {
            // Another step to undo than what was typed.
            self.changed_at = f64::NEG_INFINITY;
            let mut next = self.p.clone();
            next.detents.remove(index);
            self.change(next, now);
        }
    }

    pub(super) fn sheet(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let p = Palette::get();
        let now = ui.input(|i| i.time);
        ui.spacing_mut().item_spacing.y = 8.0;
        self.documents(ui, cx, now);
        let checked = compiled(&self.p, cx.v, self.start.side);
        self.selected = self.selected.min(self.p.points.len() - 1);
        let pressed = self.paper(ui, cx, &checked.guard, &checked.result);
        // Again: the paper may have changed the curve.
        let checked = compiled(&self.p, cx.v, self.start.side);
        if extra_rest(&checked.result.points, self.p.feel(), &checked.guard) {
            let text = tr(
                "New detent in the power range. Check the release simulation before activation.",
            );
            ui.label(
                RichText::new(text)
                    .size(cab_bridge_ui::size::NOTE)
                    .color(p.warning),
            );
        }
        kit::note(
            ui,
            tr(
                "Points show the base curve. Solid lines include strength, spring, friction and detents. The red area protects emergency braking.",
            ),
        );
        if let Some(error) = checked.result.error {
            let text = RichText::new(tr(error))
                .size(cab_bridge_ui::size::BODY)
                .color(p.danger);
            ui.label(text.font(kit::heading(cab_bridge_ui::size::BODY)));
        }
        let wish = self.point_buttons(ui, &checked.guard);
        let wish = wish.or_else(|| pressed.map(Wish::Choose));
        // The fields take what was typed in them before another point has its place.
        // A button keeps the focus, to be pressed again without a mouse.
        if wish.is_some() && ui.text_edit_focused() {
            ui.memory_mut(|m| m.focused().map(|id| m.surrender_focus(id)));
        }
        self.point_fields(ui, &checked.guard, now);
        if matches!(wish, Some(Wish::Insert | Wish::Remove)) {
            // Another step to undo than what was typed.
            self.changed_at = f64::NEG_INFINITY;
        }
        match wish {
            Some(Wish::Choose(i)) => self.selected = i,
            Some(Wish::Insert) => self.insert_point(cx, &checked.guard, now),
            Some(Wish::Remove) => self.remove_point(now),
            None => {}
        }
        self.detents(ui, now);
    }
}

/// The detent with a new value, kept inside the travel. None when nothing was typed.
fn changed_detent(
    d: Detent,
    x: Option<i32>,
    width: Option<i32>,
    force: Option<i32>,
) -> Option<Detent> {
    x.or(width).or(force)?;
    let width = width.unwrap_or(d.width);
    // Whole hundredths that keep both edges inside.
    let reach = END - (width + 1) / 2;
    Some(Detent {
        x: x.unwrap_or(d.x).clamp(-reach, reach),
        width,
        force: force.unwrap_or(d.force),
    })
}
