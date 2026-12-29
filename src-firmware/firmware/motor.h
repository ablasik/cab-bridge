// The motors of the lever modules: what the Pico asks each motor chip for, and the force it wants. No hardware, so it is tested
// on the PC with a simulated chip. What goes over the wire is in tmc9660.h, the pins are in wires.cpp.
#pragma once
#include <cmath>
#include <cstdint>
#include <cstring>
#include "curve.h"
#include "tmc9660.h"

// ---- Force

namespace Drive {
// Lever and motor (StepperOnline 17HS15-1504-ME1K), docs/6-design.mdx
constexpr float GRIP = 0.105f;       // m from the axle to the middle of the grip
constexpr float RATIO = (float)ROTOR_TEETH / MOTOR_TEETH;
constexpr float KT = 0.212f;         // Nm per A of current vector: 0.45 Nm with 1.5 A in both coils
constexpr float OHM = 1.3f * 2.3f;   // of a coil, 75 degrees warmer than its data sheet says
constexpr float INERTIA = 8.6e-4f + 57e-7f * RATIO * RATIO;  // kg m2 at the axle: the lever, and the motor through the belt
constexpr float WEIGHT = 0.094f;     // Nm, the lever lying flat
constexpr int POLES = 50, COUNTS = ENCODER_STEPS;  // pole pairs, steps in one turn of the motor
/// 1 when the encoder counts against the phases of the motor: to be found out on the first motor, docs/5-electronics.mdx.
constexpr int ENCODER_INVERTED = 0;

// Limits
constexpr float FORCE_MAX = 8 * GRIP;  // Nm at the axle
constexpr float WATT_MAX = 7;          // copper and push together, or the supply breaks down
constexpr float HEAT_MAX = 2;          // W in the copper, averaged over a minute
constexpr float HEAT_S = 60, RAMP_S = 0.3f;
constexpr float WEAK = 2.5f * GRIP;    // while the lever looks for its zero

// The spring in the chip: it pulls with F when its target stands F / SPRING ahead
constexpr float SPRING = 15, DAMPER = 0.03f;  // Nm/rad and Nms/rad at the lever
constexpr float FLANK_MAX = 15;               // Nm/rad, steepest flank a feel may have
constexpr float ZETA = 0.4f, DAMPING_MIN = 0.01f;
constexpr float LATE_S = 0.4e-3f;             // from a sample to the new target in the chip

constexpr float RAD = 0.01745329252f;
/// Steps of ACTUAL_POSITION: 65536 for each pole pair, PM p. 71.
constexpr float UNITS_PER_DEGREE = 65536.f * POLES * RATIO / 360, UNITS_PER_RAD = UNITS_PER_DEGREE / RAD;
constexpr float WATT_PER_NM2 = OHM / (RATIO * KT * RATIO * KT);

constexpr int milliamps(float nm) { return (int)(nm / (RATIO * KT) * 1000 + 0.5f); }

/// Raw value of a lever for the settings: steps of the encoder from its zero mark, which lies at RAW_ZERO.
constexpr int RAW_ZERO = 8192, RAW_TURN = MODULE_TURN;
static_assert(RAW_ZERO > RAW_TURN / 4 && RAW_ZERO + RAW_TURN / 4 < 0x10000, "a travel to either side of the mark fits into the settings");
constexpr float UNITS_PER_RAW = 65536.f * POLES / COUNTS;
constexpr int raw(int32_t units) { return RAW_ZERO + (int)((float)units / UNITS_PER_RAW + (units < 0 ? -0.5f : 0.5f)); }
constexpr int32_t units(int raw) { return (int32_t)((raw - RAW_ZERO) * UNITS_PER_RAW); }

/// The travel between the hard stops is 88.6 degrees. A stored range far from it gives the feel no middle to start from. From 90 on
/// two zero marks could lie in the travel, and the angle could be a turn of the motor off.
constexpr bool goodTravel(int low, int high) {
  const int steps = high > low ? high - low : low - high;
  return steps > 82 * RAW_TURN / 360 && steps < 90 * RAW_TURN / 360;
}
}  // namespace Drive

/// EXTERNAL_TEMPERATURE of the sensor on the motor (10 kOhm, B 3984) behind 2k2 and 2k2: 2.5 V are 65535, PM p. 84. The converter
/// ends at 1.25 V (DS p. 54), that is 76 degrees, so everything has to happen below.
namespace Heat {
constexpr int BROKEN = 900;    // -30 degrees
constexpr int FADE = 27756;    // 60 degrees: from here on less force
constexpr int STOP = 31027;    // 70 degrees: no force
constexpr int CHIP = 31609;    // 72 degrees: the chip switches the motor off by itself
constexpr int SHORTED = 32500; // 75 degrees, where no motor gets that was stopped at 70

inline float share(int raw) { return raw <= FADE ? 1 : raw >= STOP ? 0 : (float)(STOP - raw) / (STOP - FADE); }
inline int celsius(int raw) {
  const float volt = raw * 2.5f / 65535, ohm = volt > 0.001f ? 3.3f * 2200 / volt - 4400 : 1e7f;
  return (int)lroundf(1 / (1 / 298.15f + logf(ohm / 10000) / 3984) - 273.15f);
}
}  // namespace Heat

/// The force of one lever: the line of its feel, its weight, and the limits. Floating point without a unit for it: no root and
/// no sine here.
class Haptic {
public:
  /// 0 in the settings is a lever without force.
  bool matches(int number, int strength, int extra) const {
    return feel == number && gain == strength && drag == extra;
  }
  bool choose(int number, int strength = 100, int extra = 0) {
    gain = strength;
    drag = extra;
    feel = number;
    n = 0;
    restart();
    if (gain < 25 || gain > 100 || drag < 0 || drag > 100) return false;
    if (number < 1 || number > FEEL_COUNT) return false;
    const Feel& f = FEELS[number - 1];
    if (f.count < 2 || f.count > FEEL_POINTS) return false;
    for (int i = 0; i < f.count; i++) {
      at[i] = f.points[i].deg * (0.01f * Drive::RAD);
      torque[i] = f.points[i].newton * (0.01f * Drive::GRIP) * (gain * 0.01f);
      if (!i) continue;
      slope[i - 1] = (torque[i] - torque[i - 1]) / (at[i] - at[i - 1]);
      // Only a flank that pulls back swings, so only it is damped. Free travel stays light.
      damping[i - 1] = slope[i - 1] < 0 ? fmaxf(Drive::DAMPING_MIN, 2 * Drive::ZETA * sqrtf(-slope[i - 1] * Drive::INERTIA)) : Drive::DAMPING_MIN;
      if (!(at[i] > at[i - 1]) || !(-slope[i - 1] <= Drive::FLANK_MAX)) return false;
    }
    n = f.count;
    return true;
  }
  int chosen() const { return feel; }
  bool ready() const { return n > 0; }

