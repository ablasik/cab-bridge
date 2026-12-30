//! Alone in its program: the fault only shows while there is one listener.

fn lost() {
    tracing::warn!(target: "dragon_bridge", "Lost");
}

#[test]
fn an_event_that_another_thread_met_first_is_heard() {
    let log = dragon_bridge_diagnostics::Log::default();
    let _guard = log.listen();
    std::thread::spawn(lost).join().unwrap();
    lost();
    assert_eq!(log.events().len(), 1);
}
