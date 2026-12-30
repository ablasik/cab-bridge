//! What the buzzer of the desk says: the safety systems, a new fault, and a song.

use crate::time::{Duration, Instant, millis, seconds, since};
use crate::units::Percent;
use bitflags::bitflags;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    /// 0 is a pause.
    pub hz: u16,
    pub ms: u16,
}

/// The buzzer MLT-8530 resonates here.
const LOUDEST: u16 = 2700;
/// At the end of a note, so that two equal ones are heard apart.
const GAP: Duration = millis(25);

const C6: u16 = 1047;
const D6: u16 = 1175;
const E6: u16 = 1319;
const F6: u16 = 1397;
const FIS6: u16 = 1480;
const G6: u16 = 1568;
const A6: u16 = 1760;
const B6: u16 = 1976;
const C7: u16 = 2093;
const EIGHTH: u16 = 160;
const QUARTER: u16 = 320;
const DOTTED: u16 = 480;
const HALF: u16 = 640;
const WHOLE: u16 = 1280;
const MERRY_CHRISTMAS: [Note; 30] = [
    n(D6, QUARTER),
    n(G6, QUARTER),
    n(G6, EIGHTH),
    n(A6, EIGHTH),
    n(G6, EIGHTH),
    n(FIS6, EIGHTH),
    n(E6, QUARTER),
    n(E6, QUARTER),
    n(E6, QUARTER),
    n(A6, QUARTER),
    n(A6, EIGHTH),
    n(B6, EIGHTH),
    n(A6, EIGHTH),
    n(G6, EIGHTH),
    n(FIS6, QUARTER),
    n(D6, QUARTER),
    n(D6, QUARTER),
    n(B6, QUARTER),
    n(B6, EIGHTH),
    n(C7, EIGHTH),
    n(B6, EIGHTH),
    n(A6, EIGHTH),
    n(G6, QUARTER),
    n(E6, QUARTER),
    n(D6, EIGHTH),
    n(D6, EIGHTH),
    n(E6, QUARTER),
    n(A6, QUARTER),
    n(FIS6, QUARTER),
    n(G6, HALF),
];
const JINGLE_BELLS: [Note; 25] = [
    n(E6, QUARTER),
    n(E6, QUARTER),
    n(E6, HALF),
    n(E6, QUARTER),
    n(E6, QUARTER),
    n(E6, HALF),
    n(E6, QUARTER),
    n(G6, QUARTER),
    n(C6, DOTTED),
    n(D6, EIGHTH),
    n(E6, WHOLE),
    n(F6, QUARTER),
    n(F6, QUARTER),
    n(F6, DOTTED),
    n(F6, EIGHTH),
    n(F6, QUARTER),
    n(E6, QUARTER),
    n(E6, QUARTER),
    n(E6, EIGHTH),
    n(E6, EIGHTH),
    n(G6, QUARTER),
    n(G6, QUARTER),
    n(F6, QUARTER),
    n(D6, QUARTER),
    n(C6, WHOLE),
];
const FAULT: [Note; 4] = [n(2000, 150), n(1500, 150), n(2000, 150), n(1500, 300)];
const SAMPLE: [Note; 1] = [n(LOUDEST, 120)];

const fn n(hz: u16, ms: u16) -> Note {
    Note { hz, ms }
}

/// Both songs are from before 1900 and free to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tune {
    MerryChristmas,
    JingleBells,
    Fault,
    /// How loud the buzzer is.
    Sample,
}

impl Tune {
    pub const SONGS: [Self; 2] = [Self::MerryChristmas, Self::JingleBells];

    pub const fn name(self) -> &'static str {
        match self {
            Self::MerryChristmas => "Merry Christmas",
            Self::JingleBells => "Jingle Bells",
            Self::Fault | Self::Sample => "",
        }
    }

    pub const fn notes(self) -> &'static [Note] {
        match self {
            Self::MerryChristmas => &MERRY_CHRISTMAS,
            Self::JingleBells => &JINGLE_BELLS,
            Self::Fault => &FAULT,
            Self::Sample => &SAMPLE,
        }
    }
}

