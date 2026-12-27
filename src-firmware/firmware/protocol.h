// Frame format, see docs/SERIAL-PROTOCOL.md.
#pragma once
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
/// contacts for each of the eight modules from 12 on, then four more buttons of the control module. A lever pushed into its emergency zone sets the emergency bit.
enum DeskBit : uint8_t { DOORS_LEFT = 3, DOORS_CLOSE, DOORS_RIGHT, ACKNOWLEDGE, SANDING, HORN_1, EMERGENCY, HORN_2, ETCS, SPRING_BRAKE = 60, RELEASE_BRAKE, CRUISE, SHUNTING };

/// Buttons on PlatformPins::BUTTONS, in the same order.
constexpr uint8_t DESK_BUTTONS[] = {DOORS_LEFT, ACKNOWLEDGE, SANDING, HORN_1, HORN_2, ETCS, SPRING_BRAKE, RELEASE_BRAKE};

/// What is on each pin of the expander on the main board, GPA0 to GPA7 and then GPB0 to GPB7: the contacts of four
/// buttons on port B, a lamp on every other pin.
constexpr uint8_t PANEL_CONTACTS = 0b01110001;
constexpr uint8_t PANEL_PINS[] = {DOORS_RIGHT, SANDING, HORN_2, HORN_1, ACKNOWLEDGE, ETCS, DOORS_LEFT, DOORS_CLOSE,
                                  DOORS_CLOSE, SPRING_BRAKE, RELEASE_BRAKE, CRUISE, CRUISE, SHUNTING, DOORS_RIGHT, SHUNTING};
constexpr bool isContact(int pin) { return pin >= 8 && PANEL_CONTACTS >> (pin - 8) & 1; }

/// Pressed contacts on port B of the expander as bits of the protocol.
inline uint64_t panelButtons(uint8_t pressed) {
  uint64_t out = 0;
  for (int i = 0; i < 8; i++) out |= (uint64_t)(pressed & PANEL_CONTACTS & 1 << i ? 1 : 0) << PANEL_PINS[i + 8];
  return out;
}

/// The twelve lamps in the order of the lamp test.
constexpr uint8_t DESK_LAMPS[] = {SPRING_BRAKE, RELEASE_BRAKE, CRUISE, SHUNTING, DOORS_LEFT, HORN_1, ACKNOWLEDGE, HORN_2, DOORS_CLOSE, ETCS, SANDING, DOORS_RIGHT};

/// Lit buttons to the outputs of the expander, port A in the low byte.
inline uint16_t lampOutputs(uint64_t lit) {
  uint16_t out = 0;
  for (int i = 0; i < 16; i++) out |= (isContact(i) ? 0 : lit >> PANEL_PINS[i] & 1) << i;
  return out;
}

constexpr int CONTACTS = 6, DIRECTION_CONTACTS = 3, MODULE_BIT = 12;

/// Bit of a contact, and of the lamp in it. The direction buttons have the same bits on every module.
inline int contactBit(int module, int contact, bool direction) {
  return direction && contact < DIRECTION_CONTACTS ? contact : MODULE_BIT + module * CONTACTS + contact;
}

/// Pressed contacts of a lever module as bits of the protocol.
inline uint64_t moduleButtons(uint8_t pressed, int module, bool direction) {
  uint64_t out = 0;
  for (int i = 0; i < CONTACTS; i++) out |= (uint64_t)(pressed >> i & 1) << contactBit(module, i, direction);
  return out;
}

/// The same way back for the lamps, as GPB1 to GPB6. GPB0 connects the angle sensor.
inline uint8_t moduleOutputs(uint64_t lit, int module, bool direction, bool sensor) {
  uint8_t out = sensor ? 1 : 0;
  for (int i = 0; i < CONTACTS; i++) out |= (lit >> contactBit(module, i, direction) & 1) << (i + 1);
  return out;
}

/// Lamps lit at once. More are left dark from the highest bit down.
constexpr int MAX_LAMPS = 24;
inline uint64_t limitLamps(uint64_t lit) {
  while (__builtin_popcountll(lit) > MAX_LAMPS) lit &= ~(1ull << (63 - __builtin_clzll(lit)));
  return lit;
}

