// What the user reads about the motor of a lever: one table for the screen, the web page and the diagnosis.
#pragma once
#include "haptic_link.h"

enum class HapticLook : uint8_t { Quiet, Good, Busy, Warn, Bad };

struct HapticText {
  HapticLook look;
  const char *polish, *english;  // of the screen, 25 letters at most
  const char *text, *fix;        // of the web page, translated in texts.h
};

/// In the order of HapticStatus.
constexpr HapticText HAPTIC_TEXTS[] = {
    {HapticLook::Quiet, "", "", "", ""},
    {HapticLook::Good, "silnik działa", "motor works", "The motor works.", ""},
    {HapticLook::Busy, "silnik startuje", "motor starts", "The motor starts.", ""},
    {HapticLook::Busy, "krótki test", "short check", "Short check: the lever moves by about one degree. Let go of it.", ""},
    {HapticLook::Busy, "pełny test, puść ją", "full check, hands off", "Full check: the lever goes from stop to stop. Do not touch it.", ""},
    {HapticLook::Warn, "wymaga pełnego testu", "needs the full check", "The motor has not learned its lever yet.", "Put the lever in its middle, let go of it and start the full check. It takes 20 seconds."},
    {HapticLook::Warn, "test, gdy nikt nie jedzie", "check when nobody drives", "The motor has to check itself first. The lever moves by itself then, so that waits until DragonBridge has no game running and nobody has touched the lever for three seconds.", ""},
    {HapticLook::Warn, "silnik chce 20 V 3 A", "motor needs 20 V 3 A", "The motor needs a USB-C charger with 20 V and 3 A (60 W or more). The lever works without its notches.", ""},
    {HapticLook::Bad, "brak 20 V w dźwigni", "no 20 V at the lever", "The 20 V do not arrive at the motor, or there is no driver module in its socket.", "Unplug the desk. Check the driver module and the cable from LEVER 1 or LEVER 2 of the power board."},
    {HapticLook::Bad, "płytka silnika milczy", "motor board is silent", "The board of the motor does not answer. The lever works without its notches.", "Unplug the desk. Check the ribbon at the haptic board and its number switch."},
    {HapticLook::Bad, "zaktualizuj silnik", "update the motor", "The board of the motor has a firmware this desk does not understand.", "Update the motor on the page Levers."},
    {HapticLook::Bad, "usterka", "fault", "The motor stopped.", "Try again. If it stops again, look at the page Diagnosis."},
    {HapticLook::Bad, "kąty się nie zgadzają", "angles do not agree", "The motor and the angle sensor see different angles, so the motor is off.", "Store the range of the lever again, then try again. If this comes back, a magnet turns on its axle: tighten its screw and run the full check."},
    {HapticLook::Bad, "kable 20 V zamienione", "20 V cables swapped", "The cables LEVER 1 and LEVER 2 are swapped. LEVER 1 belongs to the left side.", "Unplug the desk and swap the two plugs at the power board."},
    {HapticLook::Busy, "wgrywanie, nie odłączaj", "update, do not unplug", "The motor gets its new firmware. Do not unplug the desk.", ""},
    {HapticLook::Bad, "aktualizacja nieudana", "update failed", "The update of the motor failed. Its old firmware is still there.", "Try the update again. If it fails again, unplug the desk, hold BOOT on the haptic board while you plug its service socket into the computer, and copy dragonbridge-haptic.uf2 onto the new drive."},
    {HapticLook::Busy, "zaraz ruszy! puść ją", "moves soon! let go", "The full check starts in three seconds: the lever moves by itself then. Let go of it.", ""},
};
static_assert(sizeof(HAPTIC_TEXTS) / sizeof(HapticText) == (int)HapticStatus::Count, "one for each");

