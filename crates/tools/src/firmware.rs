//! Builds the firmware for the Pico with the Pico SDK, and drives the virtual desk.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::licenses::hash;
use crate::{Done, Error, command, root, run};

const FOLDER: &str = "crates/pico";
/// The versions the images are made with. The Makefile reads them here and installs them.
pub const SDK: &str = "2.3.1";
pub const COMPILER: &str = "16.2.Rel1";
/// The SDK offers the radio only beside lwIP, which does not get into an image.
const PARTS: [&str; 3] = ["lib/cyw43-driver", "lib/lwip", "lib/tinyusb"];
const HELP: &str = "run make sdk, or see \"Build of the firmware\" in docs/7-software.mdx";

/// Where the variable says, or the place that the Pico extension of VS Code uses as well.
fn installed(variable: &str, usual: &str) -> Result<PathBuf, Error> {
    if let Some(folder) = env::var_os(variable) {
        return Ok(folder.into());
    }
    Ok(env::home_dir()
        .ok_or("no home folder")?
        .join(".pico-sdk")
        .join(usual))
}

/// The Pico SDK, in the right version and with its parts.
pub fn sdk() -> Result<PathBuf, Error> {
    let folder = installed("PICO_SDK_PATH", &format!("sdk/{SDK}"))?;
    let place = folder.display();
    let versions = fs::read_to_string(folder.join("pico_sdk_version.cmake"))
        .map_err(|e| format!("no Pico SDK {SDK} in {place} ({e}): {HELP}"))?;
    let names = ["MAJOR", "MINOR", "REVISION"];
    let mut numbers = names.into_iter().zip(SDK.split('.'));
    if !numbers.all(|(name, n)| versions.contains(&format!("set(PICO_SDK_VERSION_{name} {n})"))) {
        return Err(format!("{place} is not the Pico SDK {SDK}: {HELP}").into());
    }
    for part in PARTS {
        // git leaves an empty folder for a part that was not asked for.
        if fs::read_dir(folder.join(part)).map_or(0, Iterator::count) == 0 {
            return Err(format!("no {part}: git -C {place} submodule update --init {part}").into());
        }
    }
    Ok(folder)
}

fn compiler() -> Result<PathBuf, Error> {
    let usual = format!("toolchain/{}", COMPILER.replace('.', "_"));
    let folder = installed("PICO_TOOLCHAIN_PATH", &usual)?;
    let program = folder.join("bin/arm-none-eabi-gcc");
    let said = command(&program.to_string_lossy())
        .arg("--version")
        .output();
    let said = said.map(|out| String::from_utf8_lossy(&out.stdout).into_owned());
    if !said.is_ok_and(|said| said.contains(COMPILER)) {
        let place = folder.display();
        return Err(format!("no Arm GNU Toolchain {COMPILER} in {place}: {HELP}").into());
    }
    Ok(folder)
}

/// A board of the SDK, and the name of its image.
struct Board {
    name: &'static str,
    image: &'static str,
}

const BOARDS: [Board; 2] = [
    Board {
        name: "pico2",
        image: "cabbridge-pico2.uf2",
    },
    Board {
        name: "pico2_w",
        image: "cabbridge-pico2w.uf2",
    },
];

/// What the firmware is made of.
pub const SOURCES: [&str; 3] = ["crates/pico", "crates/firmware", "crates/brand"];
/// Beside the images: the digest of the source they were built from.
const SOURCE: &str = "source.txt";

pub fn images() -> PathBuf {
    root().join("build/firmware")
}

/// A digest of everything in `SOURCES`, also of what is not committed.
fn source() -> Result<String, Error> {
    let list = [
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "-z",
    ];
    let out = command("git").args(list).args(SOURCES).output()?;
    if !out.status.success() {
        return Err(format!("git: {}", String::from_utf8_lossy(&out.stderr)).into());
    }
    let mut all = format!("{SDK}\0{COMPILER}\0").into_bytes();
    for file in String::from_utf8(out.stdout)?.split_terminator('\0') {
        // One that was deleted is still in the list.
        let content = fs::read(root().join(file)).unwrap_or_default();
        all.extend(format!("{file}\0{}\0", hash(&content)).bytes());
    }
    Ok(hash(&all))
}

