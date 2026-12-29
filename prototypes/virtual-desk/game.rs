//! SimRail as the app sees it: an MQTT 3.1.1 broker that exists only during a game session. It keeps what the app
//! sent and sends floats with a type byte, see docs/8-simrail.mdx.
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A value the app sent.
struct Sent {
    at: Instant,
    topic: String,
    value: f32,
}

#[derive(Default)]
struct Session {
    client: Option<TcpStream>,
    /// Number of its connection.
    newest: usize,
    /// Everything the app sent in this session.
    received: Vec<Sent>,
    /// Topic that must not get more than 0 now, and what it got anyway.
    forbidden: Option<String>,
    violations: Vec<f32>,
    /// What the game reports, sent again to a client that subscribes.
    outputs: HashMap<String, f32>,
    subscribed: Vec<String>,
}

pub struct Game {
    pub port: u16,
    session: Arc<Mutex<Session>>,
    running: Option<Arc<AtomicBool>>,
    hangs: Arc<AtomicBool>,
}

fn open(port: u16) -> std::io::Result<TcpListener> {
    let _one = crate::START.lock().unwrap();
    TcpListener::bind(("127.0.0.1", port))
}

impl Game {
    /// The game is not running yet.
    pub fn new() -> Self {
        // Not a port the system gives to others: the game comes back on the same one.
        static NEXT: AtomicU16 = AtomicU16::new(0);
        let first = 10_000 + (std::process::id() % 200) as u16 * 100;
        let mut ports = std::iter::repeat_with(|| first + NEXT.fetch_add(1, Ordering::Relaxed));
        let port = ports.find(|p| open(*p).is_ok());
        Self {
            port: port.unwrap(),
            session: Default::default(),
            running: None,
            hangs: Default::default(),
        }
    }

