// A desk with motors for the tests: the motor chips as far as motor.h uses them, their bus with its delays, and a lever on
// each motor. The chip calculates in the units motor.h assumes, so this proves the law and the order of things, not the units.
#pragma once
#include <algorithm>
#include <cassert>
#include <cmath>
#include <cstring>
#include <deque>
#include <map>
#include <utility>
#include <vector>
#include "../firmware/motor.h"

struct SimLever {
  static constexpr double STEP = 50e-6, STOP = 44.3, COGGING = 0.015, MARKS = 360 / Drive::RATIO, UNITS = Drive::UNITS_PER_DEGREE;
  double degrees = 0, speed = 0;   // rad/s
  double hand = NAN;               // where a stiff hand holds it, in degrees
  bool exact = false;              // the hand is as strong and quick as it takes, for the virtual desk
  double friction = 0.6 * Drive::GRIP;
  double index = 5;                // where the zero mark is, again after every turn of the motor
  double current = 0, heat = 0, most = 0;  // A, J in the copper, Nm

  /// One step with the torque the chip wants. True when the zero mark passed.
  bool step(double wanted) {
    const double before = degrees;
    if (exact && !std::isnan(hand)) {
      // Quicker, and the lever jumps when a busy computer holds up core 1: the firmware takes that for a chip that has restarted.
      const double most = 20 / Drive::RAD * STEP;
      degrees += std::max(-most, std::min(most, hand - degrees));
      speed = 0, current = 0;
      return passed(before);
    }
    current += (wanted - current) * STEP / 0.2e-3;
    const double x = degrees * Drive::RAD, torque = current * Drive::RATIO * Drive::KT;
    heat += current * current * Drive::OHM * STEP;
    if (fabs(torque) > most) most = fabs(torque);
    double sum = torque + Drive::WEIGHT * sin(x) - Drive::RATIO * COGGING * sin(4 * (x * Drive::RATIO * Drive::POLES + 0.7));
    if (!std::isnan(hand)) sum += 60 * (hand - degrees) * Drive::RAD - 0.3 * speed;
    if (fabs(degrees) > STOP) sum += -400 * (degrees - copysign(STOP, degrees)) * Drive::RAD - 0.4 * speed;
    const double drag = friction / Drive::INERTIA * STEP;
    speed += sum / Drive::INERTIA * STEP;
    speed = fabs(speed) <= drag ? 0 : speed - copysign(drag, speed);
    degrees += speed * STEP / Drive::RAD;
    return passed(before);
  }
  bool onMark() const { return fabs(remainder(degrees - index, MARKS)) < 0.02; }
  bool passed(double before) const { return floor((before - index) / MARKS) != floor((degrees - index) / MARKS); }
};

struct SimChip {
  enum { Reset, Bootloader, Running } state = Reset;
  bool there = true, bootOnly = false;
  int line = 0;
  uint8_t address = 1;
  bool fast = false;
  uint32_t bank = 0, pointer = 0;
  std::map<uint32_t, uint32_t> memory;
  std::map<int, int32_t> set, global;
  double bornUs = 0, heardUs = 0, alignUs = 0;
  int64_t offset = 0;
  bool aligned = false, positionMode = false, dead = false, stuckIndex = false;
  bool done = false;       // what it says about its alignment: for a millisecond still the old answer
  bool unplugged = false;  // the encoder: the count stands still and the mark is there all the time
  double counted = 0;      // degrees the encoder has seen
  bool mute = false;       // it hears and obeys, but its answers get lost
  bool nosy = false;       // its heartbeat also counts what is meant for its neighbour: the manual does not say
  bool pinless = false;    // it refuses to switch a lamp
  double asked = 0;        // A, what it wants from its motor
  uint32_t errors = 0, driver = 0;
  uint8_t contacts = 0;  // closed
  uint8_t lamps = 0;     // GPIO2 to 4 and 9 as bits 0 to 3
  int temperature = 13216;
  int noise = 0;
  double alignTime = 1e6;
  double sense = 1;  // -1 after an alignment that a hand has spoiled: the force has the wrong sign
  SimLever lever;

  int64_t position() const { return offset + (int64_t)floor(counted * SimLever::UNITS / 819.2) * 4096 / 5; }

