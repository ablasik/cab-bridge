//! The factory feels, read from the header of the firmware so that the window and the motor agree.

use std::sync::LazyLock;

use dragon_bridge_scene::Side;

/// The number of a lever without force.
pub const NO_FORCE: u8 = 0;
/// Numbers of factory feels that need something of their own.
pub const IMPULS_DRIVE: u8 = 1;
pub const DRAGON_CRUISE: u8 = 4;
pub const DRAGON_DRIVE: u8 = 6;
pub const ELF_DRIVE: u8 = 8;
pub const IMPULS_BRAKE: u8 = 10;

/// The feel of a lever for which nothing else was chosen.
pub fn usual(side: Side) -> u8 {
    match side {
        Side::Drive => IMPULS_DRIVE,
        Side::Brake => IMPULS_BRAKE,
    }
}

/// The force of a feel at an angle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Force {
    /// In 0.01 degrees.
    pub angle: i32,
    /// In 0.01 N.
    pub force: i32,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Feel {
    /// The number of the feel: 1 is S1.
    pub id: u8,
    pub pl: String,
    pub en: String,
    /// A lever with two ends and no neutral position.
    pub brake: bool,
    pub points: Vec<Force>,
}

impl Feel {
    pub fn name(&self) -> &str {
        if crate::i18n::language() == crate::i18n::Language::Polish {
            &self.pl
        } else {
            &self.en
        }
    }
}

/// All feels of the firmware, in the order of their numbers.
pub fn factory() -> &'static [Feel] {
    static FEELS: LazyLock<Vec<Feel>> =
        LazyLock::new(|| curves(include_str!("../../../src-firmware/firmware/feels.h")));
    &FEELS
}

fn curves(header: &str) -> Vec<Feel> {
    header
        .split("{\"")
        .skip(1)
        .filter_map(|entry| feel(header, entry))
        .collect()
}

/// One entry of FEELS, from behind its first quote: `S1 ..", "S1 ..", FEEL_S1, sizeof(..)..}`.
fn feel(header: &str, entry: &str) -> Option<Feel> {
    let entry = entry.split_once('}')?.0;
    let (pl, rest) = entry.split_once("\", \"")?;
    let (en, rest) = rest.split_once("\", FEEL_S")?;
    let (id, tail) = rest.split_once(',')?;
    let table = header.split_once(&format!("FEEL_S{id}[] = "))?.1;
    let points = table
        .split_once(';')?
        .0
        .split('{')
        .filter_map(|pair| {
            let (angle, force) = pair.split_once('}')?.0.split_once(',')?;
            Some(Force {
                angle: angle.trim().parse().ok()?,
                force: force.trim().parse().ok()?,
            })
        })
        .collect();
    Some(Feel {
        id: id.parse().ok()?,
        pl: pl.into(),
        en: en.into(),
        brake: tail.contains("true"),
        points,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_ten_firmware_curves_are_parsed_in_motor_order_with_signed_forces_and_full_travel() {
        let all = factory();
        assert_eq!(all.len(), 10);
        let brakes: Vec<u8> = all.iter().filter(|f| f.brake).map(|f| f.id).collect();
        assert_eq!(brakes, [2, 3, 10]);
        for (i, f) in all.iter().enumerate() {
            assert_eq!(usize::from(f.id), i + 1);
            assert_eq!(f.points[0].angle, -4444);
            assert_eq!(f.points[f.points.len() - 1].angle, 4444);
            assert!(f.points.windows(2).all(|p| p[0].angle < p[1].angle));
        }
        assert_eq!(all[0].points[1].force, -225);
        for (id, name) in [
            (IMPULS_DRIVE, "S1 Impuls, drive"),
            (DRAGON_CRUISE, "S4 Dragon, cruise"),
            (DRAGON_DRIVE, "S6 Dragon 2, drive"),
            (ELF_DRIVE, "S8 Elf, drive"),
            (IMPULS_BRAKE, "S10 Impuls 2, brake"),
        ] {
            assert_eq!(all[usize::from(id) - 1].en, name);
        }
    }
}
