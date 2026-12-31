//! A game as the app sees it: an MQTT 3.1.1 broker that exists only during a game session. It keeps what the app sent and sends
//! floats with a type byte, see docs/8-simrail.mdx. It takes them with that byte, as `MaSzyna`, and without it, as `SimRail`.
use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// A value the app sent.
struct Sent {
    at: Instant,
    topic: String,
    value: f32,
    /// It came with the byte of its type.
    typed: bool,
}

#[derive(Default)]
struct Session {
    client: Option<TcpStream>,
    /// Number of its connection.
    newest: usize,
    /// Everything the app sent in this session.
    received: Vec<Sent>,
    /// Topic that must not get a value above 0 from now on, and the values it got anyway.
    forbidden: Option<String>,
    violations: Vec<f32>,
    /// What the game reports, sent again to a client that subscribes.
    outputs: HashMap<String, f32>,
    subscribed: Vec<String>,
    heard: Option<Listener>,
}

pub struct Game {
    port: u16,
    session: Arc<Mutex<Session>>,
    running: Option<Arc<AtomicBool>>,
    hangs: Arc<AtomicBool>,
    heard: Option<Listener>,
}

/// Held while a process starts or a port is opened: on macOS a process can inherit a port that is just being opened, and
/// keeps it.
pub static START: Mutex<()> = Mutex::new(());

/// Hears every value that the app sends.
pub type Listener = Arc<dyn Fn(&str, f32) + Send + Sync>;

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

fn open(port: u16) -> std::io::Result<TcpListener> {
    let _one = lock(&START);
    // macOS gives the port a second time when the other program listens on every address.
    // Windows tries a closed port for two seconds.
    let other =
        TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(200));
    if other.is_ok() {
        return Err(ErrorKind::AddrInUse.into());
    }
    TcpListener::bind(("127.0.0.1", port))
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

impl Game {
    /// The game is not running yet.
    pub fn new() -> Self {
        // Not a port the system gives to others: the game comes back on the same one.
        static NEXT: AtomicU16 = AtomicU16::new(0);
        let first = 10_000 + (std::process::id() % 200) as u16 * 100;
        let mut ports = std::iter::repeat_with(|| first + NEXT.fetch_add(1, Ordering::Relaxed));
        let port = ports.find(|p| open(*p).is_ok()).unwrap_or(first);
        Self::on(port)
    }

    /// The real game uses 1883.
    pub fn on(port: u16) -> Self {
        Self {
            port,
            session: Arc::default(),
            running: None,
            hangs: Arc::default(),
            heard: None,
        }
    }

