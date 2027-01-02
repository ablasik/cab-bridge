//! The feels S1 to S14 of docs/6-design.mdx. The angle is in 0.01 degrees, positive away from the driver. The force at
//! the grip is in 0.01 N, positive towards larger angles. Straight lines lie between the points. The points were taken
//! from the printed detents, with the angles stretched by 1.1 from 40 to 44 degrees of travel to each side.

use crate::lever::{Emergency, LeverKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeelPoint {
    pub deg: i16,
    pub newton: i16,
}

/// The most points a table may have.
pub const FEEL_POINTS: usize = 40;

/// The lever a motor imitates. The number is that of the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feel {
    S1 = 1,
    S2,
    S3,
    S4,
    S5,
    S6,
    S7,
    S8,
    S9,
    S10,
    S11,
    S12,
    S13,
    S14,
}

#[derive(Debug, Clone, Copy)]
pub struct FeelTable {
    pub polish: &'static str,
    pub english: &'static str,
    pub points: &'static [FeelPoint],
    /// Where a drive lever has its neutral, in 0.01 degrees from the middle between the stops. None: the user stores it.
    pub zero: Option<i16>,
    /// Travel past full service that this lever has for the emergency brake.
    pub emergency: Emergency,
    /// Drive levers push the wrong way on a brake: its table is mirrored, and its stored low end is the one away from the
    /// driver.
    pub kind: LeverKind,
}

impl Feel {
    pub const ALL: [Self; 14] = [
        Self::S1,
        Self::S2,
        Self::S3,
        Self::S4,
        Self::S5,
        Self::S6,
        Self::S7,
        Self::S8,
        Self::S9,
        Self::S10,
        Self::S11,
        Self::S12,
        Self::S13,
        Self::S14,
    ];

    pub const fn number(self) -> u8 {
        self as u8
    }

    pub fn from_number(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|feel| feel.number() == number)
    }

    /// The feel of an Impuls lever of this kind, as in docs/6-design.mdx.
    pub const fn usual(kind: LeverKind) -> Self {
        match kind {
            LeverKind::Drive => Self::S1,
            LeverKind::Brake => Self::S10,
        }
    }

    pub const fn table(self) -> &'static FeelTable {
        match self {
            Self::S1 => &TABLE_S1,
            Self::S2 => &TABLE_S2,
            Self::S3 => &TABLE_S3,
            Self::S4 => &TABLE_S4,
            Self::S5 => &TABLE_S5,
            Self::S6 => &TABLE_S6,
            Self::S7 => &TABLE_S7,
            Self::S8 => &TABLE_S8,
            Self::S9 => &TABLE_S9,
            Self::S10 => &TABLE_S10,
            Self::S11 => &TABLE_S11,
            Self::S12 => &TABLE_S12,
            Self::S13 => &TABLE_S13,
            Self::S14 => &TABLE_S14,
        }
    }
}

const fn zone(permille: u8) -> Emergency {
    match Emergency::new(permille) {
        Some(zone) => zone,
        None => Emergency::ZERO,
    }
}

/// The old vehicles have their zero near the stop at the driver, and the whole travel drives.
const FROM_STOP: i16 = -4200;

const fn p(deg: i16, newton: i16) -> FeelPoint {
    FeelPoint { deg, newton }
}

