//! The editor of force curves.

use std::ops::RangeInclusive;

use dragon_bridge_ui as kit;
use egui::{Align, Event, Key, Layout, Modifiers, RichText, Ui, UiBuilder};
use egui_lucide::Lucide;

use dragon_bridge::commands::controller::{Curve, CurveCommand, CurveRequest, export_curve};
use dragon_bridge::error::BridgeError;
use dragon_bridge::state::Bridge;
use dragon_bridge_scene::Side;

use crate::haptics_controls::{self as controls, numeric};
use crate::haptics_curve::{
    self as curve, Compiled, Guard, Profile, Way, Ways, binding, compile, extra_rest, feel,
    from_preset, library, protected_range,
};
use crate::haptics_device::{self as device, Action, Device};
use crate::haptics_simulator::Released;
use crate::haptics_simulator::Simulator;
use crate::i18n::tr;
use crate::live::{Link, View};
use crate::page::{Content, CurveStart, Cx};
use crate::{feels, twin, widgets};
use dragon_bridge_ui::Palette;

#[path = "haptics_sheet.rs"]
mod sheet;

/// Changes closer together than this are one step of undo.
const ONE_CHANGE: f64 = 0.3;
const UNDO: usize = 50;

/// The curve laid beside the edited one.
#[derive(Clone, Debug, Default, PartialEq)]
enum Compare {
    Nothing,
    #[default]
    Base,
    Factory(u8),
    Saved(String),
}

/// Where a curve was opened from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Library,
    /// It has no name in the library yet.
    File,
}

/// What is asked before it is done.
enum Question {
    Replace(Profile),
    Delete(String),
    Open(Profile, Place),
    /// A request for the motor, with the text of its question.
    Write(CurveRequest, String),
}

pub struct Haptics {
    start: CurveStart,
    /// The edited curve, and what it was when it was opened or saved.
    p: Profile,
    saved: Profile,
    selected: usize,
    way: Way,
    both: bool,
    compare: Compare,
    undo: Vec<Profile>,
    changed_at: f64,
    simulator: Simulator,
    device: Device,
    question: Option<Question>,
    was_active: bool,
}

impl Default for Haptics {
    fn default() -> Self {
        let p = from_preset(feel(feels::usual(Side::Drive)), "");
        Self {
            start: CurveStart::default(),
            saved: p.clone(),
            p,
            selected: 0,
            way: Way::Away,
            both: true,
            compare: Compare::Base,
            undo: Vec::new(),
            changed_at: f64::NEG_INFINITY,
            simulator: Simulator::at(16.0),
            device: Device::default(),
            question: None,
            was_active: false,
        }
    }
}

fn first_selected(p: &Profile) -> usize {
    p.points.iter().position(|k| k.x > 400).unwrap_or(0)
}

fn vehicle(v: &View) -> &str {
    v.profile.as_ref().map_or("", |p| p.name.as_str())
}

/// A curve compiled for the lever on the desk, and the range it was held to.
struct Checked {
    guard: Guard,
    result: Compiled,
}

fn compiled(p: &Profile, v: &View, side: Side) -> Checked {
    let lever = twin::lever(v, side).and_then(|i| v.config.as_ref()?.levers.get(i));
    let guard = protected_range(p.feel(), lever);
    let result = compile(p, &guard);
    Checked { guard, result }
}

impl Haptics {
    fn dirty_curve(&self) -> bool {
        self.saved != self.p
    }

    fn change(&mut self, next: Profile, now: f64) {
        if next == self.p {
            return;
        }
        if now - self.changed_at > ONE_CHANGE || self.undo.is_empty() {
            if self.undo.len() == UNDO {
                self.undo.remove(0);
            }
            self.undo.push(self.p.clone());
        }
        self.changed_at = now;
        self.simulator.pause();
        self.p = next;
    }

    fn revert(&mut self) {
        let Some(previous) = self.undo.pop() else {
            return;
        };
        self.p = previous;
        self.simulator.pause();
        self.changed_at = f64::NEG_INFINITY;
        self.selected = 1;
    }

