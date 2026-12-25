// Simulation around control.h and rig.h: lever, belt, motor, driver, supply, sensors, wiring and a hand, in steps of 10 us.
// Used by sim.cpp, the tests of the firmware and the virtual desk.
#pragma once
#include "../../src-firmware/firmware/feels.h"
#include "../../src-firmware/haptic/rig.h"
#include <algorithm>
#include <functional>
#include <random>
#include <vector>

using namespace haptic;

/// A feel as the haptic board gets it.
struct Table {
  Knot knots[KNOTS_MAX];
  int count;
  Table(std::initializer_list<Knot> list) : count((int)list.size()) { std::copy(list.begin(), list.end(), knots); }
  explicit Table(const Feel& f) : count(f.count) {
    for (int i = 0; i < count; i++) knots[i] = {f.points[i].deg / 100.f, f.points[i].newton / 100.f};
  }
};
inline const Table S1(FEELS[0]), S10(FEELS[9]);

constexpr double DEG = M_PI / 180, H = 10e-6;  // step of the physics
constexpr double LAG = 100e-6;                   // of the current behind its set value, only in the linear model: more than the driver needs

struct Plant {  // lever side values; sources and assumptions in README.md
  double motorInertia = 57e-7 * RATIO * RATIO, leverInertia = 7.2e-4;
  double beltStiff = 70, beltDamp = 0.004;
  double friction = FRICTION * GRIP, weight = WEIGHT, cogging = COG;
  double ohm = 1.12 * OHM_ALL, henry = 1.2 * HENRY;  // 30 degrees warmer than the control law thinks, and the slowest current
  // Supply: 20 V through an LM317 as current limiter and a diode, 15 V at the full limit, 20 uF of ceramic capacitors with what
  // the voltage leaves of them, and a clamp. The output of the power board switches itself off when it stays low.
  double open = 18, limit = 0.23, series = 3 / limit, farad = 14e-6, clamp = 24, chip = 0.025, trip = 6, tripAfter = 0.1;
  double dead = 1.5 * DEAD_VOLT;                 // V lost while both transistors are off; half as much again as the control law thinks
  double noise = 0.015 * DEG, bend = 0.6 * DEG;  // of a sensor, the worst its data sheet allows
  double sensorDelay = SENSOR_LATE, computeDelay = OUTPUT_LATE, extraDelay = 0;
  double monostable = 2.5e-3, disable = 6e-6;    // s from the last heartbeat to the driver being off
};

struct Hand {
  double mass = 0, stiff = 0, damp = 0;  // at the grip: kg, N/m, Ns/m
};
constexpr Hand NONE{}, LIGHT{0.1, 300, 4}, FIRM{0.4, 1500, 25};

struct Faults {
  bool motorFrozen = false, motorDead = false, leverDead = false, beltSlips = false;
  bool hang = false, noMonostable = false;               // the processor stops, the driver keeps the last voltages
  bool spiLost = false;                                  // a wire of the bus, or no module in the socket
  bool flipA = false, flipB = false, swapped = false, ahead = false, openA = false, openB = false, sensorTurned = false;
  double magnet = 0;                                     // rad the magnet of the motor sensor has turned on its shaft
};

struct Sim {
  Plant p;
  Rig rig;
  Lever& lever = rig.lever;
  Hand hand = NONE;
  std::function<double(double)> path;  // of the hand, rad; empty: hand off, its mass too
  Faults fault;
  bool link = true, ideal = false;     // ideal: no friction, noise, steps or cogging, to find the edge of stability
  double gain = 1, rate = 5000;
  double t = 0, th = 0, w = 0, tm = 0, wm = 0, ia = 0, ib = 0, z = 0, regenPeak = 0, copper = 0, powerPeak = 0,  handForce = 0;
  double slip = 0, frozen = 0, busMean = 0, volts = 18, source = 0, taken = 0, clamped = 0;  // at the driver; A out of the limiter, A into the driver behind a filter, J
  double low = 0;                        // s the output was pulled down
  bool output = true;                    // of the power board
  double set = 0, setNext = 0;           // current, only when ideal
  std::function<Coils(const Raw&)> brain;  // instead of the rig alone
  Coils coils, coilsNext;
  double heartbeat = -1;             // s, below 0: never yet
  int motorMagnet = 9000, leverMagnet = 41000;  // glued on at some angle
  double applyAt = 1e9, nextControl = 0;
  std::vector<double> past = std::vector<double>(4096, 0), pastLever = std::vector<double>(4096, 0);
  size_t head = 0;
  std::mt19937 rng{1};
  std::normal_distribution<double> normal{0, 1};

