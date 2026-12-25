// The motor of a haptic lever as far as it can be tested without hardware: start-up checks, correction of the sensors,
// voltages of the coils, rest and faults. The simulation in prototypes/haptic-lever and haptic.ino run the same code.
//
// The driver is a TMC5160 in StealthChop with a fixed amplitude and direct mode (data sheet, chapter 21): it puts a
// signed voltage on each coil. It measures no current, so the voltage for a current is calculated here.
#pragma once
#include "control.h"

namespace haptic {

constexpr float HERTZ = 5000;
constexpr float COUNTS = 65536;                              // of a sensor per turn
constexpr float TURN = 360 * RAD;
constexpr int CODE_MAX = 255;                                // register value for the whole supply on a coil; 9 bits with sign
constexpr float OHM_ALL = OHM + 0.1f;                        // with two transistors and the sense resistor of the module
constexpr float SHUNT = 0.33f;                               // ohm between the ground of the driver module and ground, where its current is read
constexpr float DEAD_VOLT = 0.2f;                            // lost while both transistors are off: 167 ns, twice in 28 us, of 17 V
constexpr float STEP_MAX = 0.08f;                            // A in one step: the field of the coils takes its energy from a small capacitor
// The limiter in the power board lets 0.23 A through and has about 15 V left then, 0.2 A at worst. Less than that goes into the
// coils, and less again while the voltage falls: from POWER_VOLTS on nothing, before the output switches itself off.
constexpr float POWER_MAX = 2.6f, POWER_VOLTS = 12.5f, POWER_SLOPE = 1.3f;  // W, V, W/V
constexpr float SENSOR_LATE = 40e-6f, OUTPUT_LATE = 140e-6f;  // s
constexpr float SETUP_AMPS = 0.3f;                           // 2.9 N at the grip
constexpr float SETUP_SPEED = 6;                             // electrical turns per second, 14 degrees of the lever
constexpr float TRAVEL = 81 * RAD, TRAVEL_OFF = 4 * RAD;       // of the lever between its hard stops
constexpr float CHECK_WAY = 0.5f, CHECK_OFF = 0.15f;         // electrical turns: the short check moves the lever by 1.2 degrees
constexpr float SUPPLY_MIN = 12, SUPPLY_MAX = 28;            // V: the driver needs 10, the clamp (SMBJ20A) starts at 22.2 to 24.5 and reaches 26.5
constexpr float PAUSE_S = 0.05f, PAUSE_MAX_S = 1, SUPPLY_GOOD = 14;  // s with this voltage before the motor goes on, and s until it gives up
constexpr int PAUSES = 8;                                    // so many in ten seconds are a fault
constexpr float REST_IN = 0.1f * RAD, REST_OUT = 0.2f * RAD;  // of the lever: within the first it rests, beyond the second it moves
constexpr float REST_S = 0.3f, REST_FADE_S = 0.2f, SETTLE_S = 0.5f;  // s until it counts as resting, into rest, and until the current no longer changes
constexpr float WAKE_FADE_S = 0.01f;                         // s, out of it
// The magnet of the motor sensor may turn on its shaft: from 1.8 degrees of the motor on, 0.6 of the lever, the coils push the wrong way.
// What the belt gives way under the ordered force is taken off, for one of 140 Nm/rad, so belts of 70 to 600 stay below 0.4 degrees.
constexpr float SLIP = 0.5f * RAD, SLIP_S = 0.02f, GIVE = KT * RATIO / 140;  // of the lever; rad per A

struct Raw {
  uint16_t motor, lever;
  bool motorOk, leverOk;
  bool driverOk;  // it answered, repeated the last values, and reports neither a reset nor an error
  float volts;    // at the driver, measured in this step
  float amps;     // the driver takes from its supply
  bool link = false;
};

struct Coils {
  int16_t a = 0, b = 0;  // voltage as register value
  bool on = false;       // false: no heartbeat, so the hardware switches the driver off
};

/// Setup finds the hard stops and learns the sensors, Check only proves the wiring. Pause: the supply is too low for a moment.
enum class Mode : uint8_t { Idle, Setup, Check, Run, Pause, Fault };
enum class Why : uint8_t { None, Sensor, Supply, Driver, WrongWay, Coil, Belt, Slipped, Travel, Lever };

struct Sines {
  static constexpr int STEPS = 1024;
  float sine[STEPS];
  Sines() {
    for (int i = 0; i < STEPS; i++) sine[i] = std::sin(i * (TURN / STEPS));
  }
  /// `phase` has 65536 steps per electrical turn.
  float sin(int32_t phase) const { return sine[(phase >> 6) & (STEPS - 1)]; }
  float cos(int32_t phase) const { return sin(phase + 16384); }
};

/// Error of an angle sensor over its turn, learned by the start-up check. In counts, to add to a reading.
class Bend {
 public:
  void clear() { *this = Bend(); }
  void add(uint16_t raw, float error) {
    sum[raw >> 9] += error;
    if (hits[raw >> 9] < 255) hits[raw >> 9]++;
  }

