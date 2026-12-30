//! Whether the charger is strong enough, read from the chips of the main board.

use crate::chips::PortReader;
use crate::field::Field;
use crate::hardware::{Analog, Hardware};
use crate::lever_input::oversampled;
use crate::motors::MotorWires;
use crate::state::{SupplyFaults, SupplyState};
use crate::supply::{self, BoardPins, ChargerWatch, LampShort, PortRegisters, VBUS_MAX, WeakFive};
use crate::time::Instant;
use crate::units::{Milliamps, Millivolts, Watts};

/// The lamps and the motors get power only while the controller and the measured voltage agree. Below 20 V the main board
/// makes no 12 V, and the lever boards are dead, whatever this says.
#[derive(Debug, Clone, Copy, Default)]
pub struct Supply {
    port: PortReader,
    charger: ChargerWatch,
    lamp_short: LampShort,
    weak_five: WeakFive,
    vbus: Millivolts,
    /// From the last good reading.
    offered: Offer,
    /// Only a main board that answers can say so.
    board: BoardWords,
}

#[derive(Debug, Clone, Copy, Default)]
struct Offer {
    current: Milliamps,
    vbus: Millivolts,
}

#[derive(Debug, Clone, Copy, Default)]
struct BoardWords {
    socket_empty: bool,
    lamp_volts: bool,
}

impl Supply {
    pub fn update<H: Hardware, W: MotorWires>(
        &mut self,
        field: &mut Field<H, W>,
        lit: usize,
        now: Instant,
    ) {
        if let Some(pins) = self.port.update(field) {
            self.board = BoardWords::default();
            if let Ok(pins) = pins {
                self.board.socket_empty = !pins.contains(BoardPins::COMPUTER);
                self.board.lamp_volts = pins.contains(BoardPins::LAMP_VOLTS);
                self.lamp_short.update(pins, lit, now);
                self.weak_five.update(pins, self.vbus, now);
            }
        }
        let pin = i32::from(oversampled(&mut field.hardware, Analog::Gp28)) * 3300 / 16383;
        self.vbus = supply::vbus_from_pin(Millivolts(pin));
        if self.vbus > VBUS_MAX {
            self.charger.cut();
        }
        let port = self.port.registers();
        let enough = port.full_power(self.vbus);
        // One failed reading is no weaker charger.
        if enough {
            self.offered = Offer {
                current: port.current(),
                vbus: self.vbus,
            };
        }
        self.charger.update(enough, now);
    }

    pub const fn on(&self) -> bool {
        self.charger.on()
    }

    /// True when no fault would make a force of the haptics editor unsafe.
    pub const fn sound(&self) -> bool {
        self.on() && !self.lamp_short.on() && !self.weak_five.on()
    }

    pub const fn motors(&self) -> usize {
        supply::motors_for(self.offered.current)
    }

    pub fn budget(&self, motors: usize) -> Watts {
        if self.on() {
            let motors = motors.min(self.motors());
            supply::motor_power(self.offered.current, self.offered.vbus, motors)
        } else {
            Watts::default()
        }
    }

    pub const fn state(&self) -> SupplyState {
        SupplyState {
            port: self.vbus,
            lamps: self.on(),
            lamp_volts: self.board.lamp_volts,
            faults: SupplyFaults {
                lamp_short: self.lamp_short.on(),
                weak_five: self.weak_five.on(),
            },
        }
    }
}

impl Supply {
    pub const fn registers(&self) -> &PortRegisters {
        self.port.registers()
    }

    /// No computer at the socket DATA.
    pub const fn socket_empty(&self) -> bool {
        self.board.socket_empty
    }
}
