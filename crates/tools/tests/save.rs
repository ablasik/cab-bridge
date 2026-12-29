//! A board whose checks fail must not touch the files that were saved before.
#![expect(clippy::unwrap_used, reason = "a test")]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn saved(pcb: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let folders = ["gerber", "assembly", "schematics", "kicad"].map(|f| pcb.join(f));
    let files = folders.iter().flat_map(|f| std::fs::read_dir(f).unwrap());
    let files = files.map(|f| f.unwrap().path()).filter(|f| f.is_file());
    files
        .map(|f| (f.clone(), std::fs::read(f).unwrap()))
        .collect()
}

#[test]
fn a_failed_check_leaves_the_saved_files_alone() {
    let pcb = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../hardware/platform/pcb");
    let before = saved(&pcb);
    assert!(before.len() > 20);
    let board = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_dragon-bridge-tools"));
        let out = command.arg("board").args(args).env("KICAD_CLI", "false");
        let out = out.output().unwrap();
        assert!(!out.status.success(), "{args:?}");
        String::from_utf8(out.stderr).unwrap()
    };
    let help = |text: String| text.starts_with("cargo tool board <command>");
    assert!(!help(board(&["save", "lid"])));
    // A flag that a command does not know stops it before KiCad runs.
    for args in [
        ["save", "lid", "--check"],
        ["retro", "lid", "--check"],
        ["jlc", "lid", "--force"],
    ] {
        assert!(help(board(&args)), "{args:?}");
    }
    let mut changed = saved(&pcb);
    for (file, content) in &before {
        if changed.get(file) == Some(content) {
            changed.remove(file);
        } else {
            changed.entry(file.clone()).or_default();
        }
    }
    let changed: Vec<_> = changed.keys().collect();
    assert!(changed.is_empty(), "{changed:?}");
}