    pub fn start(&mut self) {
        let forbidden = self.session.lock().unwrap().forbidden.take();
        *self.session.lock().unwrap() = Session {
            forbidden,
            ..Default::default()
        };
        let listener = open(self.port).unwrap();
        listener.set_nonblocking(true).unwrap();
        let running = Arc::new(AtomicBool::new(true));
        self.running = Some(running.clone());
        let (session, hangs) = (self.session.clone(), self.hangs.clone());
        std::thread::spawn(move || {
            let mut number = 0;
            while running.load(Ordering::Relaxed) {
                if let Ok((socket, _)) = listener.accept() {
                    number += 1;
                    socket.set_nonblocking(false).unwrap();
                    let (session, hangs) = (session.clone(), hangs.clone());
                    std::thread::spawn(move || serve(socket, number, &session, &hangs));
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        });
    }

    /// Back to the main menu: the broker is gone.
    pub fn stop(&mut self) {
        if let Some(running) = self.running.take() {
            running.store(false, Ordering::Relaxed);
        }
        if let Some(client) = self.session.lock().unwrap().client.take() {
            client.shutdown(Shutdown::Both).ok();
        }
        std::thread::sleep(Duration::from_millis(50)); // the listener closes
    }

    /// The game loads something and reads nothing.
    pub fn hang(&self, hangs: bool) {
        self.hangs.store(hangs, Ordering::Relaxed);
    }

    pub fn report(&self, topic: &str, value: f32) {
        let mut s = self.session.lock().unwrap();
        s.outputs.insert(topic.into(), value);
        s.send(topic, value);
    }

    pub fn last(&self, topic: &str) -> Option<f32> {
        let s = self.session.lock().unwrap();
        s.received
            .iter()
            .rev()
            .find(|r| r.topic == topic)
            .map(|r| r.value)
    }

    /// Values the game got on this topic since `from`.
    pub fn since(&self, from: Instant, topic: &str) -> Vec<f32> {
        let s = self.session.lock().unwrap();
        let all = s
            .received
            .iter()
            .filter(|r| r.at >= from && r.topic == topic);
        all.map(|r| r.value).collect()
    }

    /// Topics the game got anything on since `from`.
    pub fn topics(&self, from: Instant) -> Vec<String> {
        let s = self.session.lock().unwrap();
        let all = s.received.iter().filter(|r| r.at >= from);
        let mut topics: Vec<_> = all.map(|r| r.topic.clone()).collect();
        topics.sort();
        topics.dedup();
        topics
    }

    pub fn expect(&self, topic: &str, value: f32, limit_ms: u64) -> Duration {
        let start = Instant::now();
        let limit = Duration::from_millis(limit_ms);
        while self.last(topic) != Some(value) {
            let got = self.last(topic);
            assert!(
                start.elapsed() < limit,
                "{topic} is {got:?}, not {value}, after {limit:?}"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
        start.elapsed()
    }

    /// From now on nothing above 0 may come on this topic, None ends it.
    pub fn forbid(&self, topic: Option<&str>) {
        let mut s = self.session.lock().unwrap();
        s.forbidden = topic.map(String::from);
        let violations = std::mem::take(&mut s.violations);
        drop(s);
        assert!(violations.is_empty(), "forbidden values: {violations:?}");
    }

    /// When the first value came on this topic after `from`.
    pub fn first(&self, from: Instant, topic: &str) -> Option<Instant> {
        let s = self.session.lock().unwrap();
        let mut all = s.received.iter();
        all.find(|r| r.at >= from && r.topic == topic).map(|r| r.at)
    }

    /// Forget all but the last value of each topic.
    pub fn trim(&self) {
        let mut s = self.session.lock().unwrap();
        let mut seen = std::collections::HashSet::new();
        let mut kept: Vec<_> = std::mem::take(&mut s.received);
        kept.reverse();
        kept.retain(|r| seen.insert(r.topic.clone()));
        kept.reverse();
        s.received = kept;
    }

    /// The value is `value` and stays so.
    pub fn stays(&self, topic: &str, value: f32, ms: u64) {
        let start = Instant::now();
        assert_eq!(self.last(topic), Some(value), "{topic}");
        std::thread::sleep(Duration::from_millis(ms));
        let other = self.since(start, topic).into_iter().find(|v| *v != value);
        assert_eq!(other, None, "{topic} did not stay at {value}");
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Session {
    fn send(&mut self, topic: &str, value: f32) {
        if !self.subscribed.iter().any(|t| t == topic) {
            return;
        }
        let mut body = (topic.len() as u16).to_be_bytes().to_vec();
        body.extend(topic.as_bytes());
        body.push(1);
        body.extend(value.to_le_bytes());
        if let Some(client) = &mut self.client {
            client
                .write_all(&[&[0x30, body.len() as u8], &body[..]].concat())
                .ok();
        }
    }
}

fn serve(mut socket: TcpStream, number: usize, session: &Mutex<Session>, hangs: &AtomicBool) {
    // Any error is the end of the connection.
    let _ = (|| -> std::io::Result<()> {
        loop {
            while hangs.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(10));
            }
            let mut byte = [0u8; 1];
            socket.read_exact(&mut byte)?;
            let kind = byte[0];
            let (mut length, mut shift) = (0usize, 0);
            loop {
                socket.read_exact(&mut byte)?;
                length |= usize::from(byte[0] & 0x7F) << shift;
                shift += 7;
                if byte[0] & 0x80 == 0 {
                    break;
                }
            }
            let mut body = vec![0; length];
            socket.read_exact(&mut body)?;
            let text = |at: usize| {
                let end = at + 2 + usize::from(u16::from_be_bytes([body[at], body[at + 1]]));
                (
                    String::from_utf8_lossy(&body[at + 2..end]).into_owned(),
                    end,
                )
            };
            let mut s = session.lock().unwrap();
            // A broker ends the old connection of a client that connects again (MQTT 3.1.1, 3.1.4-2). After a hang the
            // buffers of the old ones are still full.
            if number < s.newest {
                return Ok(());
            }
            match kind >> 4 {
                1 => {
                    s.newest = number;
                    s.client = Some(socket.try_clone()?);
                    s.subscribed.clear();
                    socket.write_all(&[0x20, 2, 0, 0])?;
                }
                3 => {
                    let (topic, end) = text(0);
                    let value = f32::from_le_bytes(body[end..].try_into().expect("a raw float"));
                    if value > 0.0 && s.forbidden.as_ref() == Some(&topic) {
                        s.violations.push(value);
                    }
                    crate::trace::add(format!("game: {topic} {value}"));
                    s.received.push(Sent {
                        at: Instant::now(),
                        topic,
                        value,
                    });
                }
                8 => {
                    let (mut at, mut topics) = (2, Vec::new());
                    while at < body.len() {
                        let (topic, end) = text(at);
                        topics.push(topic);
                        at = end + 1; // the QoS
                    }
                    let mut answer = vec![0x90, 2 + topics.len() as u8, body[0], body[1]];
                    answer.resize(4 + topics.len(), 0);
                    socket.write_all(&answer)?;
                    s.subscribed.extend(topics.iter().cloned());
                    for topic in topics {
                        if let Some(value) = s.outputs.get(&topic).copied() {
                            s.send(&topic, value);
                        }
                    }
                }
                12 => socket.write_all(&[0xD0, 0])?,
                14 => return Ok(()),
                _ => panic!("unexpected MQTT packet {kind:#x}"),
            }
        }
    })();
    socket.shutdown(Shutdown::Both).ok();
}
