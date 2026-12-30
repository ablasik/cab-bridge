//! Everything core 0 does, in one place for the Pico and for the virtual desk.

use crate::config::Layout;
use crate::desk::{Desk, Start};
use crate::http::{Ends, Request, Response};
use crate::platform::Platform;
use crate::screen::{Screen, Sounder};
use crate::time::{Instant, seconds, since};
use crate::web;

pub struct Station<P> {
    desk: Desk<P>,
    /// Only the modular desk has one.
    screen: Option<Screen>,
    sounder: Sounder,
    /// The last frame of core 1, and when it came.
    frames: u32,
    moved: Option<Instant>,
}

impl<P: Platform> Station<P> {
    pub fn new(mut desk: Desk<P>) -> Self {
        let modular = desk.config.layout == Layout::Platform;
        Self {
            screen: modular.then(|| Screen::new(&mut desk)).flatten(),
            desk,
            sounder: Sounder::default(),
            frames: 0,
            moved: None,
        }
    }

    pub const fn desk(&mut self) -> &mut Desk<P> {
        &mut self.desk
    }

    pub const fn screen(&mut self) -> Option<&mut Screen> {
        self.screen.as_mut()
    }

    /// As often as possible. Says when the desk has to start again.
    pub fn poll(&mut self) -> Option<Start> {
        self.desk.poll();
        if self.desk.config.layout == Layout::Platform {
            // Faults must still be heard during a display test or without a picture.
            self.sounder.poll(&mut self.desk);
        }
        if let Some(screen) = &mut self.screen {
            screen.poll(&mut self.desk, &mut self.sounder);
        }
        self.desk.restarts()
    }

    /// Whether the watchdog may be fed: both cores have to work.
    pub fn is_alive(&mut self) -> bool {
        let now = self.desk.now();
        let frames = self.desk.shared(|shared| shared.frames());
        if frames != self.frames {
            self.frames = frames;
            self.moved = Some(now);
        }
        self.moved
            .is_some_and(|moved| since(now, moved) < seconds(1))
    }

    pub fn answer(&mut self, request: &Request, ends: Ends) -> Response {
        web::answer(&mut self.desk, self.screen.as_mut(), request, ends)
    }
}