const FEEL_S1: &[FeelPoint] = &[
    p(-4444, 97),
    p(-4290, -225),
    p(-4235, -295),
    p(-4202, -318),
    p(-3927, -137),
    p(-3828, -137),
    p(-3795, -88),
    p(-3784, -48),
    p(-3762, -8),
    p(-3718, 8),
    p(-3663, 128),
    p(-3553, 137),
    p(-3322, 291),
    p(-3300, 274),
    p(-3179, 28),
    p(-3146, 0),
    // The gate at the end of normal braking. Its rest lies past full service, or a lever left in it brakes too little.
    p(-3091, -120),
    p(-2990, -120),
    p(-2860, 0),
    p(-605, 0),
    p(-572, 48),
    p(-561, 88),
    p(-539, 128),
    p(-528, 137),
    p(-385, 137),
    p(-165, 245),
    p(-88, 181),
    p(88, -181),
    p(165, -245),
    p(385, -137),
    p(528, -137),
    p(539, -128),
    p(561, -88),
    p(572, -48),
    p(605, 0),
    p(4180, 0),
    p(4444, -552),
];
const FEEL_S2: &[FeelPoint] = &[
    p(-4444, 68),
    p(-4279, -277),
    p(-4191, -385),
    p(-4004, -430),
    p(-3729, -120),
    p(-3685, -120),
    p(-3575, 120),
    p(-3531, 120),
    p(-3432, 228),
    p(-1529, 120),
    p(-143, 120),
    p(-132, 113),
    p(-88, 26),
    p(-66, 0),
    p(77, -7),
    p(121, -94),
    p(143, -120),
    p(1529, -120),
    p(3432, -228),
    p(3531, -120),
    p(3575, -120),
    p(3685, 120),
    p(3729, 120),
    p(4004, 430),
    p(4191, 385),
    p(4279, 277),
    p(4444, -68),
];
const FEEL_S3: &[FeelPoint] = &[
    p(-4444, 112),
    p(-4257, -209),
    p(-3443, 212),
    p(-3157, -212),
    p(-2343, 212),
    p(-2057, -212),
    p(-1243, 212),
    p(-957, -212),
    p(-143, 212),
    p(143, -212),
    p(957, 212),
    p(1243, -212),
    p(2057, 212),
    p(2343, -212),
    p(3157, 212),
    p(3443, -212),
    p(4257, 209),
    p(4444, -112),
];
const FEEL_S4: &[FeelPoint] = &[
    p(-4444, 104),
    p(-4301, -194),
    p(-4224, -264),
    p(-3872, -122),
    p(-3718, -120),
    p(-3663, 0),
    p(4180, 0),
    p(4444, -552),
];
const FEEL_S5: &[FeelPoint] = &[
    p(-4444, 552),
    p(-4290, 238),
    p(-4202, 329),
    p(-4180, 338),
    p(-3234, 188),
    p(-3212, 165),
    p(-3080, -109),
    p(-3058, -135),
    p(-1870, -238),
    p(-1782, -244),
    p(-1661, -124),
    p(-1595, -120),
    p(-1485, 120),
    p(-1419, 124),
    p(-1188, 346),
    p(-616, 239),
    p(-594, 233),
    p(-561, 195),
    p(-363, -219),
    p(-330, -259),
    p(165, -376),
    p(429, -124),
    p(495, -120),
    p(605, 120),
    p(671, 124),
    p(814, 261),
    p(2002, 143),
    p(2035, 115),
    p(2145, -115),
    p(2178, -143),
    p(3366, -261),
    p(3509, -124),
    p(3575, -120),
    p(3685, 120),
    p(3751, 124),
    p(3971, 338),
    p(4092, 433),
    p(4136, 417),
    p(4180, 359),
    p(4444, -193),
];
const FEEL_S6: &[FeelPoint] = &[
    p(-4444, 552),
    p(-4180, 0),
    p(-605, 0),
    p(-528, 145),
    p(-385, 145),
    p(-176, 255),
    p(-88, 181),
    p(88, -181),
    p(176, -255),
    p(385, -145),
    p(528, -145),
    p(605, 0),
    p(4180, 0),
    p(4444, -552),
];
const FEEL_S7: &[FeelPoint] = &[
    p(-4444, 108),
    p(-4301, -187),
    p(-4235, -239),
    p(-4015, -133),
    p(-3872, -133),
    p(-3861, -126),
    p(-3839, -86),
    p(-3828, -46),
    p(-3795, 0),
    p(-2893, 0),
    p(-2860, 46),
    p(-2849, 86),
    p(-2827, 126),
    p(-2662, 138),
    p(-2629, 111),
    p(-2519, -111),
    p(-2486, -138),
    p(-2321, -126),
    p(-2299, -86),
    p(-2288, -46),
    p(-2255, 0),
    p(4180, 0),
    p(4444, -552),
];
const FEEL_S8: &[FeelPoint] = &[
    p(-4444, 184),
    p(-4422, 138),
    p(-4334, 179),
    p(-4268, 128),
    p(-4081, -248),
    p(-4004, -308),
    p(-3718, -132),
    p(-3597, -126),
    p(-3443, 126),
    p(-3322, 132),
    p(-3124, 253),
    p(-2970, 0),
    p(-1793, 0),
    p(-1727, 126),
    p(-1441, 188),
    p(-1386, 136),
    p(-1243, -152),
    p(-1188, -190),
    p(-913, -126),
    p(-847, 0),
    p(-363, 0),
    p(-297, 126),
    p(-22, 190),
    p(44, 136),
    p(187, -152),
    p(242, -190),
    p(517, -126),
    p(583, 0),
    p(1067, 0),
    p(1133, 126),
    p(1419, 192),
    p(1661, -178),
    p(1903, -131),
    p(2090, 131),
    p(2772, 304),
    p(2871, 231),
    p(3069, -135),
    p(4268, -196),
    p(4444, -552),
];
const FEEL_S9: &[FeelPoint] = &[
    p(-4444, 163),
    p(-4279, -182),
    p(-4246, -223),
    p(-3443, -302),
    p(-3289, -122),
    p(-3245, -120),
    p(-3135, 120),
    p(-3091, 122),
    p(-2981, 245),
    p(-1210, 133),
    p(-1166, 151),
    p(-792, 120),
    p(-77, 120),
    p(-44, 92),
    p(44, -92),
    p(77, -120),
    p(792, -120),
    p(1166, -151),
    p(1210, -133),
    p(2981, -245),
    p(3091, -122),
    p(3135, -120),
    p(3245, 120),
    p(3289, 122),
    p(3443, 302),
    p(4246, 223),
    p(4279, 182),
    p(4444, -163),
];
const FEEL_S10: &[FeelPoint] = &[
    p(-4444, 390),
    p(-4345, 369),
    p(-4301, 321),
    p(-4015, -277),
    p(-3982, -315),
    p(-3509, -394),
    p(-3289, -129),
    p(-3245, -120),
    p(-3135, 120),
    p(-3091, 129),
    p(-2860, 416),
    p(-2497, 349),
    p(-2420, 228),
    p(-1089, 120),
    p(-649, 120),
    p(-627, 103),
    p(-517, -117),
    p(242, -186),
    p(308, -159),
    p(1584, -260),
    p(1705, -128),
    p(1760, -120),
    p(1870, 120),
    p(1925, 128),
    p(2123, 337),
    p(2508, 281),
    p(2541, 238),
    p(2761, -222),
    p(2805, -267),
    p(3245, -314),
    p(3410, -128),
    p(3465, -120),
    p(3575, 120),
    p(3630, 128),
    p(3740, 250),
    p(4257, 213),
    p(4312, 156),
    p(4444, -120),
];
const FEEL_S11: &[FeelPoint] = &[
    p(-4444, 240),
    p(-4305, 240),
    p(-4095, -240),
    p(-2872, 240),
    p(-2662, -240),
    p(-1438, 240),
    p(-1228, -240),
    p(-5, 240),
    p(205, -240),
    p(1428, 240),
    p(1638, -240),
    p(2862, 240),
    p(3072, -240),
    p(4295, 240),
    p(4444, -100),
];
const FEEL_S12: &[FeelPoint] = &[
    p(-4444, 240),
    p(-4305, 240),
    p(-4095, -240),
    p(-3995, 0),
    p(1195, 0),
    p(1295, 240),
    p(1505, -240),
    p(1605, 0),
    p(4195, 0),
    p(4295, 240),
    p(4444, -100),
];
const FEEL_S13: &[FeelPoint] = &[
    p(-4444, 240),
    p(-4305, 240),
    p(-4095, -240),
    p(-3995, 0),
    p(-643, 0),
    p(-543, 240),
    p(-333, -240),
    p(-233, 0),
    p(2045, 0),
    p(2145, 240),
    p(2355, -240),
    p(2455, 0),
    p(4195, 0),
    p(4295, 240),
    p(4444, -100),
];
// Away from the driver and towards it the places beside the middle spring back to it, both ends hold.
const FEEL_S14: &[FeelPoint] = &[
    p(-4444, 240),
    p(-4305, 240),
    p(-4095, -240),
    p(-3900, -120),
    p(-3400, -120),
    p(-3100, 120),
    p(-2900, 300),
    p(-2300, 160),
    p(-5, 240),
    p(205, -240),
    p(2500, -160),
    p(3100, -300),
    p(3300, -120),
    p(3600, 120),
    p(4100, 120),
    p(4295, 240),
    p(4444, -100),
];