  /// Bins outside the travel copy their neighbour. Afterwards the correction is 0 at the reading `zero`, and
  /// `atZero` is what it was there. False: fewer than `least` bins have been seen.
  bool learn(uint16_t zero, int least) {
    int filled = 0;
    for (int i = 0; i < BINS; i++) {
      if (hits[i] >= 2) table[i] = sum[i] / hits[i], filled++;
      else hits[i] = 0;
    }
    if (filled < least) return false;
    for (int round = 0; round < BINS; round++) {
      for (int i = 0; i < BINS; i++) {
        if (hits[i]) continue;
        const int a = (i + 1) & (BINS - 1), b = (i - 1) & (BINS - 1), from = hits[a] ? a : b;
        if (hits[from]) table[i] = table[from], hits[i] = 1;
      }
    }
    atZero = (*this)(zero);
    worst = 0;
    for (float& v : table) v -= atZero, worst = larger(worst, std::fabs(v));
    return true;
  }

  float operator()(uint16_t raw) const {
    const int32_t at = raw - 256;  // the middle of a bin
    const int bin = (at >> 9) & (BINS - 1), next = (bin + 1) & (BINS - 1);
    return table[bin] + (table[next] - table[bin]) * ((float)(at & 511) * (1 / 512.f));
  }

  static constexpr int BINS = 128;  // 2.8 degrees each
  float atZero = 0, worst = 0;

  /// Moves the place where the correction is 0. Returns the shift.
  float centre(uint16_t lower, uint16_t upper) {
    const float shift = ((*this)(lower) + (*this)(upper)) / 2;
    for (float& v : table) v -= shift;
    return shift;
  }

  /// For the flash.
  void store(int16_t* out) const {
    for (int i = 0; i < BINS; i++) out[i] = (int16_t)std::lround(table[i]);
  }
  void load(const int16_t* in, float zero) {
    clear();
    atZero = zero;
    for (int i = 0; i < BINS; i++) table[i] = in[i], worst = larger(worst, std::fabs(table[i]));
  }

 private:
  float sum[BINS] = {}, table[BINS] = {};
  uint8_t hits[BINS] = {};
};

/// What the full check found out. It stays true until somebody takes the lever apart.
struct Learned {
  uint16_t zeroMotor, zeroLever;
  int16_t phase;  // of the coils at the zero of the motor, in counts
  int16_t motor[Bend::BINS], lever[Bend::BINS];
};

class Rig {
 public:
  Lever lever{HERTZ};
  Mode mode = Mode::Idle;
  Why why = Why::None;
  bool mayRest = true;     // false only to compare
  bool resting = false;    // the coils get a constant voltage
  bool known = false;      // the full check has passed, now or in an earlier life
  bool ready = false;      // and since the last start or fault the wiring was proved
  float motorAngle = 0, leverAngle = 0;
  float ohm = OHM_ALL;     // of a coil with the driver, learned from the current of the supply
  Bend motorBend, leverBend;

  Learned learned() const {
    Learned l;
    l.zeroMotor = zeroMotor, l.zeroLever = zeroLever, l.phase = (int16_t)std::lround(motorBend.atZero);
    motorBend.store(l.motor), leverBend.store(l.lever);
    return l;
  }
  void remember(const Learned& l) {
    zeroMotor = l.zeroMotor, zeroLever = l.zeroLever;
    motorBend.load(l.motor, l.phase), leverBend.load(l.lever, 0);
    known = true;
  }

  /// The full check: from one hard stop to the other and back. The lever stands somewhere near its middle, nobody holds it.
  void startSetup() {
    begin(Mode::Setup);
    known = false;
    motorBend.clear();
    leverBend.clear();
  }

