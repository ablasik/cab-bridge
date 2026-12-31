//! Everything that is run by hand or by CI: `cargo tool`, see docs/7-software.mdx.

mod art;
mod boards;
mod bringup;
mod cad;
mod firmware;
mod format;
mod licenses;
mod policy;
mod release;
mod schema;
mod site;
mod types;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

pub type Error = Box<dyn std::error::Error>;
pub type Done = Result<(), Error>;

const HELP: &str = "\
cargo tool <command>

  check               format, lints, dependencies, tests and licence list of everything
    --without-window  the same without the slow tests of the window, which CI runs beside it
  format [--check]    the Markdown of the repository in one form, --staged for that of the next commit
  package             installer of the app for this system, into build/package
  firmware [--lint]   firmware for the Pico 2 and the Pico 2 W, into build/firmware
  art                   the letters, icons and drawings of the firmware again
  virtual-desk [name] firmware, app logic and a fake game together, --part 1/3 for a third of it
  settings-page [scene] the page of a simulated desk: fresh, good, faults or panel
  board <command>     the circuit boards: checks and production files, without a command: help
  cad <command>       the 3D model of the desk: its files, checks and pictures, without a command: help
  tables [--check]    writes docs/tables.json from the boards, the model and the firmware, or only compares it
  types               looks for tuples as types, which Clippy has no lint for; part of check
  schema [--check]    the JSON Schemas of the input files, from the code that reads them
  site                shows the finished website on this computer
  licenses [--check]  makes the lists of licences again, or only looks whether they are up to date
  bundle              the firmware with its notices for a download, into build/release";

/// The root of the repository.
pub fn root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // On Windows a canonical path starts with \\?\, which not every program takes.
    if cfg!(windows) {
        return root;
    }
    root.canonicalize().unwrap_or(root)
}

/// Runs a program in the root of the repository.
///
/// # Errors
///
/// The program is not there, or it ends without success.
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

fn check(without_window: bool) -> Done {
    let cargo = |args: &str| run(command("cargo").args(args.split(' ')));
    cargo("fmt --all -- --check")?;
    format::check()?;
    licenses::check()?;
    types::check()?;
    // Known faults and abandoned crates, and only crates.io: see deny.toml.
    cargo("deny --locked --workspace check advisories bans sources")?;
    let pico = "--manifest-path crates/pico/Cargo.toml";
    cargo(&format!(
        "deny --locked {pico} --config deny.toml check advisories bans sources"
    ))?;
    cargo("clippy --locked --workspace --all-targets -- -D warnings")?;
    // What only the Pico has is not a member of the workspace. `cargo tool firmware --lint` runs Clippy on it.
    cargo(&format!("fmt {pico} -- --check"))?;
    if without_window {
        cargo("test --locked --workspace --exclude cab-bridge-app")
    } else {
        cargo("test --locked --workspace")
    }
}

/// Whether the one flag of a command is there. A mistyped one must not do the opposite of what was meant.
fn flag(rest: &[String], name: &str) -> Result<bool, Error> {
    match rest {
        [] => Ok(false),
        [only] if only == name => Ok(true),
        _ => Err(format!("only {name} is known here, not {}", rest.join(" ")).into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or_default();
    let done = match args.first().map_or("", String::as_str) {
        "check" => flag(rest, "--without-window").and_then(check),
        "types" => types::check(),
        "format" if rest == ["--staged"] => format::staged(),
        "format" => flag(rest, "--check").and_then(|only| {
            if only {
                format::check()
            } else {
                format::write()
            }
        }),
        "art" => art::run(rest),
        "package" => release::package(),
        "firmware" => flag(rest, "--lint").and_then(firmware::build),
        "virtual-desk" => firmware::virtual_desk(rest),
        "settings-page" => bringup::run(rest.first().map_or("good", String::as_str)),
        "licenses" => flag(rest, "--check").and_then(|only| {
            if only {
                licenses::check()
            } else {
                licenses::write()
            }
        }),
        "board" => boards::run(rest),
        "cad" => cad::run(rest),
        "tables" => flag(rest, "--check").and_then(boards::tables::run),
        "schema" => flag(rest, "--check").and_then(schema::write),
        "site" => site::serve(),
        "bundle" => release::bundle(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mistyped_flag_is_an_error() {
        let given = |flags: &[&str]| {
            let flags: Vec<String> = flags.iter().map(|&f| f.into()).collect();
            flag(&flags, "--check").ok()
        };
        assert_eq!(given(&[]), Some(false));
        assert_eq!(given(&["--check"]), Some(true));
        assert_eq!(given(&["--chek"]), None);
        assert_eq!(given(&["--check", "more"]), None);
    }
}
