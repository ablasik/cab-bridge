//! What the user reads about the motor of a lever: one table for the screen, the web page and the diagnosis.

use crate::motor::MotorFault;

pub struct MotorText {
    /// For the screen: 25 letters at most.
    pub polish: &'static str,
    pub english: &'static str,
    /// For the web page, translated in `texts`.
    pub text: &'static str,
    /// What to do about it.
    pub fix: &'static str,
}

impl MotorFault {
    #[expect(clippy::too_many_lines, reason = "a table")]
    pub const fn text(self) -> &'static MotorText {
        match self {
            Self::None => &MotorText {
                polish: "silnik działa",
                english: "motor works",
                text: "The motor works.",
                fix: "",
            },
            Self::Silent => &MotorText {
                polish: "moduł nie odpowiada",
                english: "module is silent",
                text: "The lever board does not answer.",
                fix: "Unplug the desk. Check the ribbon, with its red wire on pin 1, and the switch MODULE NO of the lever board: first module 1 on and 2 off, second module 1 off and 2 on. Without the green lamps 20V and 3V3 on the board it has no supply.",
            },
            Self::Garbled => &MotorText {
                polish: "zakłócenia na taśmie",
                english: "errors on the ribbon",
                text: "The answers of the lever board are damaged.",
                fix: "Two lever boards on one side with the same number answer together: check the switch MODULE NO of both. With one board check the plugs of the ribbon.",
            },
            Self::Refused => &MotorText {
                polish: "układ silnika odmawia",
                english: "motor chip refuses",
                text: "The motor chip does not take a setting.",
                fix: "Restart the desk. If this stays, note the number behind it: it names the setting.",
            },
            Self::Driver => &MotorText {
                polish: "zwarcie silnika",
                english: "motor is shorted",
                text: "The motor chip found a short circuit at the motor. The lever has no force until the desk starts again.",
                fix: "Unplug the desk. Check the plug MOTOR and its four wires: about 2.3 ohms between red and black and between yellow and blue, nothing between the pairs.",
            },
            Self::MotorHot => &MotorText {
                polish: "silnik jest za gorący",
                english: "motor is too hot",
                text: "The motor is too hot, so the lever has no force. The angle still counts.",
                fix: "Let it cool down. If this comes back, something rubs: move the lever with the desk unplugged.",
            },
            Self::ChipHot => &MotorText {
                polish: "układ za gorący",
                english: "motor chip is too hot",
                text: "The motor chip is too hot, so the lever has no force.",
                fix: "Let the desk cool down, then start it again.",
            },
            Self::SensorBroken => &MotorText {
                polish: "czujnik temp. odłączony",
                english: "temp. sensor is open",
                text: "The wire of the temperature sensor is broken, so the lever has no force. The angle still counts.",
                fix: "Unplug the desk. Check the plug MOTOR TEMP: 8 to 15 kilohms between its two wires.",
            },
            Self::SensorShorted => &MotorText {
                polish: "zwarty czujnik temp.",
                english: "temp. sensor is shorted",
                text: "The temperature sensor is shorted, or the motor is far too hot. The lever has no force.",
                fix: "Unplug the desk and let the motor cool down. Then check the plug MOTOR TEMP: 8 to 15 kilohms between its two wires.",
            },
            Self::NoZeroMark => &MotorText {
                polish: "brak znaku zera",
                english: "no zero mark",
                text: "The lever went from stop to stop without passing the zero mark of its encoder.",
                fix: "Unplug the desk. Move the belt by one tooth on the small pulley, either way: then the mark lies in the travel. Store the range of the lever again afterwards. If that does not help, check the plug ENCODER.",
            },
            Self::Held => &MotorText {
                polish: "puść dźwignię",
                english: "let go of the lever",
                text: "Something held the lever while it looked for its zero.",
                fix: "Let go of it: it tries again after ten seconds. If nobody touched it, unplug the desk and check the plugs MOTOR and ENCODER.",
            },
            Self::WrongWay => &MotorText {
                polish: "ruch w złą stronę",
                english: "moves the wrong way",
                text: "The lever moved against its motor.",
                fix: "Let go of it: it tries again after ten seconds. If nobody touched it, unplug the desk and check the plugs MOTOR and ENCODER.",
            },
            Self::Range => &MotorText {
                polish: "zły zakres, kalibruj",
                english: "wrong range, calibrate",
                text: "The stored range is not the travel between the two hard stops, so the lever has no force.",
                fix: "Store both ends again, right at the stops.",
            },
            Self::Restarted => &MotorText {
                polish: "szuka zera od nowa",
                english: "looks for zero again",
                text: "The motor chip lost the angle and starts again.",
                fix: "If this comes back, check the plugs ENCODER and MOTOR and the ribbon.",
            },
            Self::Charger => &MotorText {
                polish: "za słaba ładowarka",
                english: "charger too weak",
                text: "The charger is too weak for one more motor.",
                fix: "Three motors need a USB-C charger with 20 V and 2.25 A (45 W), four need 3 A (60 W).",
            },
        }
    }
}