    fn load(&mut self, next: Profile, from: Place) {
        self.saved = next.clone();
        if from == Place::File {
            self.saved.name.clear();
        }
        self.selected = first_selected(&next);
        self.p = next;
        self.simulator.pause();
        self.compare = Compare::Base;
        self.undo.clear();
        self.changed_at = f64::NEG_INFINITY;
    }

    fn ask_to_open(&mut self, next: Profile, from: Place) {
        if self.dirty_curve() {
            self.question = Some(Question::Open(next, from));
        } else {
            self.load(next, from);
        }
    }

    fn valid(&self, v: &View) -> Option<Profile> {
        let result = compiled(&self.p, v, self.start.side).result;
        self.p.checked().filter(|_| result.error.is_none())
    }

    fn keep(&mut self, cx: &mut Cx<'_>) {
        let Some(clean) = self.valid(cx.v) else {
            cx.nav.complain(tr("Correct the graph before testing."));
            return;
        };
        let other = library(&cx.prefs.values.curves)
            .iter()
            .any(|a| a.name == clean.name && *a != clean);
        if other {
            self.question = Some(Question::Replace(clean));
        } else {
            self.store(clean, cx);
        }
    }

    fn store(&mut self, clean: Profile, cx: &mut Cx<'_>) {
        if curve::upsert(&mut cx.prefs.values.curves, &clean) {
            self.p = clean.clone();
            self.saved = clean;
            cx.nav.say(tr("Saved locally"));
        } else {
            cx.nav
                .complain(tr("Cannot save the local library. Export your work."));
        }
    }

    fn import(&mut self, cx: &mut Cx<'_>) {
        // The dialog holds the window up, so a trial ends first.
        self.device.stop_trial(cx.link.bridge());
        let dialog = rfd::FileDialog::new().add_filter("JSON", &["json"]);
        if let Some(path) = dialog.pick_file() {
            self.import_file(&path, cx);
        }
    }

    fn export(&self, cx: &mut Cx<'_>) {
        self.device.stop_trial(cx.link.bridge());
        let suggested = format!("{}.json", self.p.name.trim().replace('/', "-"));
        let dialog = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name(suggested);
        if let Some(path) = dialog.save_file() {
            self.export_to(&path, cx);
        }
    }

    fn import_file(&mut self, path: &std::path::Path, cx: &mut Cx<'_>) {
        let small = std::fs::metadata(path).is_ok_and(|m| m.len() <= 32768);
        let text = small.then(|| std::fs::read_to_string(path).ok()).flatten();
        let Some(doc) = text.and_then(|t| curve::imported(&t)) else {
            cx.nav.complain(tr("Invalid curve file"));
            return;
        };
        match compiled(&doc, cx.v, self.start.side).result.error {
            Some(error) => cx.nav.complain(tr(error)),
            None => self.ask_to_open(doc, Place::File),
        }
    }

    fn export_to(&self, path: &std::path::Path, cx: &mut Cx<'_>) {
        let Some(curve) = self.p.checked() else {
            return cx.nav.complain(tr("Export failed"));
        };
        let json = serde_json::to_string_pretty(&curve).map_err(|e| BridgeError::Export(e.into()));
        match json.and_then(|json| export_curve(path, &json)) {
            Ok(()) => cx.nav.say(tr("Curve exported")),
            Err(e) => cx.nav.fail(&e),
        }
    }

    fn lever(&self, v: &View) -> Option<usize> {
        twin::lever(v, self.start.side)
    }

    fn device_state(&self, v: &View) -> device::State {
        let valid = self.valid(v).is_some();
        device::state(v, self.lever(v), self.p.base, valid)
    }

    fn stop(&self, v: &View, link: &Link, ctx: &egui::Context) {
        let written = self.device.levers();
        let shown = self.lever(v).and_then(|i| u8::try_from(i).ok());
        let shown = shown.filter(|i| written.contains(i) || self.device_state(v).active);
        // Nothing runs on the lever of this page, or the desk does not say which one it is.
        let levers = shown.map_or(written, |lever| [lever].into());
        for lever in levers {
            self.device.stop(link.bridge(), lever, ctx);
        }
    }

    /// A curve is on the lever, or this window sent one that the desk does not show, yet or at all.
    fn stoppable(&self, v: &View) -> bool {
        self.device_state(v).active || self.device.may_run()
    }

