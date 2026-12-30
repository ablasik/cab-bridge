//! The settings in flash, as records that survive a firmware update.
//!
//! Each record is an id, a length and data. Never change what an id means and never reorder the fields of a lever: only add
//! ids, or fields at the end. An older record then leaves the new fields at their defaults, and an unknown one is skipped.
//! The 12th byte of a lever is not read: an old firmware for motors had its feels there. A lever module without a 13th byte
//! was stored for the boards before the motors, whose raw values came from another sensor: it keeps its settings, but not
//! its range.

use crate::config::{Config, LEVERS, Language, Layout, Theme};
use crate::feels::Feel;
use crate::lever::{Emergency, Haptics, LeverConfig, LeverKind, Raw, Source, Zone};
use crate::module::ModuleId;
use crate::units::Percent;
use bitflags::bitflags;
use heapless::{String, Vec};

pub const SIZE: usize = 512;
pub type Image = [u8; SIZE];

const MARK: [u8; 4] = *b"DBS1";
/// Mark, length of the records, checksum, count.
const HEADER: usize = 14;
/// The checksum begins with the count.
const COUNT: usize = 10;

bitflags! {
    /// Which points of a lever are stored.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Points: u8 {
        const LOW = 1 << 0;
        const NEUTRAL = 1 << 1;
        const HIGH = 1 << 2;
    }
}

mod id {
    pub const LAYOUT: u8 = 1;
    pub const GAMEPAD: u8 = 2;
    pub const BRIGHTNESS: u8 = 3;
    pub const LANGUAGE: u8 = 4;
    pub const DIRECTION: u8 = 5;
    pub const SSID: u8 = 6;
    pub const PASSWORD: u8 = 7;
    pub const KEY: u8 = 8;
    pub const DIM_LAMPS: u8 = 9;
    pub const GLOW: u8 = 10;
    pub const ASSIGNED: u8 = 11;
    pub const VOLUME: u8 = 12;
    pub const THEME: u8 = 13;
    /// And the number of the lever.
    pub const LEVER: u8 = 32;
}

/// FNV-1a.
fn checksum(data: &[u8]) -> u32 {
    data.iter().fold(2_166_136_261, |sum: u32, byte| {
        (sum ^ u32::from(*byte)).wrapping_mul(16_777_619)
    })
}

fn record(out: &mut Vec<u8, SIZE>, id: u8, data: &[u8]) -> Option<()> {
    let length = u8::try_from(data.len()).ok()?;
    out.extend_from_slice(&[id, length]).ok()?;
    out.extend_from_slice(data).ok()
}

/// Lever 0 to 7 as a record. One that is not there has the sensor 0.
fn lever_fields(lever: Option<&LeverConfig>) -> [u8; 15] {
    let Some(lever) = lever else {
        return [0; 15];
    };
    let mut points = Points::empty();
    points.set(Points::LOW, lever.low.is_some());
    points.set(Points::NEUTRAL, lever.neutral.is_some());
    points.set(Points::HIGH, lever.high.is_some());
    let bytes = |raw: Option<Raw>| raw.unwrap_or_default().0.to_le_bytes();
    let [low, low_high] = bytes(lever.low);
    let [neutral, neutral_high] = bytes(lever.neutral);
    let [high, high_high] = bytes(lever.high);
    [
        lever.source.number(),
        points.bits(),
        low,
        low_high,
        neutral,
        neutral_high,
        high,
        high_high,
        lever.zone.get(),
        lever.emergency.get(),
        (lever.kind == LeverKind::Brake).into(),
        0,
        lever.haptics.feel.map_or(0, Feel::number),
        lever.haptics.strength.get(),
        lever.haptics.damping.get(),
    ]
}

