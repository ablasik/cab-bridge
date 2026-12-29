//! Everything that is run by hand or by CI: `cargo tool`, see docs/7-software.mdx.

mod boards;
mod bringup;
mod firmware;
mod licenses;
mod policy;
mod release;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

pub type Error = Box<dyn std::error::Error>;
pub type Done = Result<(), Error>;

const HELP: &str = "\
cargo tool <command>

  check               format, lints, dependencies, tests and licence list of everything
  package             installer of the app for this system, into build/package
  firmware            firmware for the Pico 2 and the Pico 2 W, into build/firmware
  test-firmware       logic of the firmware, on this computer
  virtual-desk [name] firmware, app logic and a fake game together
  settings-page       the page of the desk with made-up readings, --cost for its size
  board <command>     the circuit boards: checks and production files, without a command: help
  tables [--check]    writes docs/tables.json from the boards, the model and the firmware, or only compares it
  licenses [--check]  makes the lists of licences again, or only looks whether they are up to date
  bundle              what goes with every download, into build/release
  verify <folder>     builds the firmware again from that folder and compares it";

/// The root of the repository.
pub fn root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // On Windows a canonical path starts with \\?\, which not every program takes.
    if cfg!(windows) {
        return root;
    }
    root.canonicalize().unwrap_or(root)
}

/// Runs a program in the root of the repository. Any other end than success is an error.
pub fn run(command: &mut Command) -> Done {
    let name = command.get_program().to_string_lossy().into_owned();
    let status = command.status().map_err(|e| format!("{name}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{name} ended with {status}").into())
    }
}

pub fn command(program: &str) -> Command {
    let mut command = Command::new(program);
    command.current_dir(root());
    command
}

fn check() -> Done {
    let cargo = |args: &str| run(command("cargo").args(args.split(' ')));
    let web = "--target wasm32-unknown-unknown";
    cargo("fmt --all -- --check")?;
    licenses::check()?;
    // Known faults and abandoned crates, and only crates.io: see deny.toml.
    cargo("deny --locked --workspace check advisories bans sources")?;
    cargo("clippy --locked --workspace --all-targets -- -D warnings")?;
    cargo(&format!(
        "clippy --locked -p dragon-bridge-web {web} -- -D warnings"
    ))?;
    cargo("test --locked --workspace")?;
    firmware::test()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or_default();
    let has = |flag: &str| rest.iter().any(|a| a == flag);
    let done = match args.first().map_or("", String::as_str) {
        "check" => check(),
        "package" => release::package(),
        "firmware" => firmware::build(),
        "test-firmware" => firmware::test(),
        "virtual-desk" => firmware::virtual_desk(rest),
        "settings-page" => bringup::run(has("--cost")),
        "licenses" if has("--check") => licenses::check(),
        "licenses" => licenses::write(),
        "board" => boards::run(rest),
        "tables" => boards::tables::run(has("--check")),
        "bundle" => release::bundle(),
        "verify" => match rest {
            [folder] => release::verify(Path::new(folder)),
            _ => Err("cargo tool verify <folder made by bundle>".into()),
        },
        _ => {
            println!("{HELP}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