/// Why the motor stopped, in the order of HapticBus::Reason.
constexpr HapticText HAPTIC_REASONS[] = {
    {HapticLook::Bad, "usterka silnika", "motor fault", "The motor stopped.", "Try again. If it stops again, look at the page Diagnosis."},
    {HapticLook::Bad, "czujnik silnika", "motor sensor", "One of the two sensors of the motor does not answer.", "Unplug the desk. Check the cables MOTOR SENSOR and LEVER SENSOR of the haptic board."},
    {HapticLook::Bad, "zasilanie silnika", "motor supply", "The supply of the motor broke down.", "Check the cable from LEVER 1 or LEVER 2 of the power board. If it happens again, look for a short circuit there."},
    {HapticLook::Bad, "sterownik silnika", "motor driver", "The driver module of the motor does not answer or reports an error.", "Unplug the desk and press the driver module into its socket. If this stays, change the module."},
    {HapticLook::Bad, "cewka odwrotnie", "coil turned round", "The motor turns the wrong way.", "Unplug the desk. Turn one coil round in the plug MOTOR: swap A+ and A-."},
    {HapticLook::Bad, "cewka silnika", "motor coil", "A coil of the motor takes no current.", "Unplug the desk. Check the plug MOTOR and its four wires."},
    {HapticLook::Bad, "pasek lub czujnik", "belt or sensor", "The lever does not follow its motor.", "Unplug the desk. Check the belt, and that the plugs MOTOR SENSOR and LEVER SENSOR are not swapped."},
    {HapticLook::Bad, "ktoś trzyma dźwignię?", "somebody holds it?", "The motor could not move the lever.", "Let go of the lever: after three seconds it may move and try again by itself. If nobody held it, look for something that rubs, and turn the spring plunger of the friction pad out a little."},
    {HapticLook::Bad, "zły zakres ruchu", "wrong travel", "The way between the two hard stops is not right.", "Start the full check with the lever in its middle, and do not touch it. If this stays, look for something between the lever and its stops."},
    {HapticLook::Bad, "pasek lub magnes silnika", "belt or motor magnet", "The two sensors of the motor do not agree: the belt has jumped a tooth, or the magnet has turned on the shaft of the motor.", "First take speakers, phones and headphones away from the side of the desk and try again: their magnets reach the sensors. If it stays, tighten the belt and the magnet of the motor, then run the full check."},
    {HapticLook::Bad, "restart płytki silnika", "motor board restarted", "The program of the haptic board hung and started again.", "Try again. If this comes back, note what you did before it."},
};
static_assert(sizeof(HAPTIC_REASONS) / sizeof(HapticText) == (int)HapticBus::Reason::Count, "one for each");

inline const HapticText& hapticText(const HapticView& v) {
  const int reason = (int)v.reason < (int)HapticBus::Reason::Count ? (int)v.reason : 0;
  return v.status == HapticStatus::Fault ? HAPTIC_REASONS[reason] : HAPTIC_TEXTS[(int)v.status];
}
/// On the screen as a warning of its own, 25 letters at most, and in full on the web page and in the app.
constexpr const char *NO_SPRING_POLISH = "sama nie wraca", *NO_SPRING_ENGLISH = "no spring-back";
constexpr const char* NO_SPRING = "Without its motor this lever does not spring back: a brake position brakes until you move the lever out of it.";
inline bool lacksSpring(const LeverConfig& cfg, const HapticView& v) { return cfg.haptic() && hapticText(v).look >= HapticLook::Warn && FeelMap::springs(*cfg.haptic()); }

constexpr const char* UNSAVED = "The motor could not store what the full check learned: it works until the desk loses its power. Run the full check again. If this comes back, the memory of the haptic board is broken.";

/// What makes sense to ask the motor for: its firmware, another try, or the full check.
inline bool offersUpdate(const HapticView& v) { return v.oldFirmware || v.status == HapticStatus::UpdateFailed || v.status == HapticStatus::WrongVersion; }
inline bool offersAgain(const HapticView& v) { return v.status == HapticStatus::Fault || v.status == HapticStatus::Unlike || v.status == HapticStatus::Crossed; }
inline bool offersSetup(const HapticView& v) { return v.status == HapticStatus::Running || v.status == HapticStatus::NeedsSetup || v.status == HapticStatus::Fault || v.status == HapticStatus::Unlike; }
/// The full check is the way out of this fault: another try would only find it again.
inline bool needsSetup(const HapticView& v) { return v.status == HapticStatus::Fault && (v.reason == HapticBus::Reason::Travel || v.reason == HapticBus::Reason::Disagree); }
/// Nothing for the driver to know about.
inline bool hapticFine(const HapticView& v) { return hapticText(v).look <= HapticLook::Busy; }