const TABLE_S1: FeelTable = FeelTable {
    polish: "S1 Impuls, jazda",
    english: "S1 Impuls, drive",
    points: FEEL_S1,
    zero: Some(0),
    emergency: zone(145),
    kind: LeverKind::Drive,
};
const TABLE_S2: FeelTable = FeelTable {
    polish: "S2 hamulec lokalny",
    english: "S2 local brake",
    points: FEEL_S2,
    zero: None,
    emergency: zone(0),
    kind: LeverKind::Brake,
};
const TABLE_S3: FeelTable = FeelTable {
    polish: "S3 zawór EU07",
    english: "S3 EU07 brake valve",
    points: FEEL_S3,
    zero: None,
    emergency: zone(0),
    kind: LeverKind::Brake,
};
const TABLE_S4: FeelTable = FeelTable {
    polish: "S4 Dragon, tempomat",
    english: "S4 Dragon, cruise",
    points: FEEL_S4,
    zero: None,
    emergency: zone(0),
    kind: LeverKind::Drive,
};
const TABLE_S5: FeelTable = FeelTable {
    polish: "S5 Traxx, jazda",
    english: "S5 Traxx, drive",
    points: FEEL_S5,
    zero: None,
    emergency: zone(0),
    kind: LeverKind::Drive,
};
const TABLE_S6: FeelTable = FeelTable {
    polish: "S6 Dragon 2, jazda",
    english: "S6 Dragon 2, drive",
    points: FEEL_S6,
    zero: Some(0),
    emergency: zone(0),
    kind: LeverKind::Drive,
};
const TABLE_S7: FeelTable = FeelTable {
    polish: "S7 Pendolino, jazda",
    english: "S7 Pendolino, drive",
    points: FEEL_S7,
    zero: None,
    emergency: zone(0),
    kind: LeverKind::Drive,
};
const TABLE_S8: FeelTable = FeelTable {
    polish: "S8 Elf, jazda",
    english: "S8 Elf, drive",
    points: FEEL_S8,
    zero: None,
    emergency: zone(145),
    kind: LeverKind::Drive,
};
const TABLE_S9: FeelTable = FeelTable {
    polish: "S9 Traxx, tempomat",
    english: "S9 Traxx, cruise",
    points: FEEL_S9,
    zero: None,
    emergency: zone(0),
    kind: LeverKind::Drive,
};
const TABLE_S10: FeelTable = FeelTable {
    polish: "S10 Impuls 2, hamulec",
    english: "S10 Impuls 2, brake",
    points: FEEL_S10,
    zero: None,
    emergency: zone(0),
    kind: LeverKind::Brake,
};
const TABLE_S11: FeelTable = FeelTable {
    polish: "S11 EN57, jazda",
    english: "S11 EN57, drive",
    points: FEEL_S11,
    zero: Some(FROM_STOP),
    emergency: zone(0),
    kind: LeverKind::Drive,
};
const TABLE_S12: FeelTable = FeelTable {
    polish: "S12 EU07/EP08, jazda",
    english: "S12 EU07/EP08, drive",
    points: FEEL_S12,
    zero: Some(FROM_STOP),
    emergency: zone(0),
    kind: LeverKind::Drive,
};
const TABLE_S13: FeelTable = FeelTable {
    polish: "S13 ET22, jazda",
    english: "S13 ET22, drive",
    points: FEEL_S13,
    zero: Some(FROM_STOP),
    emergency: zone(0),
    kind: LeverKind::Drive,
};
const TABLE_S14: FeelTable = FeelTable {
    polish: "S14 CD 163, jazda",
    english: "S14 CD 163, drive",
    points: FEEL_S14,
    zero: Some(FROM_STOP),
    emergency: zone(0),
    kind: LeverKind::Drive,
};