    /// In every frame, whatever page is open: another connection has no curve and no question of the last one.
    pub fn follow(&mut self, v: &View) {
        if self.device.follow(v.connection()) {
            self.drop_write();
        }
    }

    /// Before anything is drawn while this page is open: Escape and Space stop the lever, and so
    /// does a window that is left or closed while a trial may run.
    pub fn before(&mut self, ctx: &egui::Context, v: &View, link: &Link) {
        let left = ctx.input(|i| {
            i.viewport().close_requested()
                || i.events
                    .iter()
                    .any(|e| matches!(e, Event::WindowFocused(false)))
        });
        if left {
            self.drop_write();
            self.device.stop_trial(link.bridge());
        }
        if !self.stoppable(v) {
            return;
        }
        let stops = |key: &Key| matches!(key, Key::Escape | Key::Space);
        let pressed = ctx.input_mut(|i| {
            let pressed = i.events.iter().any(
                |e| matches!(e, Event::Key { key, pressed: true, repeat: false, .. } if stops(key)),
            );
            // No other control may act on these keys.
            i.events.retain(|e| match e {
                Event::Key { key, .. } => !stops(key),
                Event::Text(text) => text != " ",
                Event::Copy
                | Event::Cut
                | Event::Paste(_)
                | Event::PasteImage(_)
                | Event::MiddleClickPaste { .. }
                | Event::ModifiersChanged(_)
                | Event::PointerMoved(_)
                | Event::MouseMoved(_)
                | Event::PointerButton { .. }
                | Event::PointerGone
                | Event::Zoom(_)
                | Event::Rotate(_)
                | Event::Ime(_)
                | Event::Touch { .. }
                | Event::MouseWheel { .. }
                | Event::WindowFocused(_)
                | Event::AccessKitActionRequest(_) => true,
            });
            pressed
        });
        if pressed {
            self.drop_write();
            self.stop(v, link, ctx);
        }
    }

    fn drop_write(&mut self) {
        if matches!(self.question, Some(Question::Write(..))) {
            self.question = None;
        }
    }