  Sim() = default;
  Sim(const Sim& o) : Sim() { *this = o; }
  Sim& operator=(const Sim& o) {  // a reference inside cannot be assigned
    if (this == &o) return *this;
    p = o.p, rig = o.rig, hand = o.hand, path = o.path, fault = o.fault, link = o.link, ideal = o.ideal, gain = o.gain, rate = o.rate;
    t = o.t, th = o.th, w = o.w, tm = o.tm, wm = o.wm, ia = o.ia, ib = o.ib, z = o.z, slip = o.slip, frozen = o.frozen;
    set = o.set, setNext = o.setNext, coils = o.coils, coilsNext = o.coilsNext, heartbeat = o.heartbeat, applyAt = o.applyAt, nextControl = o.nextControl;
    past = o.past, pastLever = o.pastLever, head = o.head, rng = o.rng, busMean = o.busMean, volts = o.volts, taken = o.taken, output = o.output, brain = o.brain;
    return *this;
  }

  void place(double deg) {
    th = tm = deg * DEG;
    std::fill(past.begin(), past.end(), th);
    std::fill(pastLever.begin(), pastLever.end(), th);
    if (ideal) lever.start((float)th);
  }
  double old(const std::vector<double>& v, double delay) { return v[(head + v.size() - (size_t)std::lround(delay / H)) % v.size()]; }

  uint16_t sensor(double turn, int magnet) {
    turn += p.noise * normal(rng) + p.bend * (0.8 * std::sin(turn + 1) + 0.2 * std::sin(2 * turn));
    return (uint16_t)((std::lround(turn / TURN * COUNTS) + magnet) & ~1);  // the last bit is the parity
  }
  /// What the converter makes of the voltage over the shunt: whole counts, two of them noise (9.2 of its 12 bits are good), and 3 mV beside.
  float amps() {
    const double count = 3.3 / 4096 / SHUNT;
    return (float)(std::fmax(0, std::round((taken + 0.003 / SHUNT) / count + 2 * normal(rng))) * count);
  }
  Raw read() {
    double m = old(past, p.sensorDelay + p.extraDelay);
    if (fault.motorFrozen) m = frozen;
    else frozen = m;
    if (fault.sensorTurned) m = -m;
    return {sensor(m * RATIO + fault.magnet, motorMagnet), sensor(old(pastLever, p.sensorDelay + p.extraDelay), leverMagnet), !fault.motorDead, !fault.leverDead,
            !fault.spiLost, (float)volts, amps(), link};
  }

  void control() {
    if (ideal) {
      const float amps = lever.step({(float)old(past, p.sensorDelay + p.extraDelay), true, (float)old(pastLever, p.sensorDelay + p.extraDelay), true, link});
      setNext = gain * amps;
    } else {
      if (fault.hang) return;
      const Coils c = brain ? brain(read()) : rig.step(read());
      if (!fault.spiLost) coilsNext = c;
      if (c.on) heartbeat = t;
    }
    applyAt = t + p.computeDelay;
  }