  /// The short check, 1.2 degrees towards the middle and back. With one coil turned or gone the motor moves another way.
  bool startCheck() {
    if (!known) return false;
    begin(Mode::Check);
    return true;
  }

  bool startRun() {
    if (!ready || !lever.hasFeel() || mode == Mode::Run) return false;
    if (!(std::fabs(motorAngle - leverAngle) < SLIP)) return fail(Why::Lever), false;
    mode = Mode::Run;
    why = Why::None;
    pauses = 0;
    enter();
    return true;
  }

  void stop() {
    if (mode != Mode::Fault) mode = Mode::Idle;
  }
  /// The fault was seen, or its reason is gone. The wiring has to be proved again, unless only the supply was away.
  void clear() {
    mode = Mode::Idle;
    why = Why::None;
  }

  /// The motor alone on the bench, without sensors and without a lever: the voltage that a resting lever gets, or a slow turn.
  /// At rest it is constant to the last bit, as in run(). Following the measured supply would be a sound of its own.
  Coils alone(const Raw& in, float turnsPerSecond) {
    if (!in.driverOk || !(in.volts > SUPPLY_MIN && in.volts < SUPPLY_MAX)) return bench = {};
    if (turnsPerSecond == 0 && bench.on && std::fabs(in.volts * inverse - 1) < 0.05f) return bench;
    inverse = 1 / in.volts;
    field += turnsPerSecond / HERTZ;
    field -= std::floor(field);
    return bench = pull(field, SETUP_AMPS);
  }

  /// Something outside of this class went wrong.
  void halt(Why reason) { fail(reason); }

  Coils step(const Raw& in) {
    clock++;
    if (in.motorOk) motorWay += (int16_t)(in.motor - rawMotor), rawMotor = in.motor;
    if (in.leverOk) leverWay += (int16_t)(in.lever - rawLever), rawLever = in.lever;
    if (in.motorOk) motorAngle = ((float)(int16_t)(in.motor - zeroMotor) + motorBend(in.motor)) * (TURN / COUNTS / RATIO);
    if (in.leverOk) leverAngle = ((float)(int16_t)(in.lever - zeroLever) + leverBend(in.lever)) * (TURN / COUNTS);
    if (mode == Mode::Idle || mode == Mode::Fault) return {};
    // The supply changes little between two steps, so its inverse follows without a division.
    inverse *= 2 - inverse * in.volts;
    if (!(inverse > 0.9f / SUPPLY_MAX && inverse < 1.1f / SUPPLY_MIN)) inverse = 1 / larger(1, in.volts);
    badSupply = in.volts > SUPPLY_MIN && in.volts < SUPPLY_MAX ? 0 : badSupply + 1;
    if (mode == Mode::Pause) return pause(in);
    if (badSupply > 2) {
      if (mode != Mode::Run || in.volts > SUPPLY_MIN || ++pauses > PAUSES) return fail(Why::Supply);
      mode = Mode::Pause;
      clock = 0;
      return {};
    }
    if (pauses && clock % (uint32_t)(10 * HERTZ / PAUSES) == 0) pauses--;
    badDriver = in.driverOk ? 0 : badDriver + 1;
    if (badDriver > 2) return fail(Why::Driver);
    return mode == Mode::Setup ? setup(in) : mode == Mode::Check ? check(in) : run(in);
  }

 private:
  Sines sines;
  uint16_t zeroMotor = 0, zeroLever = 0;
  uint16_t rawMotor = 0, rawLever = 0;
  int32_t motorWay = 0, leverWay = 0;      // since the start, across the wrap of the sensors
  int32_t endMotor = 0, endLever = 0;      // at the lower hard stop
  uint16_t lowMotor = 0, lowLever = 0, highMotor = 0, highLever = 0;  // readings at the stops
  int stage = 0, pauses = 0, badSupply = 0, badSensor = 0, badDriver = 0, quiet = 0;
  uint32_t clock = 0;
  int good = 0;
  float inverse = 1 / 17.f, lastAmps = 0, leftA = 0, leftB = 0;
  Coils last, bench;
  float power = 0;  // W into the coils, if the currents are what they should be
  int steady = 0;
  uint32_t turns = 0;
  float idleAmps = 0, expected = 0, seen = 0;  // A from the supply: driver alone, and for the coils
  float field = 0;                 // electrical turns, where the coils pull to
  float before[2] = {}, bias = 0, astray = 0;
  int16_t quarter = 0;
  float calm = 0, anchor = 0;        // rad, angle without most of its noise, and where the lever came to rest
  float meanAmps = 0, meanCounts = 0, still[2] = {};  // current and motor angle on average, and the coil currents they make
  float stretch = 0;                                  // of the belt, in counts of the motor
  float slip = 0;                                     // rad between both sensors that the belt does not explain
  float live = 1, holdA = 0, holdB = 0;  // part of the law in the output, and the rest of it

