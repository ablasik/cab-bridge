//! The cable as a pseudo terminal, which the app opens as a serial port.

use crate::say;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
use rustix::io::{FdFlags, fcntl_setfd};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{OptionalActions, tcgetattr, tcsetattr};
use std::io::Result;
use std::os::fd::OwnedFd;

pub struct Port(OwnedFd);

impl Port {
    pub fn plug_in() -> Result<Self> {
        let port = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY)?;
        grantpt(&port)?;
        unlockpt(&port)?;
        fcntl_setfd(&port, FdFlags::CLOEXEC)?;
        fcntl_setfl(&port, fcntl_getfl(&port)? | OFlags::NONBLOCK)?;
        // On macOS a port nobody has opened yet has no settings. The app makes them when it opens the port.
        if let Ok(mut raw) = tcgetattr(&port) {
            raw.make_raw();
            tcsetattr(&port, OptionalActions::Now, &raw)?;
        }
        say(&format!(
            "usb {}",
            ptsname(&port, vec![])?.to_string_lossy()
        ));
        Ok(Self(port))
    }

    /// Whether somebody has the port open.
    pub fn is_open(&mut self) -> bool {
        let mut asked = [PollFd::new(&self.0, PollFlags::IN | PollFlags::OUT)];
        let now = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        let [state] = &mut asked;
        poll(std::slice::from_mut(state), Some(&now)).is_ok()
            && !state.revents().intersects(PollFlags::HUP | PollFlags::NVAL)
    }

    pub fn read(&mut self, bytes: &mut [u8]) -> Result<usize> {
        Ok(rustix::io::read(&self.0, bytes)?)
    }

    pub fn write(&mut self, bytes: &[u8]) -> Result<usize> {
        Ok(rustix::io::write(&self.0, bytes)?)
    }
}