  /// The force fades in again. The motor stays as warm as it is.
  void restart() { known = false, ramp = 0, line = 0; }

  /// From the angle now (rad from the middle, positive away from the driver) to the place of the target of the spring in the chip.
  /// `dt` is the time since the last sample in seconds, `share` lowers the force of a warm motor,
  /// `most` is what the supply has for it in W.
  float step(float x, float dt, float share, float most = Drive::WATT_MAX, const ForceCurve* curve = nullptr) {
    if (!known || dt > 0.01f) seen = x, speed = 0, ramp = 0, known = true;  // after a pause the old speed says nothing
    const float blend = 300 * dt;
    speed += blend / (1 + blend) * ((x - seen) / dt - speed);
    seen = x;
    const float ahead = x + speed * (Drive::LATE_S + dt / 2);

    while (line < n - 2 && ahead > at[line + 1]) line++;
    while (line > 0 && ahead < at[line]) line--;
    float f = ahead <= at[0] ? torque[0] : ahead >= at[n - 1] ? torque[n - 1] : torque[line] + slope[line] * (ahead - at[line]);
    if (curve) {
      // Only a validated, locally interpolated table can replace the static
      // grip force. Gravity, start ramp, heat and supply limits below still apply.
      const float scale = curve->trial ? .25f : curve->strength * .01f;
      f = curve->force(ahead / Drive::RAD, speed) * Drive::GRIP * scale;
    }
    ramp = fminf(1, ramp + dt / Drive::RAMP_S);
    f = (f - Drive::WEIGHT * ahead) * ramp;  // sin(x) = x, 10 % off at 44 degrees

    // What the motor may hold for ever takes over from what it may give for some seconds.
    const float warm = fminf(1, fmaxf(0, 4 * (heat / Drive::HEAT_MAX - 0.75f)));
    f = clamp(f, (Drive::FORCE_MAX - warm * (Drive::FORCE_MAX - held)) * share);
    const float copper = f * f * Drive::WATT_PER_NM2, watt = copper + fmaxf(0, f * speed);
    most = fminf(most, Drive::WATT_MAX);
    if (watt > most) f *= most / watt;
    heat += (copper - heat) * dt / Drive::HEAT_S;
    force = f;
    // The spring lags behind a moving lever, and its damper brakes more than most feels want: both taken off again.
    const float compensation = curve ? Drive::DAMPER * .25f * (1 - curve->damping * .01f)
                                     : fmaxf(0, Drive::DAMPER - damping[line]) * (1 - drag * .01f);
    return ahead + (f + compensation * speed) / Drive::SPRING;
  }

  float heat = 0, force = 0;  // W, Nm

private:
  float held = sqrtf(Drive::HEAT_MAX / Drive::WATT_PER_NM2);  // Nm that make HEAT_MAX in the copper

  int gain = 100, drag = 0;
  int feel = -1, n = 0, line = 0;
  float at[FEEL_POINTS] = {}, torque[FEEL_POINTS] = {}, slope[FEEL_POINTS] = {}, damping[FEEL_POINTS] = {};
  float seen = 0, speed = 0, ramp = 0;
  bool known = false;

  static float clamp(float v, float limit) { return fminf(limit, fmaxf(-limit, v)); }
};

// ---- The chip of one module

enum class MotorState : uint8_t { Absent, Starting, Searching, Running, Resting };
/// Why a lever has no force, or no angle. Their texts are in motor_text.h, in the same order.
enum class MotorFault : uint8_t { None, Silent, Garbled, Refused, Driver, MotorHot, ChipHot, SensorBroken, SensorShorted, NoZeroMark, Held, WrongWay, Range, Restarted, Charger, Count };

/// What the rest of the firmware wants from a module.
struct MotorOrders {
  const ForceCurve* curve = nullptr;  // core 1 snapshot, stable until the next order
  uint32_t curveId = 0;
  bool wanted = false;  // a lever in the settings uses it
  bool power = true;    // the charger is strong enough for this motor too
  float watt = Drive::WATT_MAX;  // what the supply has for this motor
  uint8_t strength = 100, damping = 0;
  int feel = 0;         // 0: no force
  int low = 0, high = 0;  // raw values of the stored ends, both 0: not calibrated
  uint8_t outputs = 0;  // bits 0 to 2 are the lamps, bit 3 is the glow of all three
};

struct MotorView {
  MotorState state = MotorState::Absent;
  MotorFault fault = MotorFault::None;
  uint16_t refused = 0;      // number of the setting the chip did not take, or its GDRV_ERROR_FLAGS folded
  uint16_t temperature = 0;  // raw, 0: not read yet
  uint32_t reads = 0, lost = 0;
};

/// One question on the bus and how long to wait for its answer. An answer is as long as its question.
struct Talk {
  uint8_t bytes[Tmc::BYTES];
  uint8_t length = 0;
  bool fast = true;  // 1 Mbit/s, or 115200 bit/s for a chip that has no crystal clock yet
  uint32_t waitUs = 3000;
};

/// A time to wait. It is forgotten once it is over: the clock of microseconds starts again at 0 every 71 minutes.
struct Pause {
  uint32_t sinceUs = 0, lengthUs = 0;
  void start(uint32_t us, uint32_t length) { sinceUs = us, lengthUs = length; }
  bool over(uint32_t us) {
    if (us - sinceUs >= lengthUs) lengthUs = 0;
    return !lengthUs;
  }
};

struct BootRow {
  Tmc::Boot command;
  uint32_t value, mask = 0;  // WRITE: these bits of what was read before. READ: bits that have to be `value`
};
struct Row {
  Tmc::Operation operation;
  uint16_t type;
  int32_t value;
};

class LeverModule {
public:
  static constexpr uint32_t LOST_US = 25000;  // without an answer: the chip has stopped its motor by then, see HEARTBEAT_MS
  static constexpr int HEARTBEAT_MS = 25;
  static constexpr uint32_t ALIGN_US = 1000000;  // ABN_1_INIT_DELAY, PM p. 48: no alignment takes less
  static constexpr int32_t FAR = 1 << 30;     // ACTUAL_POSITION until the zero mark sets it to 0
  static constexpr uint32_t TRY_AGAIN_US = 10000000, BLOCKED_US = 500000;

  MotorOrders orders;
  MotorView view;
  uint8_t pressed = 0;       // contacts, bit 0 is GPIO10
  int32_t position = 0;      // steps from the zero mark
  uint32_t sampledUs = 0;
  bool angleKnown = false;   // `position` is the place of the lever
  Haptic haptic;
  uint32_t lastCurve = 0;

