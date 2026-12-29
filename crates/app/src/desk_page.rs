//! The page round the 3D desk: the picture, its parts, and the panel of the chosen part.

use dragon_bridge::commands::bridge::get_bridge_mode;
use dragon_bridge::commands::controller::{CurveRequest, set_curve};
use dragon_bridge::settings::BridgeMode;
use dragon_bridge_scene::{Part, Shot, Side};
use dragon_bridge_ui::{self as kit, Palette, rgb};
use egui::{
    Align, Align2, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, pos2, vec2,
};
use egui_lucide::Lucide;

use crate::demo::Demo;
use crate::i18n::tr;
use crate::lcd::Lcd;
use crate::page::{Content, Cx, Page};
use crate::ready::{Action, next_step};
use crate::viewport::Shown;
use crate::widgets::{Panels, eyebrow, heading, icon, jump, note, side_name, split_panel, title};
use crate::{desk_stage, first_run, screen, signals, twin, viewport};

const INSET: f32 = 28.0;
/// The strip of the scroll bar, beside the content.
const BAR: f32 = 14.0;

/// `panel` is the page beside the desk, None for the first page.
pub fn show(
    ui: &mut egui::Ui,
    cx: &mut Cx<'_>,
    demo: &mut Demo,
    mut panel: Option<&mut dyn Content>,
) {
    let Panels {
        page: stage,
        side: right,
    } = split_panel(ui.max_rect());
    ui.scope_builder(UiBuilder::new().max_rect(stage), |ui| {
        let modular = demo.is_on() || twin::is_desk(cx.v);
        let replaced = !demo.is_on()
            && match panel.as_deref_mut() {
                Some(page) => page.picture(ui, cx),
                None if !modular => {
                    // Without the first one, the whole desk.
                    let parts: Vec<_> = entries(cx).into_iter().skip(1).collect();
                    desk_stage::list(ui, cx, &parts);
                    true
                }
                None => false,
            };
        // The first page, and one without a flat picture of its own.
        let flat = !replaced && !demo.is_on() && cx.nav.flat;
        if flat {
            desk_stage::flat(ui, cx);
        } else if !replaced {
            // The demo keeps its controls below the picture, above the dock.
            let below = if demo.is_on() { 210.0 } else { 0.0 };
            let (above, controls) = stage.split_top_bottom_at_y(stage.bottom() - below);
            ui.scope_builder(UiBuilder::new().max_rect(above), |ui| picture(ui, cx, demo));
            if demo.is_on() {
                let controls = controls.with_max_y(controls.bottom() - INSET - 62.0);
                let controls = controls.shrink2(vec2(INSET, 0.0));
                ui.scope_builder(UiBuilder::new().max_rect(controls), |ui| demo.show(ui));
            }
        }
        let switch = modular.then_some(!replaced && !flat);
        head(ui, stage, cx, demo.is_on(), switch);
        dock(ui, stage, cx);
    });
    let p = Palette::get();
    ui.painter().rect_filled(right, 0.0, p.card);
    ui.painter()
        .vline(right.left(), right.y_range(), Stroke::new(1.0, p.line));
    let room = right.shrink(INSET);
    ui.scope_builder(
        UiBuilder::new().max_rect(room.with_max_x(room.right() + BAR)),
        |ui| {
            egui::ScrollArea::vertical()
                .id_salt(cx.nav.page)
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.set_max_width(room.width());
                    custom_haptics(ui, cx);
                    match panel {
                        Some(_) if demo.is_on() && demo.panel(ui, cx.nav.page) => {}
                        Some(panel) => panel.show(ui, cx),
                        None if demo.is_on() => {
                            title(ui, tr("Local demo"));
                            parts(ui, cx, true);
                        }
                        None => {
                            ready(ui, cx);
                            first_run::show(ui, cx);
                            parts(ui, cx, false);
                        }
                    }
                });
        },
    );
}

/// The number of a lever, also before the desk told it.
pub fn lever_number(cx: &Cx<'_>, side: Side) -> usize {
    let [drive, brake] = twin::levers(cx.v);
    let drive = drive.unwrap_or(0);
    match side {
        Side::Drive => drive,
        Side::Brake => brake.unwrap_or_else(|| usize::from(drive == 0)),
    }
}

