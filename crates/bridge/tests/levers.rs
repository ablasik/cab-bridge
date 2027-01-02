//! From the notch to the value the game gets, with the real code: the angle goes through `LeverConfig::position` of the
//! firmware and the 14-bit result through `AxisMapping::output_value`. Every new lever is checked this way. The calibration
//! is that of the firmware: low and high are the two hard stops, neutral is the notch of a drive lever.
#![expect(clippy::unwrap_used, reason = "a test")]

use std::path::{Path, PathBuf};

use cab_bridge::models::AxisMapping;
use cab_bridge_firmware::feels::Feel;
use cab_bridge_firmware::lever::{LeverConfig, LeverKind, MODULE_TURN, Position, Raw, Source};
use cab_bridge_firmware::module::ModuleId;
use serde_json::{Value, json};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// AS5600: 4096 per turn. The offset makes the wrap from 4095 to 0 lie inside the travel on purpose.
fn raw(angle: f64) -> Raw {
    let steps = (angle * 4096.0 / 360.0 + 4090.0).round();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "0 to 4095"
    )]
    Raw(steps.rem_euclid(4096.0) as u16)
}

struct Lever {
    axis: Value,
    low: f64,
    high: f64,
    neutral: Option<f64>,
}

impl Lever {
    fn values(&self, angles: &[f64]) -> Vec<f64> {
        let kind = self.neutral.map_or(LeverKind::Brake, |_| LeverKind::Drive);
        let config = LeverConfig {
            low: Some(raw(self.low)),
            high: Some(raw(self.high)),
            neutral: self.neutral.map(raw),
            ..LeverConfig::new(Source::Angle, kind)
        };
        let axis: AxisMapping = serde_json::from_value(self.axis.clone()).unwrap();
        let positions = angles
            .iter()
            .map(|angle| config.position(raw(*angle)).unwrap());
        positions
            .map(|position| axis.output_value(f64::from(position.get()) / 16383.0))
            .collect()
    }
}

fn axis(profile: &str, index: usize) -> Value {
    let file = root().join(format!("profiles/{profile}.json"));
    let profile: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let axis = profile.pointer(&format!("/axes/{index}"));
    axis.unwrap().clone()
}

fn with(mut axis: Value, change: &[(&str, Value)]) -> Value {
    for (key, value) in change {
        let fields = axis.as_object_mut().unwrap();
        fields.insert((*key).to_owned(), value.clone());
    }
    axis
}

fn notches(first: f64, step: f64, count: u8) -> Vec<f64> {
    (0..count).map(|i| first - step * f64::from(i)).collect()
}

fn close(title: &str, got: &[f64], meant: &[f64]) {
    assert_eq!(got.len(), meant.len(), "{title}");
    let near = got.iter().zip(meant).all(|(g, m)| (g - m).abs() < 0.05);
    assert!(near, "{title}: the game gets {got:?}, wanted {meant:?}");
}

/// The hard stops of the lever in degrees, where the range is stored.
const STOP: f64 = 44.3;

#[test]
fn every_notch_gives_the_game_its_value() {
    let lever = |axis, low, high, neutral| Lever {
        axis,
        low,
        high,
        neutral,
    };
    let up_to = |n: u8| (0..=n).map(f64::from).collect::<Vec<_>>();
    let five = [-40.0, -20.0, 0.0, 20.0, 40.0];

    // The real profile has six steps, for the lever S10 of the Impuls 2.
    let train_brake = with(
        axis("dragon2-desk", 1),
        &[
            ("steps", json!(5)),
            ("stepValues", json!([0, 1, 2, 3, 4])),
            (
                "stepLabels",
                json!(["Fill", "Decrease", "Maintain", "Increase", "Emergency"]),
            ),
        ],
    );
    // The profile has none yet.
    let local_brake = json!({
        "index": 9, "name": "Local brake", "mqttTopic": "physics_input_general/local_brake",
        "manipulatorType": "stepped", "outputMin": 0, "outputMax": 4, "steps": 5,
        "stepLabels": ["Release", "Decrease", "Maintain", "Increase", "Full brake"],
    });
    // Each value also `spread` degrees to both sides of its notch.
    for (title, lever, notches, meant, spread) in [
        (
            "EN57 brake",
            lever(axis("en57-desk", 1), -STOP, STOP, None),
            notches(-40.0, -80.0 / 7.0, 8),
            vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 5.6, 6.0],
            1.0,
        ),
        (
            "Dragon train brake, proposed axis",
            lever(train_brake, -STOP, STOP, None),
            five.to_vec(),
            up_to(4),
            1.0,
        ),
        (
            "S3 EU07 brake valve",
            lever(axis("eu07-desk", 1), STOP, -STOP, None),
            notches(40.0, 10.0, 9),
            up_to(8),
            1.0,
        ),
        (
            "S2 Dragon and Traxx local brake, proposed axis",
            lever(local_brake, -STOP, STOP, None),
            five.to_vec(),
            up_to(4),
            1.0,
        ),
        (
            // The place of 0 km/h is the neutral notch: OFF there and below.
            "S4 Dragon cruise control",
            lever(axis("dragon2-desk", 2), STOP, -STOP, Some(30.0)),
            vec![STOP, 30.0, -STOP],
            vec![-1.0, -1.0, 120.0],
            0.3,
        ),
    ] {
        for side in [-spread, 0.0, spread] {
            let angles: Vec<_> = notches.iter().map(|a| a + side).collect();
            let got = lever.values(&angles);
            close(&format!("{title}, {side:+} degrees"), &got, &meant);
        }
    }
}