/// The first `count` lamps of the desk, for a test without the game: the control module, then the three contacts
/// with buttons of every module found, then their other contacts.
inline uint64_t testLamps(int count, uint8_t found, int directionModule) {
  uint64_t lit = 0;
  auto add = [&](int bit) {
    if (count > 0 && !(lit >> bit & 1)) lit |= 1ull << bit, count--;
  };
  for (uint8_t bit : DESK_LAMPS) add(bit);
  for (int first : {0, DIRECTION_CONTACTS}) {
    for (int m = 0; m < 8; m++) {
      for (int i = first; found >> m & 1 && i < first + DIRECTION_CONTACTS; i++) add(contactBit(m, i, m == directionModule));
    }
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

/// Pins of the TCA9534A on the power board. Only BOARD_BRIGHT is an output, a resistor holds it high until then.
constexpr uint8_t BOARD_COMPUTER = 1 << 4;  // 5 V at the socket DATA
constexpr uint8_t BOARD_BRIGHT = 1 << 0;    // high = 12 V for the lamps, low = 5 V, dim
constexpr uint8_t BOARD_FAULT = 1 << 3;     // low = the switch of the lamps limits the current, or it feeds no lamp

/// A short of the lamp supply. The switch reports the same when it feeds less than 20 mA, so its word counts only while
/// several lamps are bright. Otherwise the last answer stays.
struct LampShort {
  static constexpr int LAMPS = 4;
  static constexpr uint32_t LAST_MS = 500;
  bool on = false;
  uint32_t sinceMs = 0;  // when the reading last agreed with `on`, or counted for nothing

  bool update(uint8_t pins, int lit, uint32_t now) {
    const bool fault = !(pins & BOARD_FAULT);
    if (lit < LAMPS || !(pins & BOARD_BRIGHT) || fault == on) sinceMs = now;
    else if (now - sinceMs >= LAST_MS) on = fault, sinceMs = now;
    return on;
  }
};

/// Which registers of the power board a pass of the loop reads, one group at a time so that no pass gets long. What the port
/// offers comes twice in a round.
enum class PortRead : uint8_t { None, Status, Policy, Request, Profiles, Second, Board };
constexpr PortRead PORT_ROUND[] = {PortRead::Status, PortRead::Board, PortRead::Policy, PortRead::None, PortRead::Request,
                                   PortRead::Status, PortRead::Profiles, PortRead::None, PortRead::Second, PortRead::Request};
constexpr int PORT_TURNS = sizeof(PORT_ROUND);

/// A charger with 20 V and 1.5 A, as every one of 30 W or more has. The whole desk with all lamps takes 0.45 A, at the worst
/// limits 0.85 A. With anything less the lamps stay dark. The chip and the measured voltage have to agree.
constexpr int NEEDED_MA = 1500;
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

/// Clock of a ribbon with this many modules. The closed sensor switch of every node board loads the wires, so more than one
/// module needs the slow mode of I2C, which allows edges of 1000 ns instead of 300 ns.
inline uint32_t busHz(int modules) { return modules > 1 ? 100000 : 400000; }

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

/// At most one module in this time repeats its outputs, so that eight of them never do it in one pass. All have their turn
/// within a second.
constexpr uint32_t REPEAT_GAP_MS = 100;

/// Contacts that count only after they stayed the same. One pass of the loop takes 1 ms, on a slow ribbon up to 3 ms.
struct Debounce {
  static constexpr int HOLD_MS = 20;

  uint64_t state = 0;
  uint8_t age[64] = {}, seen[64] = {};

  /// `ms` since the last call. The modules are read in turn, so more than `modules` passes make sure of a second reading.
  uint64_t update(uint64_t reading, int ms, int modules = 0) {
    if (ms > HOLD_MS) ms = HOLD_MS;
    for (int i = 0; i < 64; i++) {
      const uint64_t bit = 1ull << i;
      if (!((reading ^ state) & bit)) {
        age[i] = seen[i] = 0;
        continue;
      }
      if (age[i] < HOLD_MS) age[i] += ms;
      if (seen[i] < 255) seen[i]++;
      if (age[i] < HOLD_MS || seen[i] <= modules) continue;
      state ^= bit;
      age[i] = seen[i] = 0;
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
