//! The page around the 3D desk: the picture, its parts, and the panel of the chosen part.

use cab_bridge::commands::bridge::get_bridge_mode;
use cab_bridge::commands::controller::{CurveRequest, set_curve};
use cab_bridge::settings::BridgeMode;
use cab_bridge_scene::{Part, Shot, Side};
use cab_bridge_ui::{self as kit, Palette, rgb};
use egui::{
    Align, Align2, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, pos2, vec2,
};
use egui_lucide::Lucide;

use crate::i18n::tr;
use crate::lcd::{Lcd, Vehicle};
use crate::page::{Content, Cx, Page};
use crate::ready::{Action, next_step};
use crate::viewport::Shown;
use crate::virtual_desk::VirtualDesk;
use crate::widgets::side_name;
use crate::{desk_stage, screen, signals, sketch, twin, viewport};
use cab_bridge_ui::{INSET, Panels, heading, note, paint_icon, split_panel, title};

/// `panel` is the page beside the desk.
pub fn show(ui: &mut egui::Ui, cx: &mut Cx<'_>, desk: &mut VirtualDesk, panel: &mut dyn Content) {
    let Panels {
        page: stage,
        side: right,
    } = split_panel(ui.max_rect());
    ui.scope_builder(UiBuilder::new().max_rect(stage), |ui| {
        let virtual_one = desk.is_on(cx.v);
        // What is left for the 3D desk.
        let free = panel.picture(ui, cx);
        let solid = free.filter(|_| virtual_one || twin::is_desk(cx.v));
        if let Some(free) = solid {
            // The virtual desk has its controls below the picture, above the dock.
            let below = if virtual_one { 240.0 } else { 0.0 };
            let (above, controls) = free.split_top_bottom_at_y(free.bottom() - below);
            // Big and flat, to click through all of it.
            let flat = desk
                .screen()
                .filter(|_| virtual_one && cx.nav.page == Page::Screen);
            if let Some(lcd) = flat {
                ui.painter().rect_filled(above, 0.0, Palette::get().stage);
                let below_head = above.with_min_y(above.top() + INSET + 74.0);
                ui.scope_builder(UiBuilder::new().max_rect(below_head), |ui| {
                    desk.show_screen(ui, lcd);
                });
            } else {
                // From above the desk is as high as the picture: its upper buttons would lie under the name.
                let above = if cx.nav.page == Page::Buttons {
                    ui.painter().rect_filled(above, 0.0, Palette::get().floor);
                    above.with_min_y(above.top() + INSET + 74.0)
                } else {
                    above
                };
                ui.scope_builder(UiBuilder::new().max_rect(above), |ui| picture(ui, cx, desk));
            }
            if virtual_one {
                let controls = controls.with_max_y(controls.bottom() - INSET - 62.0);
                let controls = controls.with_min_y(controls.top() + 12.0);
                let controls = controls.shrink2(vec2(INSET, 0.0));
                ui.scope_builder(UiBuilder::new().max_rect(controls), |ui| desk.show(ui));
            }
        } else if free.is_some() {
            // Another controller has no picture. Without the first one, the whole desk.
            let parts: Vec<_> = entries(cx).into_iter().skip(1).collect();
            desk_stage::list(ui, cx, &parts);
        }
        head(ui, stage, cx);
        if solid.is_some() {
            camera(ui, stage, cx);
        }
        dock(ui, stage, cx);
    });
    kit::side_panel(ui, right);
    let salt = cx.nav.page;
    kit::column(ui, right, "panel", |ui| {
        kit::scroll(ui, salt, |ui| {
            custom_haptics(ui, cx);
            let page = cx.nav.page;
            if page != Page::Desk && cx.draft.profile(cx.v).is_none() {
                return no_vehicle(ui, cx);
            }
            if page == Page::Desk {
                ready(ui, cx);
            }
            panel.show(ui, cx);
            if page == Page::Desk {
                signals::show(ui, cx);
            }
        });
    });
}

/// Instead of a panel that has nothing to show yet.
fn no_vehicle(ui: &mut egui::Ui, cx: &mut Cx<'_>) {
    let entries = entries(cx);
    let entry = entries.iter().find(|e| e.is_open(cx));
    let name = entry.map_or("", |e| &e.label);
    title(ui, name, Some(tr("First choose the vehicle you drive.")));
    if kit::button(ui, tr("Choose a vehicle"), kit::Button::Primary).clicked() {
        cx.nav.go(Page::Vehicles);
    }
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
        | Page::Vehicles
        | Page::Editor
        | Page::Haptics
        | Page::Service
        | Page::Settings => Shot::Perspective,
    }
}