/// The settings for the flash. `count` grows with every save: the newer of two copies has the higher one. Nothing when they
/// do not fit.
pub fn write(config: &Config, count: u32) -> Option<Image> {
    let mut records = Vec::<u8, SIZE>::new();
    let out = &mut records;
    let direction = config.direction.map(Source::Module);
    for (id, value) in [
        (id::LAYOUT, u8::from(config.layout == Layout::Platform)),
        (id::GAMEPAD, config.gamepad.into()),
        (id::BRIGHTNESS, config.brightness.get()),
        (id::DIM_LAMPS, config.lamps.dim.into()),
        (id::GLOW, config.lamps.glow.into()),
        (id::VOLUME, config.volume.get()),
        (id::THEME, (config.theme == Theme::Light).into()),
        (id::ASSIGNED, config.assigned.into()),
        (id::LANGUAGE, (config.language == Language::English).into()),
        (id::DIRECTION, direction.map_or(0, Source::number)),
    ] {
        record(out, id, &[value])?;
    }
    record(out, id::SSID, &config.network.name)?;
    record(out, id::PASSWORD, config.network.password.as_bytes())?;
    record(out, id::KEY, config.network.key.as_bytes())?;
    for (id, lever) in (id::LEVER..).zip(&config.levers) {
        record(out, id, &lever_fields(lever.as_ref()))?;
    }
    let count = count.to_le_bytes();
    let mut counted = Vec::<u8, SIZE>::from_slice(&count).ok()?;
    counted.extend_from_slice(&records).ok()?;

    let mut image = [0xFF; SIZE];
    let (header, rest) = image.split_first_chunk_mut::<COUNT>()?;
    let [a, b, c, d] = MARK;
    let [length, length_high] = u16::try_from(records.len()).ok()?.to_le_bytes();
    let [s0, s1, s2, s3] = checksum(&counted).to_le_bytes();
    *header = [a, b, c, d, length, length_high, s0, s1, s2, s3];
    rest.get_mut(..counted.len())?.copy_from_slice(&counted);
    Some(image)
}

/// Settings from the flash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub config: Config,
    pub count: u32,
    /// Without a value this firmware does not know. Otherwise the levers must not be used as they are.
    pub known: bool,
}

/// Reads settings of this or another firmware version, when there are some.
pub fn read(image: &Image) -> Option<Stored> {
    let &[
        a,
        b,
        c,
        d,
        len,
        len_high,
        s0,
        s1,
        s2,
        s3,
        n0,
        n1,
        n2,
        n3,
        ..,
    ] = image;
    let length = usize::from(u16::from_le_bytes([len, len_high]));
    let checked = image.get(COUNT..HEADER + length)?;
    if [a, b, c, d] != MARK || u32::from_le_bytes([s0, s1, s2, s3]) != checksum(checked) {
        return None;
    }
    let mut stored = Stored {
        config: Config {
            // Older versions did that before the first save.
            assigned: true,
            ..Config::default()
        },
        count: u32::from_le_bytes([n0, n1, n2, n3]),
        known: true,
    };
    let mut rest = image.get(HEADER..HEADER + length)?;
    while let [id, length, after @ ..] = rest
        && let Some((data, next)) = after.split_at_checked((*length).into())
    {
        stored.known &= stored.take(*id, data).is_ok();
        rest = next;
    }
    Some(stored)
}

/// A value this firmware does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Unknown;

/// What a record says, nothing for a value that is not a text or too long.
fn text<const N: usize>(data: &[u8]) -> Option<String<N>> {
    core::str::from_utf8(data).ok()?.try_into().ok()
}

impl Stored {
    /// A record this firmware does not know is no fault: a newer firmware wrote it.
    fn take(&mut self, id: u8, data: &[u8]) -> Result<(), Unknown> {
        let config = &mut self.config;
        match id {
            id::SSID => config.network.name = Vec::from_slice(data).ok().ok_or(Unknown)?,
            id::PASSWORD => config.network.password = text(data).ok_or(Unknown)?,
            id::KEY => config.network.key = text(data).ok_or(Unknown)?,
            id::LEVER.. => {
                if let Some(lever) = config.levers.get_mut(usize::from(id - id::LEVER)) {
                    *lever = read_lever(data)?;
                }
            }
            _ => {
                if let Some(value) = data.first() {
                    self.take_value(id, *value)?;
                }
            }
        }
        Ok(())
    }

