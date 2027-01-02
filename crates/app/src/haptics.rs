//! The editor of force curves.

use std::ops::RangeInclusive;

use cab_bridge_ui as kit;
use egui::{Align, Event, Key, Layout, Modifiers, Ui, UiBuilder};
use egui_lucide::Lucide;

use cab_bridge::commands::controller::{Curve, CurveCommand, CurveRequest, export_curve};
use cab_bridge::error::BridgeError;
use cab_bridge::state::Bridge;
use cab_bridge_scene::Side;

use crate::haptics_controls::numeric;
use crate::haptics_curve::{
    self as curve, Compiled, Guard, Profile, Way, Ways, binding, compile, extra_rest, feel,
    from_preset, library, protected_range,
};
use crate::haptics_device::{self as device, Action, Device};
use crate::haptics_simulator::Released;
use crate::haptics_simulator::Simulator;
use crate::i18n::{self, Value, tr};
use crate::live::{Link, View};
use crate::page::{Content, CurveStart, Cx};
use crate::{feels, twin, widgets};
use cab_bridge_ui::Palette;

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
    /// What was undone, until the next change.
    redo: Vec<Profile>,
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
            redo: Vec::new(),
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
        self.redo.clear();
        self.changed_at = now;
        self.simulator.pause();
        self.p = next;
    }

    fn revert(&mut self) {
        let Some(previous) = self.undo.pop() else {
            return;
        };
        self.redo.push(std::mem::replace(&mut self.p, previous));
        self.simulator.pause();
        self.changed_at = f64::NEG_INFINITY;
    }

    fn repeat(&mut self) {
        let Some(next) = self.redo.pop() else {
            return;
        };
        self.undo.push(std::mem::replace(&mut self.p, next));
        self.simulator.pause();
        self.changed_at = f64::NEG_INFINITY;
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
        self.redo.clear();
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
            cx.nav.say(tr(
                "Saved on this computer. The lever feels it once you apply it.",
            ));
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
        // The button was there before the last typed value.
        if self.valid(cx.v).is_none() {
            return cx.nav.complain(tr("Correct the graph before testing."));
        }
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
            return cx.nav.complain(tr(
                "Export failed. Choose another folder or check the free space.",
            ));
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

    /// True when the curve is to be saved, after the focused field has taken what was typed in it.
    fn keys(&mut self, ui: &Ui) -> bool {
        if self.question.is_some() {
            return false;
        }
        let save = ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S));
        if save {
            // A field takes its value when it is left.
            ui.memory_mut(|m| m.focused().inspect(|id| m.surrender_focus(*id)));
        }
        match widgets::step_keys(ui) {
            Some(widgets::Step::Undo) => self.revert(),
            Some(widgets::Step::Redo) => self.repeat(),
            None => {}
        }
        save
    }

    fn answer(&mut self, ui: &Ui, cx: &mut Cx<'_>) {
        let Some(question) = &self.question else {
            return;
        };
        let editor = tr("Haptics editor");
        let named = |pattern, name| i18n::format(pattern, &[Value::new("name", name)]);
        let (title, text, yes) = match question {
            Question::Replace(curve) => (
                editor,
                named(
                    /* tr */ "Replace the saved curve '{name}'?",
                    &curve.name,
                ),
                tr("Replace"),
            ),
            Question::Delete(name) => (
                editor,
                named(
                    /* tr */ "Delete the curve '{name}' and its vehicle links?",
                    name,
                ),
                tr("Delete"),
            ),
            Question::Open(..) => return self.ask_to_replace(ui, cx),
            Question::Write(request, text) => {
                let yes = match request.command {
                    CurveCommand::Trial(_) => tr("Test 5 s · 25 %"),
                    CurveCommand::Apply(_) | CurveCommand::Stop => tr("Apply for session"),
                };
                (tr("Physical lever"), text.clone(), yes)
            }
        };
        let ask = if matches!(question, Question::Write(..)) {
            kit::ask
        } else {
            kit::ask_danger
        };
        let Some(agreed) = ask(ui.ctx(), title, &text, yes) else {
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
            Some(Question::Open(..)) | None => {}
        }
    }

    /// Another curve is to be opened over unsaved changes.
    fn ask_to_replace(&mut self, ui: &Ui, cx: &mut Cx<'_>) {
        let Some(answer) = widgets::ask_to_save(ui.ctx()) else {
            return;
        };
        let Some(Question::Open(next, from)) = self.question.take() else {
            return;
        };
        match answer {
            kit::Unsaved::Stay => return,
            kit::Unsaved::Discard => {}
            kit::Unsaved::Save => {
                self.keep(cx);
                // Refused, or it would replace another curve.
                if self.dirty_curve() {
                    return;
                }
            }
        }
        self.load(next, from);
    }

    /// Returns what was clicked.
    fn head(&self, ui: &mut Ui, cx: &Cx<'_>) -> Option<Top> {
        let valid = self.valid(cx.v).is_some();
        let locomotive = cx.v.profile.as_ref().map_or("", |c| &c.locomotive);
        let locomotive = if locomotive.is_empty() {
            tr("No vehicle")
        } else {
            locomotive
        };
        let mut note = format!("{} · {locomotive}", widgets::side_name(self.start.side));
        if self.dirty_curve() {
            note = format!("{note} · {}", tr("Unsaved changes"));
        }
        let head = kit::EditorHead {
            title: tr("Haptics editor"),
            note: &note,
        };
        let mut clicked = None;
        let back = kit::editor_head(ui, &head, |ui| {
            let normal = kit::Button::Normal;
            let save = Some(Lucide::Save);
            let primary = kit::Button::Primary;
            if kit::action(ui, save, tr("Save locally"), primary, valid).clicked() {
                clicked = Some(Top::Save);
            }
            let export = Some(Lucide::Download);
            if kit::action(ui, export, tr("Export"), normal, valid).clicked() {
                clicked = Some(Top::Export);
            }
            let import = Some(Lucide::Upload);
            if kit::action(ui, import, tr("Import"), normal, true).clicked() {
                clicked = Some(Top::Import);
            }
            let undo = Some(Lucide::Undo2);
            let any = !self.undo.is_empty();
            if kit::action(ui, undo, tr("Undo"), normal, any).clicked() {
                clicked = Some(Top::Undo);
            }
        });
        if back { Some(Top::Back) } else { clicked }
    }

    fn act(&mut self, top: Top, cx: &mut Cx<'_>) {
        match top {
            Top::Back => cx.nav.go(self.start.origin),
            Top::Save => self.keep(cx),
            Top::Export => self.export(cx),
            Top::Import => self.import(cx),
            Top::Undo => self.revert(),
        }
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
        let percent = |v: i32| format!("{v} %");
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
                tr("Release the lever and clear its travel. Test at 25 % for up to five seconds?"),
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

/// The buttons at the top of the page.
#[derive(Clone, Copy)]
enum Top {
    Back,
    Save,
    Export,
    Import,
    Undo,
}

/// A slider under its name and its value.
fn slider(
    ui: &mut Ui,
    title: &str,
    value: &mut i32,
    range: RangeInclusive<i32>,
    shown: impl FnOnce(i32) -> String,
) {
    let value_text = kit::strong(shown(*value));
    kit::ends(
        ui,
        |ui| {
            ui.label(title);
        },
        |ui| ui.label(value_text),
    );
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
        let save = self.keys(ui);
        let clicked = self.head(ui, cx);
        let rest = ui.available_rect_before_wrap();
        let side = (rest.width() * 0.32).clamp(325.0, 460.0);
        let (sheet, aside) = rest.split_left_right_at_x(rest.right() - side);
        ui.scope_builder(
            UiBuilder::new().max_rect(sheet.with_max_x(sheet.right() - kit::INSET)),
            |ui| {
                kit::scroll(ui, "curve-sheet", |ui| self.sheet(ui, cx));
            },
        );
        let line = egui::Stroke::new(1.0, Palette::get().line);
        ui.painter().vline(aside.left(), aside.y_range(), line);
        let mut inside = aside.with_min_x(aside.left() + kit::INSET);
        if self.stoppable(cx.v) {
            let (rest, bottom) = inside.split_top_bottom_at_y(inside.bottom() - 46.0);
            inside = rest;
            let layout = Layout::top_down_justified(Align::Center);
            ui.scope_builder(UiBuilder::new().max_rect(bottom).layout(layout), |ui| {
                ui.spacing_mut().interact_size.y = 36.0;
                if device::stop_button(ui, true) {
                    self.stop(cx.v, cx.link, ui.ctx());
                }
            });
        }
        ui.scope_builder(UiBuilder::new().max_rect(inside), |ui| {
            kit::scroll(ui, "curve-aside", |ui| self.aside(ui, cx));
        });
        // Only now has every field taken what was typed in it.
        if let Some(top) = clicked.or_else(|| save.then_some(Top::Save)) {
            self.act(top, cx);
        }
        self.answer(ui, cx);
    }

    fn dirty(&self) -> bool {
        self.dirty_curve()
    }

    fn discard(&mut self) {
        self.saved = self.p.clone();
    }

    fn save(&mut self, cx: &mut Cx<'_>) -> bool {
        self.keep(cx);
        true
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