fn shot(cx: &Cx<'_>) -> Shot {
    match cx.nav.page {
        Page::Levers if cx.nav.lever == lever_number(cx, Side::Brake) => Shot::TrainBrake,
        Page::Levers => Shot::DriveLever,
        Page::Buttons => Shot::Buttons,
        Page::Screen => Shot::Screen,
        Page::Desk
        | Page::Telemetry
        | Page::Vehicles
        | Page::Editor
        | Page::Haptics
        | Page::Service
        | Page::Settings => Shot::Perspective,
    }
}

fn picture(ui: &mut egui::Ui, cx: &mut Cx<'_>, demo: &mut Demo) {
    let Some(gpu) = cx.gpu else { return };
    let shot = shot(cx);
    cx.desk.follow(shot);
    let mut pose = twin::pose(cx.v);
    if let Some(button) = cx.nav.button.filter(|_| cx.nav.page == Page::Buttons) {
        pose.lights.retain(|l| l.button != button);
        pose.lights.push(twin::light(button, rgb(0xff_ba_33)));
    }
    let lcd = glass(cx);
    let stage = ui.max_rect();
    let picked = cx.desk.show(
        ui,
        gpu,
        Shown {
            pose: &pose,
            backdrop: viewport::backdrop(),
            lcd,
        },
    );
    if !demo.is_on() && cx.nav.page == Page::Desk && cx.desk.rests_at(Shot::Perspective) {
        desk_stage::labels(ui, cx, stage, &pose);
    }
    let Some(part) = picked else { return };
    if demo.is_on() {
        return demo.input(part);
    }
    match part {
        Part::Lever(side) => cx.nav.open_lever(lever_number(cx, side)),
        Part::Knob(_) | Part::Screen => cx.nav.go(Page::Screen),
        Part::Button(number) => {
            cx.nav.button = Some(number);
            cx.nav.go(Page::Buttons);
        }
    }
}

/// The screen page shows what is being edited, every other one what the desk shows.
fn glass(cx: &Cx<'_>) -> Lcd {
    let vehicle = if cx.nav.page == Page::Screen {
        Some(screen::preview(cx))
    } else {
        twin::live(cx.v).and_then(|l| l.vehicle.clone())
    };
    vehicle.map_or_else(|| Lcd::driving(cx.v), Lcd::vehicle)
}

/// Force curves of the haptics editor that are on the desk, with the way back to the presets.
fn custom_haptics(ui: &mut egui::Ui, cx: &Cx<'_>) {
    let Some(live) = twin::live(cx.v).filter(|l| l.custom_mask != 0) else {
        return;
    };
    let p = Palette::get();
    let title = if live.trial_mask != 0 {
        tr("Test active · max 5 s")
    } else {
        tr("Custom haptics")
    };
    ui.label(RichText::new(title).font(heading(15.0)).color(p.ink));
    for side in Side::ALL {
        let lever = twin::lever(cx.v, side).filter(|l| live.has_custom_curve(*l));
        let Some(lever) = lever else { continue };
        let label = format!("{} · {}", side_name(side), tr("Stop and restore preset"));
        if kit::button(ui, label, kit::Button::Normal).clicked() {
            let stop = CurveRequest::stop(crate::number::byte(lever));
            cx.run(move |bridge| set_curve(&stop, bridge));
        }
    }
    ui.add_space(16.0);
}