fn picture(ui: &mut egui::Ui, cx: &mut Cx<'_>, desk: &mut VirtualDesk) {
    let virtual_one = desk.is_on(cx.v);
    let Some(gpu) = cx.gpu else { return };
    let shot = shot(cx);
    cx.desk.follow(shot);
    let mut pose = twin::pose(cx.v);
    if let Some(button) = cx.nav.button.filter(|_| cx.nav.page == Page::Buttons) {
        pose.lights.retain(|l| l.button != button);
        pose.lights
            .push(twin::light(button, rgb(cab_bridge_brand::DARK.live)));
    }
    let own = virtual_one.then(|| desk.screen()).flatten();
    let lcd = own.unwrap_or_else(|| glass(cx));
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
    if !virtual_one && cx.nav.page == Page::Desk && cx.desk.rests_at(Shot::Perspective) {
        desk_stage::labels(ui, cx, stage, &pose);
    }
    let Some(part) = picked else { return };
    if virtual_one {
        return desk.click(part);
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
        let page = twin::live(cx.v).and_then(|l| l.vehicle.as_ref());
        let controls = cx.v.profile.as_ref().map(|p| &p.screen_controls[..]);
        let controls = controls.unwrap_or_default();
        page.map(|page| Vehicle::live(page, controls, twin::theme(cx.v)))
    };
    vehicle.map_or_else(|| Lcd::home(cx.v), Lcd::vehicle)
}

/// Force curves of the haptics editor that are on the desk, with the way back to the presets.
fn custom_haptics(ui: &mut egui::Ui, cx: &Cx<'_>) {
    let Some(live) = twin::live(cx.v).filter(|l| l.custom_mask != 0) else {
        return;
    };
    let title = if live.trial_mask != 0 {
        tr("Test active · max 5 s")
    } else {
        tr("Custom haptics")
    };
    kit::subtitle(ui, title);
    for side in Side::ALL {
        let lever = twin::lever(cx.v, side).filter(|l| live.has_custom_curve(*l));
        let Some(lever) = lever else { continue };
        let label = format!("{} · {}", side_name(side), tr("Stop and restore preset"));
        if kit::button(ui, label, kit::Button::Normal).clicked() {
            let stop = CurveRequest::stop(crate::number::byte(lever));
            cx.link.run_now(move |bridge| set_curve(&stop, bridge));
        }
    }
    ui.add_space(16.0);
}

/// The vehicle.
fn head(ui: &mut egui::Ui, stage: Rect, cx: &mut Cx<'_>) {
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
        note(ui, tr("Active vehicle"));
        let profile = cx.v.profile.as_ref();
        let label = profile.map_or_else(|| tr("Choose a vehicle"), |p| p.title());
        let title = RichText::new(label)
            .font(heading(cab_bridge_ui::size::PAGE))
            .color(p.ink);
        // It leads to another page, so the arrow points there.
        let arrow = kit::icon(Lucide::ChevronRight, 18.0, p.ink);
        let vehicle = egui::Button::new((title, arrow)).frame(false).truncate();
        let named = ui.add(vehicle);
        if named.clicked() {
            cx.nav.go(Page::Vehicles);
        }
        let size = vec2(34.0 * sketch::RATIO, 34.0);
        let at = pos2(named.rect.right() + 12.0, named.rect.center().y - 20.0);
        let place = Rect::from_min_size(at, size);
        // A long name or a narrow window leaves no room for it.
        if place.right() <= head.right() {
            sketch::paint(ui, place, profile.and_then(|p| p.picture.as_deref()));
        }
    });
}

/// The upper right corner of the stage.
fn controls(stage: Rect) -> Rect {
    let corner = pos2(stage.right() - INSET - 260.0, stage.top() + INSET);
    Rect::from_min_size(corner, vec2(260.0, 36.0))
}