    fn take_value(&mut self, id: u8, value: u8) -> Result<(), Unknown> {
        let config = &mut self.config;
        match id {
            id::LAYOUT => {
                config.layout = match value {
                    0 => Layout::Panel,
                    1 => Layout::Platform,
                    _ => return Err(Unknown),
                }
            }
            id::GAMEPAD => config.gamepad = value != 0,
            id::BRIGHTNESS => config.brightness = Percent::new(value).ok_or(Unknown)?,
            id::DIM_LAMPS => config.lamps.dim = value != 0,
            id::GLOW => config.lamps.glow = value != 0,
            id::VOLUME => config.volume = Percent::new(value).ok_or(Unknown)?,
            id::THEME => {
                config.theme = if value == 0 {
                    Theme::Dark
                } else {
                    Theme::Light
                };
            }
            id::ASSIGNED => config.assigned = value != 0,
            id::LANGUAGE => {
                config.language = if value == 0 {
                    Language::Polish
                } else {
                    Language::English
                };
            }
            id::DIRECTION => config.direction = module(value)?,
            _ => {}
        }
        Ok(())
    }
}

/// The module of a sensor number, 0 for none.
fn module(number: u8) -> Result<Option<ModuleId>, Unknown> {
    if number == 0 {
        return Ok(None);
    }
    let source = Source::from_number(number).ok_or(Unknown)?;
    source.module().ok_or(Unknown).map(Some)
}

fn read_lever(data: &[u8]) -> Result<Option<LeverConfig>, Unknown> {
    let byte = |at: usize| data.get(at).copied();
    let source = match byte(0) {
        None | Some(0) => return Ok(None),
        Some(number) => Source::from_number(number).ok_or(Unknown)?,
    };
    let kind = if byte(10).is_some_and(|brake| brake != 0) {
        LeverKind::Brake
    } else {
        LeverKind::Drive
    };
    let mut lever = LeverConfig::new(source, kind);
    if let Some(zone) = byte(8) {
        lever.zone = Zone::new(zone).ok_or(Unknown)?;
    }
    // Stored for the boards before the motors: another sensor, so neither its range nor its feel means anything.
    if source.is_module() && data.len() < 13 {
        return Ok(Some(lever));
    }
    if let Some(emergency) = byte(9) {
        lever.emergency = Emergency::new(emergency).ok_or(Unknown)?;
    }
    lever.haptics = read_haptics(data)?;
    if !lever.fits(lever.haptics.feel) {
        return Err(Unknown);
    }
    let points = Points::from_bits_retain(byte(1).unwrap_or(0));
    let word = |at: usize, point: Points| match data.get(at..at + 2) {
        Some(&[low, high]) if points.contains(point) => Some(Raw(u16::from_le_bytes([low, high]))),
        _ => None,
    };
    lever.low = word(2, Points::LOW);
    // The cruise lever has its OFF at the stop: a neutral point of an older firmware counts for nothing.
    lever.neutral = word(4, Points::NEUTRAL).filter(|_| !lever.cruise_from_stop());
    lever.high = word(6, Points::HIGH);
    Ok(Some(lever))
}

fn read_haptics(data: &[u8]) -> Result<Haptics, Unknown> {
    let mut haptics = Haptics::default();
    if let Some(number) = data.get(12).filter(|number| **number > 0) {
        haptics.feel = Some(Feel::from_number(*number).ok_or(Unknown)?);
    }
    if let Some(&[strength, damping]) = data.get(13..15) {
        let strong = Percent::new(strength).filter(|_| strength >= Haptics::MIN_STRENGTH);
        haptics.strength = strong.ok_or(Unknown)?;
        haptics.damping = Percent::new(damping).ok_or(Unknown)?;
    }
    Ok(haptics)
}