  void tick() {
    if (t >= nextControl) {
      control();
      nextControl += 1 / rate;
    }
    if (t >= applyAt) {
      set = setNext;
      coils = coilsNext;
      applyAt = 1e9;
    }
    double torque;
    if (ideal) {
      ib += (set - ib) * H / LAG;
      torque = KT * ib;
    } else {
      const double e = tm * RATIO * POLES + 0.7, wmot = wm * RATIO, s = std::sin(e), c = std::cos(e);  // 0.7: the magnet sits at any angle
      const bool awake = heartbeat >= 0 && (fault.noMonostable || t - heartbeat < p.monostable + p.disable);
      double codeA = coils.a / 256., codeB = coils.b / 256.;
      if (fault.swapped) std::swap(codeA, codeB);
      if (fault.ahead) std::swap(codeA, codeB), codeA = -codeA;  // each plug on the other coil, the field turns the same way
      if (fault.flipA) codeA = -codeA;
      if (fault.flipB) codeB = -codeB;
      const auto coil = [&](double& i, double duty, double emf, bool open) {
        if (open) return i = 0;
        double v = duty * volts - p.dead * std::clamp(i / 0.03, -1., 1.);  // averaged over a PWM cycle of 28 us
        if (!awake) v = i > 0 ? -volts - 1.8 : volts + 1.8;  // off: the current dies through the diodes
        const double was = i;
        i += (v - p.ohm * i - emf) * H / p.henry;
        if (!awake && (was == 0 || was * i < 0)) i = 0;      // diodes conduct one way, and the coils never reach the supply
        copper += i * i * OHM * H;
        return v * i;
      };
      const double bus = coil(ia, codeA, -KT * wmot * s, fault.openA) + coil(ib, codeB, KT * wmot * c, fault.openB);
      source = output ? std::clamp((p.open - volts) / p.series, 0., p.limit) : 0;
      low = volts < p.trip && output ? low + H : 0;
      if (low > p.tripAfter) output = false;
      volts += (source - p.chip - bus / std::fmax(volts, 1)) / p.farad * H;
      taken += (p.chip + bus / std::fmax(volts, 1) - taken) * H / 1e-3;
      if (volts > p.clamp) clamped += (volts * volts - p.clamp * p.clamp) / 2 * p.farad, volts = p.clamp;
      volts = std::fmax(volts, 0.5);
      busMean += (bus - busMean) * H / 1e-3;
      regenPeak = std::fmax(regenPeak, -busMean);
      powerPeak = std::fmax(powerPeak, busMean);
      torque = KT * (ib * c - ia * s) - p.cogging * std::sin(4 * e);
    }
    const double belt = p.beltStiff * (tm - th - slip) + p.beltDamp * (wm - w);
    if (fault.beltSlips) slip = 6 * DEG;  // one tooth of 2 mm on the 60 tooth wheel
    wm += (torque * RATIO - belt) / p.motorInertia * H;
    tm += wm * H;

    double rub = 0;
    if (!ideal) {  // friction with a real standstill (LuGre)
      const double s0 = p.friction / 5e-4, dz = w - std::fabs(w) * z * s0 / p.friction;
      z += dz * H;
      rub = s0 * z + 0.02 * dz;
    }
    double pull = 0, inertia = p.leverInertia;
    if (path) {
      const double goal = path(t), v = (path(t + 1e-5) - goal) / 1e-5;
      pull = GRIP * GRIP * (hand.stiff * (goal - th) + hand.damp * (v - w));
      inertia += hand.mass * GRIP * GRIP;
    }
    handForce = pull / GRIP;
    double stop = 0;  // printed hard stop just behind the travel
    if (std::fabs(th) > 40.5 * DEG) stop = -400 * (th - std::copysign(40.5 * DEG, th)) - 0.3 * w;
    w += (belt + pull + stop - rub + (ideal ? 0 : p.weight * std::sin(th))) / inertia * H;
    th += w * H;
    head = (head + 1) % past.size();
    past[head] = tm;
    pastLever[head] = th;
    t += H;
  }
  void run(double seconds, const std::function<void()>& each = {}) {
    for (const double end = t + seconds; t < end;) {
      tick();
      if (each) each();
    }
  }
};