  Coils fail(Why reason) {
    mode = Mode::Fault;
    why = reason;
    ready = ready && reason == Why::Supply;
    return {};
  }
  void begin(Mode next) {
    ohm = OHM_ALL;
    mode = next;
    why = Why::None;
    stage = 0;
    clock = 0;
    field = 0;
    lastAmps = leftA = leftB = 0;
    badSensor = badSupply = badDriver = 0;
    ready = false;
  }
  void enter() {
    lever.start(leverAngle);
    clock = 0;
    badSupply = badDriver = 0;
    wake(0);
    live = 1;
    lastAmps = leftA = leftB = slip = 0;
    stretch = (motorAngle * RATIO - leverAngle * RATIO) * (COUNTS / TURN);
  }

  /// The driver is off, so the supply comes back within a millisecond, unless something else is wrong with it.
  Coils pause(const Raw& in) {
    if (clock > (uint32_t)(PAUSE_MAX_S * HERTZ)) return fail(Why::Supply);
    good = in.volts > SUPPLY_GOOD && in.motorOk && in.leverOk ? good + 1 : 0;
    if (good < (int)(PAUSE_S * HERTZ)) return {};
    if (!(std::fabs(motorAngle - leverAngle) < SLIP)) return fail(Why::Lever);
    good = 0;
    mode = Mode::Run;
    enter();
    return {};
  }

  /// Voltages to register values. One step is 0.07 V or 0.16 N, so what rounding leaves goes into the next step.
  Coils output(float voltA, float voltB, float ampsA, float ampsB) {
    const float scale = inverse * (CODE_MAX + 1);
    last = {code((voltA + dead(ampsA)) * scale, leftA), code((voltB + dead(ampsB)) * scale, leftB), true};
    if (((turns + 1) & 7) == 0) power = voltA * ampsA + voltB * ampsB;
    return last;
  }
  /// The driver measures no current, but its supply tells: the coils take power, and that depends on their resistance.
  /// Warm copper has more. Not while the voltage is constant, that would never settle. Also finds a coil that is gone.
  /// Only while the lever stands or turns slowly, and in every eighth step, because nothing here is fast. One count of the
  /// converter is 2.4 mA, so little currents say nothing.
  bool learnOhm(float amps, float speed, bool constant) {
    steady = std::fabs(speed) >= 1 ? 0 : steady < STEADY_STEPS ? steady + 1 : steady;
    if (++turns & 7) return true;
    expected += (power * inverse - expected) * SLOW;
    seen += (amps - idleAmps - seen) * SLOW;
    if (steady < STEADY_STEPS || !(expected > 0.012f)) return true;
    if (!constant) ohm = smaller(1.4f * OHM_ALL, larger(0.8f * OHM_ALL, ohm + (expected - seen) * LEARN));
    return seen > 0.6f * expected;
  }
  static constexpr float SLOW = 8 / (0.05f * HERTZ), LEARN = 0.4f;
  static constexpr int STEADY_STEPS = (int)(0.2f * HERTZ);

  static int16_t code(float steps, float& left) {
    const float x = smaller(CODE_MAX, larger(-CODE_MAX, steps + left));
    const int16_t whole = (int16_t)(x < 0 ? x - 0.5f : x + 0.5f);
    left = x - (float)whole;
    return whole;
  }
  static float dead(float amps) { return smaller(DEAD_VOLT, larger(-DEAD_VOLT, amps * (DEAD_VOLT / 0.03f))); }

  static constexpr float PER_TURN = COUNTS / POLES;  // counts of the motor sensor in an electrical turn
  static constexpr uint32_t IDLE_STEPS = (uint32_t)(0.2f * HERTZ);

