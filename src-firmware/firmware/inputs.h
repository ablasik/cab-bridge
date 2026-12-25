// Levers, buttons and the USB report. Runs on core 1, so web traffic cannot delay the controls.
#pragma once
#include "config.h"
#include "haptic_link.h"
#include "health.h"
#include "protocol.h"

constexpr int AXES = LEVERS + 1, KNOB_AXIS = LEVERS;

enum class LeverStatus : uint8_t { Off, Ok, NoSensor, NoMagnet, NotCalibrated };

struct InputState {
  int axes[AXES];       // the levers, then the headlight knob
  uint16_t raw[LEVERS];
  LeverStatus status[LEVERS];
  uint8_t agc[LEVERS];  // AS5600 gain, mid range is best
  HapticView haptic[LEVERS];  // the motor of each lever
  uint8_t hapticBoards;       // bit per lever module whose haptic board answered since the start
  uint64_t buttons;
  int lights;           // position of the headlight knob
  bool expander;        // the MCP23017 of this layout answers
  uint8_t modules;      // desk: bit per lever module found at the start
  bool desk;            // this Pico sits on the main board of the desk
  bool lampSupply;      // desk: a charger with 20 V and 3 A feeds the button lamps
  bool dataSocketEmpty; // desk: no computer at the socket DATA
  bool powerBoard;      // desk: the USB-C controller answers and is set up
  uint16_t portMv;      // desk: voltage at the USB-C socket
  uint32_t frames;
  char frame[FRAME_SIZE];
};

namespace Inputs {
/// Whether this Pico sits on the main board of the desk. Call first, it starts the I2C bus.
bool findDesk();
/// Bit per lever module with an angle sensor. Desk only, it also takes the pins of the right ribbon.
uint8_t scanModules();
void begin(const Config& cfg);         // core 0, before core 1 starts
void loop();                           // core 1
InputState snapshot();
/// What core 1 notes for the diagnosis page. Core 0 only, good until the next call.
const Health& health();
/// Ask every address of the I2C buses. The answers are in health() a quarter of a second later.
void scanBuses();
void setLever(int i, const LeverConfig& cfg);
/// Whether the game runs. Then no lever may move by itself.
void setDriven(bool driven);
/// What the user can ask the motor of a lever for. Setup moves it from stop to stop. False while somebody drives.
enum class HapticOrder : uint8_t { None, Again, Setup, Update };
bool orderHaptic(int lever, HapticOrder order);
enum Press : uint8_t { NONE, SHORT, LONG };
/// The menu knob was turned by `steps`, or pressed.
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
/// Light the first lamps of the desk for two minutes instead of those from the game, 0 ends it. The port still limits them.
void startLampTest(int count);
/// The same for the lamp of one button.
void lightLamp(int bit);
/// Settings the headlight knob can reach, at least 2.
void setKnobPositions(int positions);
}
