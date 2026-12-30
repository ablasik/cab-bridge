//! From the notch to the value the game gets, with the real code: the angle goes through `LeverConfig::position`
//! (src-firmware/firmware/lever.h, compiled here) and the 14-bit result through `AxisMapping::output_value`.
//! Every new lever is checked this way. The calibration is that of the firmware: low and high are the two hard stops,
//! neutral is the notch of a drive lever.
#![expect(clippy::unwrap_used, reason = "a test")]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use dragon_bridge::models::AxisMapping;
use serde_json::{Value, json};

const FIRMWARE: &str = r#"
#include <cstdio>
#include "firmware/lever.h"
int main() {
  int low, neutral, high, hasNeutral, raw;
  if (scanf("%d %d %d %d", &low, &neutral, &high, &hasNeutral) != 4) return 1;
  LeverConfig c;
  c.reset(Source::Angle);
  c.set(CAL_LOW, low);
  c.set(CAL_HIGH, high);
  if (hasNeutral) c.set(CAL_NEUTRAL, neutral);
  while (scanf("%d", &raw) == 1) printf("%d\n", c.position(raw));
}
"#;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn firmware() -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let (source, program) = (folder.join("lever.cpp"), folder.join("lever"));
    std::fs::write(&source, FIRMWARE).unwrap();
    let done = compile(&source, &program).status().unwrap();
    assert!(done.success());
    program
}

#[cfg(not(windows))]
fn compile(source: &Path, program: &Path) -> Command {
    let compiler = std::env::var("CXX").unwrap_or_else(|_| "c++".into());
    let mut command = Command::new(compiler);
    command
        .args(["-std=c++17", "-I"])
        .arg(root().join("src-firmware"))
        .arg("-o")
        .args([program, source]);
    command
}

/// Visual Studio is not on the path outside its own prompt, so it is looked up.
#[cfg(windows)]
fn compile(source: &Path, program: &Path) -> Command {
    let compiler = find_msvc_tools::find_tool(std::env::consts::ARCH, "cl.exe");
    let mut command = compiler.unwrap().to_command();
    command
        .current_dir(source.parent().unwrap())
        .args(["/nologo", "/std:c++17", "/EHsc", "/utf-8", "/I"])
        .arg(root().join("src-firmware"))
        .arg(source)
        .arg(format!("/Fe:{}", program.with_extension("exe").display()));
    command
}

/// AS5600: 4096 per turn. The offset makes the wrap from 4095 to 0 lie inside the travel on purpose.
fn raw(angle: f64) -> String {
    (angle * 4096.0 / 360.0 + 4090.0)
        .round()
        .rem_euclid(4096.0)
        .to_string()
}

struct Lever {
    axis: Value,
    low: f64,
    high: f64,
    neutral: Option<f64>,
}

impl Lever {
    fn values(&self, firmware: &Path, angles: &[f64]) -> Vec<f64> {
        let mut input = vec![
            raw(self.low),
            raw(self.neutral.unwrap_or(self.low)),
            raw(self.high),
            u8::from(self.neutral.is_some()).to_string(),
        ];
        input.extend(angles.iter().map(|a| raw(*a)));
        let mut run = Command::new(firmware)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = run.stdin.take().unwrap();
        stdin.write_all(input.join(" ").as_bytes()).unwrap();
        drop(stdin);
        let out = run.wait_with_output().unwrap();
        assert!(out.status.success());
        let axis: AxisMapping = serde_json::from_value(self.axis.clone()).unwrap();
        let out = String::from_utf8(out.stdout).unwrap();
        let values: Vec<f64> = out
            .lines()
            .map(|p| axis.output_value(p.parse::<f64>().unwrap() / 16383.0))
            .collect();
        assert_eq!(values.len(), angles.len());
        values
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
    let firmware = firmware();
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
            let got = lever.values(&firmware, &angles);
            close(&format!("{title}, {side:+} degrees"), &got, &meant);
        }
    }
}
