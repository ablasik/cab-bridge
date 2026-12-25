// The registers of a haptic board on the I2C bus. Both firmwares include this file: src-firmware/firmware, which asks, and
// src-firmware/haptic, which answers. The hardware around it is in hardware/platform/HAPTIC.md.
//
// A message begins with the register, everything after it ends with a CRC-16. A write counts only at its STOP, complete and
// with the right CRC, so one that was cut off changes nothing. A read gives a copy from the moment its register was chosen.
// Numbers have the low byte first, as both processors keep them.
#pragma once
#include <cstdint>
#include <cstring>
#include "feels.h"
#include "protocol.h"

namespace HapticBus {

constexpr uint8_t ADDRESS = 0x30;  // plus the number of the module on its ribbon
constexpr uint8_t PROTOCOL = 1;    // raise it when anything below changes, except Identity and the update
#ifndef HAPTIC_FIRMWARE
#define HAPTIC_FIRMWARE 1  // the tests
#endif
constexpr uint16_t FIRMWARE = HAPTIC_FIRMWARE;  // of the haptic board. build.mjs makes it from the sources, so no change is forgotten

/// The board switches its motor off when nobody renewed the permission for so long. Longer than saving the settings takes.
constexpr uint32_t PERMISSION_MS = 300;

enum Register : uint8_t { IDENTITY = 0x00, STATUS = 0x10, CONTROL = 0x20, FEEL = 0x30, UPDATE = 0x40 };

/// What the lever does now. The numbers are part of the protocol.
enum class State : uint8_t {
  Off,         // no 20 V, or no driver module in its socket
  Waiting,     // no permission or no feel yet
  NeedsSetup,  // the full check never passed on this board
  NeedsCheck,  // the short check has to wait until the lever may move
  Checking,    // the short check, the lever moves by a degree
  SettingUp,   // the full check, the lever goes from stop to stop
  Running,
  Fault,
  Updating
};
/// Why it stopped, in the order of haptic::Why. Restarted: the program of the board hung.
enum class Reason : uint8_t { None, Sensor, Supply, Driver, WrongWay, Coil, Belt, Slipped, Travel, Disagree, Restarted, Count };

/// Run allows forces. Move allows the checks as well: only while nobody drives.
enum class Permission : uint8_t { None, Run, Move };
/// Done once for every new sequence number.
enum class Command : uint8_t { None, Setup, Clear, Update };

enum Flag : uint8_t { SUPPLY = 1, SEATED = 2, KNOWN = 4, READY = 8, RESTING = 16, PAUSED = 32, UNSAVED = 64 };  // UNSAVED: the flash did not take what the full check learned

constexpr int16_t NO_POSITION = INT16_MAX;

#pragma pack(push, 1)
/// Never changes, so that every version can read it from every other one.
struct Identity {
  uint8_t mark = 'H', protocol = PROTOCOL;
  uint16_t firmware = FIRMWARE;
  uint16_t crc = 0;
};
struct Status {
  uint8_t life = 0;  // counts on with the control loop
  State state = State::Off;
  Reason reason = Reason::None;
  uint8_t flags = 0;
  int16_t lever = 0, motor = 0;  // 0.01 degrees at the lever, positive away from the driver
  uint16_t millivolts = 0;       // at the driver
  uint16_t feel = 0;             // CRC of the table in use, 0 without one
  uint8_t sequence = 0;          // of the last command done
  uint8_t spare = 0;
  uint16_t crc = 0;
};
struct Control {
  Permission permission = Permission::None;
  Command command = Command::None;
  uint8_t sequence = 0;
  uint8_t spare = 0;
  int16_t position = NO_POSITION;  // the game wants the lever here, 0.01 degrees
  uint16_t crc = 0;
};
/// A table goes over in parts, so that no transfer holds the ribbon up for long.
struct FeelPart {
  static constexpr int POINTS = 8;
  uint8_t first = 0, count = 0;  // of this part, of the table
  FeelPoint points[POINTS] = {};
  uint16_t crc = 0;
};
/// A piece of a new firmware for the board, in the order of the file. It begins with an UpdateBegin in place of the data, at the
/// offset UPDATE_BEGIN. The board takes the new firmware only when it is complete.
struct UpdatePart {
  static constexpr int BYTES = 32;  // 3.5 ms on a slow ribbon
  uint32_t offset = 0;
  uint8_t data[BYTES] = {};
  uint16_t crc = 0;
};
/// Read back at UPDATE.
struct UpdateState {
  uint32_t next = 0;  // offset it waits for
  uint8_t failed = 0, spare = 0;
  uint16_t crc = 0;
};
#pragma pack(pop)
struct UpdateBegin {
  uint32_t length, sum;  // of the whole file, imageSum()
};
constexpr uint32_t UPDATE_BEGIN = 0xFFFFFFFF;
/// FNV-1a, goes on from the sum of what came before.
inline uint32_t imageSum(const uint8_t* data, int length, uint32_t sum = 2166136261u) {
  for (int i = 0; i < length; i++) sum = (sum ^ data[i]) * 16777619u;
  return sum;
}
static_assert(sizeof(Identity) == 6 && sizeof(Status) == 16 && sizeof(Control) == 8 && sizeof(FeelPart) == 36 && sizeof(UpdatePart) == 38 && sizeof(UpdateState) == 8, "both sides count on it");
constexpr int LONGEST = sizeof(UpdatePart) + 1;

/// Over the register and everything before the CRC.
template <class T> uint16_t sum(uint8_t reg, const T& message) {
  char bytes[sizeof(T) + 1];
  bytes[0] = (char)reg;
  memcpy(bytes + 1, &message, sizeof(T));
  return crc16(bytes, 1 + (int)sizeof(T) - 2);
}
template <class T> T sealed(uint8_t reg, T message) {
  message.crc = sum(reg, message);
  return message;
}
template <class T> bool intact(uint8_t reg, const T& message) { return message.crc == sum(reg, message); }

/// The CRC of a table, never 0.
inline uint16_t feelCheck(const FeelPoint* points, int count) {
  const uint16_t crc = crc16((const char*)points, count * (int)sizeof(FeelPoint));
  return crc ? crc : 1;
}

/// The table at the board, put together from its parts in their order. The first part starts over.
struct FeelStore {
  FeelPoint points[FEEL_POINTS];
  int count = 0, next = 0;

