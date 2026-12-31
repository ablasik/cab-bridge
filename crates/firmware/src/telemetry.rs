//! What the game reports, sent by `CabBridge` for the screen. Format: docs/7-software.mdx.

use crate::buttons::Buttons;
use crate::config::Language;
use crate::protocol::CRC;
use crate::text::{Glyphs, glyphs};
use crate::time::{Duration, Instant, seconds, since};
use heapless::{String, Vec};

pub const GAUGES: usize = 3;
pub const LAMPS: usize = 8;
pub const CONTROLS: usize = 32;
const KEEP: Duration = seconds(3);
/// The last word about the game counts for a minute.
const KEEP_GAME: Duration = seconds(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Severity {
    #[default]
    Normal,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Gauge {
    pub name: Glyphs<16>,
    pub text: Glyphs<12>,
    /// How far the gauge is filled, 0 to 1000.
    pub permille: u16,
    pub severity: Severity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LampColor {
    #[default]
    White,
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
}

impl LampColor {
    fn new(name: &str) -> Self {
        match name {
            "r" => Self::Red,
            "o" => Self::Orange,
            "y" => Self::Yellow,
            "g" => Self::Green,
            "b" => Self::Blue,
            _ => Self::White,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lamp {
    pub name: Glyphs<12>,
    pub on: bool,
    pub color: LampColor,
}

/// A vehicle function the driver can operate from the screen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Control {
    pub label: Glyphs<16>,
    pub value: Glyphs<8>,
    /// Pick a value with the knob, otherwise a press acts at once.
    pub choice: bool,
    /// Ask first.
    pub confirm: bool,
}

/// A value that is forgotten when it is not repeated, so old ones never look current.
#[derive(Debug, Clone)]
struct Heard<T> {
    value: T,
    at: Instant,
}

impl<T> Heard<T> {
    fn fresh(&self, now: Instant, keep: Duration) -> bool {
        since(now, self.at) < keep
    }
}

/// Short message, such as the name of the chosen light signal.
pub type Notice = Glyphs<38>;

/// What the desk waits for without a game, and how it gets it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Waiting {
    pub title: String<64>,
    pub help: String<64>,
}

impl Waiting {
    /// As much of the texts as fits.
    pub fn new(title: &str, help: &str) -> Self {
        let cut = |text: &str| {
            let mut out = String::new();
            for c in text.chars() {
                if out.push(c).is_err() {
                    break;
                }
            }
            out
        };
        Self {
            title: cut(title),
            help: cut(help),
        }
    }
}

/// What the driver calls the vehicle of the active profile.
pub type VehicleName = Glyphs<24>;

#[derive(Debug, Clone, Default)]
pub struct Telemetry {
    gauges: [Option<Heard<Gauge>>; GAUGES],
    lamps: [Option<Heard<Lamp>>; LAMPS],
    controls: [Option<Heard<Control>>; CONTROLS],
    language: Option<Language>,
    knob_positions: Option<u8>,
    notice: Option<Notice>,
    vehicle: Option<Heard<VehicleName>>,
    waiting: Option<Heard<Waiting>>,
    lit: Option<Heard<Buttons>>,
    game: Option<Heard<()>>,
    any: Option<Heard<()>>,
    line: Vec<u8, 127>,
    overflow: bool,
}

/// The number at the start, 0 without one.
fn number(text: &str) -> i32 {
    let sign = usize::from(text.starts_with(['-', '+']));
    let digits = text
        .bytes()
        .skip(sign)
        .take_while(u8::is_ascii_digit)
        .count();
    let number = text.get(..sign + digits).unwrap_or_default();
    number.parse().unwrap_or(0)
}

fn forget_old<T>(all: &mut [Option<Heard<T>>], now: Instant) {
    for one in all {
        if one.as_ref().is_some_and(|heard| !heard.fresh(now, KEEP)) {
            *one = None;
        }
    }
}

fn store<T>(all: &mut [Option<Heard<T>>], slot: usize, value: T, at: Instant) {
    if let Some(place) = all.get_mut(slot) {
        *place = Some(Heard { value, at });
    }
}

impl Telemetry {
    pub fn gauge(&self, slot: usize) -> Option<&Gauge> {
        Some(&self.gauges.get(slot)?.as_ref()?.value)
    }

    pub fn lamp(&self, slot: usize) -> Option<&Lamp> {
        Some(&self.lamps.get(slot)?.as_ref()?.value)
    }

    /// Controls come without gaps, so the first missing one ends the list.
    pub fn controls(&self) -> impl Iterator<Item = &Control> {
        let known = self.controls.iter().map_while(Option::as_ref);
        known.map(|heard| &heard.value)
    }

    /// Settings of the headlight knob in the active profile.
    pub const fn knob_positions(&self) -> Option<u8> {
        self.knob_positions
    }

    /// Language `CabBridge` asked for since the last call.
    pub const fn take_language(&mut self) -> Option<Language> {
        self.language.take()
    }

    pub fn take_notice(&mut self) -> Option<Notice> {
        self.notice.take()
    }

    /// The vehicle of the active profile, also without a game. Nothing without `CabBridge`, or with an old one.
    pub fn vehicle(&self, now: Instant) -> Option<&VehicleName> {
        let vehicle = self.vehicle.as_ref()?;
        vehicle.fresh(now, KEEP).then_some(&vehicle.value)
    }

    /// What `CabBridge` calls the wait for its game. Nothing without it, or with an old one.
    pub fn waiting(&self, now: Instant) -> Option<&Waiting> {
        let waiting = self.waiting.as_ref()?;
        waiting.fresh(now, KEEP).then_some(&waiting.value)
    }

    /// Buttons with a lit lamp, none when nothing was heard for a while.
    pub fn lit(&self, now: Instant) -> Buttons {
        let lit = self.lit.as_ref().filter(|lit| lit.fresh(now, KEEP));
        lit.map_or(Buttons::empty(), |lit| lit.value)
    }

    /// Whether a game runs. `CabBridge` says so every second. When it is silent, the last word counts for a minute.
    pub fn playing(&self, now: Instant) -> bool {
        let within = |heard: &Option<Heard<()>>, keep| {
            heard.as_ref().is_some_and(|heard| heard.fresh(now, keep))
        };
        if within(&self.game, KEEP) || self.known() != 0 || self.controls().next().is_some() {
            return true;
        }
        !within(&self.any, KEEP) && within(&self.game, KEEP_GAME)
    }

    /// Bit per known gauge and lamp: the layout of the drive page depends on it.
    pub fn known(&self) -> u32 {
        let gauges = self.gauges.iter().map(Option::is_some);
        let lamps = self.lamps.iter().map(Option::is_some);
        let all = gauges.chain(lamps).enumerate();
        all.fold(0, |mask, (i, known)| mask | u32::from(known) << i)
    }

    /// Forget what was not repeated.
    pub fn expire(&mut self, now: Instant) {
        forget_old(&mut self.gauges, now);
        forget_old(&mut self.lamps, now);
        forget_old(&mut self.controls, now);
    }

    /// One received byte. A line that is damaged or unknown is ignored.
    pub fn feed(&mut self, byte: u8, now: Instant) {
        if byte != b'\n' {
            self.overflow |= self.line.push(byte).is_err();
            return;
        }
        let line = core::mem::take(&mut self.line);
        if !core::mem::take(&mut self.overflow) {
            self.take(core::str::from_utf8(&line).unwrap_or_default(), now);
        }
    }

    fn take(&mut self, line: &str, at: Instant) {
        let Some((content, sum)) = line.split_once("|C,") else {
            return;
        };
        let right = sum.len() == 4 && !sum.bytes().any(|c| c.is_ascii_lowercase() || c == b'+');
        let sum = u16::from_str_radix(sum, 16).ok().filter(|_| right);
        if !content.starts_with('$') || sum != Some(CRC.checksum(content.as_bytes())) {
            return;
        }
        self.any = Some(Heard { value: (), at });
        match content {
            "$T,pl" => self.language = Some(Language::Polish),
            "$T,en" => self.language = Some(Language::English),
            "$S,1" => self.game = Some(Heard { value: (), at }),
            _ => self.take_value(content, at),
        }
    }

    fn take_value(&mut self, content: &str, at: Instant) {
        let Some((kind, rest)) = content.split_once(',') else {
            return;
        };
        match kind {
            "$N" => self.notice = Some(glyphs(rest)),
            "$V" => {
                let value = glyphs(rest);
                self.vehicle = Some(Heard { value, at });
            }
            "$H" => {
                let (title, help) = rest.split_once(',').unwrap_or((rest, ""));
                let value = Waiting::new(title, help);
                self.waiting = Some(Heard { value, at });
            }
            "$B" => {
                let digits = rest.bytes().take_while(u8::is_ascii_hexdigit).count();
                let bits = u64::from_str_radix(rest.get(..digits).unwrap_or_default(), 16);
                let value = Buttons::from_bits_retain(bits.unwrap_or(0));
                self.lit = Some(Heard { value, at });
            }
            "$K" => {
                let positions = u8::try_from(number(rest)).ok();
                let known = positions.filter(|positions| (2..=64).contains(positions));
                self.knob_positions = known.or(self.knob_positions);
            }
            _ => self.take_slot(kind, rest, at),
        }
    }

    fn take_slot(&mut self, kind: &str, rest: &str, at: Instant) {
        let mut fields = rest.split(',');
        let mut field = || fields.next();
        let Some(slot) = field().and_then(|slot| usize::try_from(number(slot)).ok()) else {
            return;
        };
        let (Some(a), Some(b), Some(c)) = (field(), field(), field()) else {
            return;
        };
        match (kind, field()) {
            ("$G", Some(name)) => {
                let gauge = Gauge {
                    name: glyphs(name),
                    text: glyphs(c),
                    permille: u16::try_from(number(a).max(0)).unwrap_or(1000).min(1000),
                    severity: match number(b) {
                        0 => Severity::Normal,
                        1 => Severity::Warning,
                        _ => Severity::Critical,
                    },
                };
                store(&mut self.gauges, slot, gauge, at);
            }
            ("$L", None) => {
                let lamp = Lamp {
                    name: glyphs(c),
                    on: a.starts_with('1'),
                    color: LampColor::new(b),
                };
                store(&mut self.lamps, slot, lamp, at);
            }
            ("$M", Some(label)) => {
                let control = Control {
                    label: glyphs(label),
                    value: glyphs(c),
                    choice: a.starts_with('e'),
                    confirm: b.starts_with('1'),
                };
                store(&mut self.controls, slot, control, at);
            }
            _ => {}
        }
    }
}
