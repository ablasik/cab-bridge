//! From the notch to the value the game gets, with the real code: the angle goes through `LeverConfig::position` of the
//! firmware and the 14-bit result through `AxisMapping::output_value`. Every new lever is checked this way. The calibration
//! is that of the firmware: low and high are the two hard stops, neutral is the notch of a drive lever.
#![expect(clippy::unwrap_used, reason = "a test")]

use std::path::{Path, PathBuf};

use cab_bridge::models::AxisMapping;
use cab_bridge_firmware::feels::Feel;
use cab_bridge_firmware::lever::{LeverConfig, LeverKind, Raw, Source};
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

    let en57 = lever(axis("en57-desk", 0), STOP, -STOP, Some(30.0));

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
            "S13 EN57 drive, last notch at the stop",
            en57,
            notches(30.0, (30.0 + STOP) / 6.0, 7),
            up_to(6),
            1.0,
        ),
        (
            "S12 EN57 brake",
            lever(axis("en57-desk", 1), -STOP, STOP, None),
            notches(-40.0, -80.0 / 7.0, 8),
            vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 5.6, 6.0],
            1.0,
        ),
        (
            "S11 Dragon train brake, proposed axis",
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