  /// True when the table is complete with this part.
  bool add(const FeelPart& part) {
    if (part.first == 0) count = part.count, next = 0;
    if (part.count != count || part.first != next || next >= count || count > FEEL_POINTS) return false;
    for (int i = 0; i < FeelPart::POINTS && next < count; i++) points[next++] = part.points[i];
    return next == count;
  }
};

/// The bytes on the bus at the side that answers. No hardware: the interrupt of haptic.ino and the tests feed it.
class Target {
 public:
  /// A byte arrived.
  void take(uint8_t byte) {
    if (length < (int)sizeof(in)) in[length] = byte;
    if (length <= (int)sizeof(in)) length++;
  }
  /// STOP, or a new START: what came is complete. One byte alone chooses what will be read.
  template <class Take> void end(const Identity& identity, const Status& status, const UpdateState& update, Take&& written) {
    if (length == 1) {
      at = size = 0;
      if (in[0] == IDENTITY) answer(identity);
      if (in[0] == STATUS) answer(status);
      if (in[0] == UPDATE) answer(update);
    }
    if (length > 1 && length <= (int)sizeof(in)) written(in[0], in + 1, length - 1);
    length = 0;
  }
  uint8_t give() { return at < size ? out[at++] : 0xFF; }

 private:
  uint8_t in[LONGEST], out[sizeof(Status)];
  int length = 0, at = 0, size = 0;

  template <class T> void answer(const T& message) {
    static_assert(sizeof(T) <= sizeof(out), "it does not fit");
    memcpy(out, &message, size = sizeof(T));
  }
};

/// A message that was written. False when it is not exactly one of this type.
template <class T> bool read(uint8_t reg, const uint8_t* data, int length, T& message) {
  if (length != (int)sizeof(T)) return false;
  memcpy(&message, data, sizeof(T));
  return intact(reg, message);
}

}  // namespace HapticBus