/// Whether the images come from the source that is here now.
pub fn check_source() -> Done {
    built_from(&images(), &source()?)
}

fn built_from(images: &Path, source: &str) -> Done {
    let built = fs::read_to_string(images.join(SOURCE)).unwrap_or_default();
    if built.trim() == source {
        return Ok(());
    }
    let place = images.display();
    Err(format!("{place} was built from another source: run cargo tool firmware").into())
}

/// Both images. `lint` also runs Clippy on what only the Pico has.
pub fn build(lint: bool) -> Done {
    let (sdk, compiler) = (sdk()?, compiler()?);
    let out = images();
    fs::create_dir_all(&out)?;
    // Until both are done nobody knows what they are.
    fs::write(out.join(SOURCE), "")?;
    // A downloaded archive of the source has no git. It can be built, but not bundled.
    let before = source().ok();
    run(command("rustup").args(["target", "add", "thumbv8m.main-none-eabi"]))?;
    for Board { name, image } in BOARDS {
        let work = root().join("build/firmware-work").join(name);
        // An image does not tell the folders of the computer it was built on.
        let home = env::home_dir().ok_or("no home folder")?;
        let places = [
            Place::new(&home, "/home"),
            Place::new(&root(), "/source"),
            Place::new(&sdk, "/sdk"),
            Place::new(&compiler, "/compiler"),
            Place::new(&work, "/build"),
        ];
        let maps = |flag: &str| {
            let maps = places
                .iter()
                .map(|p| format!("{flag}={}={}", p.here, p.there));
            maps.collect::<Vec<_>>().join(" ")
        };
        // CMake writes the paths of Windows with this slash too.
        let c = maps("-ffile-prefix-map").replace('\\', "/");
        run(command("cmake")
            // Forgets the places of an SDK that was there before.
            .args(["--fresh", "-G", "Ninja", "-S", FOLDER, "-B"])
            .arg(&work)
            .arg(format!("-DPICO_BOARD={name}"))
            .args(["-DPICO_PLATFORM=rp2350-arm-s", "-DPICO_NO_PICOTOOL=1"])
            .args(["-DCMAKE_BUILD_TYPE=Release", "--log-level=WARNING"])
            .env("PICO_SDK_PATH", &sdk)
            .env("PICO_TOOLCHAIN_PATH", &compiler)
            .env("CFLAGS", &c)
            .env("CXXFLAGS", &c)
            .env("ASMFLAGS", &c)
            .env("RUSTFLAGS", maps("--remap-path-prefix")))?;
        let targets = if lint {
            vec!["all", "clippy"]
        } else {
            vec!["all"]
        };
        run(command("ninja").arg("-C").arg(&work).args(targets))?;
        fs::write(out.join(image), uf2(&fs::read(work.join("firmware.bin"))?)?)?;
        println!("build/firmware/{image}");
    }
    let Some(before) = before else { return Ok(()) };
    if source()? != before {
        return Err("The source changed during the build: run it again.".into());
    }
    Ok(fs::write(out.join(SOURCE), before + "\n")?)
}

/// A folder here, and what the image calls it.
struct Place {
    here: String,
    there: &'static str,
}

impl Place {
    fn new(here: &Path, there: &'static str) -> Self {
        Self {
            here: here.display().to_string(),
            there,
        }
    }
}

/// Size of the flash of both boards, in bytes.
const FLASH: usize = 4 * 1024 * 1024;
/// Two sectors for the settings, and one that an update may erase: crates/pico/src/flash.rs.
const RESERVED: usize = 3 * 4096;
const PAGE: usize = 256;

