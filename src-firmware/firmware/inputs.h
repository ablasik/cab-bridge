// Levers, buttons and the USB report. Runs on core 1, so web traffic cannot delay the controls.
#pragma once
#include <climits>
#include "config.h"
#include "health.h"
#include "protocol.h"

constexpr int AXES = LEVERS + 1, KNOB_AXIS = LEVERS;

/// The app has the same numbers (crates/app/src/controller.rs). Searching: the lever does not know its angle yet. NoPower: a lever module
/// without its 20 V.
enum class LeverStatus : uint8_t { Off, Ok, NoSensor, NoMagnet, NotCalibrated, Searching, NoPower, Count };

struct InputState {
  int axes[AXES];       // the levers, then the headlight knob
  uint16_t raw[LEVERS];
  LeverStatus status[LEVERS];
  uint8_t agc[LEVERS];  // AS5600 gain, mid range is best
  uint64_t buttons;
  int lights;           // position of the headlight knob
  bool expander;        // the MCP23017 of this layout answers
  uint8_t modules;      // desk: bit per lever module found since the start
  bool searched;        // desk: every place of a lever module was asked once
  MotorView motors[MODULES];
  bool desk;            // this Pico sits on the main board of the desk
  bool held[LEVERS];    // no power until this drive lever was at neutral
  uint8_t menuTurn, lightTurn, knobPush;  // 24 clicks per revolution, then the LIGHT and MENU switch bits
  uint8_t customMask, trialMask;  // lever indices, not module numbers
  uint64_t lampBits;     // lamp commands after the port limit and lamp test
  uint8_t lost;         // desk: bit per lever module in use that does not answer
  bool lampSupply;      // desk: a charger with 20 V feeds the button lamps and the motors
  bool lampVolts;       // desk: the converter for the 12 V works
  bool lampShort;       // desk: their supply is shorted or overloaded
  bool weakFive;        // desk: the converter for the 5 V does not hold its voltage
  bool dataSocketEmpty; // desk: no computer at the socket DATA
  bool powerBoard;      // desk: the USB-C controller answers and is set up
  uint16_t portMv;      // desk: voltage at the USB-C socket
  uint32_t frames;
  char frame[FRAME_SIZE];
};

/// What the PC knows of the gamepad. A report it is not ready for is left out and not noted, so the next one has it.
struct GamepadReport {
  int axes[AXES] = {};
  uint64_t buttons = 0;

  /// The PC went away and knows nothing any more: the next report goes out whatever it says.
  void forget() { axes[0] = INT_MIN; }

  bool due(const int (&newAxes)[AXES], uint64_t newButtons, bool ready) {
    if (!ready || (!memcmp(axes, newAxes, sizeof(axes)) && buttons == newButtons)) return false;
    memcpy(axes, newAxes, sizeof(axes));
    buttons = newButtons;
    return true;
  }
};

namespace Inputs {
void setCurve(int lever, const ForceCurve* curve);
void curveHeartbeat(bool connected, bool idle);
/// Whether this Pico sits on the main board of the desk. Call first, it starts the I2C bus.
bool findDesk();
void begin(const Config& cfg);         // core 0, before core 1 starts
void loop();                           // core 1
InputState snapshot();
/// What core 1 notes for the diagnosis page. Core 0 only, good until the next call.
const Health& health();
/// Core 1 stands still and keeps the motor chips awake, without a force, until resume(). False when it does not run yet.
bool pause();
void resume();
/// Ask every address of the I2C bus. The answers are in health() a quarter of a second later.
void scanBuses();
void setLever(int i, const LeverConfig& cfg);
/// The lever module with the direction buttons.
void setDirection(Source module);
enum Press : uint8_t { NONE, SHORT, LONG, TURNED };
/// The menu knob was turned by `steps`, or pressed. TURNED: turned while it was held down.
struct KnobEvent {
  int steps = 0;
  Press press = NONE;
  uint32_t ms = 0;  // when
};
/// The oldest thing done with the menu knob since the last call. Nothing when that is more than a second ago: core 0
/// stood still, and the driver saw another picture than the one that counts now.
KnobEvent takeKnob();
/// Buttons whose lamp is lit, as bits of the protocol.
void setLamps(uint64_t buttons);
/// The lamps of the desk at a part of their light, and whether idle ones glow.
void setLight(bool dim, bool glow);
/// Light the first lamps of the desk for two minutes instead of those from the game, 0 ends it. The port still limits them.
void startLampTest(int count);
/// The same for the lamp of one button.
void lightLamp(int bit);
/// Settings the headlight knob can reach, at least 2.
void setKnobPositions(int positions);
}