  void reset(bool on, double us) {
    if (on == (state != Reset)) return;
    *this = [&] {
      SimChip fresh;
      fresh.there = there, fresh.bootOnly = bootOnly, fresh.line = line, fresh.lever = lever, fresh.contacts = contacts, fresh.temperature = temperature, fresh.noise = noise, fresh.alignTime = alignTime, fresh.dead = dead, fresh.stuckIndex = stuckIndex, fresh.unplugged = unplugged, fresh.counted = counted, fresh.sense = sense, fresh.mute = mute, fresh.nosy = nosy, fresh.pinless = pinless;
      return fresh;
    }();
    state = on ? Bootloader : Reset;
    bornUs = us;
  }

  void step(double us) {
    double amps = 0;
    const int mode = set[Tmc::COMMUTATION_MODE];
    if (state == Running && mode) {
      if (global[Tmc::HEARTBEAT_CONFIG] && us - heardUs > global[Tmc::HEARTBEAT_TIMEOUT] * 1000.0) errors |= Tmc::ERROR_HEARTBEAT, set[Tmc::COMMUTATION_MODE] = 0;
      if (temperature >= set[Tmc::EXTERNAL_TEMPERATURE_SHUTDOWN]) errors |= Tmc::ERROR_MOTOR_HOT, set[Tmc::COMMUTATION_MODE] = 0;
      if (dead) errors |= Tmc::ERROR_DRIVER, driver = 1, set[Tmc::COMMUTATION_MODE] = 0;
      if (!aligned && us - alignUs > 1000) done = false;
      if (!aligned && us - alignUs > alignTime) aligned = done = true;
      if (aligned) {
        const double most = set[Tmc::MAX_TORQUE] / 1000.0;
        if (positionMode) {
          const double way = (double)((int64_t)set[Tmc::TARGET_POSITION] - position()), speed = lever.speed * 218741 * Drive::RATIO;
          amps = (way * set[Tmc::POSITION_P] - speed) * set[Tmc::VELOCITY_P] / 16777216 * 78 / 1024 / 1000;
        } else amps = set[Tmc::TARGET_TORQUE] / 1000.0;
        amps = sense * std::max(-most, std::min(most, amps));
      }
    }
    asked = amps;
    const bool passed = lever.step(amps);
    if (!unplugged) counted = lever.degrees;
    if ((passed || lever.onMark() || unplugged) && set[Tmc::ABN_1_CLEAR_ON_NEXT_NULL] && !stuckIndex) offset -= position(), set[Tmc::ABN_1_CLEAR_ON_NEXT_NULL] = 0;
  }

