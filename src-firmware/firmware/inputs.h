// Levers, buttons and the USB report. Runs on core 1, so web traffic cannot delay the controls.
#pragma once
#include "config.h"
#include "health.h"
#include "protocol.h"

constexpr int AXES = LEVERS + 1, KNOB_AXIS = LEVERS;

enum class LeverStatus : uint8_t { Off, Ok, NoSensor, NoMagnet, NotCalibrated };

struct InputState {
  int axes[AXES];       // the levers, then the headlight knob
  uint16_t raw[LEVERS];
  LeverStatus status[LEVERS];
  uint8_t agc[LEVERS];  // AS5600 gain, mid range is best
  uint64_t buttons;
  int lights;           // position of the headlight knob
  bool expander;        // the MCP23017 of this layout answers
  uint8_t modules;      // desk: bit per lever module found at the start
  bool desk;            // this Pico sits on the main board of the desk
  bool held[LEVERS];    // no power until this drive lever was at neutral
  uint8_t lost;         // desk: bit per lever module in use that does not answer
  bool lampSupply;      // desk: a charger with 20 V feeds the button lamps
  bool lampShort;       // desk: their supply is shorted or overloaded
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
/// The lamps of the desk at 5 V instead of 12 V.
void setDim(bool dim);
/// Light the first lamps of the desk for two minutes instead of those from the game, 0 ends it. The port still limits them.
void startLampTest(int count);
/// The same for the lamp of one button.
void lightLamp(int bit);
/// Settings the headlight knob can reach, at least 2.
void setKnobPositions(int positions);
}