  explicit LeverModule(uint8_t address = 3) : address(address) {}

  bool present() const { return stage > Stage::Ready; }
  bool joining() const { return stage >= Stage::Probe && stage < Stage::Ready; }
  bool running() const { return stage >= Stage::Contact; }
  bool waitsForGo() const { return stage == Stage::Ready; }
  /// It has a sample and the chip waits for the target made from it.
  bool inHurry() const { return stage == Stage::Write || stage == Stage::SearchWrite; }

  void forget(MotorFault why = MotorFault::None) {
    // Perhaps only its answers are lost. The manual does not say whether talk with its neighbour counts for its heartbeat.
    farewell = stage >= Stage::Set ? 3 : 0;
    stage = Stage::Gone;
    limp = forced = false;
    view.state = MotorState::Absent, view.fault = why, view.temperature = 0;
    pressed = 0, outputs = 0, angleKnown = false, aside = false, misses = 0;
  }
  /// `probe` whether a chip still runs with the address it had, or give one to a chip that has just been reset. That goes over the
  /// slow bus, so never while another one runs on this side: it would not understand it.
  void join(bool probe, uint32_t us) {
    const MotorFault why = view.fault;
    forget(why);
    farewell = 0;
    enter(probe ? Stage::Probe : Stage::Name, us);
  }
  void go(uint32_t us) { enter(Stage::Go, us); }
  /// Its reset line is down: there is nobody to talk to.
  void drop() { forget(view.fault), farewell = 0; }

  /// The question that keeps the chip awake for the time core 1 has to stand still, without a force once it had one.
  bool standStill(uint8_t* out) const {
    if (stage < Stage::Set) return false;
    if (stage >= Stage::Arm && stage < Stage::Errors && !limp) Tmc::frame(out, address, Tmc::SAP, Tmc::TARGET_TORQUE, 0, 0);
    else Tmc::frame(out, address, Tmc::GAP, Tmc::STATUS_FLAGS, 0, 0);
    return true;
  }

  /// A target from before the pause belongs to a place where the lever may no longer be: ask for the angle first.
  void goOn(uint32_t us) {
    heardUs = us;
    if (stage == Stage::Write) stage = Stage::Read;
    if (stage == Stage::SearchWrite) stage = Stage::SearchRead;
  }

  /// The next question, false while there is none.
  bool next(uint32_t us, Talk& t) {
    if (stage == Stage::Gone && farewell) {
      farewell--;
      t = {};
      ask(t, Tmc::SAP, Tmc::COMMUTATION_MODE, Tmc::MODE_OFF);
      return true;
    }
    if (stage == Stage::Gone || stage == Stage::Ready || !quiet.over(us)) return false;
    t = {};
    if (aside || stage == Stage::Rest) {
      if (rest.over(us) && stage == Stage::Rest && !aside && !latched && orders.wanted && orders.power && view.temperature < Heat::FADE) enter(Stage::Clear, us);
      else return askAside(t), true;
    }
    switch (stage) {
      case Stage::Probe: ask(t, Tmc::GAP, Tmc::STATUS_FLAGS); break;
      case Stage::Name:
        // Byte 0 the pin (1 = GPIO8), byte 1 the pause around an answer, then who asks and the new address, DS p. 86
        boot(t, Tmc::NEW_ADDRESS, Tmc::BOOTSTRAP_RS485, (uint32_t)address << 24 | (uint32_t)Tmc::HOST << 16 | PAUSE << 8 | 1);
        t.fast = false;
        break;
      case Stage::Boot: {
        const BootRow& row = BOOT[at];
        boot(t, address, row.command, row.command != Tmc::READ_32 && row.mask ? (last & ~row.mask) | row.value : row.value);
        t.fast = at > BAUD_ROW;
        break;
      }
      case Stage::Go: boot(t, address, GO[at].command, GO[at].value); break;
      case Stage::Contact: ask(t, Tmc::GAP, Tmc::STATUS_FLAGS); break;
      case Stage::Set: ask(t, SETTINGS[at].operation, SETTINGS[at].type, SETTINGS[at].value); break;
      case Stage::Clear: ask(t, Tmc::SAP, CLEAR[at].type, CLEAR[at].value); break;
      case Stage::Sensor: ask(t, Tmc::GAP, Tmc::EXTERNAL_TEMPERATURE); break;
      case Stage::Align: ask(t, Tmc::SAP, Tmc::COMMUTATION_MODE, Tmc::MODE_ABN); break;
      case Stage::Aligned: ask(t, Tmc::GAP, Tmc::ABN_1_INIT_STATE); break;
      case Stage::Arm: ask(t, Tmc::SAP, ARM[at].type, ARM[at].value); break;
      case Stage::SearchRead:
      case Stage::Read: ask(t, Tmc::GAP, Tmc::ACTUAL_POSITION); break;
      case Stage::SearchWrite: ask(t, Tmc::SAP, Tmc::TARGET_POSITION, target); break;
      case Stage::Strong: ask(t, Tmc::SAP, STRONG[at].type, STRONG[at].value); break;
      case Stage::Write:
        if (limp) ask(t, Tmc::SAP, Tmc::COMMUTATION_MODE, Tmc::MODE_OFF);
        else ask(t, Tmc::SAP, forced ? Tmc::TARGET_POSITION : Tmc::TARGET_TORQUE, forced ? target : 0);
        break;
      case Stage::Errors: ask(t, Tmc::GAP, at ? Tmc::GDRV_ERROR_FLAGS : Tmc::ERROR_FLAGS); break;
      case Stage::Off: ask(t, Tmc::SAP, Tmc::COMMUTATION_MODE, Tmc::MODE_OFF); break;
      default: return false;
    }
    return true;
  }