    #[must_use]
    pub fn heard_by(mut self, listener: Listener) -> Self {
        self.heard = Some(listener);
        self
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// # Panics
    /// When another program has the port.
    pub fn start(&mut self) {
        let started = self.try_start();
        assert!(started.is_ok(), "{started:?}");
    }

    /// # Errors
    /// When another program has the port, such as the real game.
    pub fn try_start(&mut self) -> std::io::Result<()> {
        let forbidden = lock(&self.session).forbidden.take();
        *lock(&self.session) = Session {
            forbidden,
            heard: self.heard.clone(),
            ..Default::default()
        };
        let listener = open(self.port)?;
        listener.set_nonblocking(true)?;
        let running = Arc::new(AtomicBool::new(true));
        self.running = Some(Arc::clone(&running));
        let (session, hangs) = (Arc::clone(&self.session), Arc::clone(&self.hangs));
        std::thread::spawn(move || {
            let mut number = 0;
            while running.load(Ordering::Relaxed) {
                if let Ok((socket, _)) = listener.accept() {
                    number += 1;
                    if socket.set_nonblocking(false).is_err() {
                        continue;
                    }
                    let (session, hangs) = (Arc::clone(&session), Arc::clone(&hangs));
                    std::thread::spawn(move || serve(socket, number, &session, &hangs));
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        Ok(())
    }

    pub const fn runs(&self) -> bool {
        self.running.is_some()
    }

    /// Back to the main menu: the broker is gone.
    pub fn stop(&mut self) {
        if let Some(running) = self.running.take() {
            running.store(false, Ordering::Relaxed);
        }
        if let Some(client) = lock(&self.session).client.take() {
            // The app may have closed it already.
            drop(client.shutdown(Shutdown::Both));
        }
        std::thread::sleep(Duration::from_millis(50)); // the listener closes
    }

    /// The game loads something and reads nothing.
    pub fn hang(&self, hangs: bool) {
        self.hangs.store(hangs, Ordering::Relaxed);
    }

    pub fn report(&self, topic: &str, value: f32) {
        let mut s = lock(&self.session);
        s.outputs.insert(topic.into(), value);
        s.send(topic, value);
    }

    pub fn last(&self, topic: &str) -> Option<f32> {
        let s = lock(&self.session);
        s.received
            .iter()
            .rev()
            .find(|r| r.topic == topic)
            .map(|r| r.value)
    }

    /// Whether every value on this topic had the byte of its type, `None` when some had it and some not.
    pub fn typed(&self, topic: &str) -> Option<bool> {
        let s = lock(&self.session);
        let mut all = s.received.iter().filter(|r| r.topic == topic);
        let typed = all.next()?.typed;
        all.all(|r| r.typed == typed).then_some(typed)
    }

    /// Values the game got on this topic since `from`.
    pub fn since(&self, from: Instant, topic: &str) -> Vec<f32> {
        let s = lock(&self.session);
        let all = s
            .received
            .iter()
            .filter(|r| r.at >= from && r.topic == topic);
        all.map(|r| r.value).collect()
    }

    /// Topics the game got anything on since `from`.
    pub fn topics(&self, from: Instant) -> Vec<String> {
        let s = lock(&self.session);
        let all = s.received.iter().filter(|r| r.at >= from);
        let mut topics: Vec<_> = all.map(|r| r.topic.clone()).collect();
        topics.sort();
        topics.dedup();
        topics
    }

    /// Waits for a value.
    ///
    /// # Panics
    /// When it does not come in time.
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
    ///
    /// # Panics
    /// When it is not so.
    pub fn forbid(&self, topic: Option<&str>) {
        let mut s = lock(&self.session);
        s.forbidden = topic.map(String::from);
        let violations = std::mem::take(&mut s.violations);
        drop(s);
        assert!(violations.is_empty(), "forbidden values: {violations:?}");
    }

    /// When the first value came on this topic after `from`.
    pub fn first(&self, from: Instant, topic: &str) -> Option<Instant> {
        let s = lock(&self.session);
        let mut all = s.received.iter();
        all.find(|r| r.at >= from && r.topic == topic).map(|r| r.at)
    }

    /// Forget all but the last value of each topic.
    pub fn trim(&self) {
        let mut s = lock(&self.session);
        let mut seen = std::collections::HashSet::new();
        let mut kept: Vec<_> = std::mem::take(&mut s.received);
        kept.reverse();
        kept.retain(|r| seen.insert(r.topic.clone()));
        kept.reverse();
        s.received = kept;
    }

    /// The value is `value` and stays so.
    ///
    /// # Panics
    /// When it is not so.
    pub fn stays(&self, topic: &str, value: f32, ms: u64) {
        let start = Instant::now();
        assert_eq!(self.last(topic), Some(value), "{topic}");
        std::thread::sleep(Duration::from_millis(ms));
        let other = self
            .since(start, topic)
            .into_iter()
            .find(|v| v.to_bits() != value.to_bits());
        assert_eq!(other, None, "{topic} did not stay at {value}");
    }
}

/// A vehicle that is good enough to see its lamps and gauges move. It follows the levers and the direction, and knows its
/// values by the ends of their names, so it fits most vehicles.
impl Game {
    /// Reports what changed since the last call.
    pub fn drive(&self) {
        self.trim();
        let mut s = lock(&self.session);
        for topic in s.subscribed.clone() {
            let value = s.answer(&topic);
            if s.outputs.insert(topic.clone(), value) != Some(value) {
                s.send(&topic, value);
            }
        }
    }
}

impl Session {
    /// The last value the app sent on a topic with this end.
    fn sent(&self, end: &str) -> Option<f32> {
        let mut all = self.received.iter().rev();
        all.find(|sent| sent.topic.ends_with(end))
            .map(|sent| sent.value)
    }

    fn answer(&self, topic: &str) -> f32 {
        // The combined lever brakes below 0, the train brake has steps up to 5 or 8.
        let lever = self.sent("drive_handle").unwrap_or(0.0);
        let brake = self.sent("main_brake").unwrap_or(0.0) / 5.0;
        let braking = brake.max(-lever).clamp(0.0, 1.0);
        let direction = self.sent("direction_rq").unwrap_or(2.0);
        let is = |on: bool| f32::from(u8::from(on));
        let pressed = |end| is(self.sent(end).unwrap_or(0.0) > 0.0);
        let name = topic.rsplit('/').next().unwrap_or(topic);
        match name {
            "pipe_pressure" => 5.0 * (1.0 - braking * 0.7),
            "supply_pressure" => 8.4,
            "supply_voltage" => 3300.0,
            "battery_voltage" => 24.0,
            "direction_forward" => is(direction > 0.0 && direction < 2.0),
            "direction_neutral" => is(direction >= 2.0),
            "direction_backward" | "direction_reverse" => is(direction < 0.0),
            "spring_brake_active" => pressed("springbrake_on"),
            "shunting_mode" => pressed("shunting_mode_rq"),
            "door_left_allowed" | "doors_left_lamp" => pressed("door_left"),
            "door_right_allowed" | "doors_right_lamp" => pressed("door_right"),
            "etcs_ack_light" => pressed("etcs_ack_button"),
            _ if name.contains("brakecyl") || name.contains("brake_cylinder") => 4.0 * braking,
            _ if name.starts_with("shp") => pressed("security_system_button"),
            _ if name.starts_with("motor") => 400.0 * lever.max(0.0),
            _ => 0.0,
        }
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Session {
    fn publish(&mut self, packet: &Packet) {
        let Text { text: topic, end } = packet.text(0);
        let (typed, value) = match packet.body[end..] {
            [a, b, c, d] => (false, [a, b, c, d]),
            [1, a, b, c, d] => (true, [a, b, c, d]),
            _ => panic!("{topic} is no float"),
        };
        let value = f32::from_le_bytes(value);
        if value > 0.0 && self.forbidden.as_ref() == Some(&topic) {
            self.violations.push(value);
        }
        if let Some(heard) = &self.heard {
            heard(&topic, value);
        }
        self.received.push(Sent {
            at: Instant::now(),
            topic,
            value,
            typed,
        });
    }

    fn subscribe(&mut self, socket: &mut TcpStream, packet: &Packet) -> std::io::Result<()> {
        let body = &packet.body;
        let (mut at, mut topics) = (2, Vec::new());
        while at < body.len() {
            let Text { text: topic, end } = packet.text(at);
            topics.push(topic);
            at = end + 1; // the QoS
        }
        let mut answer = vec![0x90, 2 + topics.len() as u8, body[0], body[1]];
        answer.resize(4 + topics.len(), 0);
        socket.write_all(&answer)?;
        self.subscribed.extend(topics.iter().cloned());
        for topic in topics {
            if let Some(value) = self.outputs.get(&topic).copied() {
                self.send(&topic, value);
            }
        }
        Ok(())
    }

    fn send(&mut self, topic: &str, value: f32) {
        if !self.subscribed.iter().any(|t| t == topic) {
            return;
        }
        let mut body = (topic.len() as u16).to_be_bytes().to_vec();
        body.extend(topic.as_bytes());
        body.push(1);
        body.extend(value.to_le_bytes());
        if let Some(client) = &mut self.client {
            // A client that is gone gets the value again when it subscribes.
            drop(client.write_all(&[&[0x30, body.len() as u8], &body[..]].concat()));
        }
    }
}

fn serve(mut socket: TcpStream, number: usize, session: &Mutex<Session>, hangs: &AtomicBool) {
    // Any error is the end of the connection.
    drop(talk(&mut socket, number, session, hangs));
    // The app may have closed it already.
    drop(socket.shutdown(Shutdown::Both));
}

struct Packet {
    kind: u8,
    body: Vec<u8>,
}

/// A string of a packet, and where it ends.
struct Text {
    text: String,
    end: usize,
}

impl Packet {
    fn read(socket: &mut TcpStream) -> std::io::Result<Self> {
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
        Ok(Self { kind, body })
    }

    /// The string at `at`, and where it ends.
    fn text(&self, at: usize) -> Text {
        let body = &self.body;
        let end = at + 2 + usize::from(u16::from_be_bytes([body[at], body[at + 1]]));
        Text {
            text: String::from_utf8_lossy(&body[at + 2..end]).into_owned(),
            end,
        }
    }
}

fn talk(
    socket: &mut TcpStream,
    number: usize,
    session: &Mutex<Session>,
    hangs: &AtomicBool,
) -> std::io::Result<()> {
    loop {
        while hangs.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let packet = Packet::read(socket)?;
        let mut s = lock(session);
        // A broker ends the old connection of a client that connects again (MQTT 3.1.1, 3.1.4-2). After a hang the
        // buffers of the old ones are still full.
        if number < s.newest {
            return Ok(());
        }
        match packet.kind >> 4 {
            1 => {
                s.newest = number;
                s.client = Some(socket.try_clone()?);
                s.subscribed.clear();
                socket.write_all(&[0x20, 2, 0, 0])?;
            }
            3 => s.publish(&packet),
            8 => s.subscribe(socket, &packet)?,
            12 => socket.write_all(&[0xD0, 0])?,
            14 => return Ok(()),
            _ => panic!("unexpected MQTT packet {:#x}", packet.kind),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_of_a_running_game_is_refused() {
        let other = TcpListener::bind("0.0.0.0:0").unwrap();
        let mut game = Game::on(other.local_addr().unwrap().port());
        let refused = game.try_start().unwrap_err();
        assert_eq!(refused.kind(), ErrorKind::AddrInUse);
        drop(other);
        game.start();
    }
}