/// The file a Pico takes as a USB drive, <https://github.com/microsoft/uf2>.
fn uf2(program: &[u8]) -> Result<Vec<u8>, Error> {
    const START: u32 = 0x1000_0000;
    /// A program for the Arm cores of the RP2350, data sheet section 5.5.3.
    const PROGRAM: u32 = 0xE48B_FF59;
    /// For an address and not for a program.
    const ABSOLUTE: u32 = 0xE48B_FF57;
    if program.len() > FLASH - RESERVED {
        return Err(format!("{} bytes reach into the settings", program.len()).into());
    }
    let pages = program.chunks(PAGE);
    let count = u32::try_from(pages.len())?;
    // Erratum RP2350-E10: without a block at the end of the flash the first one may be lost.
    let mut out = block(&[0xEF; PAGE], START + 0x00FF_FF00, 0, 2, ABSOLUTE);
    for (number, page) in (0..count).zip(pages) {
        let place = START + number * u32::try_from(PAGE)?;
        out.extend(block(page, place, number, count, PROGRAM));
    }
    Ok(out)
}

fn block(page: &[u8], place: u32, number: u32, count: u32, family: u32) -> Vec<u8> {
    const HAS_FAMILY: u32 = 0x2000;
    let size = 256;
    let head = [
        0x0A32_4655,
        0x9E5D_5157,
        HAS_FAMILY,
        place,
        size,
        number,
        count,
        family,
    ];
    let mut out: Vec<u8> = head.into_iter().flat_map(u32::to_le_bytes).collect();
    out.extend(page);
    out.resize(512 - 4, 0);
    out.extend(0x0AB1_6F30_u32.to_le_bytes());
    out
}

/// The firmware built for this computer drives the app logic through the scenarios.
pub fn virtual_desk(names: &[String]) -> Done {
    const PROGRAM: &str = "virtual-desk-firmware";
    run(command("cargo")
        .args(["build", "--quiet", "--locked"])
        .args(["-p", "cab-bridge-simulator", "--bin", PROGRAM]))?;
    let out = root().join("build/virtual-desk");
    fs::create_dir_all(&out)?;
    let target =
        env::var_os("CARGO_TARGET_DIR").map_or_else(|| root().join("target"), PathBuf::from);
    let named = |path: PathBuf| path.with_extension(env::consts::EXE_EXTENSION);
    let built = named(target.join("debug").join(PROGRAM));
    fs::copy(built, named(out.join("firmware")))?;
    run(command("cargo")
        .args(["run", "--quiet", "--locked", "-p", "cab-bridge"])
        .args(["--example", "virtual-desk", "--"])
        .args(names)
        .env("VIRTUAL_DESK", &out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_of_another_source_are_refused() {
        let folder = tempfile::tempdir().unwrap();
        let now = source().unwrap();
        let built = || built_from(folder.path(), &now).is_ok();
        assert!(!built(), "nobody wrote down what they are");
        for (text, fits) in [
            ("", false),
            ("other\n", false),
            (&*format!("{now}\n"), true),
        ] {
            fs::write(folder.path().join(SOURCE), text).unwrap();
            assert_eq!(built(), fits, "{text}");
        }
    }

    #[test]
    fn the_file_for_the_pico_has_a_block_for_each_page() {
        let file = uf2(&[7; PAGE + 1]).unwrap();
        assert_eq!(file.len(), 3 * 512);
        let word = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap());
        // Address, number, count and family of the second page.
        let second = [12, 20, 24, 28].map(|field| word(1024 + field));
        assert_eq!(second, [0x1000_0100, 1, 2, 0xE48B_FF59]);
        assert_eq!((file[1024 + 32], file[1024 + 33]), (7, 0));
    }

    #[test]
    fn a_program_does_not_reach_the_settings() {
        assert!(uf2(&vec![0; FLASH - RESERVED]).is_ok());
        assert!(uf2(&vec![0; FLASH - RESERVED + 1]).is_err());
    }
}