  /// The answer to the last question. `n` is 0 or less than asked for when it did not come.
  void heard(const uint8_t* in, int n, uint32_t us) {
    if (stage == Stage::Gone) return;
    uint32_t value = 0;
    uint8_t status;
    if (stage < Stage::Contact && stage != Stage::Probe) {
      status = n == Tmc::BOOT_BYTES && Tmc::bootAnswer(in, address, value) ? Tmc::REPLY_OK : 0;
    } else {
      int32_t v = 0;
      status = n == Tmc::BYTES ? Tmc::answer(in, address, operation, v) : 0;
      value = (uint32_t)v;
    }
    view.reads++;
    if (!status) return miss(n > 0, us);
    heardUs = us;
    misses = 0;
    if (aside || stage == Stage::Rest) return heardAside(status, (int32_t)value);
    // Outside the search and the drive a refusal is a mistake in this program, there the motor is off for a reason.
    if (status != Tmc::REPLY_OK) {
      if (stage >= Stage::Align && stage < Stage::Errors) return enter(Stage::Errors, us);
      return give(MotorFault::Refused, asked, us);
    }
    take(value, us);
    aside = stage >= Stage::Clear && !inHurry() && stage != Stage::Errors;
  }

private:
  // In the order of a start. Up to Go the bootloader answers, from Contact on the parameter mode.
  enum class Stage : uint8_t { Gone, Probe, Name, Boot, Ready, Go, Contact, Set, Clear, Sensor, Align, Aligned, Arm, SearchRead, SearchWrite, Strong, Read, Write, Errors, Off, Rest };

  static constexpr uint32_t PAUSE = 4;  // before and after an answer, so that the driver of the Pico has let go of the bus. The data sheet names no unit
  /// The boot settings, DS p. 88 to 92 and PM p. 12 to 16, and the way round erratum EDS-3 (DS p. 104) for the pins that start as something else.
  static constexpr BootRow BOOT[] = {
      {Tmc::SET_BANK, Tmc::BANK_CONFIG},
      {Tmc::SET_ADDRESS, Tmc::CONFIG + 24},
      {Tmc::WRITE_32, 99 | 3 << 9 | 1 << 13 | 1 << 16 | 15 << 18},  // clock: crystal of 16 MHz, PLL
      {Tmc::READ_32, 1u << 30, 1u << 30},                           // PLL_STATUS
      {Tmc::SET_ADDRESS, Tmc::CONFIG + 0},
      {Tmc::WRITE_16, 3 | 1 << 8},  // VEXT1 5 V for the encoder, a short of it is a fault
      {Tmc::SET_ADDRESS, Tmc::CONFIG + 16},
      {Tmc::WRITE_16, 1 << 2 | 1 << 3 | 1 << 4 | 1 << 9},  // outputs: three lamps and the glow
      {Tmc::SET_ADDRESS, Tmc::CONFIG + 22},
      {Tmc::WRITE_16, 7 << 9 | 1 << 15},  // pull-ups of GPIO16 to 18 as they are, GPIO5 is AIN3
      {Tmc::SET_ADDRESS, Tmc::CONFIG + 32},
      {Tmc::WRITE_16, 1 << 1 | 2 << 10 | 1 << 12 | 1 << 14},  // encoder on GPIO17, 13 and 14
      {Tmc::SET_ADDRESS, Tmc::CONFIG + 36},
      {Tmc::WRITE_16, 1 << 4 | 18 << 5},  // brake chopper on GPIO18, watchdog of the chip on
      {Tmc::SET_ADDRESS, Tmc::CONFIG + 6},
      {Tmc::WRITE_16, 1 << 1 | 1 << 5 | 5 << 7},  // no SPI, BL_UART_TXEN on GPIO8, 1 Mbit/s from the next frame on
      {Tmc::SET_BANK, Tmc::BANK_RAM},
      {Tmc::SET_ADDRESS, 0x48013000},
      {Tmc::READ_32, 0},
      {Tmc::WRITE_32, 0x00011100, 0x00FFFF00},  // GPIO2 to 4 are pins, GPIO5 is analog
      {Tmc::SET_ADDRESS, 0x48013004},
      {Tmc::READ_32, 0},
      {Tmc::WRITE_32, 0, 0xF0000FF0},  // GPIO9, 10 and 15
      {Tmc::SET_ADDRESS, 0x48013008},
      {Tmc::READ_32, 0},
      {Tmc::WRITE_32, 0, 0x0000000F},  // GPIO16
      {Tmc::SET_BANK, Tmc::BANK_CONFIG},
      {Tmc::SET_ADDRESS, Tmc::CONFIG + 8},
  };
  static constexpr int BAUD_ROW = 15, CLOCK_ROW = 2, ROWS = sizeof(BOOT) / sizeof(BootRow);
  static constexpr BootRow GO[] = {{Tmc::WRITE_16, 2 | 1 << 3 | 1 << 12}};  // parameter mode, start

  /// Gains that make the position loop of the chip a spring with SPRING and DAMPER at the lever. A speed of 1 rad/s at the lever is
  /// 218741 internal steps for each 1:1 of the belt (PM p. 64), a current of 1 mA is 1024 / 78 raw ones (PM p. 40). That the speed loop works in raw current
  /// is read from PM figure 13 and 15, not written there: check the stiffness on the first motor.
  static constexpr float SPEED_UNITS = 218741 * Drive::RATIO, RAW_PER_MA = 1024 / 78.f;
  static constexpr int POSITION_GAIN = (int)(Drive::SPRING / Drive::DAMPER * SPEED_UNITS / Drive::UNITS_PER_RAD + 0.5f);
  static constexpr int VELOCITY_GAIN = (int)(Drive::DAMPER / (Drive::RATIO * Drive::KT) * 1000 * RAW_PER_MA / SPEED_UNITS * 16777216 + 0.5f);

