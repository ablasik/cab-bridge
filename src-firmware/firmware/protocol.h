// Frame format, see docs/SERIAL-PROTOCOL.md.
#pragma once
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <initializer_list>

constexpr int FRAME_SIZE = 96;

/// CRC-16/IBM-3740: polynomial 0x1021, starts with 0xFFFF.
inline uint16_t crc16(const char* data, int length) {
  uint16_t crc = 0xFFFF;
  for (int i = 0; i < length; i++) {
    crc ^= (uint8_t)data[i] << 8;
    for (int bit = 0; bit < 8; bit++) crc = crc << 1 ^ (crc & 0x8000 ? 0x1021 : 0);
  }
  return crc;
}

/// Add the checksum and line end to `n` characters in `buf`. Returns the new length.
inline int finishLine(char* buf, int size, int n) { return n + snprintf(buf + n, size - n, "|C,%04X\n", crc16(buf, n)); }

/// Buttons are 64 bits in hexadecimal. Two halves, because the small printf has no 64-bit numbers.
inline int hexButtons(char* buf, int size, uint64_t buttons) {
  return snprintf(buf, size, "%08lX%08lX", (unsigned long)(buttons >> 32), (unsigned long)(buttons & 0xFFFFFFFF));
}

inline int formatFrame(char* buf, int size, const int* axes, int count, uint64_t buttons) {
  int n = snprintf(buf, size, "$A");
  for (int i = 0; i < count; i++) n += snprintf(buf + n, size - n, ",%d", axes[i]);
  n += snprintf(buf + n, size - n, "|B,");
  n += hexButtons(buf + n, size - n, buttons);
  return finishLine(buf, size, n);
}

/// Axis that is not there or not calibrated. DragonBridge does not send it to the game.
constexpr int NO_AXIS = -1;

/// An MCP23017 has 14 inputs: Microchip lists GPA7 and GPB7 as outputs only.
inline uint32_t moduleInputs(uint16_t pressed) { return (pressed & 0x7F) | ((pressed >> 1) & 0x3F80); }

/// Bits of the modular desk: 0 to 2 direction (on a lever module), then the control module, then six
/// for each of the eight modules from 12 on, of which the first three are used, then four more buttons of the control module. A
/// lever pushed into its emergency zone sets the emergency bit.
enum DeskBit : uint8_t { DOORS_LEFT = 3, DOORS_CLOSE, DOORS_RIGHT, ACKNOWLEDGE, SANDING, HORN_1, EMERGENCY, HORN_2, ETCS, SPRING_BRAKE = 60, RELEASE_BRAKE, CRUISE, SHUNTING };

/// A place of the button panel that has nothing.
constexpr uint8_t NOTHING = 64;
/// The contact on each pin of the MCP23017 of the panel, GPA0 to GPA7 and then GPB0 to GPB7.
constexpr uint8_t PANEL_CONTACTS[] = {HORN_1, ACKNOWLEDGE, DOORS_LEFT, ETCS, NOTHING, SPRING_BRAKE, RELEASE_BRAKE, NOTHING,
                                      CRUISE, SHUNTING, NOTHING, DOORS_RIGHT, DOORS_CLOSE, SANDING, HORN_2, NOTHING};
/// The lamp on each output of the two TLC59108F, first the one at 0x44, then the one at 0x45.
constexpr uint8_t PANEL_LAMPS[] = {RELEASE_BRAKE, NOTHING, DOORS_LEFT, HORN_1, ACKNOWLEDGE, ETCS, NOTHING, SPRING_BRAKE,
                                   SHUNTING, NOTHING, DOORS_RIGHT, SANDING, HORN_2, DOORS_CLOSE, NOTHING, CRUISE};

/// Pressed contacts of the panel, port A in the low byte, as bits of the protocol.
inline uint64_t panelButtons(uint16_t pressed) {
  uint64_t out = 0;
  for (int i = 0; i < 16; i++) {
    if (pressed >> i & 1 && PANEL_CONTACTS[i] != NOTHING) out |= 1ull << PANEL_CONTACTS[i];
  }
  return out;
}