/// The safety systems of the vehicle that sound now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Safety {
    /// A steady tone.
    pub shp: bool,
    /// The alerter, a broken tone.
    pub ca: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Player {
    tune: Option<Tune>,
    started: Option<Instant>,
    pending_fault: bool,
}

impl Player {
    pub fn play(&mut self, next: Tune, now: Instant) {
        let fault = self.playing(Tune::Fault);
        if next == Tune::Fault && fault {
            self.pending_fault = true;
        } else if next == Tune::Fault || !(fault || self.pending_fault) {
            self.tune = Some(next);
            self.started = Some(now);
        }
    }

    pub const fn stop(&mut self) {
        self.tune = None;
    }

    pub fn playing(&self, tune: Tune) -> bool {
        self.tune == Some(tune)
    }

    /// The pitch now, or nothing for silence. The safety systems end what else plays. Counted by the time since the start,
    /// so a slow moment of the desk shortens a note, but the song keeps its beat.
    pub fn pitch(&mut self, now: Instant, safety: Safety) -> Option<u16> {
        if safety.shp || safety.ca {
            self.pending_fault |= self.playing(Tune::Fault);
            self.stop();
        }
        if safety.shp {
            return Some(LOUDEST);
        }
        if safety.ca {
            let half = now.as_ticks() / millis(200).as_ticks();
            return half.is_multiple_of(2).then_some(2000);
        }
        if self.tune.is_none() && core::mem::take(&mut self.pending_fault) {
            self.play(Tune::Fault, now);
        }
        let mut at = since(now, self.started?);
        for note in self.tune?.notes() {
            let length = millis(note.ms.into());
            if at < length {
                return (at < length - GAP && note.hz > 0).then_some(note.hz);
            }
            at -= length;
        }
        self.stop();
        None
    }
}

bitflags! {
    /// A bit for each kind of fault, see `alerts`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct Faults: u64 {
        const _ = !0;
    }
}

/// Notices a fault once, after it lasted: levers that find their zero and modules that start are not faults.
#[derive(Debug, Clone, Copy)]
pub struct FaultWatch {
    seen: Faults,
    reported: Faults,
    /// When each bit changed last.
    changed: [Option<Instant>; Faults::BITS],
}

impl Default for FaultWatch {
    fn default() -> Self {
        Self {
            seen: Faults::empty(),
            reported: Faults::empty(),
            changed: [None; Faults::BITS],
        }
    }
}

impl Faults {
    pub const BITS: usize = 40;

    pub const fn bit(number: usize) -> Self {
        Self::from_bits_retain(1 << number)
    }
}

impl FaultWatch {
    const LASTS: Duration = seconds(3);

    /// Both edges of each fault are debounced on their own. True for a new one.
    pub fn update(&mut self, faults: Faults, now: Instant) -> bool {
        let edges = faults ^ self.seen;
        self.seen = faults;
        let mut alert = false;
        for (i, changed) in self.changed.iter_mut().enumerate() {
            let bit = Faults::bit(i);
            if edges.contains(bit) {
                *changed = Some(now);
            }
            let lasts = changed.is_some_and(|changed| since(now, changed) >= Self::LASTS);
            if lasts && (self.seen ^ self.reported).contains(bit) {
                self.reported.toggle(bit);
                alert |= self.seen.contains(bit);
            }
        }
        alert
    }
}