  static constexpr Row SETTINGS[] = {
      {Tmc::SGP, Tmc::HEARTBEAT_TIMEOUT, HEARTBEAT_MS},
      {Tmc::SGP, Tmc::HEARTBEAT_CONFIG, 1},  // of the UART
      {Tmc::SAP, Tmc::COMMUTATION_MODE, Tmc::MODE_OFF},
      {Tmc::SAP, Tmc::EXTERNAL_TEMPERATURE_SHUTDOWN, Heat::CHIP},
      {Tmc::SAP, Tmc::CHIP_TEMPERATURE_SHUTDOWN, 24344},  // 125 degrees, PM p. 84
      {Tmc::SAP, Tmc::BRAKE_CHOPPER_VOLTAGE_LIMIT, 225},  // 22.5 V, measured with 3 %: it also lets go above the 21 V of a charger, 0.5 V lower
      {Tmc::SAP, Tmc::BRAKE_CHOPPER_ENABLE, 1},
      {Tmc::SAP, Tmc::MOTOR_TYPE, 2},  // stepper
      {Tmc::SAP, Tmc::MOTOR_POLE_PAIRS, Drive::POLES},
      {Tmc::SAP, Tmc::MOTOR_PWM_FREQUENCY, 20000},
      {Tmc::SAP, Tmc::PWM_SWITCHING_SCHEME, 0},
      {Tmc::SAP, Tmc::OUTPUT_VOLTAGE_LIMIT, 14745},  // 90 % of the supply
      {Tmc::SAP, Tmc::ADC_I1_INVERTED, 0},           // PM table 27
      {Tmc::SAP, Tmc::ADC_I3_INVERTED, 0},
      {Tmc::SAP, Tmc::CURRENT_SCALING_FACTOR, 78},  // 50 mOhm, gain 10, peak values, before any current
      {Tmc::SAP, Tmc::MAX_FLUX, Drive::milliamps(3 * Drive::GRIP)},
      {Tmc::SAP, Tmc::OPENLOOP_CURRENT, Drive::milliamps(3 * Drive::GRIP)},  // turns the rotor by up to 3.6 degrees, once
      {Tmc::SAP, Tmc::TORQUE_P, 352},  // for 2.3 Ohm and 4.4 mH, settles in 0.2 ms
      {Tmc::SAP, Tmc::TORQUE_I, 2355},
      {Tmc::SAP, Tmc::ABN_1_STEPS, Drive::COUNTS},
      {Tmc::SAP, Tmc::ABN_1_DIRECTION, Drive::ENCODER_INVERTED},
      {Tmc::SAP, Tmc::ABN_1_INIT_METHOD, 1},  // pull the rotor to one place and to the next, without the swing of method 0
      {Tmc::SAP, Tmc::VELOCITY_LOOP_DOWNSAMPLING, 0},
      {Tmc::SAP, Tmc::VELOCITY_METER_SWITCH_THRESHOLD, 265306},  // PM p. 66 for 20 kHz
      {Tmc::SAP, Tmc::VELOCITY_METER_SWITCH_HYSTERESIS, 26530},
      {Tmc::SAP, Tmc::VELOCITY_NORM_P, 3},
      {Tmc::SAP, Tmc::VELOCITY_P, VELOCITY_GAIN},
      {Tmc::SAP, Tmc::VELOCITY_I, 0},
      {Tmc::SAP, Tmc::POSITION_NORM_P, 0},
      {Tmc::SAP, Tmc::POSITION_P, POSITION_GAIN},
      {Tmc::SAP, Tmc::OCP_UVW_LOW_THRESHOLD, 1},  // 125 mV over a transistor, about 5 A
      {Tmc::SAP, Tmc::OCP_UVW_HIGH_THRESHOLD, 1},
      {Tmc::SAP, Tmc::OCP_Y2_LOW_THRESHOLD, 1},
      {Tmc::SAP, Tmc::OCP_Y2_HIGH_THRESHOLD, 1},
  };
  /// Before every start of the motor.
  static constexpr Row CLEAR[] = {
      {Tmc::SAP, Tmc::COMMUTATION_MODE, Tmc::MODE_OFF},
      {Tmc::SAP, Tmc::MAX_TORQUE, Drive::milliamps(Drive::WEAK)},
      {Tmc::SAP, Tmc::ERROR_FLAGS, -1},
      {Tmc::SAP, Tmc::GDRV_ERROR_FLAGS, -1},
  };
  static constexpr Row ARM[] = {{Tmc::SAP, Tmc::ACTUAL_POSITION, FAR}, {Tmc::SAP, Tmc::ABN_1_CLEAR_ON_NEXT_NULL, 1}};
  static constexpr Row STRONG[] = {{Tmc::SAP, Tmc::ABN_1_CLEAR_ON_NEXT_NULL, 0}, {Tmc::SAP, Tmc::MAX_TORQUE, Drive::milliamps(Drive::FORCE_MAX)}};
  template <class T, int N> static constexpr int count(const T (&)[N]) { return N; }

  static constexpr float SEARCH_SPEED = 20 * Drive::UNITS_PER_DEGREE / 1e6f;  // steps in a microsecond, 20 degrees in a second
  static constexpr int32_t LEAD = (int32_t)(1.5f * Drive::UNITS_PER_DEGREE), DEGREE = (int32_t)Drive::UNITS_PER_DEGREE;
  static constexpr int SENSOR_READS = 8;
  static constexpr uint8_t PINS_IN[] = {10, 15, 16}, PINS_OUT[] = {2, 3, 4, 9};
  /// What is asked between two rounds of the lever: contacts 0 to 2, then the temperature or the errors.
  static constexpr int TEMPERATURE = 3, ERRORS = 7, ASIDES = 8;

  uint8_t address;
  Stage stage = Stage::Gone;
  uint8_t at = 0, operation = 0, outputs = 0, asideTurn = 0, driverFaults = 0, settingTo = 0, spoiled = 0, markMisses = 0;
  uint16_t asked = 0;
  int8_t settingOutput = -1;  // pin in PINS_OUT that is being set
  int misses = 0;
  bool aside = false, forced = false;
  bool limp = false;     // the angle is good, the motor stays off
  bool latched = false;  // no more tries
  bool pinRefused = false;
  uint8_t farewell = 0;  // how often a module that is given up is still told to switch its motor off
  int lastMiddle = 0;
  uint32_t last = 0, heardUs = 0;
  Pause quiet, rest;  // until the next question, until the next try
  int32_t target = 0;
  // The search
  int32_t from = 0, seen = 0, mark = 0, home = 0, low = 0, high = 0, place = 0;
  int8_t way = 1;
  bool turned = false, returning = false;
  bool zeroed = false, counts = false;  // the mark was found, the encoder has moved
  bool obeyed = false;                  // the lever has gone where its motor pushed
  uint32_t markUs = 0;

  void enter(Stage s, uint32_t us) {
    stage = s, at = 0, misses = 0, aside = false;
    heardUs = us;
    quiet = {};
  }
  void boot(Talk& t, uint8_t to, uint8_t command, uint32_t value) {
    asked = command;
    Tmc::bootFrame(t.bytes, to, command, value);
    t.length = Tmc::BOOT_BYTES;
  }
  void ask(Talk& t, uint8_t what, uint16_t type, int32_t value = 0) {
    operation = what, asked = type;
    Tmc::frame(t.bytes, address, what, type, 0, value);
    t.length = Tmc::BYTES;
  }

  void miss(bool garbled, uint32_t us) {
    view.lost++;
    misses++;
    if (stage == Stage::Sensor && garbled) {
      // Two modules with the same number answer at once: they agree on everything but the temperature.
      at = 0;
      if (++spoiled >= 3) return forget(MotorFault::Garbled);
    }
    if (stage < Stage::Set) {  // nothing is running yet: ask again, not too fast
      quiet.start(us, 5000);
      if (misses < (stage == Stage::Contact ? 60 : 10)) return;
      return forget(garbled ? MotorFault::Garbled : MotorFault::Silent);
    }
    // More than one: a single miss after a pause of this core says nothing about the module.
    if (misses >= 3 && us - heardUs > LOST_US) forget(garbled ? MotorFault::Garbled : MotorFault::Silent);
  }

