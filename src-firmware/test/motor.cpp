// The motors of the lever modules against a simulated chip, started by test.cpp.
#undef NDEBUG
#include "motor.h"
#include "../firmware/app.h"
#include <cstdio>

namespace {



/// Raw value of an angle on a lever whose mark is at 5 degrees.
int rawAt(double degrees) { return Drive::raw((int32_t)((degrees - 5) * Drive::UNITS_PER_DEGREE)); }

/// Calibrated as a user does it: the low end of a brake is away from the driver.
void order(LeverModule& m, int feel) {
  const bool away = feel && FEELS[feel - 1].releasedAway;
  m.orders.wanted = true, m.orders.feel = feel;
  m.orders.low = rawAt(away ? 44.3 : -44.3), m.orders.high = rawAt(away ? -44.3 : 44.3);
}

struct Rig : SimDesk {
  LeverModule &left = motors.at[0][0], &right = motors.at[1][0];
  explicit Rig(int feel = 0) { order(left, feel), order(right, feel); }
  void start(double seconds = 8) { motors.power(true, clock()), go(seconds); }
};

/// The force of a table at an angle in N.
double tableForce(const Feel& f, double degrees) {
  const double d = degrees * 100;
  int i = 0;
  while (i < f.count - 2 && d > f.points[i + 1].deg) i++;
  const FeelPoint &a = f.points[i], &b = f.points[i + 1];
  return (a.newton + (d - a.deg) * (b.newton - a.newton) / (b.deg - a.deg)) / 100;
}

void checkFrames() {
  assert(!Drive::goodTravel(rawAt(-40), rawAt(40)));
  assert(Drive::goodTravel(rawAt(-44.3), rawAt(44.3)));
  using namespace Tmc;
  // The examples of the manuals: DS p. 93 and 94, PM p. 160.
  uint8_t f[BYTES];
  uint32_t v = 0;
  int32_t s = 0;
  bootFrame(f, 1, 0, 0);
  f[6] = 1, f[7] = crc8(f, 7);
  const uint8_t info[] = {0x55, 1, 0, 0, 0, 0, 1, 0x1D}, version[] = {0xFF, 1, 0, 0, 1, 0, 0, 0xA3};
  assert(!memcmp(f, info, 8) && bootAnswer(version, 1, v) && v == 0x00010000 && !bootAnswer(version, 3, v));
  bootFrame(f, 1, 0, 1);
  assert(!memcmp(f, info, 8));
  const uint8_t global[] = {1, 0x94, 0x0A, 2, 0, 0, 0, 0, 0xA1}, got[] = {0xFF, 1, 0x64, 0x94, 0, 0, 7, 0x83, 0x82};
  frame(f, 1, 0x94, 10, 2, 0);
  assert(!memcmp(f, global, 9) && answer(got, 1, 0x94, s) == REPLY_OK && s == 0x783);
  uint8_t broken[9];
  for (int bit = 0; bit < 72; bit++) {
    memcpy(broken, got, 9);
    broken[bit / 8] ^= 1 << bit % 8;
    assert(answer(broken, 1, 0x94, s) != REPLY_OK);
  }
  frame(f, 3, GAP, ERROR_FLAGS, 0, -2);
  assert(f[2] == 0x2B && f[3] == 0x10 && f[7] == 0xFE && f[8] == sum(f));
}

/// The largest permitted directional split with a delayed position loop. Use
/// rotor counts (not the fractional plant angle) as the speed filter input.
void checkEditedCurves() {
  ForceCurve curve;
  for (const char* bad : {"", "0:0:0", "-4444:1:0,4444:0:0", "-4444:0:0,0:-151:150,4444:0:0",
      "-4444:0:0,0:0:0,1:-5:-5,4444:0:0", "-4444:0:0,4444:0:0,", "-4444:0:0,4444:0:0x",
      "-4444:999999:0,4444:0:0", "-4444:0:0,4444:0:10"}) assert(!curve.parse(bad));
  LeverConfig lever;
  lever.reset(Source::Module);
  lever.set(CAL_LOW, rawAt(-44.3)), lever.set(CAL_HIGH, rawAt(44.3));
  assert(App::centerDrive(lever));
  curve.base = 1;
  curve.strength = 100;
  const auto& base = FEELS[0];
  curve.count = base.count;
  for (int i = 0; i < base.count; ++i) {
    auto p = base.points[i];
    const int split = abs(p.deg) < 200 ? 150 : 0;
    curve.points[i] = {p.deg, (int16_t)(p.newton - split), (int16_t)(p.newton + split)};
  }
  // Taper at the edges of the split to respect both slope limits.
  for (int i = 0; i < base.count; ++i) {
    auto p = base.points[i];
    if (p.deg >= -385 && p.deg <= 385) {
      curve.points[i].away = p.newton - 150;
      curve.points[i].back = p.newton + 150;
    }
  }
  assert(curve.fits(lever));
  curve.points[1].away--;
  assert(!curve.fits(lever));
  curve.points[1].away++;
  assert(fabsf(curve.force(0,0)) < .001f);
  assert(fabsf(curve.force(0,3) + 1.5f) < .001f);
  assert(fabsf(curve.force(0,-3) - 1.5f) < .001f);
  for (bool hand : {false,true}) {
    for (int period : {8,12,20}) {
      Haptic h;
      assert(h.choose(1));
      double x = 1.5 * Drive::RAD, velocity = 0, target = x, next = x, peak = 0;
      constexpr double dt = .0001;
      const double tick = 2 * M_PI / MODULE_TURN;
      for (int k = 0; k < 20000; ++k) {
        if (k % period == 0) {
          const double measured = round(x / tick) * tick;
          next = h.step(measured, period * dt, 1, Drive::WATT_MAX, &curve);
          assert(fabs(h.force) <= Drive::FORCE_MAX + 1e-5);
        }
        if (k % period == 4) target = next; // 0.4 ms transport delay
        const double torque = (target - x) * Drive::SPRING - velocity * Drive::DAMPER + Drive::WEIGHT * sin(x);
        const double load = hand ? -.08 * velocity - .5 * x : 0;
        velocity += dt * (torque + load) / (Drive::INERTIA + (hand ? .002 : 0));
        x += dt * velocity;
        assert(std::isfinite(x) && fabs(x) < 3 * Drive::RAD);
        if (k > 15000) peak = fmax(peak, fabs(x));
      }
      assert(peak < tick * 2);
    }
  }
}

void checkLimits() {
  checkEditedCurves();
  for (int i = 1; i <= FEEL_COUNT; i++) {
    Haptic h;
    assert(h.choose(i) && FEELS[i - 1].count <= FEEL_POINTS && FEELS[i - 1].points[0].deg == -4444 && FEELS[i - 1].points[FEELS[i - 1].count - 1].deg == 4444);
  }
  Haptic h;
  assert(h.choose(1) && h.matches(1, 100, 0));
  assert(h.choose(1, 25, 100) && h.matches(1, 25, 100));
  assert(!h.choose(1, 101) && !h.choose(1, 24) && !h.choose(1, 100, 101) && !h.ready());
  assert(!h.choose(0) && !h.choose(FEEL_COUNT + 1) && !h.ready());

  // Same stationary grip, half the requested force, with identical weight compensation.
  Haptic full, half, damped;
  assert(full.choose(1) && half.choose(1, 50) && damped.choose(1, 100, 100));
  for (int i = 0; i < 500; ++i) {
    full.step(.08f, .002f, 1);
    half.step(.08f, .002f, 1);
    damped.step(.08f, .002f, 1);
  }
  assert(fabsf(full.force) > .001f && fabsf(half.force * 2 - full.force + Drive::WEIGHT * .08f) < .00001f);
  assert(full.step(.081f, .002f, 1) > damped.step(.081f, .002f, 1));

  // Pushed along at any speed for two minutes: never more than 8 N and 7 W, and 2 W once it is warm.
  for (int feel = 1; feel <= FEEL_COUNT; feel++) {
    for (double speed : {0.3, 3., 12.}) {
      h = Haptic();
      h.choose(feel);
      double t = 0, sum = 0;
      for (int i = 0; i < 120000; i++, t += 0.002) {
        const double x = 0.7 * sin(speed / 0.7 * t), w = speed * cos(speed / 0.7 * t);
        h.step((float)x, 0.002f, 1);
        const double copper = h.force * h.force * Drive::WATT_PER_NM2;
        // The speed is known a little late, so the push may be 5 % more.
        assert(fabs(h.force) <= Drive::FORCE_MAX * 1.001 && copper + fmax(0, h.force * w) < Drive::WATT_MAX * 1.05);
        sum += copper;
      }
      assert(sum / 120000 < Drive::HEAT_MAX && h.heat < Drive::HEAT_MAX * 1.02);
    }
  }
  // A weak supply gives less than 7 W.
  h = Haptic(), h.choose(1);
  for (int i = 0; i < 20000; i++) {
    const double t = i * 0.002, w = 3 * cos(3 / 0.7 * t);
    h.step((float)(0.7 * sin(3 / 0.7 * t)), 0.002f, 1, 2);
    assert(h.force * h.force * Drive::WATT_PER_NM2 + fmax(0, h.force * w) < 2 * 1.05);
  }
  // A warm motor gets less, a hot one nothing.
  using namespace Heat;
  assert(share(13216) == 1 && share(FADE) == 1 && share((FADE + STOP) / 2) > 0.4f && share(STOP) == 0);
  assert(abs(celsius(13216) - 25) <= 1 && abs(celsius(FADE) - 60) <= 1 && abs(celsius(STOP) - 70) <= 1 && abs(celsius(CHIP) - 72) <= 1);
  assert(BROKEN < 1700 && STOP < CHIP && CHIP < SHORTED && SHORTED < 32767);  // the converter ends at 1.25 V
  h = Haptic(), h.choose(10);
  for (int i = 0; i < 500; i++) h.step(-0.45f, 0.002f, 0);
  assert(h.force == 0);
}

/// Every feel: the lever finds its zero, is put somewhere and let go, and comes to rest where its table holds it.
void checkFeels() {
  double worst = 0, tremble = 0;
  for (int feel = 1; feel <= FEEL_COUNT; feel++) {
    for (int pause : {100, 1000}) {
      Rig d(feel);
      if (pause > 100) d.chips[0][0].lever.friction *= 4 / 3.;  // when more of it than the pad sits in the motor
      d.start();
      assert(d.left.view.state == MotorState::Running && d.left.angleKnown && d.left.view.fault == MotorFault::None);
      SimLever& lever = d.chips[0][0].lever;
      for (double from : {-39., -31., -24., -11., -2., 3., 14., 27., 38.}) {
        lever.hand = from;
        d.go(0.4, pause);
        lever.hand = NAN;
        d.go(1.2, pause);
        double low = 1e9, high = -1e9;
        for (int i = 0; i < 30; i++) {
          d.go(0.01, pause);
          low = fmin(low, lever.degrees), high = fmax(high, lever.degrees);
        }
        tremble = fmax(tremble, high - low);
        const double left = fabs(tableForce(FEELS[feel - 1], lever.degrees));
        if (fabs(lever.degrees) < 44) worst = fmax(worst, left);
        assert(high - low < 0.1);
        // It rests where friction and the magnets of the motor can hold it, or at a stop.
        assert(left < (lever.friction + Drive::RATIO * SimLever::COGGING) / Drive::GRIP + 0.05 || fabs(lever.degrees) > 43.5);
        assert(abs(Drive::raw(d.left.position) - rawAt(lever.degrees)) <= 2);
      }
      assert(lever.most <= Drive::FORCE_MAX * 1.01);
    }
  }
  printf("levers with motors: ten feels at rest within %.3f degrees, at most %.2f N left in the table\n", tremble, worst);
}

void checkSearch() {
  // Wherever the lever and its mark are, it finds the mark, comes back and has the same angle.
  for (double at : {-43., -30., -10., 4., 5., 6., 30., 43.}) {
    for (double mark : {5., -30.}) {
      Rig d;
      SimLever& lever = d.chips[0][0].lever;
      lever.degrees = at, lever.index = mark;
      d.motors.power(true, 0);
      double fastest = 0;  // over 0.1 s: between two steps of its magnets the motor jumps
      bool early = false;
      for (int i = 0; i < 150; i++) {
        const double before = lever.degrees;
        d.go(0.1);
        fastest = fmax(fastest, fabs(lever.degrees - before) / 0.1);
        early |= d.left.angleKnown && fabs((lever.degrees - mark) * Drive::UNITS_PER_DEGREE - d.left.position) > 3000;
      }
      assert(d.left.view.state == MotorState::Running && !early);
      // Without a feel nothing takes its weight off: near an end it sinks onto the stop afterwards.
      assert(fabs(at) > 40 ? fabs(lever.degrees - at) < 4 : fastest < 30 && fabs(lever.degrees - at) < 4);
      assert(lever.most <= Drive::WEAK * 1.01);
    }
  }
  // A hand that holds it stops it: weak force, then nothing, then another try.
  Rig d;
  SimLever& lever = d.chips[0][0].lever;
  lever.degrees = lever.hand = -10;
  d.start(6);
  assert(d.left.view.state == MotorState::Resting && d.left.view.fault == MotorFault::Held && !d.left.angleKnown && lever.most <= Drive::WEAK * 1.01);
  assert(d.right.view.state == MotorState::Running);
  d.go(2);
  assert(fabs(lever.current) < 0.001);
  lever.hand = NAN;
  d.go(14);
  assert(d.left.view.state == MotorState::Running && d.left.view.fault == MotorFault::None);

  // The motor pushes the wrong way and carries the lever over its mark: that is no zero to work with, and never the full force.
  for (const double from : {6.0, 7.0, 7.9, 20.0}) {
    Rig bad(1);
    SimLever& turned = bad.chips[0][0].lever;
    bad.chips[0][0].sense = -1, turned.degrees = from;
    bad.start(8);
    assert(bad.left.view.state != MotorState::Running && bad.left.view.fault == MotorFault::WrongWay && turned.most <= Drive::WEAK * 1.01);
  }

  // An unplugged encoder shows its mark at once and never moves: no zero, and no angle for the game.
  Rig open;
  open.chips[0][0].unplugged = true, open.chips[0][0].lever.degrees = 30;
  open.start(8);
  assert(!open.left.angleKnown && open.left.view.fault == MotorFault::Held && open.right.view.state == MotorState::Running);

  // Every tooth of the belt once around the motor: the mark is found when it lies in the travel, and named when it does not.
  int outside = 0;
  for (int tooth = 0; tooth < MOTOR_TEETH; tooth++) {
    Rig belt;
    SimLever& turned = belt.chips[0][0].lever;
    turned.index = -44 + tooth * 360. / ROTOR_TEETH;
    bool inside = false;
    for (int turn = -1; turn <= 1; turn++) inside |= fabs(turned.index + turn * SimLever::MARKS) < SimLever::STOP;
    belt.start(15);
    assert(belt.left.angleKnown == inside && (belt.left.view.fault == MotorFault::NoZeroMark) == !inside);
    outside += !inside;
  }
  printf("levers with motors: the zero mark lies outside the travel on %d of %d teeth\n", outside, MOTOR_TEETH);
  // Then it stops trying after the third time.
  Rig wrong;
  wrong.chips[0][0].lever.index = 45;
  wrong.start(60);
  const double stayed = wrong.chips[0][0].lever.degrees;
  wrong.go(20);
  assert(wrong.chips[0][0].lever.degrees == stayed && wrong.left.view.state == MotorState::Resting);
  assert(wrong.left.view.fault == MotorFault::NoZeroMark && !wrong.left.angleKnown && fabs(wrong.chips[0][0].lever.current) < 0.001);
}

void checkLosses() {
  // A cut ribbon: the motor is off, the angle unknown, the other side does not notice. It comes back by itself.
  Rig d(1);
  d.start();
  const uint32_t reads = d.right.view.lost;
  d.cut[0] = true, d.lineUp();
  d.go(0.05);
  assert(!d.left.present() && !d.left.angleKnown && d.left.view.fault == MotorFault::Silent && !d.left.pressed);
  d.go(3);
  assert(d.right.view.state == MotorState::Running && d.right.angleKnown && d.right.view.lost == reads);
  d.cut[0] = false, d.lineUp();
  d.go(9);
  assert(d.left.view.state == MotorState::Running && d.left.view.fault == MotorFault::None);

  // A short break with two modules on the side: both go on, and nobody speaks slowly beside a running one.
  struct Listener : Rig {
    int slow = 0;
    Listener() : Rig(1) {}
    void send(int side, const uint8_t* data, int n, bool fast) override {
      for (const SimChip& c : chips[side]) slow += !fast && c.state == SimChip::Running;
      SimDesk::send(side, data, n, fast);
    }
  } pair;
  pair.chips[0][1].there = true, order(pair.motors.at[0][1], 10);
  pair.start(9);
  assert(!pair.slow);
  pair.cut[0] = true, pair.go(0.1);
  assert(!pair.left.present() && !pair.motors.at[0][1].present());
  pair.cut[0] = false, pair.go(9);
  assert(!pair.slow && pair.left.view.state == MotorState::Running && pair.motors.at[0][1].view.state == MotorState::Running);

  // A module that gets its supply back at any moment of the search is found as the one it was.
  for (int i = 0; i < 25; i++) {
    Rig back(1);
    back.start();
    back.chips[0][0].there = false, back.lineUp();
    back.go(1.5 + i * 0.05);
    back.chips[0][0].there = true, back.lineUp();
    back.go(11);
    assert(back.left.view.state == MotorState::Running && back.motors.found == 0x11);
  }

  // Only the answers of one module are lost. It is told to let go, or its neighbour's talk could keep it at an old place.
  {
    Rig half(1);
    SimChip &lost = half.chips[0][0], &beside = half.chips[0][1];
    beside.there = true, order(half.motors.at[0][1], 10);
    lost.nosy = true;
    half.start(9);
    lost.lever.hand = 2;
    half.go(0.5);
    assert(fabs(lost.asked) > 0.1);
    lost.mute = true;
    half.go(0.1);
    assert(!half.left.present() && !lost.set[Tmc::COMMUTATION_MODE] && lost.asked == 0);
    assert(half.motors.at[0][1].view.state == MotorState::Running);
  }

  // A lamp that the chip refuses does not hide a hot motor.
  {
    Rig dark(1);
    dark.chips[0][0].pinless = true, dark.left.orders.outputs = 1;
    dark.start();
    assert(dark.left.view.state == MotorState::Running);
    dark.chips[0][0].temperature = Heat::STOP + 50;
    dark.go(0.5);
    assert(dark.left.view.fault == MotorFault::MotorHot);
  }

  // Core 1 stands still and nobody keeps the chip awake: it lets go by itself.
  d.chips[0][0].lever.hand = 2;
  d.go(0.5);
  assert(fabs(d.chips[0][0].lever.current) > 0.1);
  for (int i = 0; i < 1000; i++) d.chips[0][0].step(d.us += 50);
  assert(fabs(d.chips[0][0].lever.current) < 0.001 && d.chips[0][0].errors & Tmc::ERROR_HEARTBEAT);
  d.chips[0][0].lever.hand = NAN;
  d.go(9);
  assert(d.left.view.state == MotorState::Running);

  // After a pause no target from before it goes out.
  for (int i = 0; !d.left.inHurry(); i++) assert(i < 1000), d.go(50e-6, 50);
  d.motors.goOn(d.clock());
  assert(!d.left.inHurry());

  // For an hour and a half nothing happens, and the clock starts again at 0 meanwhile. The chips do not calculate here, only answer.
  {
    Rig calm(1);
    calm.start();
    for (const double end = calm.us + 5.4e9; calm.us < end;) {
      const uint32_t before = calm.left.sampledUs;
      for (int i = 0; i < 100; i++) calm.us += 200, calm.motors.loop(calm.clock());
      assert(calm.left.view.state == MotorState::Running && calm.left.sampledUs != before);
      for (auto& side : calm.chips) side[0].heardUs = calm.us;
      // The next seconds go by in one step, as long as nobody waits for anything.
      if (fmod(calm.us, 1e6) < 20000) calm.us += 5e6, calm.motors.goOn(calm.clock());
    }
  }

  // Core 1 pauses for 30 ms right before a frame goes out, again and again: no module is thrown away for that.
  for (int i = 0; i < 40; i++) {
    d.motors.loop(d.clock() - 30000);
    d.go(0.02 + i * 50e-6);
    assert(d.left.present() && d.right.present() && d.left.view.state == MotorState::Running);
  }

  // No supply: everything is off at once, and that is no fault of a module.
  d.motors.power(false, d.clock());
  assert(!d.left.present() && d.left.view.fault == MotorFault::None && !d.lines[0] && !d.lines[1]);
  d.motors.power(true, d.clock());
  d.go(8);
  assert(d.left.view.state == MotorState::Running && d.right.view.state == MotorState::Running);

  // One side only. The empty one costs nothing.
  Rig single(1);
  single.chips[1][0].there = false, single.right.orders = {};
  single.start();
  assert(single.left.view.state == MotorState::Running && single.motors.found == 1 && single.motors.searched);

  // Four modules, and the time between two samples of a lever.
  Rig full(1);
  for (int side = 0; side < SIDES; side++) full.chips[side][1].there = true, order(full.motors.at[side][1], 10);
  full.start(9);
  assert(full.motors.found == 0x33);
  for (auto& side : full.motors.at) {
    for (LeverModule& m : side) {
      assert(m.view.state == MotorState::Running);
      const uint32_t before = m.sampledUs;
      full.go(0.005);
      assert(m.sampledUs != before);
    }
  }
  uint32_t longest = 0, last = full.left.sampledUs;
  for (int i = 0; i < 20000; i++) {
    full.go(0.0001);
    if (full.left.sampledUs != last) longest = std::max(longest, full.left.sampledUs - last), last = full.left.sampledUs;
  }
  printf("levers with motors: a new target at least every %.1f ms with two modules on a side\n", longest / 1000.);
  assert(longest < 5000);

  // Two modules with the first number set: they answer together, and no motor moves.
  Rig twins(1);
  twins.chips[0][1].there = true, twins.chips[0][1].line = 0, twins.chips[0][1].temperature = 14000;
  twins.start(3);
  assert(twins.left.view.fault == MotorFault::Garbled && !twins.left.angleKnown && twins.chips[0][0].lever.most == 0 && twins.chips[0][1].lever.most == 0);
  assert(twins.right.view.state != MotorState::Absent);
}

void checkFaults() {
  auto fault = [](MotorFault wanted, bool angle, auto breakIt) {
    Rig d(1);
    d.start();
    d.chips[0][0].lever.hand = 2;
    d.go(0.5);
    breakIt(d);
    d.go(0.3);
    if (d.left.view.fault != wanted) printf("fault %d instead of %d\n", (int)d.left.view.fault, (int)wanted);
    assert(d.left.view.fault == wanted && d.left.angleKnown == angle && fabs(d.chips[0][0].lever.current) < 0.001);
    assert(d.right.view.state == MotorState::Running && d.right.view.fault == MotorFault::None);
  };
  fault(MotorFault::SensorBroken, true, [](Rig& d) { d.chips[0][0].temperature = 20; });
  fault(MotorFault::MotorHot, true, [](Rig& d) { d.chips[0][0].temperature = 31200; });
  fault(MotorFault::Driver, true, [](Rig& d) { d.chips[0][0].dead = true; });
  fault(MotorFault::Restarted, false, [](Rig& d) { d.chips[0][0].offset += 40 * (int64_t)Drive::UNITS_PER_DEGREE, d.go(0.01); });
  fault(MotorFault::Range, true, [](Rig& d) { d.left.orders.high -= 400; });
  fault(MotorFault::Charger, false, [](Rig& d) { d.left.orders.power = false; });
  // A shorted sensor reads higher than any motor gets. The chip sees it too and may be first.
  fault(MotorFault::SensorShorted, true, [](Rig& d) { d.chips[0][0].temperature = 32750; });

  // A short from the start on: three tries, then none.
  Rig dead(1);
  dead.chips[0][0].dead = true;
  dead.start(60);
  assert(dead.left.view.fault == MotorFault::Driver && dead.left.view.state == MotorState::Resting && !dead.left.angleKnown);
  dead.chips[0][0].errors = 0, dead.chips[0][0].dead = false;
  dead.go(30);
  assert(dead.left.view.state == MotorState::Resting);

  // Cooled down again the force comes back by itself.
  Rig warm(1);
  warm.start();
  warm.chips[0][0].temperature = 31200, warm.go(0.3);
  warm.chips[0][0].temperature = 29000, warm.go(0.3);
  assert(warm.left.view.fault == MotorFault::MotorHot);
  warm.chips[0][0].temperature = 27000, warm.go(0.3);
  assert(warm.left.view.fault == MotorFault::None);

  // Buttons and lamps of a module go on without its motor.
  Rig b;
  b.left.orders.wanted = false;
  b.start(2);
  b.chips[0][0].contacts = 0b101, b.left.orders.outputs = 0b1010;
  b.go(0.1);
  assert(b.left.present() && b.left.pressed == 0b101 && b.chips[0][0].lamps == 0b1010 && b.chips[0][0].lever.most == 0);
  b.left.orders.outputs = 0, b.chips[0][0].contacts = 0;
  b.go(0.1);
  assert(!b.left.pressed && !b.chips[0][0].lamps);
}

}  // namespace

void checkMotors() {
  checkFrames();
  checkLimits();
  checkSearch();
  checkLosses();
  checkFaults();
  checkFeels();
}
