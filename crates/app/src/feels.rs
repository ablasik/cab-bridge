//! The factory feels, read from the header of the firmware so that the window and the motor agree.

use std::sync::LazyLock;

#[derive(Debug, PartialEq)]
pub struct Feel {
    /// The number of the feel: 1 is S1.
    pub id: u8,
    pub pl: String,
    pub en: String,
    /// A lever with two ends and no neutral position.
    pub brake: bool,
    /// Angle in 0.01 degrees and force in 0.01 N.
    pub points: Vec<(i32, i32)>,
}

impl Feel {
    pub fn name(&self) -> &str {
        if dragon_bridge_ui::text::language() == "pl" {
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
            let (x, y) = pair.split_once('}')?.0.split_once(',')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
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
            assert_eq!(f.points[0].0, -4444);
            assert_eq!(f.points[f.points.len() - 1].0, 4444);
            assert!(f.points.windows(2).all(|p| p[0].0 < p[1].0));
        }
        assert_eq!(all[0].points[1].1, -225);
        assert_eq!(all[0].en, "S1 Impuls, drive");
    }
}