  /// Motor off, and another try later.
  void give(MotorFault why, uint16_t detail, uint32_t us, uint32_t pause = TRY_AGAIN_US) {
    enter(Stage::Off, us);
    view.fault = why, view.refused = detail, view.state = MotorState::Resting;
    angleKnown = limp = false;
    rest.start(us, pause);
  }

  bool advance(int rows) { return ++at < rows; }

  void take(uint32_t value, uint32_t us) {
    switch (stage) {
      case Stage::Probe:
        view.state = MotorState::Starting;
        return enter(Stage::Contact, us);
      case Stage::Name: return enter(Stage::Boot, us);
      case Stage::Boot:
        if (BOOT[at].command == Tmc::READ_32) {
          last = value;
          if ((value & BOOT[at].mask) != BOOT[at].value) return miss(false, us);
        }
        if (at == CLOCK_ROW || at == BAUD_ROW) quiet.start(us, 15000);  // the clock takes some ms, and nothing may be sent meanwhile
        if (!advance(ROWS)) enter(Stage::Ready, us);
        return;
      case Stage::Go:
        view.state = MotorState::Starting;
        enter(Stage::Contact, us);
        quiet.start(us, 20000);
        return;
      case Stage::Contact:
        if (!(value & Tmc::ADC_CALIBRATED)) return miss(false, us);
        if (!(value & Tmc::ABN1_AVAILABLE)) return give(MotorFault::Refused, Tmc::STATUS_FLAGS, us);
        return enter(Stage::Set, us);
      case Stage::Set:
        if (!advance(count(SETTINGS))) enter(Stage::Clear, us);
        return;
      case Stage::Clear:
        if (advance(count(CLEAR))) return;
        enter(Stage::Sensor, us);
        spoiled = 0;
        return;
      case Stage::Sensor:
        view.temperature = (uint16_t)value;
        if (advance(SENSOR_READS)) return;
        if (!orders.wanted || !orders.power) return give(orders.wanted ? MotorFault::Charger : MotorFault::None, 0, us);
        if (value >= (uint32_t)Heat::STOP) return give(value >= (uint32_t)Heat::SHORTED ? MotorFault::SensorShorted : MotorFault::MotorHot, 0, us);
        view.state = MotorState::Searching;
        return enter(Stage::Align, us);
      case Stage::Align:
        enter(Stage::Aligned, us);
        rest.start(us, 8000000);
        return;
      case Stage::Aligned:
        // Earlier it may still be the answer of the alignment before this one.
        if (value == (uint32_t)Tmc::INIT_DONE && us - rest.sinceUs >= ALIGN_US) return enter(Stage::Arm, us);
        if (rest.over(us)) give(MotorFault::Refused, Tmc::ABN_1_INIT_STATE, us);
        return;
      case Stage::Arm:
        if (advance(count(ARM))) return;
        enter(Stage::SearchRead, us);
        from = seen = mark = low = high = place = FAR, way = 1, turned = returning = zeroed = counts = obeyed = false, markUs = sampledUs = us;
        return;
      case Stage::SearchRead: return search((int32_t)value, us);
      case Stage::SearchWrite: stage = Stage::SearchRead; return;
      case Stage::Strong:
        if (advance(count(STRONG))) return;
        enter(Stage::Read, us);
        view.state = MotorState::Running, view.fault = MotorFault::None;
        forced = limp = false;
        haptic.restart();
        return;
      case Stage::Read: return drive((int32_t)value, us);
      case Stage::Write: stage = Stage::Read; return;
      case Stage::Errors: return errors(value, us);
      case Stage::Off: return enter(Stage::Rest, us);
      default: return;
    }
  }

  /// Slow and weak towards the zero mark. A stop or a hand turns it round once, after that it lets go and tries again later.
  void search(int32_t now, uint32_t us) {
    const uint32_t passed = us - sampledUs;
    sampledUs = us;
    if (!zeroed && now < FAR / 2 && now > -FAR / 2) {
      zeroed = true;
      home = from - seen;
      low = high = mark = place = now, markUs = us;
    }
    if (now < low) low = now;
    if (now > high) high = now;
    counts |= high - low > DEGREE / 2;
    // An unplugged encoder can show its mark all the time (am26lv32e.pdf, open inputs read high): a zero counts only once the
    // angle has changed. A lever that stands on its mark goes on until then.
    if (zeroed && counts && !returning) {
      // Back to where the lever stood, so that the driver finds it as it was left.
      returning = true;
      way = home < now ? -1 : 1;
      mark = place = now, markUs = us;
    }
    if (returning && (home - now) * way <= DEGREE / 2) return enter(Stage::Strong, us);
    if ((now - mark) * way > DEGREE) mark = now, markUs = us, obeyed = true;
    const bool wrong = (now - mark) * way < -3 * DEGREE;
    if (wrong || us - markUs > BLOCKED_US) {
      // First of all: the chip calls its alignment done even when a hand kept the motor from turning, and then the force has the
      // wrong sign. Only a lever that has followed its motor may get the full force.
      if (wrong) return give(MotorFault::WrongWay, 0, us);
      if (returning) return obeyed ? enter(Stage::Strong, us) : give(MotorFault::Held, 0, us);  // a hand has it, but the zero is known
      if (turned) {
        const bool all = high - low > 70 * DEGREE;
        // The mark comes once in a turn of the motor, and that is more than the travel. Three tries, then the belt has to be moved.
        if (all) latched = ++markMisses >= 3;
        return give(all ? MotorFault::NoZeroMark : MotorFault::Held, 0, us);
      }
      turned = true, way = -way, mark = place = now, markUs = us;
    }
    seen = now;
    // The target goes at its own speed, but never far from the lever: a hand feels no spring that gets stronger.
    place += way * (int32_t)(SEARCH_SPEED * passed);
    if (place > now + LEAD) place = now + LEAD;
    if (place < now - LEAD) place = now - LEAD;
    target = place;
    stage = Stage::SearchWrite;
  }