  /// First nothing for 0.2 s, to see what the driver takes for itself, then the current rises. False: a coil takes none.
  bool rise(const Raw& in, float& amps) {
    amps = smaller(1, larger(0, (float)clock * (1 / (0.3f * HERTZ)) - 0.7f)) * SETUP_AMPS;
    // While the current rises its part lost in the transistors is too large to judge a coil.
    if (clock >= IDLE_STEPS) return learnOhm(in.amps, 0, false) || clock < 3 * IDLE_STEPS;
    if (clock == 1) idleAmps = in.amps;
    idleAmps += (in.amps - idleAmps) * (SLOW / 8), seen = expected = 0;
    return true;
  }
  Coils pull(float turns, float amps) {
    const int32_t phase = (int32_t)(turns * COUNTS);
    const float a = amps * sines.cos(phase), b = amps * sines.sin(phase);
    return output(ohm * a, ohm * b, a, b);
  }
  bool blind(const Raw& in) {
    badSensor = in.motorOk && in.leverOk ? 0 : badSensor + 1;
    return badSensor > 5;
  }

  /// Moves the lever with a small current, before any force is allowed. It proves that both coils, both sensors and the
  /// belt are there and the right way round, finds the middle between the hard stops, and measures the errors of both sensors.
  Coils setup(const Raw& in) {
    if (blind(in)) return fail(Why::Sensor);
    float amps = SETUP_AMPS;
    if (stage == 0 && !rise(in, amps)) return fail(Why::Coil);
    const float speed = SETUP_SPEED / HERTZ;
    const float motor = (float)motorWay, swing = (float)leverWay;
    switch (stage) {
      case 0:  // coil A alone, then coil B alone
        if (clock == (uint32_t)(1.2f * HERTZ)) {
          astray = 0;
          before[0] = motor;
          before[1] = swing;
          next(1);
        }
        break;
      case 1:  // two electrical turns: 14.4 degrees of the motor, 4.8 of the lever
        if (field < 2) {
          field += speed;
          // With one coil alone the motor does not turn evenly, it stands and jumps.
          astray = larger(astray, std::fabs(motor - before[0] - field * PER_TURN));
          clock = 0;
        } else if (clock == IDLE_STEPS) {
          const float way = motor - before[0], arm = swing - before[1];
          if (way < -1.65f * PER_TURN) return fail(Why::WrongWay);
          if (std::fabs(way - 2 * PER_TURN) > 0.25f * PER_TURN) return fail(Why::Coil);
          if (std::fabs(arm * RATIO - way) > PER_TURN) return fail(Why::Belt);
          if (astray > 0.25f * PER_TURN) return fail(Why::Coil);
          bias = motor - field * PER_TURN;
          passed = swing;
          next(2);
        }
        break;
      case 2: case 3: case 4: {  // to the lower stop, to the upper one, and down again
        const bool up = stage == 3;
        field += up ? speed : -speed;
        if (std::fabs(motor - bias - field * PER_TURN) > 0.8f * PER_TURN) return fail(Why::Slipped);
        // At every full step the motor knows its place, and through the belt that of the lever. Both ways
        // together cancel the friction. Close to a stop the motor lags.
        const int16_t now = (int16_t)std::floor(field * 4 + (up ? 0 : 1));
        if (now == quarter) break;
        quarter = now;
        if (clock > (uint32_t)(2 * HERTZ / SETUP_SPEED) && std::fabs(swing - passed) < 0.25f * PER_TURN / 4 / RATIO) {
          if (stage == 2) endMotor = motorWay, endLever = leverWay, lowMotor = in.motor, lowLever = in.lever;
          if (stage == 3) {
            const float travel = (float)(leverWay - endLever) * (TURN / COUNTS);
            if (!(std::fabs(travel - TRAVEL) < TRAVEL_OFF)) return fail(Why::Travel);
            highMotor = in.motor, highLever = in.lever;
            endMotor = (endMotor + motorWay) / 2, endLever = (endLever + leverWay) / 2;  // from here on the middle
          }
          passed = swing;
          next(stage + 1);
          break;
        }
        passed = swing;
        if (stage == 2 || clock < (uint32_t)(HERTZ / SETUP_SPEED)) break;
        const float place = (float)now * (PER_TURN / 4);
        kept[keptAt] = {in.motor, in.lever, place - motor, place * (1.f / RATIO) - swing};
        // An electrical turn late, so that the last one before a stop never counts.
        keptAt = (keptAt + 1) % KEPT;
        if (clock > (uint32_t)(2 * HERTZ / SETUP_SPEED) + 10) {
          motorBend.add(kept[keptAt].motorRaw, kept[keptAt].motor);
          leverBend.add(kept[keptAt].leverRaw, kept[keptAt].lever);
        }
        break;
      }
      case 5:
        zeroMotor = (uint16_t)(in.motor - (motorWay - endMotor));
        zeroLever = (uint16_t)(in.lever - (leverWay - endLever));
        if (!motorBend.learn(zeroMotor, 70) || !leverBend.learn(zeroLever, 22)) return fail(Why::Slipped);
        // The stops, corrected, say where the middle is. Then the electrical angle there. Whole turns do not matter.
        leverBend.centre(lowLever, highLever);
        motorBend.atZero += motorBend.centre(lowMotor, highMotor) + (float)endMotor;
        motorBend.atZero -= PER_TURN * std::floor(motorBend.atZero * (1 / PER_TURN) + 0.5f);
        next(6);
        break;
      case 6:
        field += speed;
        if (leverWay > endLever) {
          mode = Mode::Idle;
          ready = known = true;
          return {};
        }
        if (clock > (uint32_t)(5 * HERTZ)) return fail(Why::Slipped);
        break;
    }
    return pull(field, amps);
  }