/// The twelve lamps in the order of the lamp test.
constexpr uint8_t DESK_LAMPS[] = {SPRING_BRAKE, RELEASE_BRAKE, CRUISE, SHUNTING, DOORS_LEFT, HORN_1, ACKNOWLEDGE, HORN_2, DOORS_CLOSE, ETCS, SANDING, DOORS_RIGHT};

/// Lit buttons to the outputs of the two lamp chips, the one at 0x44 in the low byte.
inline uint16_t panelLamps(uint64_t lit) {
  uint16_t out = 0;
  for (int i = 0; i < 16; i++) out |= (PANEL_LAMPS[i] != NOTHING && lit >> PANEL_LAMPS[i] & 1) << i;
  return out;
}

constexpr int CONTACTS = 3, MODULE_BITS = 6, MODULE_BIT = 12;

/// Bit of a contact, and of the lamp in it. The direction buttons have the same bits on every module.
inline int contactBit(int module, int contact, bool direction) {
  return direction ? contact : MODULE_BIT + module * MODULE_BITS + contact;
}

/// Pressed contacts of a lever module as bits of the protocol.
inline uint64_t moduleButtons(uint8_t pressed, int module, bool direction) {
  uint64_t out = 0;
  for (int i = 0; i < CONTACTS; i++) out |= (uint64_t)(pressed >> i & 1) << contactBit(module, i, direction);
  return out;
}

/// The same way back for the lamps.
inline uint8_t moduleLamps(uint64_t lit, int module, bool direction) {
  uint8_t out = 0;
  for (int i = 0; i < CONTACTS; i++) out |= (lit >> contactBit(module, i, direction) & 1) << i;
  return out;
}

/// Lamps lit at once. More are left dark from the highest bit down.
constexpr int MAX_LAMPS = 24;
inline uint64_t limitLamps(uint64_t lit) {
  while (__builtin_popcountll(lit) > MAX_LAMPS) lit &= ~(1ull << (63 - __builtin_clzll(lit)));
  return lit;
}

/// The first `count` lamps of the desk, for a test without the game: the control module, then every module found.
inline uint64_t testLamps(int count, uint8_t found, int directionModule) {
  uint64_t lit = 0;
  auto add = [&](int bit) {
    if (count > 0 && !(lit >> bit & 1)) lit |= 1ull << bit, count--;
  };
  for (uint8_t bit : DESK_LAMPS) add(bit);
  for (int m = 0; m < 8; m++) {
    for (int i = 0; found >> m & 1 && i < CONTACTS; i++) add(contactBit(m, i, m == directionModule));
  }
  return lit;
}

/// Voltage at the USB-C socket from the voltage on the pin, behind 68k and 10k.
inline int vbusFromPin(int millivolts) { return millivolts * 78 / 10; }

/// 20 V at the socket: 5 % of the charger, 1 V of a long cable, 4 % of the reading.
constexpr int MIN_VBUS_MV = 17000, MAX_VBUS_MV = 22000;

/// Bits 10 to 19 of a Power Delivery object: the current of a request in 10 mA, the voltage of a profile in 50 mV.
inline int pdField(const uint8_t* object) { return (object[1] >> 2) | (object[2] & 0x0F) << 6; }

/// What the STUSB4500 knows about the port: the registers PORT_STATUS to CC_STATUS, PE_FSM and RDO, and what it asks for.
struct PortRegisters {
  uint8_t status[4] = {};   // 0x0E to 0x11
  uint8_t policy = 0;       // 0x29, state of the Power Delivery policy engine
  uint8_t request[4] = {};  // 0x91 to 0x94, the last request to the charger
  uint8_t profiles = 0;     // 0x70, how many profiles it uses
  uint8_t second[4] = {};   // 0x89 to 0x8C, the second profile

  /// It asks for 20 V and, if the charger has none, for 5 V. A new one also takes 15 V.
  bool isSetUp() const { return (profiles & 7) == 2 && pdField(second) * 50 == 20000; }

