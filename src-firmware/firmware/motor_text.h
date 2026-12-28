// What the user reads about the motor of a lever: one table for the screen, the web page and the diagnosis.
#pragma once
#include "motor.h"

struct MotorText {
  const char *polish, *english;  // of the screen, 25 letters at most
  const char *text, *fix;        // of the web page, translated in texts.h
};

/// In the order of MotorFault.
constexpr MotorText MOTOR_TEXTS[] = {
    {"silnik działa", "motor works", "The motor works.", ""},
    {"moduł nie odpowiada", "module is silent", "The lever board does not answer.",
     "Unplug the desk. Check the ribbon, with its red wire on pin 1, and the switch MODULE NO of the lever board: first module 1 on and 2 off, second module 1 off and 2 on. Without the green lamps 20V and 3V3 on the board it has no supply."},
    {"zakłócenia na taśmie", "errors on the ribbon", "The answers of the lever board are damaged.",
     "Two lever boards on one side with the same number answer together: check the switch MODULE NO of both. With one board check the plugs of the ribbon."},
    {"układ silnika odmawia", "motor chip refuses", "The motor chip does not take a setting.", "Restart the desk. If this stays, note the number behind it: it names the setting."},
    {"zwarcie silnika", "motor is shorted", "The motor chip found a short circuit at the motor. The lever has no force until the desk starts again.",
     "Unplug the desk. Check the plug MOTOR and its four wires: about 2.3 ohms between red and black and between yellow and blue, nothing between the pairs."},
    {"silnik jest za gorący", "motor is too hot", "The motor is too hot, so the lever has no force. The angle still counts.", "Let it cool down. If this comes back, something rubs: move the lever with the desk unplugged."},
    {"układ za gorący", "motor chip is too hot", "The motor chip is too hot, so the lever has no force.", "Let the desk cool down, then start it again."},
    {"czujnik temp. odłączony", "temp. sensor is open", "The wire of the temperature sensor is broken, so the lever has no force. The angle still counts.", "Unplug the desk. Check the plug MOTOR TEMP: 8 to 15 kilohms between its two wires."},
    {"zwarty czujnik temp.", "temp. sensor is shorted", "The temperature sensor is shorted, or the motor is far too hot. The lever has no force.", "Unplug the desk and let the motor cool down. Then check the plug MOTOR TEMP: 8 to 15 kilohms between its two wires."},
    {"brak znaku zera", "no zero mark", "The lever went from stop to stop without passing the zero mark of its encoder.", "Unplug the desk. Move the belt by one tooth on the small pulley, either way: then the mark lies in the travel. Store the range of the lever again afterwards. If that does not help, check the plug ENCODER."},
    {"puść dźwignię", "let go of the lever", "Something held the lever while it looked for its zero.",
     "Let go of it: it tries again after ten seconds. If nobody touched it, unplug the desk and check the plugs MOTOR and ENCODER."},
    {"ruch w złą stronę", "moves the wrong way", "The lever moved against its motor.", "Let go of it: it tries again after ten seconds. If nobody touched it, unplug the desk and check the plugs MOTOR and ENCODER."},
    {"zły zakres, kalibruj", "wrong range, calibrate", "The stored range is not the travel between the two hard stops, so the lever has no force.", "Store both ends again, right at the stops."},
    {"szuka zera od nowa", "looks for zero again", "The motor chip lost the angle and starts again.", "If this comes back, check the plugs ENCODER and MOTOR and the ribbon."},
    {"za słaba ładowarka", "charger too weak", "The charger is too weak for one more motor.", "Three motors need a USB-C charger with 20 V and 2.25 A (45 W), four need 3 A (60 W)."},
};
static_assert(sizeof(MOTOR_TEXTS) / sizeof(MotorText) == (int)MotorFault::Count, "one for each");

inline const MotorText& motorText(const MotorView& v) { return MOTOR_TEXTS[(int)v.fault]; }
