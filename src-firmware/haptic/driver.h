// What the TMC5160 is told and how it has to answer, without the pins, so it is tested on the PC.
//
// Its answer line is pulled up: the pull-down of the RP2350 does not hold (erratum E9). Without a module it reads ones.
#pragma once
#include <cstdint>

namespace haptic {

struct Answer {
  uint8_t flags;  // bit 0: has been reset, bit 1: error
  uint32_t data;
};

constexpr uint8_t DRV_WRITE = 0x80, DRV_DIRECT = 0x2D | DRV_WRITE, DRV_STATUS = 0x6F;

/// Sets the driver up. It forgets everything when its supply goes, so this runs before every check of the lever.
/// `transfer(address, data)` sends one datagram. The answer belongs to the one before: what it read, or what it wrote.
template <class Transfer> bool startDriver(Transfer transfer) {
  // StealthChop as a plain voltage source: data sheet of the TMC5160A, chapter 21, "PWM duty cycle velocity control".
  constexpr uint32_t STEALTH = 1 << 2, DIRECT_MODE = 1 << 16;
  constexpr uint32_t PWM = 255 | 4 << 8 | 1 << 16;  // full amplitude, no automatic scaling, 35 kHz
  constexpr uint32_t CHOPPER = 3 | 5 << 4 | 2 << 7 | 2 << 15;  // only has to be on, StealthChop does not use it
  constexpr uint32_t SETUP = STEALTH | DIRECT_MODE;
  constexpr struct {
    uint8_t address;
    uint32_t value;
  } SETTINGS[] = {{0x2D, 0}, {0x0A, 2 << 8}, {0x10, 31 | 31 << 8}, {0x70, PWM}, {0x00, SETUP}, {0x6C, CHOPPER}};  // 0x0A: 167 ns between two transistors
  transfer(0x04, 0);
  bool ok = transfer(0x04, 0).data >> 24 == 0x30;  // the version: is it a TMC5160?
  for (const auto& s : SETTINGS) {
    transfer(s.address | DRV_WRITE, s.value);
    ok = transfer(0x01 | DRV_WRITE, 7).data == s.value && ok;  // and clears the flag of the reset
  }
  transfer(0x6C, 0);
  const uint32_t chopper = transfer(0x00, 0).data;
  return chopper == CHOPPER && (transfer(0x00, 0).data & 0x3FFFF) == SETUP && ok;
}

/// Whether the driver repeated the voltages it was given, and reports neither a reset nor an error.
inline bool driverRepeats(const Answer& echo, uint32_t values) { return echo.data == values && !(echo.flags & 3); }

}  // namespace haptic
