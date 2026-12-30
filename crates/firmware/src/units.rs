//! Numbers that must not change places.

macro_rules! unit {
    ($(#[$doc:meta])* $name:ident($number:ty) $($exact:ident)*) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default, $($exact),*)]
        pub struct $name(pub $number);

        impl core::ops::Add for $name {
            type Output = Self;

            fn add(self, other: Self) -> Self {
                Self(self.0 + other.0)
            }
        }

        impl core::ops::Sub for $name {
            type Output = Self;

            fn sub(self, other: Self) -> Self {
                Self(self.0 - other.0)
            }
        }
    };
}

unit!(
    /// Voltage of the supply.
    Millivolts(i32) Eq Ord
);
unit!(
    /// Current of the supply or of a motor.
    Milliamps(i32) Eq Ord
);
unit!(
    /// Power of a motor.
    Watts(f32)
);
unit!(
    /// Angle of a lever from the middle of its travel, positive away from the driver.
    Radians(f32)
);
unit!(
    /// Torque at the axle of a lever.
    NewtonMetres(f32)
);

impl Millivolts {
    pub const fn volts(self) -> f32 {
        self.0 as f32 / 1000.0
    }
}

impl Milliamps {
    pub const fn amps(self) -> f32 {
        self.0 as f32 / 1000.0
    }
}

/// 0 to 100 percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Percent(u8);

impl Percent {
    pub const ZERO: Self = Self(0);
    pub const FULL: Self = Self(100);

    /// Nothing above 100.
    pub const fn new(value: u8) -> Option<Self> {
        if value <= 100 {
            Some(Self(value))
        } else {
            None
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    /// As a factor from 0 to 1.
    pub fn share(self) -> f32 {
        f32::from(self.0) * 0.01
    }
}

/// Part of the travel of a lever in 0.1 %, at most `MOST`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Permille<const MOST: u8>(u8);

impl<const MOST: u8> Permille<MOST> {
    pub const ZERO: Self = Self(0);
    pub const MOST: u8 = MOST;

    pub const fn new(value: u8) -> Option<Self> {
        if value <= MOST {
            Some(Self(value))
        } else {
            None
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    /// Of a travel in raw steps.
    pub fn of(self, span: i32) -> i32 {
        span * i32::from(self.0) / 1000
    }
}