  void drive(int32_t now, uint32_t us) {
    const float dt = (us - sampledUs) * 1e-6f;
    // The travel is 89 degrees and the mark lies in it. No hand is faster than 100 rad/s, and 25 degrees are for a pause of this core
    // between the sample and here.
    if (now > 95 * DEGREE || now < -95 * DEGREE || (angleKnown && fabsf((float)(now - position)) > (25 * Drive::UNITS_PER_DEGREE + 100 * Drive::UNITS_PER_RAD * dt))) return give(MotorFault::Restarted, 0, us, 1000000);
    position = now, sampledUs = us;
    angleKnown = true;
    stage = Stage::Write;
    if (limp) return;
    if (!orders.power) return give(MotorFault::Charger, 0, us);
    const bool set = orders.low != orders.high, fits = Drive::goodTravel(orders.low, orders.high);
    const int middle = (orders.low + orders.high) / 2;
    if (!haptic.matches(orders.feel, orders.strength, orders.damping)) haptic.choose(orders.feel, orders.strength, orders.damping);
    view.fault = sensorFault();
    const bool was = forced && middle == lastMiddle && lastCurve == orders.curveId;
    lastCurve = orders.curveId;
    forced = view.fault == MotorFault::None && set && fits && haptic.ready();
    lastMiddle = middle;
    if (view.fault == MotorFault::None && set && !fits && haptic.ready()) view.fault = MotorFault::Range;
    if (!forced) return;
    if (!was) haptic.restart();
    // Which way the encoder counts shows in the stored ends.
    const float sign = (orders.high > orders.low) != FEELS[orders.feel - 1].releasedAway ? 1 : -1;
    const int32_t zero = Drive::units(middle);
    const float x = sign * (now - zero) / Drive::UNITS_PER_RAD;
    target = zero + (int32_t)(sign * haptic.step(x, dt < 0.0002f ? 0.0002f : dt, Heat::share(view.temperature), orders.watt, orders.curve) * Drive::UNITS_PER_RAD);
  }
  MotorFault sensorFault() const {
    const int t = view.temperature;
    // Once stopped it stays so until the motor has cooled down to where the force would fade.
    if (view.fault == MotorFault::MotorHot && t > Heat::FADE) return MotorFault::MotorHot;
    return t < Heat::BROKEN ? MotorFault::SensorBroken : t >= Heat::SHORTED ? MotorFault::SensorShorted : t >= Heat::STOP ? MotorFault::MotorHot : MotorFault::None;
  }

  /// The chip has switched its motor off, or did not take a target.
  void errors(uint32_t flags, uint32_t us) {
    if (!at) {
      last = flags;
      if (flags & Tmc::ERROR_DRIVER) return (void)(at = 1);
    }
    const MotorFault why = last & Tmc::ERROR_DRIVER ? MotorFault::Driver : last & Tmc::ERROR_MOTOR_HOT ? MotorFault::MotorHot : last & Tmc::ERROR_CHIP_HOT ? MotorFault::ChipHot : MotorFault::None;
    const uint16_t detail = why == MotorFault::Driver ? (uint16_t)(flags | flags >> 16) : 0;
    if (why != MotorFault::None && angleKnown) {
      // The encoder still counts. The lever goes on without its motor until the desk starts again: a search for the zero would
      // take it out of the hand of somebody who drives.
      limp = true, forced = false;
      view.fault = why, view.refused = detail, view.state = MotorState::Resting;
      return enter(Stage::Read, us);
    }
    // Three times, then only a restart of the desk helps: a short does not go away by itself.
    if (why == MotorFault::Driver) latched = ++driverFaults >= 3;
    if (why != MotorFault::None) return give(why, detail, us, why == MotorFault::ChipHot ? 3 * TRY_AGAIN_US : TRY_AGAIN_US);
    give(MotorFault::Restarted, 0, us, 1000000);
  }

  void askAside(Talk& t) {
    // After a refused lamp another question first: the temperature must not wait for it.
    for (settingOutput = pinRefused ? -1 : 3; settingOutput >= 0; settingOutput--) {
      const uint8_t bit = 1 << settingOutput;
      if (!((outputs ^ orders.outputs) & bit)) continue;
      settingTo = orders.outputs & bit ? 1 : 0;
      return ask(t, Tmc::SIO, PINS_OUT[settingOutput], settingTo);
    }
    if (asideTurn == ERRORS) return ask(t, Tmc::GAP, Tmc::ERROR_FLAGS);
    if (asideTurn == TEMPERATURE) return ask(t, Tmc::GAP, Tmc::EXTERNAL_TEMPERATURE);
    ask(t, Tmc::GIO, PINS_IN[asideTurn % 4]);
  }
  void heardAside(uint8_t status, int32_t value) {
    aside = false;
    if (stage == Stage::Rest) quiet.start(heardUs, 2000);
    pinRefused = settingOutput >= 0 && status != Tmc::REPLY_OK;
    if (settingOutput >= 0) {
      if (status == Tmc::REPLY_OK) outputs = (outputs & ~(1 << settingOutput)) | settingTo << settingOutput;
      return;
    }
    const int turn = asideTurn;
    asideTurn = (asideTurn + 1) % ASIDES;
    if (status != Tmc::REPLY_OK) return;
    if (turn == ERRORS) {
      if (value & Tmc::ERRORS_OFF && !limp && stage > Stage::Align && stage < Stage::Errors) enter(Stage::Errors, heardUs);
    } else if (turn == TEMPERATURE) {
      view.temperature = (uint16_t)value;
      if (view.fault == MotorFault::MotorHot && value >= Heat::SHORTED) view.fault = MotorFault::SensorShorted;  // the chip was first
    } else {
      const uint8_t bit = 1 << (turn % 4);
      pressed = value ? pressed & ~bit : pressed | bit;  // a contact pulls its pin down
    }
  }
};

// ---- All modules

constexpr int SIDES = MODULES / MODULES_PER_SIDE, MOTORS_PER_SIDE = PLACES_PER_SIDE;

/// The wires: wires.cpp on the Pico, a simulation in the tests.
struct MotorWires {
  virtual ~MotorWires() {}
  /// Sends and lets go of the bus at once. What came before is thrown away.
  virtual void send(int side, const uint8_t* data, int n, bool fast) = 0;
  /// Takes what has arrived, at most `most` bytes.
  virtual int receive(int side, uint8_t* data, int most) = 0;
  /// The reset line of the first or the second module, of both sides.
  virtual void run(int line, bool on) = 0;
};

/// Starts the modules one after the other, then asks them in turn. Both sides work side by side: neither waits for the other.
class Motors {
public:
  static constexpr uint32_t RESET_US = 20000, WAKE_US = 100000, RETRY_US = 1000000;

  LeverModule at[SIDES][MOTORS_PER_SIDE] = {{LeverModule(3), LeverModule(5)}, {LeverModule(3), LeverModule(5)}};
  bool searched = false;   // every place was asked once
  uint8_t found = 0;       // since the start, bit per module as the settings count them

  explicit Motors(MotorWires& wires) : wires(wires) {}

  LeverModule* module(int number) {
    return hasPlace(number) ? &at[number / MODULES_PER_SIDE][number % MODULES_PER_SIDE] : nullptr;
  }