    fn keys(&mut self, ui: &Ui, cx: &mut Cx<'_>) {
        if self.question.is_some() {
            return;
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
            self.keep(cx);
        }
        if !ui.ctx().text_edit_focused()
            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z))
        {
            self.revert();
        }
    }

    fn answer(&mut self, ui: &Ui, cx: &mut Cx<'_>) {
        let Some(question) = &self.question else {
            return;
        };
        let editor = tr("Haptics editor");
        let (title, text, yes) = match question {
            Question::Replace(_) => (
                editor,
                tr("Replace this saved curve?").to_owned(),
                tr("Save locally"),
            ),
            Question::Delete(_) => (
                editor,
                tr("Delete this curve and its vehicle links?").to_owned(),
                tr("Delete"),
            ),
            Question::Open(..) => (
                editor,
                tr("Discard unsaved curve changes?").to_owned(),
                tr("Discard"),
            ),
            Question::Write(request, text) => {
                let yes = match request.command {
                    CurveCommand::Trial(_) => tr("Test 5 s · 25%"),
                    CurveCommand::Apply(_) | CurveCommand::Stop => tr("Apply for session"),
                };
                (tr("Physical lever"), text.clone(), yes)
            }
        };
        let Some(agreed) = widgets::ask(ui.ctx(), title, &text, yes) else {
            return;
        };
        let question = self.question.take();
        if !agreed {
            return;
        }
        match question {
            Some(Question::Replace(clean)) => self.store(clean, cx),
            Some(Question::Delete(name)) => {
                let values = &mut cx.prefs.values;
                curve::remove(&mut values.curves, &mut values.curve_links, &name);
            }
            Some(Question::Open(next, from)) => self.load(next, from),
            Some(Question::Write(request, _)) => {
                // The desk, the game or the lever may have changed while the question was open.
                let state = self.device_state(cx.v);
                let revision = cx.v.config.as_ref().and_then(|c| c.revision);
                let made_for = match &request.command {
                    CurveCommand::Trial(curve) | CurveCommand::Apply(curve) => Some(curve.revision),
                    CurveCommand::Stop => None,
                };
                if state.gate == crate::haptics_device::Gate::Open
                    && made_for.is_some()
                    && revision == made_for
                {
                    self.device.write(cx.link.bridge(), request, ui.ctx());
                } else {
                    self.device.refuse();
                }
            }
            None => {}
        }
    }

    fn head(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let p = Palette::get();
        let valid = self.valid(cx.v).is_some();
        ui.horizontal(|ui| {
            ui.set_height(44.0);
            let back = Some(Lucide::ArrowLeft);
            if controls::button(ui, back, tr("Back"), kit::Button::Ghost, true).clicked() {
                cx.nav.go(self.start.origin);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let normal = kit::Button::Normal;
                let save = Some(Lucide::Save);
                let primary = kit::Button::Primary;
                if controls::button(ui, save, tr("Save locally"), primary, valid).clicked() {
                    self.keep(cx);
                }
                let export = Some(Lucide::Download);
                if controls::button(ui, export, tr("Export"), normal, valid).clicked() {
                    self.export(cx);
                }
                let import = Some(Lucide::Upload);
                if controls::button(ui, import, tr("Import"), normal, true).clicked() {
                    self.import(cx);
                }
                let undo = Some(Lucide::Undo2);
                let any = !self.undo.is_empty();
                if controls::button(ui, undo, tr("Undo"), normal, any).clicked() {
                    self.revert();
                }
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    let title = RichText::new(tr("Haptics editor")).font(widgets::heading(20.0));
                    ui.add(egui::Label::new(title.color(p.ink)).truncate());
                    let side = widgets::side_name(self.start.side);
                    let locomotive = cx.v.profile.as_ref().map_or("", |c| &c.locomotive);
                    let locomotive = if locomotive.is_empty() {
                        tr("No vehicle")
                    } else {
                        locomotive
                    };
                    let mut line = format!("{side} · {locomotive}");
                    if self.dirty_curve() {
                        line = format!("{line} · {}", tr("Unsaved changes"));
                    }
                    let line = RichText::new(line).size(13.0).color(p.dim);
                    ui.add(egui::Label::new(line).truncate());
                });
            });
        });
        ui.separator();
    }

    /// The directions that an edit changes.
    fn ways(&self) -> Ways {
        if self.both {
            Ways::Both
        } else {
            Ways::One(self.way)
        }
    }

    /// Force scale, damping, spring and friction of the whole curve.
    fn sliders(&mut self, ui: &mut Ui, now: f64) {
        let percent = |v: i32| format!("{v}%");
        let mut next = self.p.clone();
        let mut strength = next.strength.into();
        slider(ui, tr("Force scale"), &mut strength, 25..=100, percent);
        next.strength = u8::try_from(strength).unwrap_or(next.strength);
        let mut damping = next.damping.into();
        slider(ui, tr("Extra damping"), &mut damping, 0..=100, percent);
        next.damping = u8::try_from(damping).unwrap_or(next.damping);
        slider(ui, tr("Return spring"), &mut next.spring, 0..=10, |v| {
            format!("{} N/°", numeric(v))
        });
        slider(ui, tr("Friction"), &mut next.friction, 0..=120, |v| {
            format!("{} N", numeric(v))
        });
        self.change(next, now);
    }

    fn aside(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        let now = ui.input(|i| i.time);
        ui.spacing_mut().item_spacing.y = 8.0;
        let Checked { guard, result } = compiled(&self.p, cx.v, self.start.side);
        let valid = self.p.checked().is_some() && result.error.is_none();
        let side = self.start.side;
        let curve = Released {
            profile: &self.p,
            points: &result.points,
            side,
            valid,
        };
        self.simulator.show(ui, cx, &curve);
        self.sliders(ui, now);
        let state = self.device_state(cx.v);
        if cx.v.live.is_some() {
            if self.was_active && !state.active {
                cx.nav.say(tr("Factory tuning restored"));
            }
            self.was_active = state.active;
        }
        if let Some(action) = device::show(ui, &self.device, state) {
            self.ask_to_write(action, &guard, &result, cx.v);
        }
    }

    /// Takes the curve and the revision of the desk as they are at the click.
    fn ask_to_write(&mut self, action: Action, guard: &Guard, result: &Compiled, v: &View) {
        let lever = self.lever(v).and_then(|i| u8::try_from(i).ok());
        let revision = v.config.as_ref().and_then(|c| c.revision);
        let (Some(lever), Some(revision)) = (lever, revision) else {
            return;
        };
        let curve = Curve {
            revision,
            base: self.p.base,
            strength: self.p.strength,
            damping: self.p.damping,
            points: result.wire(),
        };
        let (command, text) = match action {
            Action::Trial => (
                CurveCommand::Trial(curve),
                tr("Release the lever and clear its travel. Test at 25% for up to five seconds?"),
            ),
            Action::Apply => (
                CurveCommand::Apply(curve),
                tr(
                    "Apply this force curve until the desk disconnects or its lever settings change?",
                ),
            ),
        };
        let mut text = text.to_owned();
        if extra_rest(&result.points, self.p.feel(), guard) {
            let warning = tr(
                "New detent in the power range. Check the release simulation before activation.",
            );
            text = format!("{warning}\n{text}");
        }
        let request = CurveRequest { lever, command };
        self.question = Some(Question::Write(request, text));
    }
}