/// Steps of `period` for which the buzzer is on. 50% is the acoustic maximum. With R80 rated 500 mW, continuous SHP stays
/// below 262 mW even at 5.25 V and 13 ohms minimum coil resistance.
pub const fn level(period: u32, volume: Percent) -> u32 {
    let volume = volume.get() as u32;
    let high = period * volume * volume / 20_000;
    if high == 0 && period > 0 && volume > 0 {
        1
    } else {
        high
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUIET: Safety = Safety {
        shp: false,
        ca: false,
    };
    const SHP: Safety = Safety {
        shp: true,
        ca: false,
    };
    const CA: Safety = Safety {
        shp: false,
        ca: true,
    };

    const fn at(ms: u64) -> Instant {
        Instant::from_ticks(ms * 1000)
    }

    #[test]
    fn a_song_keeps_its_beat() {
        let song = Tune::MerryChristmas;
        let length: u64 = song.notes().iter().map(|note| u64::from(note.ms)).sum();
        let mut player = Player::default();
        assert_eq!(player.pitch(at(5), QUIET), None);
        player.play(song, at(5));
        assert_eq!(player.pitch(at(5), QUIET), Some(D6));
        assert_eq!(
            player.pitch(at(4 + u64::from(QUARTER)), QUIET),
            None,
            "the end of a note"
        );
        assert_eq!(player.pitch(at(5 + u64::from(QUARTER)), QUIET), Some(G6));
        assert_eq!(
            player.pitch(at(5 + length - u64::from(HALF)), QUIET),
            Some(G6)
        );
        assert_eq!(player.pitch(at(5 + length), QUIET), None);
        assert!(!player.playing(song));
        for note in Tune::SONGS.iter().flat_map(|song| song.notes()) {
            assert!((500..=4000).contains(&note.hz) && millis(note.ms.into()) > GAP);
        }
    }

    #[test]
    fn the_safety_systems_come_first() {
        let mut player = Player::default();
        player.play(Tune::MerryChristmas, at(0));
        assert_eq!(
            player.pitch(
                at(10),
                Safety {
                    shp: true,
                    ca: true
                }
            ),
            Some(LOUDEST)
        );
        assert_eq!(player.pitch(at(20), QUIET), None);
        let beeps = [0, 200, 400].map(|ms| player.pitch(at(ms), CA).is_some());
        assert_eq!(beeps, [true, false, true]);
    }

    #[test]
    fn a_fault_during_a_safety_signal_is_heard_afterwards() {
        for safety in [SHP, CA] {
            let mut player = Player::default();
            player.play(Tune::Fault, at(0));
            player.pitch(at(100), safety);
            player.play(Tune::MerryChristmas, at(200));
            player.pitch(at(300), safety);
            assert_eq!(player.pitch(at(400), QUIET), Some(FAULT[0].hz));
            player.play(Tune::Sample, at(450));
            assert!(player.playing(Tune::Fault));
            assert_eq!(
                [player.pitch(at(1200), QUIET), player.pitch(at(1300), QUIET)],
                [None, None]
            );
        }
    }

    #[test]
    fn a_fault_is_reported_once_after_it_lasted() {
        let (one, two) = (Faults::bit(0), Faults::bit(1));
        let mut watch = FaultWatch::default();
        for (faults, ms, alert) in [
            (one, 0, false),
            (Faults::empty(), 2999, false),
            (one, 3000, false),
            (one, 5999, false),
            (one, 6000, true),
            (one, 27000, false),
            (one | two, 30000, false),
            (one | two, 33000, true),
            (Faults::empty(), 36000, false),
            (Faults::empty(), 39000, false),
            (one, 42000, false),
            (one, 45000, true),
        ] {
            assert_eq!(watch.update(faults, at(ms)), alert, "{faults:?} at {ms}");
        }
        // A noisy second input does not restart the timer of the first.
        let mut watch = FaultWatch::default();
        let alerts = (0..=10_000).step_by(100).filter(|ms| {
            let noise = if ms / 1000 % 2 == 1 {
                two
            } else {
                Faults::empty()
            };
            watch.update(one | noise, at(*ms))
        });
        assert_eq!(alerts.collect::<alloc::vec::Vec<_>>(), [3000]);
    }

    #[test]
    fn the_buzzer_stays_within_its_resistor() {
        let level = |period, volume| level(period, Percent::new(volume).unwrap());
        for period in [4687, 6944, 9375, 12500, 37500, 65535] {
            for volume in 1..=100 {
                let high = level(period, volume);
                assert!(high >= level(period, volume - 1) && high > 0 && 2 * high <= period);
                for ohm in [9.9, 10.1] {
                    let amps = 5.25 / (13.0 + ohm);
                    assert!(amps * amps * ohm * f64::from(high) / f64::from(period) < 0.262);
                }
            }
        }
        assert_eq!(
            [
                level(10000, 0),
                level(10000, 10),
                level(10000, 100),
                level(0, 100)
            ],
            [0, 50, 5000, 0]
        );
    }
}