  /// 20 V are there and may be used. Without them the lever boards are dead, and the lines go down at once.
  void power(bool on, uint32_t us) {
    if (on == powered) return;
    powered = on;
    if (on) return begin(us);
    down();
    phase = Phase::Off;
  }

  /// As often as possible: an answer waits in the UART, which holds 32 bytes.
  void loop(uint32_t us) {
    if (phase == Phase::Off) return;
    steps(us);
    for (int side = 0; side < SIDES; side++) talk(side, us);
  }

  /// What keeps the chips of a side awake while core 1 stands still. Returns the number of frames.
  int standStill(int side, uint8_t (*out)[Tmc::BYTES]) const {
    int n = 0;
    for (const LeverModule& m : at[side]) n += m.standStill(out[n]);
    return n;
  }
  /// After that every answer that was on its way is old, and nobody was asked for a while.
  void goOn(uint32_t us) {
    for (Line& l : lines) l.asked = nullptr;
    for (auto& side : at) {
      for (LeverModule& m : side) m.goOn(us);
    }
  }

private:
  enum class Phase : uint8_t { Off, Probe, Reset, Wake1, Join1, Wake2, Join2, Run };
  struct Line {
    LeverModule* asked = nullptr;
    bool timed = false;
    uint32_t sinceUs = 0;
    Talk talk;
    uint8_t in[Tmc::BYTES];
    int got = 0, turn = 0;
  };

  MotorWires& wires;
  Line lines[SIDES];
  bool powered = false;
  Phase phase = Phase::Off;
  uint32_t phaseUs = 0, triedUs = 0;
  int only = -1;  // the side that starts again, -1 for both
  bool answered = false;  // one of its modules still has its address

  void enter(Phase p, uint32_t us) { phase = p, phaseUs = us; }
  bool here(int side) const { return only < 0 || only == side; }
  void down() {
    wires.run(0, false), wires.run(1, false);
    for (auto& side : at) {
      for (LeverModule& m : side) m.drop();
    }
    for (Line& l : lines) l.asked = nullptr;
  }
  void begin(uint32_t us) {
    down();
    only = -1;
    enter(Phase::Reset, us);
  }
  bool joining() const {
    for (auto& side : at) {
      for (const LeverModule& m : side) if (m.joining()) return true;
    }
    return false;
  }

  void steps(uint32_t us) {
    const uint32_t passed = us - phaseUs;
    switch (phase) {
      case Phase::Probe:
        answered |= !none(at[only]);  // also one that is given up again before the other has been asked
        if (joining()) return;
        if (answered) return enter(Phase::Run, us);
        wires.run(1, false);
        return enter(Phase::Wake1, us);
      case Phase::Reset:
        if (passed < RESET_US) return;
        wires.run(0, true);
        return enter(Phase::Wake1, us);
      case Phase::Wake1:
        if (passed < (only < 0 ? WAKE_US : 0)) return;
        for (int side = 0; side < SIDES; side++) if (here(side)) at[side][0].join(false, us);
        return enter(Phase::Join1, us);
      case Phase::Join1:
        if (joining()) return;
        wires.run(1, true);
        return enter(Phase::Wake2, us);
      case Phase::Wake2:
        if (passed < WAKE_US) return;
        // A first module that comes back only now has no address either and would take this one: ask only when there is a second.
        for (int side = 0; side < SIDES; side++) if (only < 0 || (only == side && expected(side, 1))) at[side][1].join(false, us);
        return enter(Phase::Join2, us);
      case Phase::Join2:
        if (joining()) return;
        for (int side = 0; side < SIDES; side++) {
          for (int i = 0; i < MOTORS_PER_SIDE; i++) {
            if (!at[side][i].waitsForGo() && !at[side][i].present()) continue;
            found |= 1u << (side * MODULES_PER_SIDE + i);
            if (at[side][i].waitsForGo()) at[side][i].go(us);
          }
        }
        searched = true;
        triedUs = us;
        return enter(Phase::Run, us);
      case Phase::Run:
        for (int m = 0; m < MODULES; m++) found |= (module(m) && module(m)->present()) << m;
        if (us - triedUs < RETRY_US || joining()) return;
        triedUs = us;
        return retry(us);
      default: return;
    }
  }

  static bool none(const LeverModule (&side)[MOTORS_PER_SIDE]) { return !side[0].present() && !side[1].present(); }

  /// A module that fell silent. One that was reset has no address any more, and two of those on a side would answer together.
  void retry(uint32_t us) {
    if (none(at[0]) && none(at[1])) return begin(us);
    for (int side = 0; side < SIDES; side++) {
      if (none(at[side]) && missing(side) && !at[1 - side][1].present()) {
        // After a break of the ribbon both may still run. Only when none does, they start again.
        only = side, answered = false;
        for (LeverModule& m : at[side]) m.join(true, us);
        return enter(Phase::Probe, us);
      }
    }
    // shortcut: a module that lost its supply beside a running one on its side, or while the second place of the other side is
    // in use, comes back only with a restart of the desk. Worth more code when a desk with three motors is built.
    for (int side = 0; side < SIDES; side++) {
      for (int i = 0; i < MOTORS_PER_SIDE; i++) {
        if (at[side][i].orders.wanted && !at[side][i].present()) at[side][i].join(true, us);
      }
    }
  }
  bool expected(int side, int i) const { return at[side][i].orders.wanted || found >> (side * MODULES_PER_SIDE + i) & 1; }
  bool missing(int side) const { return expected(side, 0) || expected(side, 1); }

  void talk(int side, uint32_t us) {
    Line& l = lines[side];
    if (l.asked) {
      l.got += wires.receive(side, l.in + l.got, l.talk.length - l.got);
      if (!l.timed) l.timed = true, l.sinceUs = us;  // only now: `us` can be old when a frame goes out
      if (l.got < l.talk.length && us - l.sinceUs < l.talk.waitUs) return;
      LeverModule* asked = l.asked;
      l.asked = nullptr;
      asked->heard(l.in, l.got, us);
    }
    // First the one whose chip waits for the target made from its last sample, then in turn.
    LeverModule* next = nullptr;
    for (LeverModule& m : at[side]) if (m.inHurry()) next = &m;
    if (next && !next->next(us, l.talk)) next = nullptr;
    for (int i = 0; !next && i < MOTORS_PER_SIDE; i++) {
      LeverModule& m = at[side][l.turn = (l.turn + 1) % MOTORS_PER_SIDE];
      if (m.next(us, l.talk)) next = &m;
    }
    if (!next) return;
    l.got = 0;
    wires.send(side, l.talk.bytes, l.talk.length, l.talk.fast);
    l.timed = false;
    l.asked = next;
  }
};