  /// A Power Delivery contract is in force: the states "ready" and "ready, sending".
  bool contract() const { return attached() && (policy == 0x18 || policy == 0x19); }
  bool attached() const { return status[0] & 1; }

  /// Current the charger gives. Our settings make the chip ask for all it has, so the request holds it.
  int milliamps() const { return contract() ? pdField(request) * 10 : 0; }
};

/// Pins of the TCA9534A on the main board, all inputs.
constexpr uint8_t BOARD_COMPUTER = 1 << 4;  // 5 V at the socket DATA
constexpr uint8_t BOARD_12V = 1 << 1;       // the 12 V converter works
constexpr uint8_t BOARD_5V = 1 << 5;        // the 5 V converter, which feeds the Pico, holds its voltage
constexpr uint8_t BOARD_FAULT = 1 << 3;     // low = the switch of the lamps limits the current, or it feeds no lamp

/// A short of the lamp supply. The switch reports the same when it feeds less than 20 mA, so its word counts only while
/// several lamps are bright. Otherwise the last answer stays.
struct LampShort {
  static constexpr int LAMPS = 4;
  static constexpr uint32_t LAST_MS = 500;
  bool on = false;
  uint32_t sinceMs = 0;  // when the reading last agreed with `on`, or counted for nothing

  /// `lit` is 0 while the lamps are off or dim: then the switch goes off 200 times a second by itself.
  bool update(uint8_t pins, int lit, uint32_t now) {
    const bool fault = !(pins & BOARD_FAULT);
    if (lit < LAMPS || fault == on) sinceMs = now;
    else if (now - sinceMs >= LAST_MS) on = fault, sinceMs = now;
    return on;
  }
};

/// The 5 V converter no longer holds its voltage while the Pico still runs. Its word counts only with enough voltage at the
/// socket: from a 5 V charger it cannot make 5 V. A short dip is kept long enough to be seen and heard.
struct WeakFive {
  static constexpr int ENOUGH_MV = 8000;
  static constexpr uint32_t KEEP_MS = 10000;
  bool on = false;
  int readings = 0;
  uint32_t seenMs = 0;

  bool update(uint8_t pins, int vbusMv, uint32_t now) {
    readings = vbusMv >= ENOUGH_MV && !(pins & BOARD_5V) ? readings + 1 : 0;
    if (readings >= 2) on = true, readings = 2, seenMs = now;  // one alone can be a disturbance
    else if (on && now - seenMs >= KEEP_MS) on = false;
    return on;
  }
};

/// Which registers of the supply a pass of the loop reads, one group at a time so that no pass gets long. What the port
/// offers comes twice in a round.
enum class PortRead : uint8_t { None, Status, Policy, Request, Profiles, Second, Board };
constexpr PortRead PORT_ROUND[] = {PortRead::Status, PortRead::Board, PortRead::Policy, PortRead::None, PortRead::Request,
                                   PortRead::Status, PortRead::Profiles, PortRead::None, PortRead::Second, PortRead::Request};
constexpr int PORT_TURNS = sizeof(PORT_ROUND);

/// A charger with 20 V and 1.5 A, as every one of 30 W or more has: lamps, screen and Pico take 0.71 A at most, a motor 0.25 A
/// while it holds its full force. With anything less lamps and motors stay off. The chip and the measured voltage have to agree.
constexpr int NEEDED_MA = 1500;
/// Two motors with 1.5 A, a third one with 2.25 A (hardware/platform/WIRING.md), a fourth one with 3 A by the same count.
inline int motorsFor(int milliamps) { return milliamps >= 3000 ? 4 : milliamps >= 2250 ? 3 : milliamps >= NEEDED_MA ? 2 : 0; }
/// W for each of `motors` motors, so that the desk stays within the current of its charger when the voltage is low: 11.5 W for lamps,
/// screen and Pico behind converters of 85 %, 0.04 A for each lever board. Two modules on a side also have to stay below the 0.83 A
/// that the fuse of their ribbon holds at 50 degrees. The same count is in hardware/platform/pcb/src/power_calc.py.
/// Never more than fuse F1 of the main board carries: 2.22 A in air of 50 degrees (Bel 0ZCF, page 3).
constexpr int FUSE_MA = 2200;
inline float motorWatts(int milliamps, int vbusMv, int motors) {
  if (milliamps > FUSE_MA) milliamps = FUSE_MA;
  const float volt = vbusMv / 1000.f, desk = 11.5f / 0.85f, board = 0.04f * volt;
  return fmaxf(0, fminf(0.355f * volt, motors > 0 ? (milliamps / 1000.f * volt - desk) / motors - board : 0));
}
inline bool fullPower(const PortRegisters& port, int vbusMv) {
  return port.isSetUp() && port.milliamps() >= NEEDED_MA && vbusMv >= MIN_VBUS_MV && vbusMv <= MAX_VBUS_MV;
}