  /// The answer to a frame, empty when there is none.
  std::vector<uint8_t> hear(const uint8_t* in, int n, bool speed, double us) {
    if (!there || state == Reset || us - bornUs < 50000) return {};
    std::vector<uint8_t> out;
    if (state == Bootloader) {
      if (n != Tmc::BOOT_BYTES || in[0] != 0x55 || in[1] != address || in[7] != Tmc::crc8(in, 7) || speed != fast) return {};
      uint32_t value = Tmc::big(in + 3);
      switch (in[2]) {
        case Tmc::BOOTSTRAP_RS485: assert((value & 0xFF) == 1), address = value >> 24; break;
        case Tmc::SET_BANK: bank = value; break;
        case Tmc::SET_ADDRESS: pointer = value; break;
        case Tmc::READ_32: value = memory[pointer] | (pointer == Tmc::CONFIG + 24 ? 1u << 30 : 0); break;
        case Tmc::WRITE_32:
        case Tmc::WRITE_16:
          memory[pointer] = value;
          if (pointer == Tmc::CONFIG + 6) assert(memory.count(Tmc::CONFIG + 24) && (value >> 7 & 7) == 5), fast = true;
          if (pointer == Tmc::CONFIG + 8 && !bootOnly) state = Running, heardUs = us;
          break;
        default: assert(false);
      }
      out = {255, address, 0, 0, 0, 0, 0, 0};
      Tmc::putBig(&out[3], value);
      out[7] = Tmc::crc8(out.data(), 7);
      return out;
    }
    if (n != Tmc::BYTES || in[0] != address || in[8] != Tmc::sum(in) || !speed) return {};
    heardUs = us;
    int32_t value = (int32_t)Tmc::big(in + 4);
    const int type = in[2] | in[3] >> 4 << 8;
    switch (in[1]) {
      case Tmc::SGP: global[type] = value; break;
      case Tmc::SAP:
        if (type == Tmc::ACTUAL_POSITION) offset += value - position();
        else if (type == Tmc::ERROR_FLAGS) errors &= ~value;
        else if (type == Tmc::GDRV_ERROR_FLAGS) driver &= ~value;
        else {
          if (type == Tmc::COMMUTATION_MODE && value != set[type]) alignUs = us, aligned = false;
          if (type == Tmc::TARGET_POSITION) positionMode = true;
          if (type == Tmc::TARGET_TORQUE) positionMode = false;
          set[type] = value;
        }
        break;
      case Tmc::GAP:
        value = type == Tmc::ACTUAL_POSITION ? (int32_t)position() : type == Tmc::ERROR_FLAGS ? errors : type == Tmc::GDRV_ERROR_FLAGS ? driver : type == Tmc::STATUS_FLAGS ? (int32_t)(Tmc::ADC_CALIBRATED | Tmc::ABN1_AVAILABLE)
                : type == Tmc::EXTERNAL_TEMPERATURE ? temperature + (noise = (noise * 5 + 3) % 17) : type == Tmc::ABN_1_INIT_STATE ? (done ? 3 : 1) : set[type];
        break;
      case Tmc::GIO: value = !(contacts >> (type == 10 ? 0 : type - 14) & 1); break;
      case Tmc::SIO: {
        const int bit = type == 9 ? 3 : type - 2;
        lamps = (lamps & ~(1 << bit)) | value << bit;
        break;
      }
      default: assert(false);
    }
    out = {255, address, (uint8_t)(in[1] == Tmc::SIO && pinless ? 3 : 100), in[1], 0, 0, 0, 0, 0};
    Tmc::putBig(&out[4], value);
    out[8] = Tmc::sum(out.data());
    return out;
  }
};

struct SimDesk : MotorWires {
  SimChip chips[SIDES][MOTORS_PER_SIDE];
  bool lines[2] = {}, cut[SIDES] = {};
  double us = 0;
  double slow = 1;  // of the answers
  std::deque<std::pair<double, uint8_t>> wire[SIDES];
  Motors motors{*this};

  SimDesk() {
    for (auto& side : chips) side[1].line = 1, side[1].there = false;
  }
  void lineUp() {
    for (int s = 0; s < SIDES; s++) {
      for (SimChip& c : chips[s]) c.reset(lines[c.line] && c.there && !cut[s], us);
    }
  }
  void run(int line, bool on) override { lines[line] = on, lineUp(); }
  void send(int side, const uint8_t* data, int n, bool fast) override {
    wire[side].clear();
    if (cut[side]) return;
    const double bit = fast ? 1 : 8.68, start = us + (2 * n * 10 + 8) * bit * slow;
    std::vector<uint8_t> sum;
    for (SimChip& c : chips[side]) {
      std::vector<uint8_t> out = c.hear(data, n, fast, us);
      if (c.nosy && c.state == SimChip::Running) c.heardUs = us;
      if (c.mute) out.clear();
      // Two at once: the bus shows the AND of both.
      if (sum.empty()) sum = out;
      else for (size_t i = 0; i < out.size(); i++) sum[i] &= out[i];
    }
    for (size_t i = 0; i < sum.size(); i++) wire[side].push_back({start, sum[i]});
  }
  int receive(int side, uint8_t* data, int most) override {
    int n = 0;
    for (; n < most && !wire[side].empty() && wire[side].front().first <= us; n++) data[n] = wire[side].front().second, wire[side].pop_front();
    return n;
  }
  /// Starts again at 0 like the one of the Pico.
  uint32_t clock() const { return (uint32_t)(uint64_t)us; }
  /// `pause` is how long core 1 is away between two rounds.
  void go(double seconds, int pause = 100) {
    for (const double end = us + seconds * 1e6; us < end;) {
      motors.loop(clock());
      for (int i = 0; i < pause; i += 50) step();
    }
  }
  void step() {
    for (auto& side : chips) for (SimChip& c : side) c.step(us);
    us += 50;
  }
};