/// Where the 3D desk is seen from.
fn camera(ui: &mut egui::Ui, stage: Rect, cx: &mut Cx<'_>) {
    let at = controls(stage);
    let layout = Layout::right_to_left(Align::Center);
    ui.scope_builder(UiBuilder::new().max_rect(at).layout(layout), |ui| {
        let own = shot(cx);
        if own == Shot::Perspective {
            ui.allocate_ui(vec2(140.0, 36.0), |ui| desk_stage::camera(ui, cx));
        }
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

impl Entry {
    fn is_open(&self, cx: &Cx<'_>) -> bool {
        cx.nav.page == self.page && self.lever.is_none_or(|l| l == cx.nav.lever)
    }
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
        all.push(entry(picture, side_name(Side::Drive), Page::Levers, drive));
        let brake = lever(Side::Brake);
        let picture = Lucide::SlidersVertical;
        all.push(entry(picture, side_name(Side::Brake), Page::Levers, brake));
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
    let font = FontId::proportional(cab_bridge_ui::size::BODY);
    let entries = entries(cx);
    let width = |e: &Entry| {
        let text = ui
            .painter()
            .layout_no_wrap(e.label.clone(), font.clone(), p.ink);
        text.size().x + 50.0
    };
    let mut widths: Vec<f32> = entries.iter().map(width).collect();
    // A foreign controller can have more levers than fit: then only their pictures.
    let short = widths.iter().sum::<f32>() + 12.0 > stage.width() - 2.0 * INSET;
    if short {
        widths.fill(42.0);
    }
    let size = vec2(widths.iter().sum::<f32>() + 12.0, 52.0);
    let centre = pos2(stage.center().x, stage.bottom() - INSET - size.y / 2.0);
    let card = Rect::from_center_size(centre, size);
    let border = Stroke::new(1.0, p.line);
    ui.painter()
        .rect(card, kit::FRAME, p.card, border, StrokeKind::Inside);
    let mut left = card.left() + 6.0;
    for (entry, width) in entries.iter().zip(widths) {
        let rect = Rect::from_min_size(pos2(left, card.top() + 6.0), vec2(width, size.y - 12.0));
        left += width;
        let id = ui.scope_id().with(("dock", &entry.label));
        let button = ui.interact(rect, id, Sense::click());
        let active = entry.is_open(cx);
        button.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, active, &entry.label)
        });
        let ink = if active { p.ink } else { p.dim };
        if active || button.hovered() || button.has_focus() {
            // Not the colour of the main button: this one says where you are.
            let fill = if active { p.chosen } else { p.hover };
            ui.painter().rect_filled(rect, kit::RADIUS, fill);
        }
        kit::focus_ring(ui, &button);
        let middle = rect.left_center();
        paint_icon(ui, entry.picture, middle + vec2(21.0, 0.0), kit::ICON, ink);
        if !short {
            let at = middle + vec2(38.0, 0.0);
            ui.painter()
                .text(at, Align2::LEFT_CENTER, &entry.label, font.clone(), ink);
        }
        // The levers share a page, and its keys open the one that was last.
        let keys = entry.page.keys().filter(|_| entry.lever.is_none());
        let button = kit::with_keys(button, &entry.label, keys);
        if button.clicked() {
            go(cx, entry);
        }
    }
}

/// Whoever never connected a desk may have none yet, or one with Wi-Fi.
fn first_steps(ui: &mut egui::Ui, cx: &mut Cx<'_>) {
    let new = cab_bridge::commands::serial::get_last_serial(cx.link.bridge()).is_none();
    if !new {
        return;
    }
    ui.add_space(8.0);
    note(ui, tr("A desk with Wi-Fi is chosen in the settings."));
    ui.add_space(8.0);
    let without = tr("Try it without a desk");
    if kit::button(ui, without, kit::Button::Normal).clicked() {
        cx.nav.virtual_desk = Some(true);
    }
}

fn ready(ui: &mut egui::Ui, cx: &mut Cx<'_>) {
    let p = Palette::get();
    let sending = get_bridge_mode(cx.link.bridge()) == BridgeMode::Mqtt;
    let step = next_step(cx.v, sending);
    let blocked = step.as_ref().filter(|s| s.blocks);
    let (picture, color, title) = match (blocked, &cx.v.port) {
        (None, _) => (Lucide::CircleCheck, p.success, tr("Ready to drive")),
        (_, None) if cx.v.reconnecting => (Lucide::Unplug, p.dim, tr("Looking for the desk")),
        (_, None) => (Lucide::Unplug, p.dim, tr("Connect the desk")),
        _ => (Lucide::CircleAlert, p.warning, tr("Before driving")),
    };
    let hint = step
        .as_ref()
        .map_or_else(|| tr("All set. You can drive."), |s| &*s.text);
    kit::status_title(ui, picture, color, title, hint);
    if let Some(action) = step.and_then(|s| s.action) {
        let kind = if action == Action::Stop {
            kit::Button::Normal
        } else {
            kit::Button::Primary
        };
        let clicked = kit::button(ui, action.label(), kind).clicked();
        if action == Action::Connect {
            first_steps(ui, cx);
        }
        ui.add_space(12.0);
        if clicked {
            match action {
                // Only the search ends: the next start still connects by itself.
                Action::Stop => cx.link.take_over(),
                Action::Connect => {
                    if !cx.link.connect() {
                        cx.nav.go(Page::Settings);
                    }
                }
                Action::TurnOn => cx.link.set_bridge_mode(BridgeMode::Mqtt),
                Action::Calibrate(lever) => cx.nav.calibrate(lever),
                Action::Settings => cx.nav.go(Page::Settings),
                Action::Vehicles => cx.nav.go(Page::Vehicles),
                Action::Service => cx.nav.go(Page::Service),
            }
        }
    }
}
