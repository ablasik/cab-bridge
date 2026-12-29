//! The connection at the start: the port of the last time, once more when it stays silent.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dragon_bridge::commands::serial;
use dragon_bridge::state::Bridge;

use crate::live::{View, there};

pub trait Desk {
    fn there(&mut self, port: &str) -> bool;
    fn connect(&mut self, port: &str, baud: u32) -> Result<(), String>;
    fn disconnect(&mut self) -> Result<(), String>;
    fn wait(&mut self, time: Duration);
    /// Waits for a frame, at most this long.
    fn receiving(&mut self, time: Duration) -> bool;
    /// A manual action came: nothing more happens by itself.
    fn taken_over(&self) -> bool;
}

/// Only the start may reset a stale Pico CDC session.
pub fn run(mut desk: impl Desk, port: &str, baud: u32) -> Result<(), String> {
    desk.wait(Duration::from_millis(800));
    if desk.taken_over() || !desk.there(port) || desk.taken_over() {
        return Ok(());
    }
    desk.connect(port, baud)?;
    if desk.taken_over() || desk.receiving(Duration::from_secs(2)) || desk.taken_over() {
        return Ok(());
    }
    // A successful disconnect disables auto-connect until the port is reopened.
    let closed = desk.disconnect();
    if closed.is_ok() {
        desk.wait(Duration::from_millis(500));
    }
    let opened = if desk.taken_over() {
        Ok(())
    } else {
        desk.connect(port, baud)
    };
    closed.and(opened)
}

pub struct Real {
    pub bridge: Bridge,
    pub view: Arc<Mutex<View>>,
    pub manual: Arc<AtomicBool>,
}

impl Desk for Real {
    fn there(&mut self, port: &str) -> bool {
        there(port)
    }

    fn connect(&mut self, port: &str, baud: u32) -> Result<(), String> {
        serial::serial_connect(port.into(), baud, &self.bridge)
    }

    fn disconnect(&mut self) -> Result<(), String> {
        serial::serial_disconnect(&self.bridge)
    }

    fn wait(&mut self, time: Duration) {
        std::thread::sleep(time);
    }

    fn receiving(&mut self, time: Duration) -> bool {
        let until = Instant::now() + time;
        while Instant::now() < until && !self.taken_over() {
            if self
                .view
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .heard_any()
            {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    fn taken_over(&self) -> bool {
        self.manual.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// A desk that stays silent, or not, and a driver who acts during one of the waits.
    #[derive(Default)]
    struct Fake<'a> {
        calls: Option<&'a RefCell<Vec<String>>>,
        acts_at: Option<u64>,
        acts_at_discovery: bool,
        healthy: bool,
        acted: bool,
    }

    impl Fake<'_> {
        fn called(&self, what: &str) {
            self.calls.unwrap().borrow_mut().push(what.into());
        }
    }

    impl Desk for Fake<'_> {
        fn there(&mut self, _port: &str) -> bool {
            self.acted |= self.acts_at_discovery;
            true
        }
        fn connect(&mut self, port: &str, _baud: u32) -> Result<(), String> {
            self.called(port);
            Ok(())
        }
        fn disconnect(&mut self) -> Result<(), String> {
            self.called("disconnect");
            Ok(())
        }
        fn wait(&mut self, time: Duration) {
            self.acted |= self.acts_at.map(u128::from) == Some(time.as_millis());
        }
        fn receiving(&mut self, time: Duration) -> bool {
            self.wait(time);
            self.healthy
        }
        fn taken_over(&self) -> bool {
            self.acted
        }
    }

    fn calls(fake: Fake<'_>) -> Vec<String> {
        let calls = RefCell::default();
        let fake = Fake {
            calls: Some(&calls),
            ..fake
        };
        run(fake, "COM1", 115_200).unwrap();
        calls.into_inner()
    }

    #[test]
    fn a_silent_port_is_tried_again_and_a_manual_action_takes_over() {
        let silent = |acts_at| {
            calls(Fake {
                acts_at,
                ..Default::default()
            })
        };
        assert_eq!(silent(None), ["COM1", "disconnect", "COM1"]);
        assert_eq!(silent(Some(800)), [""; 0]);
        assert_eq!(silent(Some(2000)), ["COM1"]);
        assert_eq!(silent(Some(500)), ["COM1", "disconnect"]);
        let during_discovery = Fake {
            acts_at_discovery: true,
            ..Default::default()
        };
        assert_eq!(calls(during_discovery), [""; 0]);
        let healthy = Fake {
            healthy: true,
            ..Default::default()
        };
        assert_eq!(calls(healthy), ["COM1"]);
    }
}
