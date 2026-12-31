//! One connection to the web server.

use super::{WEB_PORT, tcp_socket};
use crate::http::{Ends, Received, Request, Response, Status};
use crate::time::{Duration, Instant, seconds, since};
use alloc::borrow::Cow;
use alloc::collections::VecDeque;
use alloc::vec::Vec;
use smoltcp::iface::{SocketHandle, SocketSet};
use smoltcp::socket::tcp::Socket;
use smoltcp::wire::IpAddress;

/// Somebody who does not get to the end of the question, or takes nothing of the answer, makes room for others.
const PATIENCE: Duration = seconds(8);

enum Stage {
    Waiting,
    Reading(Vec<u8>),
    /// The desk has to find an answer.
    Asked(Request),
    Thinking,
    /// What is left of the answer.
    Sending(VecDeque<Cow<'static, str>>, usize),
    Leaving,
}

pub struct Visitor {
    socket: SocketHandle,
    stage: Stage,
    /// When something last moved.
    moved: Instant,
}

/// A question to the desk.
pub struct Question {
    pub request: Request,
    pub ends: Ends,
}

impl Visitor {
    pub fn new(sockets: &mut SocketSet<'static>, now: Instant) -> Self {
        Self {
            socket: sockets.add(tcp_socket(512, 1536)),
            stage: Stage::Waiting,
            moved: now,
        }
    }

    pub fn poll(&mut self, sockets: &mut SocketSet<'static>, now: Instant) {
        let socket = sockets.get_mut::<Socket<'_>>(self.socket);
        if !socket.is_open() {
            self.stage = Stage::Waiting;
            // Only a port of 0 is refused.
            socket.listen(WEB_PORT).unwrap_or_default();
        }
        if matches!(self.stage, Stage::Waiting) {
            self.moved = now;
            if !socket.may_recv() {
                return;
            }
            self.stage = Stage::Reading(Vec::new());
        }
        if since(now, self.moved) > PATIENCE {
            socket.abort();
            return;
        }
        if let Stage::Reading(got) = &mut self.stage
            && socket.can_recv()
        {
            let read = socket.recv(|bytes| {
                got.extend_from_slice(bytes);
                (bytes.len(), ())
            });
            let request = match Request::read(got) {
                Received::Part if read.is_ok() => return,
                Received::Part | Received::Bad => {
                    return self.answer(&Response::text(Status::BadRequest, ""));
                }
                Received::Whole(request) => request,
            };
            // Only now: one byte at a time would keep the place for hours.
            self.moved = now;
            self.stage = Stage::Asked(request);
        }
        self.send(socket, now);
    }

    fn send(&mut self, socket: &mut Socket<'_>, now: Instant) {
        let Stage::Sending(parts, from) = &mut self.stage else {
            return;
        };
        while let Some(part) = parts.front() {
            let rest = part.as_bytes().get(*from..).unwrap_or_default();
            let gone = socket.send_slice(rest).unwrap_or(0);
            if gone > 0 {
                self.moved = now;
            }
            if gone < rest.len() {
                *from += gone;
                return;
            }
            parts.pop_front();
            *from = 0;
        }
        socket.close();
        self.stage = Stage::Leaving;
    }

    /// Gives out its question, once.
    pub fn question(&mut self, sockets: &SocketSet<'static>) -> Option<Question> {
        if !matches!(self.stage, Stage::Asked(_)) {
            return None;
        }
        let Stage::Asked(request) = core::mem::replace(&mut self.stage, Stage::Thinking) else {
            return None;
        };
        let socket = sockets.get::<Socket<'_>>(self.socket);
        let IpAddress::Ipv4(local) = socket.local_endpoint()?.addr;
        let IpAddress::Ipv4(remote) = socket.remote_endpoint()?.addr;
        let ends = Ends { local, remote };
        Some(Question { request, ends })
    }

    /// The next visitor can come in here.
    pub fn is_free(&self, sockets: &SocketSet<'static>) -> bool {
        sockets.get::<Socket<'_>>(self.socket).is_listening()
    }

    /// Its answer is on its way.
    pub const fn is_served(&self) -> bool {
        matches!(self.stage, Stage::Sending(..))
    }

    pub const fn waits_for_answer(&self) -> bool {
        matches!(self.stage, Stage::Thinking)
    }

    pub fn answer(&mut self, answer: &Response) {
        let head = Cow::Owned(answer.head());
        let parts = core::iter::once(head).chain(answer.body().iter().cloned());
        self.stage = Stage::Sending(parts.collect(), 0);
    }
}