/// A slider under its name and its value.
fn slider(
    ui: &mut Ui,
    title: &str,
    value: &mut i32,
    range: RangeInclusive<i32>,
    shown: impl FnOnce(i32) -> String,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(13.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(shown(*value)).font(widgets::heading(13.0)));
        });
    });
    let slider = kit::slider(ui, value, range, 1.0);
    slider.widget_info(|| egui::WidgetInfo::slider(true, (*value).into(), title));
}

impl Content for Haptics {
    fn leave(&mut self, link: &Link) {
        self.question = None;
        self.device.stop_trial(link.bridge());
    }

    fn quit(&mut self, bridge: &Bridge) {
        self.device.quit(bridge);
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut Cx<'_>) {
        self.keys(ui, cx);
        self.head(ui, cx);
        let rest = ui.available_rect_before_wrap();
        let side = (rest.width() * 0.32).clamp(325.0, 460.0);
        let (sheet, aside) = rest.split_left_right_at_x(rest.right() - side);
        ui.scope_builder(UiBuilder::new().max_rect(sheet), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("curve-sheet")
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 16.0);
                    self.sheet(ui, cx);
                });
        });
        let line = egui::Stroke::new(1.0, Palette::get().line);
        ui.painter().vline(aside.left(), aside.y_range(), line);
        let mut inside = aside.with_min_x(aside.left() + 16.0);
        if self.stoppable(cx.v) {
            let (rest, bottom) = inside.split_top_bottom_at_y(inside.bottom() - 46.0);
            inside = rest;
            let layout = Layout::top_down_justified(Align::Center);
            ui.scope_builder(UiBuilder::new().max_rect(bottom).layout(layout), |ui| {
                ui.spacing_mut().interact_size.y = 40.0;
                if device::stop_button(ui, true) {
                    self.stop(cx.v, cx.link, ui.ctx());
                }
            });
        }
        ui.scope_builder(UiBuilder::new().max_rect(inside), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("curve-aside")
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 12.0);
                    self.aside(ui, cx);
                });
        });
        self.answer(ui, cx);
    }

    fn dirty(&self) -> bool {
        self.dirty_curve()
    }

    fn discard(&mut self) {
        self.saved = self.p.clone();
    }

    fn open(&mut self, cx: &mut Cx<'_>) {
        let start = cx.nav.curve;
        let link = binding(vehicle(cx.v), start.side);
        let assigned = cx.prefs.values.curve_links.get(&link).and_then(|name| {
            library(&cx.prefs.values.curves)
                .into_iter()
                .find(|p| p.name == *name)
        });
        let initial = assigned.unwrap_or_else(|| {
            let known = feels::factory().iter().find(|f| f.id == start.feel);
            let seed = known.unwrap_or_else(|| feel(feels::usual(start.side)));
            Profile {
                strength: start.strength,
                damping: start.damping,
                ..from_preset(seed, seed.name())
            }
        });
        let device = std::mem::take(&mut self.device);
        *self = Self {
            start,
            device,
            ..Self::default()
        };
        self.load(initial, Place::Library);
    }
}

#[cfg(test)]
#[path = "haptics_tests.rs"]
mod tests;