  /// The coils pull the motor to where it stands, then half an electrical turn on and back.
  Coils check(const Raw& in) {
    if (blind(in)) return fail(Why::Sensor);
    if (clock == 1) {
      if (!(std::fabs(motorAngle - leverAngle) < SLIP)) return fail(Why::Lever);
      before[0] = (float)motorWay;
      field = ((float)(int16_t)(in.motor - zeroMotor) + motorBend.atZero + motorBend(in.motor)) * (1 / PER_TURN);
      bias = leverAngle > 0 ? -CHECK_WAY : CHECK_WAY;
    }
    float amps = SETUP_AMPS;
    constexpr uint32_t THERE = (uint32_t)(0.7f * HERTZ), MOVE = (uint32_t)(0.3f * HERTZ), STAND = (uint32_t)(0.1f * HERTZ);
    if (clock < THERE && !rise(in, amps)) return fail(Why::Coil);
    const float way = ((float)motorWay - before[0]) * (1 / PER_TURN);
    if (clock > THERE) field += clock <= THERE + MOVE ? bias / MOVE : clock > THERE + MOVE + STAND && clock <= THERE + 2 * MOVE + STAND ? -bias / MOVE : 0;
    const bool out = clock == THERE + MOVE + STAND;
    if ((clock == THERE || out || clock == THERE + 2 * (MOVE + STAND)) && !(std::fabs(way - (out ? bias : 0)) < CHECK_OFF)) {
      return fail(out && way * bias < -0.1f ? Why::WrongWay : Why::Slipped);
    }
    if (clock >= THERE + 2 * (MOVE + STAND)) {
      mode = Mode::Idle;
      ready = true;
      return {};
    }
    return pull(field, amps);
  }

  struct Kept {
    uint16_t motorRaw, leverRaw;
    float motor, lever;
  };
  static constexpr int KEPT = 4;
  Kept kept[KEPT] = {};
  int keptAt = 0;
  float passed = 0;

  void next(int to) {
    stage = to;
    clock = 0;
  }