/// `solid` is whether the desk is shown in 3D, None for a controller that has no 3D picture.
fn head(ui: &mut egui::Ui, stage: Rect, cx: &mut Cx<'_>, demo: bool, solid: Option<bool>) {
    let p = Palette::get();
    let head = Rect::from_min_size(
        stage.min + vec2(INSET, INSET),
        vec2(stage.width() - 2.0 * INSET - 260.0, 74.0),
    );
    // The close view of the glass reaches under the name: a band keeps it readable.
    if cx.nav.page == Page::Screen {
        let mut band = stage;
        band.set_bottom(head.bottom());
        ui.painter().rect_filled(band, 0.0, p.stage);
    }
    ui.scope_builder(UiBuilder::new().max_rect(head), |ui| {
        eyebrow(ui, tr(if demo { "Local demo" } else { "Active vehicle" }));
        let profile = cx.v.profile.as_ref();
        let label = profile.map_or_else(|| tr("Choose a vehicle"), |p| p.title());
        let title = RichText::new(label).font(heading(30.0)).color(p.ink);
        let vehicle = ui.add_enabled(!demo, egui::Button::new(title).frame(false));
        if vehicle.clicked() {
            cx.nav.go(Page::Vehicles);
        }
        let at = vehicle.rect.right_center() + vec2(14.0, 2.0);
        icon(ui, Lucide::ChevronDown, at, 18.0, p.ink);
    });
    let at = Rect::from_min_size(
        pos2(stage.right() - INSET - 260.0, stage.top() + INSET),
        vec2(260.0, 34.0),
    );
    let layout = Layout::right_to_left(Align::Center);
    ui.scope_builder(UiBuilder::new().max_rect(at).layout(layout), |ui| {
        if cx.nav.page != Page::Telemetry
            && kit::button(ui, tr("Telemetry"), kit::Button::Normal).clicked()
        {
            cx.nav.go(Page::Telemetry);
        }
        // Buttons of other modules and other controllers have only the flat picture.
        if let Some(solid) = solid.filter(|solid| !demo && (*solid || cx.nav.flat)) {
            let other = if solid { "2D" } else { "3D" };
            if kit::button(ui, other, kit::Button::Normal).clicked() {
                cx.nav.flat = solid;
            }
        }
    });
    if solid != Some(true) {
        return;
    }
    let at = at.translate(vec2(0.0, 44.0));
    ui.scope_builder(UiBuilder::new().max_rect(at).layout(layout), |ui| {
        let own = shot(cx);
        ui.allocate_ui(vec2(140.0, 36.0), |ui| desk_stage::camera(ui, cx, own));
        if cx.desk.turned() && kit::button(ui, tr("Reset view"), kit::Button::Normal).clicked() {
            cx.desk.look(own);
        }
    });
}

pub struct Entry {
    pub picture: Lucide,
    pub label: String,
    pub page: Page,
    /// The lever behind it.
    pub lever: Option<usize>,
}

/// The parts of the controller. One that is not the desk has its own levers.
fn entries(cx: &Cx<'_>) -> Vec<Entry> {
    let entry = |picture, label: &str, page, lever| Entry {
        picture,
        label: label.into(),
        page,
        lever,
    };
    let mut all = vec![entry(Lucide::Box, tr("Whole desk"), Page::Desk, None)];
    if twin::is_desk(cx.v) {
        let lever = |side| Some(lever_number(cx, side));
        let drive = lever(Side::Drive);
        let picture = Lucide::Joystick;
        all.push(entry(picture, tr("Drive lever"), Page::Levers, drive));
        let brake = lever(Side::Brake);
        let picture = Lucide::SlidersVertical;
        all.push(entry(picture, tr("Train brake"), Page::Levers, brake));
    } else if let Some(profile) = cx.draft.profile(cx.v) {
        for axis in &profile.axes {
            let lever = Some(axis.index.into());
            all.push(entry(Lucide::Joystick, &axis.name, Page::Levers, lever));
        }
    }
    let buttons = Lucide::LayoutGrid;
    all.push(entry(buttons, tr("Buttons"), Page::Buttons, None));
    all.push(entry(Lucide::Monitor, tr("Screen"), Page::Screen, None));
    all
}

pub fn go(cx: &mut Cx<'_>, entry: &Entry) {
    match entry.lever {
        Some(lever) => cx.nav.open_lever(lever),
        None => cx.nav.go(entry.page),
    }
}