/// The rests of the force table `FEEL_S8`, with its emergency zone and the neutral notch at 15.4 degrees.
#[test]
fn every_detent_of_the_elf_gives_its_own_value() {
    let axis: AxisMapping = serde_json::from_value(axis("elf-desk", 0)).unwrap();
    let config = LeverConfig {
        low: Some(raw(-STOP)),
        high: Some(raw(STOP)),
        neutral: Some(raw(15.4)),
        emergency: Feel::S8.table().emergency,
        ..LeverConfig::new(Source::Angle, LeverKind::Drive)
    };
    for (detent, meant, emergency) in [
        // The button of the emergency brake sends 0, the lever stays at full brake.
        (-42.0, 1.0, true),
        (-13.2, 1.0, false),
        (1.1, 2.0, false),
        (15.4, 3.0, false),
        (30.0, 4.0, false),
    ] {
        for side in [-1.0, 0.0, 1.0] {
            let at = raw(detent + side);
            let position = config.position(at).unwrap();
            let got = axis.output_value(f64::from(position.get()) / 16383.0);
            close(
                &format!("S8 at {detent}, {side:+} degrees"),
                &[got],
                &[meant],
            );
            assert_eq!(config.at_emergency(at, false), emergency, "S8 at {detent}");
        }
    }
}

/// Encoder steps of a lever module, positive away from the driver.
fn module_raw(angle: f64) -> Raw {
    let steps = (angle * f64::from(MODULE_TURN) / 360.0 + 8000.0).round();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "far from both ends"
    )]
    Raw(steps as u16)
}

/// The force of a feel at an angle, positive away from the driver.
fn force(feel: Feel, at: f64) -> f64 {
    let degrees = |deg: i16| f64::from(deg) / 100.0;
    let points = feel.table().points;
    let mut parts = points.iter().zip(points.iter().skip(1));
    let (from, to) = parts.find(|(_, to)| at <= degrees(to.deg)).unwrap();
    let part = (at - degrees(from.deg)) / (degrees(to.deg) - degrees(from.deg));
    f64::from(from.newton) + part * f64::from(to.newton - from.newton)
}

/// The old vehicles: zero at -42 degrees and the last mark at 44, in even steps. Only the two stops are stored, and the marks are those of
/// the plates N12, N14, N15 and N16.
#[test]
fn every_mark_of_the_old_vehicles_gives_the_game_its_value() {
    for (profile, feel, last, held) in [
        ("en57-desk", Feel::S11, 6_u8, vec![0, 1, 2, 3, 4, 5, 6]),
        ("eu07-desk", Feel::S12, 43, vec![0, 28, 43]),
        ("ep08-desk", Feel::S12, 43, vec![0, 28, 43]),
        ("et22-desk", Feel::S13, 48, vec![0, 21, 36, 48]),
        // F-- is 4 for the game and F++ is 0.
        ("cd163-desk", Feel::S14, 4, vec![0, 2, 4]),
    ] {
        let axis: AxisMapping = serde_json::from_value(axis(profile, 0)).unwrap();
        for [low, high] in [[-STOP, STOP], [STOP, -STOP]] {
            let turn = |angle: f64| module_raw(angle * (high / STOP));
            let mut lever =
                LeverConfig::new(Source::Module(ModuleId::LEFT_FIRST), LeverKind::Drive);
            (lever.low, lever.high) = (Some(module_raw(low)), Some(module_raw(high)));
            lever.change_feel(Some(feel));
            let value = |angle: f64| {
                let position = lever.position(turn(angle)).unwrap();
                axis.output_value(f64::from(position.get()) / 16383.0)
            };
            let meant = |mark: u8| {
                let counted = f64::from(mark);
                if profile == "cd163-desk" {
                    4.0 - counted
                } else {
                    counted
                }
            };
            let angle = |mark: u8| -42.0 + 86.0 * f64::from(mark) / f64::from(last);
            for mark in 0..=last {
                assert_eq!(value(angle(mark)), meant(mark), "{profile}, mark {mark}");
            }
            // The detents hold where the marks are, and up to the stop behind zero there is no power.
            for mark in held.iter().copied() {
                let middle = angle(mark);
                assert!(
                    force(feel, middle - 0.4) > 50.0 && force(feel, middle + 0.4) < -50.0,
                    "{profile}, detent {mark}"
                );
            }
            for at in [-STOP, -43.0, -42.0, -41.0] {
                assert_eq!(lever.position(turn(at)), Some(Position::NEUTRAL));
            }
            assert_eq!(value(STOP), meant(last));
        }
    }
}

/// The knob has one click for each place of the shunt field, and zero at its end.
#[test]
fn every_click_of_the_knob_gives_its_shunt_field() {
    for profile in ["eu07-desk", "ep08-desk", "et22-desk"] {
        let axis: AxisMapping = serde_json::from_value(axis(profile, 2)).unwrap();
        for click in 0..7 {
            let place = cab_bridge_firmware::protocol::knob_position(click, 7);
            let value = axis.output_value(f64::from(place.get()) / 16383.0);
            assert_eq!(value, f64::from(click), "{profile}");
        }
        assert_eq!(axis.power_off(), Some(0.0));
    }
}