/// A yes from the port that has to last before it counts.
struct Settled {
  static constexpr uint32_t SETTLE_MS = 200;  // plugging in, and Power Delivery messages on the same wire
  static constexpr uint32_t DROP_MS = 20;     // a charger that lowers its offer must be obeyed within 60 ms

  bool on = false;
  uint32_t sinceMs = 0;  // last time the reading agreed with `on`

  bool update(bool reading, uint32_t now) {
    if (reading == on) sinceMs = now;
    else if (now - sinceMs >= (on ? DROP_MS : SETTLE_MS)) {
      on = !on;
      sinceMs = now;
    }
    return on;
  }

  void drop(uint32_t now) {
    on = false;
    sinceMs = now;
  }
};

/// A fixed rhythm: a late call does not move the next ones.
struct Rhythm {
  uint32_t periodMs, dueMs = 0;

  explicit Rhythm(uint32_t period) : periodMs(period) {}

  bool due(uint32_t now) {
    const int32_t late = now - dueMs, period = periodMs;
    if (late < 0 && late >= -period) return false;
    // After the start, whatever the clock says then, and after a long stop: do not make up for it.
    dueMs = late < 0 || late > 5 * period ? now + periodMs : dueMs + periodMs;
    return true;
  }
};

/// Contacts that count only after they stayed the same. One pass of the loop takes 1 ms. A lever module is asked for each contact
/// at least every 10 ms, so a second reading is always there.
struct Debounce {
  static constexpr int HOLD_MS = 20;

  uint64_t state = 0;
  uint8_t age[64] = {};

  /// `ms` since the last call.
  uint64_t update(uint64_t reading, int ms) {
    if (ms > HOLD_MS) ms = HOLD_MS;
    for (int i = 0; i < 64; i++) {
      const uint64_t bit = 1ull << i;
      if (!((reading ^ state) & bit)) {
        age[i] = 0;
        continue;
      }
      if (age[i] < HOLD_MS) age[i] += ms;
      if (age[i] < HOLD_MS) continue;
      state ^= bit;
      age[i] = 0;
    }
    return state;
  }
};

/// Sectors 3 and 4 of the STUSB4500 memory: the factory values, but two profiles instead of three, the second with
/// 20 V and 1.5 A, and a request for all the current the charger offers.
constexpr uint8_t PD_MEMORY[2][8] = {{0x00, 0x19, 0x54, 0xAF, 0xF5, 0x35, 0x5F, 0x00}, {0x00, 0x64, 0x90, 0x21, 0x43, 0x00, 0x50, 0xFB}};

/// Encoder with one full cycle per detent, both contacts open on the detent.
struct Encoder {
  int state = 3, count = 0;

  /// Returns a click: -1, 0 or 1.
  int update(bool a, bool b) {
    static constexpr int8_t STEP[16] = {0, -1, 1, 0, 1, 0, 0, -1, -1, 0, 0, 1, 0, 1, -1, 0};
    const int now = (a << 1) | b;
    count += STEP[(state << 2) | now];
    state = now;
    if (now != 3 || count == 0) return 0;
    const int click = count >= 2 ? 1 : count <= -2 ? -1 : 0;
    count = 0;
    return click;
  }
};

/// Position of the headlight knob as a lever value, so a profile can name every setting.
inline int knobValue(int position, int positions) { return position * 16383 / (positions - 1); }
