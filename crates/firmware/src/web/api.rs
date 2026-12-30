//! What the app reads. See crates/app/src/controller.rs.

use super::letters;
use crate::config::{Config, Theme};
use crate::desk::{Desk, VERSION};
use crate::feels::Feel;
use crate::http::{self, Response, Status};
use crate::lever::{LeverConfig, LeverKind, Position, Source};
use crate::platform::Platform;
use crate::screen::{Screen, VehicleRows};
use crate::state::{CurveUse, LeverState};
use alloc::borrow::Cow;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConfigJson {
    board: &'static str,
    version: &'static str,
    has_wifi: bool,
    revision: u32,
    layout: u8,
    gamepad: u8,
    brightness: u8,
    /// 0 dark, 1 light.
    theme: u8,
    dim_lamps: u8,
    glow: u8,
    volume: u8,
    language: u8,
    direction: u8,
    ssid: String,
    has_pass: bool,
    levers: Vec<LeverJson>,
}

#[derive(Serialize)]
struct LeverJson {
    source: u8,
    /// A bit for each stored point: low, neutral, high.
    points: u8,
    zone: f32,
    emergency: f32,
    brake: u8,
    low: u16,
    neutral: u16,
    high: u16,
    feel: u8,
    strength: u8,
    damping: u8,
}

/// A lever that is not used has the number 0 as its source.
fn lever(lever: Option<&LeverConfig>) -> LeverJson {
    let number = lever.map_or(0, |lever| lever.source.number());
    let empty = || LeverConfig::new(Source::Angle, LeverKind::Drive);
    let lever = lever.copied().unwrap_or_else(empty);
    let bits = [(lever.low, 1), (lever.neutral, 2), (lever.high, 4)];
    let stored = bits.iter().filter(|(point, _)| point.is_some());
    let raw = |point: Option<crate::lever::Raw>| point.unwrap_or_default().0;
    LeverJson {
        source: number,
        points: stored.map(|(_, bit)| bit).sum(),
        zone: f32::from(lever.zone.get()) / 10.0,
        emergency: f32::from(lever.emergency.get()) / 10.0,
        brake: (lever.kind == LeverKind::Brake).into(),
        low: raw(lever.low),
        neutral: raw(lever.neutral),
        high: raw(lever.high),
        feel: lever.haptics.feel.map_or(0, Feel::number),
        strength: lever.haptics.strength.get(),
        damping: lever.haptics.damping.get(),
    }
}

fn json(value: &impl Serialize) -> Response {
    // Only numbers and texts: this cannot fail but for a lack of memory.
    let text = serde_json::to_string(value).unwrap_or_default();
    Response::new(Status::Ok, http::JSON, Vec::from([Cow::Owned(text)]))
        .with("Cache-Control: no-store")
}

pub fn config<P: Platform>(desk: &Desk<P>) -> Response {
    let config: &Config = &desk.config;
    let direction = config.direction.map(Source::Module);
    json(&ConfigJson {
        board: P::NAME,
        version: VERSION,
        has_wifi: P::HAS_RADIO,
        revision: desk.revision(),
        layout: config.layout as u8,
        gamepad: config.gamepad.into(),
        brightness: config.brightness.get(),
        theme: (config.theme == Theme::Light).into(),
        dim_lamps: config.lamps.dim.into(),
        glow: config.lamps.glow.into(),
        volume: config.volume.get(),
        language: config.language as u8,
        direction: direction.map_or(0, Source::number),
        ssid: String::from_utf8_lossy(&config.network.name).into_owned(),
        has_pass: !config.network.password.is_empty(),
        levers: config
            .levers
            .iter()
            .map(|one| lever(one.as_ref()))
            .collect(),
    })
}

#[derive(Serialize)]
struct ReadingJson {
    value: u16,
    raw: u16,
    status: u8,
    agc: u8,
    #[serde(flatten)]
    motor: Option<MotorJson>,
}

