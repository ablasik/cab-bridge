//! Builds the firmware for the Pico and its tests for this computer.

use std::env;
use std::fs;
use std::path::PathBuf;

use crate::{Done, Error, command, root, run};

const SKETCH: &str = "src-firmware/firmware";

/// Where arduino-cli keeps the core and the libraries.
pub fn arduino_data() -> Option<PathBuf> {
    let home = env::home_dir()?;
    let places = ["Library/Arduino15", ".arduino15", "AppData/Local/Arduino15"];
    env::var_os("ARDUINO_DIRECTORIES_DATA")
        .map(PathBuf::from)
        .into_iter()
        .chain(places.map(|p| home.join(p)))
        .find(|p| p.exists())
}

/// The same, or where arduino-cli will put it: the first build on a computer makes the folder.
fn future_data() -> Option<PathBuf> {
    let place = match env::consts::OS {
        "macos" => "Library/Arduino15",
        "windows" => "AppData/Local/Arduino15",
        _ => ".arduino15",
    };
    arduino_data().or_else(|| Some(env::home_dir()?.join(place)))
}

/// Arduino IDE 2 ships the CLI, so a separate install is not needed.
fn arduino_cli() -> PathBuf {
    let inside = "app/lib/backend/resources/arduino-cli";
    let home = env::home_dir().unwrap_or_default();
    let mac = PathBuf::from("/Applications/Arduino IDE.app/Contents/Resources").join(inside);
    let windows = |folder: PathBuf| {
        folder
            .join("Arduino IDE/resources")
            .join(inside)
            .with_extension("exe")
    };
    env::var_os("ARDUINO_CLI")
        .map(PathBuf::from)
        .into_iter()
        .chain([
            mac,
            windows(home.join("AppData/Local/Programs")),
            windows("C:/Program Files".into()),
        ])
        .find(|p| p.exists())
        .unwrap_or_else(|| "arduino-cli".into())
}

pub fn build() -> Done {
    let out = root().join("build/firmware");
    fs::create_dir_all(&out)?;
    // One after the other: the first build downloads the toolchain and the libraries.
    for board in ["pico2", "pico2w"] {
        let work = root().join("build/firmware-work").join(board);
        // Without the folders of this computer in the file, so that the same source gives the same image anywhere (the
        // last matching map wins).
        let maps = [
            (env::home_dir(), "."),
            (future_data(), "/arduino-data"),
            (Some(root().join(SKETCH)), "/sketch-source"),
            (Some(work.clone()), "/build"),
        ];
        let maps: Vec<_> = maps
            .into_iter()
            .filter_map(|(from, to)| Some(format!("-ffile-prefix-map={}={to}", from?.display())))
            .collect();
        let maps = maps.join(" ");
        run(command(&arduino_cli().to_string_lossy())
            .args(["compile", "--profile", board, "--warnings", "default"])
            .args([
                "--build-property",
                &format!("compiler.c.extra_flags={maps}"),
            ])
            .args([
                "--build-property",
                &format!("compiler.cpp.extra_flags={maps}"),
            ])
            .arg("--build-path")
            .arg(&work)
            .arg(root().join(SKETCH)))?;
        let name = format!("dragonbridge-{board}.uf2");
        fs::copy(work.join("firmware.ino.uf2"), out.join(&name))?;
        println!("build/firmware/{name}");
    }
    Ok(())
}

pub fn compiler() -> String {
    env::var("CXX").unwrap_or_else(|_| "c++".into())
}

pub fn test() -> Done {
    let out = root().join("build");
    fs::create_dir_all(&out)?;
    let test = out.join("firmware-test");
    run(command(&compiler())
        .args(["-std=c++17", "-O2", "-Wall", "-Wextra", "-o"])
        .arg(&test)
        .args(["src-firmware/test/test.cpp", "src-firmware/test/motor.cpp"]))?;
    run(&mut command(&test.to_string_lossy()))
}

/// host.h stands for all of them.
const HEADERS: [&str; 16] = [
    "Arduino.h",
    "Wire.h",
    "WiFi.h",
    "SPI.h",
    "Joystick.h",
    "NCMEthernetlwIP.h",
    "SimpleMDNS.h",
    "tusb.h",
    "WebServer.h",
    "Adafruit_ST7796S.h",
    "hardware/flash.h",
    "hardware/watchdog.h",
    "hardware/pwm.h",
    "hardware/uart.h",
    "pico/mutex.h",
    "lwip/netif.h",
];

/// The firmware built for this computer drives the app logic through the scenarios.
pub fn virtual_desk(names: &[String]) -> Result<(), Error> {
    let out = root().join("build/virtual-desk");
    let include = out.join("include");
    for header in HEADERS {
        let file = include.join(header);
        fs::create_dir_all(file.parent().unwrap_or(&include))?;
        fs::write(file, "#include \"host.h\"\n")?;
    }
    // dhcp.c needs the network code of the Pico, everything else is the firmware as it is.
    let sources = [
        "firmware.ino",
        "inputs.cpp",
        "wires.cpp",
        "net.cpp",
        "display.cpp",
        "web.cpp",
    ];
    run(command(&compiler())
        .args(["-std=c++17", "-O1", "-g", "-Wall", "-Wextra", "-pthread"])
        .args([
            "-fsanitize=address,undefined",
            "-fno-sanitize-recover=undefined",
        ])
        .arg(format!("-I{}", include.display()))
        .args(["-Iprototypes/virtual-desk", &format!("-I{SKETCH}"), "-o"])
        .arg(out.join("firmware"))
        .args(["-x", "c++"])
        .args(sources.map(|s| format!("{SKETCH}/{s}")))
        .arg("prototypes/virtual-desk/host.cpp"))?;
    run(command("cargo")
        .args(["run", "--quiet", "--locked", "-p", "dragon-bridge"])
        .args(["--example", "virtual-desk", "--"])
        .args(names)
        .env("VIRTUAL_DESK", &out))
}
