//! The whole way of the log, once for a process: the start takes the log and the panics for itself.

use std::path::Path;

use dragon_bridge_diagnostics::{Log, Section, Started, start};

#[test]
fn events_and_a_panic_reach_the_file_the_window_and_the_report() {
    let folder = std::env::temp_dir().join(format!("dragon-start-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let Started { log, crash } = start(&folder);
    assert!(crash.is_none());
    tracing::warn!(target: "dragon_bridge::mqtt", cause = "no data", "Lost");
    tracing::info!(target: "wgpu_core", "too much");
    let thread = std::thread::spawn(|| panic!("a fault in a thread"));
    assert!(thread.join().is_err());

    let texts: Vec<_> = log.events().into_iter().map(|e| e.text).collect();
    assert_eq!(texts, ["Lost", "Internal error"]);
    let note = std::fs::read_to_string(folder.join("crash.txt")).unwrap();
    assert!(note.contains("a fault in a thread") && note.contains("start.rs"));

    check_report(&log, &folder.join("report.txt")).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
}

fn check_report(log: &Log, to: &Path) -> std::io::Result<()> {
    let app = Section {
        title: "App",
        text: "0.1.0".into(),
    };
    log.write_report(to, &[app])?;
    let report = std::fs::read_to_string(to)?;
    for part in [
        "==== App ====",
        "Lost cause=\"no data\"",
        "a fault in a thread",
    ] {
        assert!(report.contains(part), "{part}: {report}");
    }
    assert!(!report.contains("too much"));
    Ok(())
}
