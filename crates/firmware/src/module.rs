//! The places of the lever modules.

use bitflags::bitflags;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// On the ribbon of a side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    First,
    Second,
}

impl Side {
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

impl Place {
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
}

/// A place the main board has reset lines for. In the settings, the profiles and the protocol, the modules of the left
/// side are numbered 0 to 3 and those of the right side 4 to 7. Of each side only the first two exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleId {
    pub side: Side,
    pub place: Place,
}

impl ModuleId {
    pub const LEFT_FIRST: Self = Self::new(Side::Left, Place::First);
    pub const ALL: [Self; 4] = [
        Self::LEFT_FIRST,
        Self::new(Side::Left, Place::Second),
        Self::new(Side::Right, Place::First),
        Self::new(Side::Right, Place::Second),
    ];

    pub const fn new(side: Side, place: Place) -> Self {
        Self { side, place }
    }

    pub const fn number(self) -> u8 {
        match (self.side, self.place) {
            (Side::Left, Place::First) => 0,
            (Side::Left, Place::Second) => 1,
            (Side::Right, Place::First) => 4,
            (Side::Right, Place::Second) => 5,
        }
    }

    pub fn from_number(number: u8) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|module| module.number() == number)
    }
}

bitflags! {
    /// A bit for each module, by its number.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct ModuleSet: u8 {
        const LEFT_FIRST = 1 << 0;
        const LEFT_SECOND = 1 << 1;
        const RIGHT_FIRST = 1 << 4;
        const RIGHT_SECOND = 1 << 5;
    }
}

impl From<ModuleId> for ModuleSet {
    fn from(module: ModuleId) -> Self {
        Self::from_bits_retain(1 << module.number())
    }
}

impl ModuleSet {
    pub fn has(self, module: ModuleId) -> bool {
        self.contains(module.into())
    }

    /// The modules in the set, from the left.
    pub fn modules(self) -> impl Iterator<Item = ModuleId> + Clone {
        ModuleId::ALL
            .into_iter()
            .filter(move |module| self.has(*module))
    }
}