  Coils run(const Raw& in) {
    const float amps = lever.step({motorAngle, in.motorOk, leverAngle, in.leverOk, in.link});
    if (lever.state != State::On) return fail(in.motorOk && in.leverOk ? Why::Lever : Why::Sensor);
    if ((turns & 7) == 3) slip += (motorAngle - leverAngle - amps * GIVE - slip) * (8 / (SLIP_S * HERTZ));  // not in the step that learns the ohms
    if (!(std::fabs(slip) < SLIP)) return fail(Why::Lever);

    const int32_t counts = (int16_t)(in.motor - zeroMotor) + (int32_t)(motorBend.atZero + motorBend(in.motor));
    const float speed = lever.speed * RATIO;  // rad/s of the motor
    const int32_t phase = counts * POLES, ahead = phase + (int32_t)(speed * (POLES * COUNTS / TURN * (SENSOR_LATE + OUTPUT_LATE + 0.5f / HERTZ)));
    // Cancels the detent torque of the motor. Taken from the fast motor angle this comes too late for a belt that
    // rings at 200 Hz and keeps it ringing. So the lever tells the fast part, and the stretch of the belt follows slowly.
    const float geared = leverAngle * (RATIO * COUNTS / TURN);
    stretch += ((float)counts - geared - stretch) * STRETCH;
    float want = amps + COG / KT * sines.sin(4 * (int32_t)((geared + stretch) * POLES));
    rest(amps, (float)counts);
    const bool constant = resting && quiet == REST_STEPS + SETTLE_STEPS;
    if (!learnOhm(in.amps, speed, constant)) return fail(Why::Coil);
    if (constant) return last;  // constant to the last bit
    want *= live;
    want = smaller(lastAmps + STEP_MAX, larger(lastAmps - STEP_MAX, want));
    const float back = live * KT * speed, resist = ohm * want;
    // More power than this and the limiter in front of the driver would let its supply collapse.
    const float allowed = smaller(POWER_MAX, larger(0, (in.volts - POWER_VOLTS) * POWER_SLOPE));
    const float need = (resist + back + (HENRY * HERTZ) * (want - lastAmps)) * want, part = need > allowed ? allowed / need : 1;
    if (part < 1) want *= part;
    // The voltage that brings the coils to the wanted current within one step.
    const float q = resist * part + (HENRY * HERTZ) * (want - lastAmps) + back, d = (-HENRY * POLES) * speed * want;
    lastAmps = want;
    const float s = sines.sin(ahead), c = sines.cos(ahead);
    const float voltA = d * c - q * s, voltB = d * s + q * c, ampsA = -want * s, ampsB = want * c;
    if (live == 1) return output(voltA, voltB, ampsA, ampsB);
    return output(ohm * holdA + voltA, ohm * holdB + voltB, holdA + ampsA, holdB + ampsB);
  }

  /// A lever that stands still gets a constant voltage instead of the noise of its sensors: the one it had on
  /// average, for the place it had on average. The change from one to the other takes some milliseconds.
  void rest(float amps, float counts) {
    calm += (lever.angle - calm) * CALM;
    // While the force still grows the average would hold the lever with too little of it.
    const bool busy = !mayRest || lever.following || lever.fading() || lever.heat > 0.9f * HEAT_MAX;
    if (busy || std::fabs(calm - anchor) > (resting ? REST_OUT : REST_IN)) wake(calm);
    else if (quiet < REST_STEPS + SETTLE_STEPS) quiet++;
    if (quiet == REST_STEPS) resting = true, anchor = calm;
    if (quiet < REST_STEPS + SETTLE_STEPS) {  // a belt that still rings loosens the friction, so follow slowly until it is quiet
      meanAmps += (amps - meanAmps) * MEAN_A;
      meanCounts += (counts - meanCounts) * MEAN_C;
    }
    live = resting ? larger(0, live - 1 / (REST_FADE_S * HERTZ)) : smaller(1, live + 1 / (WAKE_FADE_S * HERTZ));
    if (live == 1) return void(holdA = holdB = 0);
    if (resting) {
      const int32_t phase = (int32_t)(meanCounts * POLES);
      const float s = sines.sin(phase), c = sines.cos(phase), hold = meanAmps + COG / KT * sines.sin(4 * phase);
      // Where the detent torque of the motor pushes away from this place, a second current pulls back as much.
      const float pull = 4 * COG / KT * larger(0, -sines.cos(4 * phase));
      still[0] = pull * c - hold * s, still[1] = pull * s + hold * c;
    }
    holdA = (1 - live) * still[0];
    holdB = (1 - live) * still[1];
  }
  void wake(float now) {
    resting = false;
    quiet = 0;
    anchor = now;
  }
  static constexpr float STRETCH = 60 / (HERTZ + 60), CALM = 600 / (HERTZ + 600), MEAN_A = 1 / (0.1f * HERTZ), MEAN_C = 1 / (0.1f * HERTZ);
  static constexpr int REST_STEPS = (int)(REST_S * HERTZ), SETTLE_STEPS = (int)(SETTLE_S * HERTZ);
};

}  // namespace haptic