#[derive(Serialize)]
struct MotorJson {
    motor: u8,
    fault: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<i32>,
}

#[derive(Serialize)]
struct VehicleJson {
    /// -1 for none.
    selected: i32,
    mode: u8,
    rows: Vec<[String; 2]>,
}

fn vehicle(shown: &VehicleRows) -> Option<VehicleJson> {
    let selected = shown.selected.and_then(|row| i32::try_from(row).ok());
    (!shown.rows.is_empty()).then(|| VehicleJson {
        selected: selected.unwrap_or(-1),
        mode: match (shown.confirming, shown.choosing) {
            (true, _) => 2,
            (false, true) => 1,
            (false, false) => 0,
        },
        rows: shown
            .rows
            .iter()
            .map(|row| [letters(&row.label), letters(&row.value)])
            .collect(),
    })
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "the JSON of the app, one field for each fact"
)]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StateJson {
    levers: Vec<ReadingJson>,
    buttons: String,
    expander: bool,
    menu_turn: u8,
    light_turn: u8,
    /// The light knob is bit 0, the menu knob bit 1.
    knob_push: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    vehicle: Option<VehicleJson>,
    custom_mask: u8,
    trial_mask: u8,
    lights: String,
    lost: u8,
    playing: bool,
    weak_five: bool,
    lamp_short: bool,
    lamp_volts: bool,
    lamp_supply: bool,
    power_board: bool,
    port_mv: i32,
    modules: u8,
    revision: u32,
    sweeping: bool,
    app: bool,
    wifi: String,
}

/// A bit for each lever that is like this.
fn mask(levers: &[LeverState], is: impl Fn(&LeverState) -> bool) -> u8 {
    let which = levers.iter().enumerate().filter(|(_, lever)| is(lever));
    which.fold(0, |mask, (number, _)| mask | 1 << number)
}

pub fn state<P: Platform>(desk: &mut Desk<P>, screen: Option<&Screen>) -> Response {
    let state = desk.state();
    let wifi = desk.wifi_status();
    let levers = state
        .levers
        .iter()
        .zip(&state.axes)
        .zip(&desk.config.levers);
    let levers = levers.map(|((now, at), lever)| {
        let module = lever.and_then(|lever| lever.source.module());
        let motor = module.map(|module| state.motors.of(module));
        ReadingJson {
            value: at.unwrap_or(Position::NEUTRAL).get(),
            raw: now.raw.0,
            status: now.status as u8,
            agc: now.agc,
            motor: motor.map(|motor| MotorJson {
                motor: motor.state as u8,
                fault: motor.fault as u8,
                temperature: motor.temperature.map(crate::haptic::Temperature::celsius),
            }),
        }
    });
    let levers = levers.collect();
    let shown = screen.map(|screen| screen.vehicle_rows(desk));
    let supply = state.supply;
    json(&StateJson {
        levers,
        buttons: format!("{:016X}", state.buttons.bits()),
        expander: state.board.expander,
        menu_turn: state.menu_knob.turn,
        light_turn: state.light_knob.turn,
        knob_push: u8::from(state.light_knob.pushed) | u8::from(state.menu_knob.pushed) << 1,
        vehicle: shown.as_ref().and_then(vehicle),
        custom_mask: mask(&state.levers, |lever| lever.curve.is_some()),
        trial_mask: mask(&state.levers, |lever| lever.curve == Some(CurveUse::Trial)),
        lights: format!("{:016X}", state.lamps.bits()),
        lost: state.lost.bits(),
        playing: desk.game_runs(),
        weak_five: supply.faults.weak_five,
        lamp_short: supply.faults.lamp_short,
        lamp_volts: supply.lamp_volts,
        lamp_supply: supply.lamps,
        power_board: state.board.power,
        port_mv: supply.port.0,
        modules: state.modules.bits(),
        revision: desk.revision(),
        sweeping: desk.sweeping(),
        app: desk.links().any(),
        wifi,
    })
}
