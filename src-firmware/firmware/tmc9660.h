// What goes over the RS-485 to the motor chip of a lever module. No hardware, so it is tested on the PC.
// PM = tmc9660-parameter-mode.pdf rev 1, DS = tmc9660.pdf rev 4, both in hardware/platform/datasheets, with the page.
#pragma once
#include <cstdint>

namespace Tmc {

/// Bootloader and parameter mode have frames of different lengths. Both answer with as many bytes as they got.
constexpr int BOOT_BYTES = 8, BYTES = 9;

inline void putBig(uint8_t* to, uint32_t value) {
  for (int i = 0; i < 4; i++) to[i] = (uint8_t)(value >> (24 - 8 * i));
}
inline uint32_t big(const uint8_t* from) { return (uint32_t)from[0] << 24 | (uint32_t)from[1] << 16 | (uint32_t)from[2] << 8 | from[3]; }

// ---- Bootloader, DS p. 72 to 92

/// x^8 + x^2 + x + 1, the lowest bit of each byte first. The text on DS p. 93 also turns the result round, its examples do not.
inline uint8_t crc8(const uint8_t* data, int n) {
  uint8_t crc = 0;
  for (int i = 0; i < n; i++) {
    for (int bit = 0; bit < 8; bit++) crc = (uint8_t)(crc << 1 ^ ((crc >> 7 ^ data[i] >> bit) & 1 ? 0x07 : 0));
  }
  return crc;
}

enum Boot : uint8_t { SET_BANK = 9, SET_ADDRESS = 11, READ_32 = 12, WRITE_32 = 18, WRITE_16 = 20, BOOTSTRAP_RS485 = 255 };  // DS p. 79 and 80
constexpr uint32_t BANK_RAM = 0, BANK_CONFIG = 5;  // DS p. 74 and 75
constexpr uint32_t CONFIG = 0x00020000;            // DS p. 87
constexpr uint8_t NEW_ADDRESS = 1, HOST = 255;     // DS p. 72: a chip after its reset, and who asks

inline void bootFrame(uint8_t* out, uint8_t address, uint8_t command, uint32_t value) {
  out[0] = 0x55, out[1] = address, out[2] = command;
  putBig(out + 3, value);
  out[7] = crc8(out, 7);
}
/// Whether this is an answer without an error (status 0, DS p. 80).
inline bool bootAnswer(const uint8_t* in, uint8_t address, uint32_t& value) {
  value = big(in + 3);
  return in[0] == HOST && in[1] == address && in[2] == 0 && in[7] == crc8(in, 7);
}

// ---- Parameter mode, PM p. 9 and 10

enum Operation : uint8_t { SAP = 5, GAP = 6, SGP = 9, SIO = 14, GIO = 15 };  // PM p. 22
constexpr uint8_t REPLY_OK = 100;                                            // PM p. 25

inline uint8_t sum(const uint8_t* data) {
  uint8_t s = 0;
  for (int i = 0; i < BYTES - 1; i++) s += data[i];
  return s;
}
/// The bank is the lower half of its byte, as in the examples on PM p. 160. `address` is odd, its lowest bit is the sync bit.
inline void frame(uint8_t* out, uint8_t address, uint8_t operation, uint16_t type, uint8_t bank, int32_t value) {
  out[0] = address, out[1] = operation, out[2] = (uint8_t)type, out[3] = (uint8_t)(type >> 8 << 4 | bank);
  putBig(out + 4, (uint32_t)value);
  out[8] = sum(out);
}
/// The status of an answer to `operation`, 0 when it is none.
inline uint8_t answer(const uint8_t* in, uint8_t address, uint8_t operation, int32_t& value) {
  value = (int32_t)big(in + 4);
  return in[0] == HOST && in[1] == address && in[3] == operation && in[8] == sum(in) ? in[2] : 0;
}

/// PM p. 100 to 144.
enum Parameter : uint16_t {
  MOTOR_TYPE = 0, MOTOR_POLE_PAIRS = 1, MOTOR_PWM_FREQUENCY = 3, COMMUTATION_MODE = 4, OUTPUT_VOLTAGE_LIMIT = 5, MAX_TORQUE = 6, MAX_FLUX = 7, PWM_SWITCHING_SCHEME = 8,
  CURRENT_SCALING_FACTOR = 21, ADC_I1_INVERTED = 31, ADC_I3_INVERTED = 33, OPENLOOP_CURRENT = 46,
  ABN_1_STEPS = 90, ABN_1_DIRECTION = 91, ABN_1_INIT_METHOD = 92, ABN_1_INIT_STATE = 93, ABN_1_CLEAR_ON_NEXT_NULL = 99, TARGET_TORQUE = 104, TORQUE_P = 109, TORQUE_I = 110,
  VELOCITY_P = 127, VELOCITY_I = 128, VELOCITY_NORM_P = 129, VELOCITY_LOOP_DOWNSAMPLING = 135, VELOCITY_METER_SWITCH_THRESHOLD = 137, VELOCITY_METER_SWITCH_HYSTERESIS = 138,
  TARGET_POSITION = 143, ACTUAL_POSITION = 144, POSITION_P = 146, POSITION_NORM_P = 148,
  BRAKE_CHOPPER_ENABLE = 212, BRAKE_CHOPPER_VOLTAGE_LIMIT = 213,
  OCP_UVW_LOW_THRESHOLD = 258, OCP_UVW_HIGH_THRESHOLD = 259, OCP_Y2_LOW_THRESHOLD = 260, OCP_Y2_HIGH_THRESHOLD = 261,
  STATUS_FLAGS = 289, EXTERNAL_TEMPERATURE = 293, EXTERNAL_TEMPERATURE_SHUTDOWN = 294, CHIP_TEMPERATURE_SHUTDOWN = 297, ERROR_FLAGS = 299, GDRV_ERROR_FLAGS = 300
};
enum Global : uint16_t { HEARTBEAT_CONFIG = 3, HEARTBEAT_TIMEOUT = 4 };  // bank 0, PM p. 148
constexpr int32_t MODE_OFF = 0, MODE_ABN = 5, INIT_DONE = 3;             // PM p. 58 and 48
constexpr uint32_t ADC_CALIBRATED = 0x00000800, ABN1_AVAILABLE = 0x20000000;  // of STATUS_FLAGS, PM p. 145
/// Of ERROR_FLAGS, PM p. 146. With each of them the chip has switched the motor off.
constexpr uint32_t ERROR_WATCHDOG = 0x200, ERROR_MOTOR_HOT = 0x2000, ERROR_CHIP_HOT = 0x4000, ERROR_DRIVER = 0x00800000, ERROR_HEARTBEAT = 0x04000000;
constexpr uint32_t ERRORS_OFF = ERROR_WATCHDOG | ERROR_MOTOR_HOT | ERROR_CHIP_HOT | ERROR_DRIVER | ERROR_HEARTBEAT;

}  // namespace Tmc