/// The parts of the desk below the picture.
fn dock(ui: &egui::Ui, stage: Rect, cx: &mut Cx<'_>) {
    let p = Palette::get();
    let font = FontId::proportional(14.0);
    let entries = entries(cx);
    let width = |e: &Entry| {
        let text = ui
            .painter()
            .layout_no_wrap(e.label.clone(), font.clone(), p.ink);
        text.size().x + 50.0
    };
    let widths: Vec<f32> = entries.iter().map(width).collect();
    let size = vec2(widths.iter().sum::<f32>() + 12.0, 52.0);
    let centre = pos2(stage.center().x, stage.bottom() - INSET - size.y / 2.0);
    let card = Rect::from_center_size(centre, size);
    let border = Stroke::new(1.0, p.line);
    ui.painter()
        .rect(card, 10.0, p.card, border, StrokeKind::Inside);
    let mut left = card.left() + 6.0;
    for (entry, width) in entries.iter().zip(widths) {
        let rect = Rect::from_min_size(pos2(left, card.top() + 6.0), vec2(width, size.y - 12.0));
        left += width;
        let id = ui.scope_id().with(("dock", &entry.label));
        let button = ui.interact(rect, id, Sense::click());
        let active = cx.nav.page == entry.page && entry.lever.is_none_or(|l| l == cx.nav.lever);
        button.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, active, &entry.label)
        });
        let ink = if active { p.on_primary } else { p.dim };
        if active || button.hovered() || button.has_focus() {
            let fill = if active { p.primary } else { p.hover };
            ui.painter().rect_filled(rect, 7.0, fill);
        }
        let middle = rect.left_center();
        icon(ui, entry.picture, middle + vec2(21.0, 0.0), 17.0, ink);
        let at = middle + vec2(38.0, 0.0);
        ui.painter()
            .text(at, Align2::LEFT_CENTER, &entry.label, font.clone(), ink);
        if button.clicked() {
            go(cx, entry);
        }
    }
}

fn ready(ui: &mut egui::Ui, cx: &mut Cx<'_>) {
    let p = Palette::get();
    let sending = get_bridge_mode(cx.link.bridge()) == BridgeMode::Mqtt;
    let step = next_step(cx.v, sending);
    let (picture, color, title) = match (&step, &cx.v.port) {
        (None, _) => (Lucide::CircleCheck, p.success, tr("Ready to drive")),
        (_, None) => (Lucide::Unplug, p.dim, tr("Connect the desk")),
        _ => (Lucide::CircleAlert, p.warning, tr("Before driving")),
    };
    ui.horizontal(|ui| {
        let (at, _) = ui.allocate_exact_size(vec2(32.0, 34.0), Sense::hover());
        icon(ui, picture, at.center(), 28.0, color);
        ui.label(RichText::new(title).font(heading(22.0)).color(p.ink));
    });
    note(
        ui,
        step.as_ref()
            .map_or_else(|| tr("All set. You can drive."), |s| s.text),
    );
    if let Some(action) = step.and_then(|s| s.action) {
        ui.add_space(10.0);
        if kit::button(ui, action.label(), kit::Button::Primary).clicked() {
            match action {
                Action::Stop => cx.link.disconnect(),
                Action::Connect => {
                    if !cx.link.connect() {
                        cx.nav.go(Page::Settings);
                    }
                }
                Action::TurnOn => cx.link.send_to_game(),
                Action::Calibrate(lever) => cx.nav.calibrate(lever),
                Action::Settings => cx.nav.go(Page::Settings),
                Action::Vehicles => cx.nav.go(Page::Vehicles),
                Action::Service => cx.nav.go(Page::Service),
            }
        }
    }
    signals::show(ui, cx);
}

fn parts(ui: &mut egui::Ui, cx: &mut Cx<'_>, demo: bool) {
    ui.add_space(26.0);
    eyebrow(ui, tr("Desk components"));
    for entry in entries(cx).iter().skip(1) {
        let part = entry.lever.and_then(|lever| twin::position(cx.v, lever));
        let percent = part.map(|part| format!("{:.0}%", part * 100.0));
        if jump(ui, entry.picture, &entry.label, None, percent.as_deref()).clicked() {
            go(cx, entry);
        }
    }
    if demo {
        return;
    }
    let (check, detail) = (tr("Check the desk"), tr("Tests and diagnostics"));
    if jump(ui, Lucide::Wrench, check, Some(detail), None).clicked() {
        cx.nav.go(Page::Service);
    }
}