const _: () = assert!(LEVERS <= 8, "the settings of eight levers fit");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::module::ModuleSet;

    fn desk() -> Config {
        let mut config = Config::new(Layout::Platform);
        config.assign_modules(ModuleSet::LEFT_FIRST | ModuleSet::RIGHT_FIRST);
        let first = config.levers[0].as_mut().unwrap();
        first.low = Some(Raw(6223));
        first.high = Some(Raw(10161));
        assert!(first.center_drive());
        config.gamepad = true;
        config.volume = Percent::new(30).unwrap();
        config.network.name = Vec::from_slice(&[b'c', 0xC4, 0x85, 0xFF]).unwrap();
        config.network.password = "secret-word".try_into().unwrap();
        config.network.key = "abcdefghjkmn".try_into().unwrap();
        config
    }

    /// An image with one more record, or another one in place of it.
    fn with(config: &Config, id: u8, data: &[u8]) -> Image {
        let old = write(config, 1).unwrap();
        let end = HEADER + usize::from(u16::from_le_bytes([old[4], old[5]]));
        let mut records = old[HEADER..end].to_vec();
        records.extend([id, u8::try_from(data.len()).unwrap()]);
        records.extend(data);
        let mut image = [0xFF; SIZE];
        image[..HEADER].copy_from_slice(&old[..HEADER]);
        image[4..6].copy_from_slice(&u16::try_from(records.len()).unwrap().to_le_bytes());
        image[HEADER..HEADER + records.len()].copy_from_slice(&records);
        let sum = checksum(&image[COUNT..HEADER + records.len()]);
        image[6..10].copy_from_slice(&sum.to_le_bytes());
        image
    }

    #[test]
    fn settings_come_back_as_they_were() {
        for config in [desk(), Config::new(Layout::Panel), Config::default()] {
            let stored = read(&write(&config, 7).unwrap()).unwrap();
            assert_eq!(
                stored,
                Stored {
                    config,
                    count: 7,
                    known: true
                }
            );
        }
    }

    #[test]
    fn a_flipped_bit_is_no_settings() {
        let image = write(&desk(), 1).unwrap();
        let used = HEADER + usize::from(image[4]);
        for at in 0..used {
            let mut broken = image;
            broken[at] ^= 0x10;
            assert_eq!(read(&broken), None, "byte {at}");
        }
    }

    #[test]
    fn what_a_newer_firmware_adds_is_skipped() {
        let stored = read(&with(&desk(), 31, &[1, 2, 3])).unwrap();
        assert!(stored.known);
        assert_eq!(stored.config, desk());
    }

    /// The network must not get lost with a lever nobody knows.
    #[test]
    fn an_unknown_value_keeps_the_network() {
        for (id, data) in [
            (id::LAYOUT, &[9][..]),
            (id::VOLUME, &[101]),
            (id::LEVER, &[5; 15]),
            (id::DIRECTION, &[8]),
        ] {
            let stored = read(&with(&desk(), id, data)).unwrap();
            assert!(!stored.known, "record {id}");
            let repaired = stored.config.repaired(Layout::Platform);
            assert_eq!(repaired.problem(), None);
            assert_eq!(repaired.network, desk().network);
        }
    }

    #[test]
    fn a_module_from_before_the_motors_loses_its_range_only() {
        let old = [6, 7, 0, 1, 0, 2, 0, 3, 70, 100, 0, 0];
        let lever = read_lever(&old).unwrap().unwrap();
        assert_eq!(lever.zone, Zone::new(70).unwrap());
        assert_eq!((lever.ends(), lever.haptics.feel), (None, Some(Feel::S1)));
    }
}
