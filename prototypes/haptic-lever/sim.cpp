// Tests of control.h and rig.h of the haptic board with the simulated lever of plant.h.
// Usage: sim [folder for the csv files]. Exit code 1 when a check fails.
#include "plant.h"
#include <initializer_list>
#include <complex>
#include <cstdio>
#include <cstring>
#include <string>
#include <vector>

int failed = 0;
void check(bool ok, const char* what, double value, const char* unit) {
  std::printf("%s  %-66s %8.3f %s\n", ok ? "ok  " : "FAIL", what, value, unit);
  failed += !ok;
}

std::string folder;
struct Csv {
  FILE* f = nullptr;
  Csv(const char* name, const char* header) {
    if (folder.empty()) return;
    f = std::fopen((folder + "/" + name).c_str(), "w");
    if (!f) std::exit((std::perror(name), 2));
    std::fprintf(f, "%s\n", header);
  }
  template <typename... T> void row(T... v) {
    if (!f) return;
    const char* sep = "";
    ((std::fprintf(f, "%s%.6g", sep, (double)v), sep = ","), ...);
    std::fprintf(f, "\n");
  }
  ~Csv() { if (f) std::fclose(f); }
};

/// A rig after its start-up check, standing in the middle, with nobody at the lever.
Sim checked(double bend) {
  const auto prepare = [](double bend) {
    Sim s;
    s.p.bend = bend;
    s.place(5);
    s.rig.startSetup();
    s.run(30, [] {});
    s.lever.setFeel(S1.knots, S1.count);
    if (s.rig.mode != Mode::Idle || !s.rig.startRun()) std::exit((std::printf("start-up check failed: %d\n", (int)s.rig.why), 2));
    s.rig.stop();
    return s;
  };
  static const Sim usual = prepare(Plant{}.bend);
  return bend == usual.p.bend ? usual : prepare(bend);
}

Sim make(const Table& feel, double deg, double bend = Plant{}.bend) {
  Sim s = checked(bend);
  if (!s.lever.setFeel(feel.knots, feel.count)) std::exit((std::puts("bad table"), 2));
  s.t = s.nextControl = 0;
  s.heartbeat = -1;
  s.applyAt = 1e9;
  s.w = s.wm = s.ia = s.ib = s.z = s.copper = s.regenPeak = s.powerPeak = s.clamped = 0;
  s.volts = s.p.open;
  s.place(deg);
  s.rig.step(s.read());  // fresh angles
  if (!s.rig.startRun()) std::exit((std::puts("does not start"), 2));
  return s;
}

/// Without the rig around the control law, to find the edge of stability.
Sim bare(const Table& feel, double rate) {
  Sim s;
  s.ideal = true;
  s.rate = rate;
  s.lever = Lever((float)rate);
  s.lever.setFeel(feel.knots, feel.count);
  s.place(0);
  return s;
}

/// Steepest flank the limits allow, 2 degrees to both sides: the worst case for stability.
constexpr float STEEP_N = SLOPE_MAX * 2 * RAD / GRIP;
const Table STEEP = {{-2, STEEP_N * 0.999f}, {2, -STEEP_N * 0.999f}};

/// Does a small push die out? Linear: no friction, noise or limits that could hide a swing.
bool settles(double rate, double gain, double extraDelay, Hand hand, Plant plant = {}) {
  Sim s = bare(STEEP, rate);
  s.gain = gain;
  s.p = plant;
  s.p.extraDelay = extraDelay;
  s.hand = hand;
  if (hand.stiff > 0) s.path = [](double) { return 0.0; };
  s.run(0.35);
  s.w += 0.02;
  // Both ends of the belt: the light motor can swing while the lever hardly moves.
  const auto swing = [&] { return std::fmax(std::fabs(s.th), std::fabs(s.tm)); };
  double early = 0, late = 0;
  s.run(0.15, [&] { early = std::fmax(early, swing()); });
  s.run(0.5);
  s.run(0.15, [&] { late = std::fmax(late, swing()); });
  return late < 0.5 * early;
}

/// Largest value that still settles, searched from below: far past the edge the force limit hides a swing.
double edge(double from, double to, double grow, double add, const std::function<bool(double)>& ok) {
  if (!ok(from)) return 0;
  double good = from;
  while (good < to && ok(good * grow + add)) good = good * grow + add;
  return good;
}

/// The same loop as a formula, to check the simulation: gain and phase margin of the open loop.
struct Margins {
  double gain, phase, crossover;
};
Margins margins(double rate, Hand hand) {
  using C = std::complex<double>;
  const Plant p;
  const double T = 1 / rate, k = SLOPE_MAX * 0.999, b = 2 * ZETA * std::sqrt(k * INERTIA), blend = FILTER * T / (1 + FILTER * T);
  Margins m{1e9, 180, 0};
  double lastPhase = 0, lastMag = 0;
  for (double w = 20; w < M_PI * rate; w *= 1.0005) {
    const C s(0, w), z = std::exp(s * T);
    const C law = k + b * blend * (1.0 - 1.0 / z) / T / (1.0 - (1 - blend) / z);
    const C hold = (1.0 - 1.0 / z) / (s * T);
    const double jl = p.leverInertia + hand.mass * GRIP * GRIP;
    const C belt = p.beltStiff + p.beltDamp * s, load = jl * s * s + double(GRIP * GRIP) * (hand.damp * s + hand.stiff) + belt;
    const C plant = ((double)MOTOR_SHARE * load + (1.0 - MOTOR_SHARE) * belt) / ((p.motorInertia * s * s + belt) * load - belt * belt);
    const C L = law * hold * plant * std::exp(-s * (p.sensorDelay + p.computeDelay)) / (1.0 + s * LAG);
    const double mag = std::abs(L), phase = std::arg(L) / DEG;
    if (lastMag) {
      if ((lastMag - 1) * (mag - 1) < 0) {
        const double pm = 180 - std::fabs(phase);  // which side is stable, the simulation tells
        if (pm < m.phase) m.phase = pm, m.crossover = w / (2 * M_PI);
      }
      if (std::fabs(phase - lastPhase) > 180 && mag < 1) m.gain = std::fmin(m.gain, 1 / mag);
    }
    lastMag = mag;
    lastPhase = phase;
  }
  return m;
}

void stability() {
  std::puts("\nStability on the steepest flank a table may have, no friction to help");
  std::puts("rate Hz | hand  | gain margin, simulated / formula | delay margin us | phase margin, formula");
  Csv csv("margins.csv", "rate,hand,gain,gain_formula,delay_us,phase,crossover");
  const Hand hands[] = {NONE, LIGHT, FIRM};
  const char* names[] = {"none", "light", "firm"};
  double worstGain = 1e9, worstDelay = 1e9, worstPhase = 1e9, mismatch = 0;
  for (const double rate : {500., 1000., 2000., 5000.}) {
    for (int h = 0; h < 3; h++) {
      const double gain = edge(1, 40, 1.03, 0, [&](double g) { return settles(rate, g, 0, hands[h]); });
      const double delay = 1e6 * edge(0, 0.02, 1.03, 10e-6, [&](double d) { return settles(rate, 1, d, hands[h]); });
      const Margins m = margins(rate, hands[h]);
      std::printf("%7.0f | %-5s | %6.2f / %6.2f | %6.0f | %4.0f deg at %.0f Hz\n", rate, names[h], gain, m.gain, delay, m.phase, m.crossover);
      csv.row(rate, h, gain, m.gain, delay, m.phase, m.crossover);
      if (rate == 5000) {
        worstGain = std::fmin(worstGain, gain);
        worstDelay = std::fmin(worstDelay, delay);
        worstPhase = std::fmin(worstPhase, m.phase);
        mismatch = std::fmax(mismatch, std::fabs(gain / m.gain - 1));
      }
    }
  }
  check(worstGain > 2, "gain margin at 5 kHz (more than 2)", worstGain, "x");
  check(worstPhase > 30, "phase margin at 5 kHz (more than 30)", worstPhase, "deg");
  check(worstDelay > 300, "extra delay the loop survives at 5 kHz (more than 300)", worstDelay, "us");
  check(mismatch < 0.1, "simulation and formula agree on the gain margin (10 %)", mismatch * 100, "%");
  {
    // What nobody knows before the rig is measured: the belt, and the inertia of another grip.
    double worst = 1e9;
    for (const double belt : {35., 70., 150., 300., 600.})
      for (const double inertia : {0.6, 1., 1.4})
        for (const Hand& hand : hands) {
          Plant p;
          p.beltStiff = belt;
          p.leverInertia *= inertia;
          worst = std::fmin(worst, edge(1, 10, 1.05, 0, [&](double g) { return settles(5000, g, 0, hand, p); }));
        }
    check(worst > 2, "same with a belt of 35 to 600 Nm/rad and 60 to 140 % inertia", worst, "x");
  }
}

float wanted(const Knot* k, int n, double deg) {
  if (deg <= k[0].deg) return k[0].newton;
  for (int i = 0; i + 1 < n; i++)
    if (deg <= k[i + 1].deg) return k[i].newton + (k[i + 1].newton - k[i].newton) * (float)((deg - k[i].deg) / (k[i + 1].deg - k[i].deg));
  return k[n - 1].newton;
}

/// A hand moves the lever over its whole travel. Returns the RMS error of the force.
double sweep(const Table& feel, Sim s, const char* file) {
  s.hand = {0.4, 6000, 40};  // stiff enough to be held on the way over a click
  s.path = [](double t) { return (-38 + 20 * std::fmin(3.8, std::fmax(0, t - 0.5))) * DEG; };
  Csv csv(file, "deg,table,felt");
  double sum = 0, felt = 0;
  int count = 0, tick = 0;
  s.run(4.3, [&] {
    felt += (-s.handForce - felt) * H / 0.004;  // a fingertip hardly feels more than 40 Hz of a steady push
    if (s.t < 0.7 || ++tick % 500) return;
    const double deg = s.th / DEG, table = wanted(feel.knots, feel.count, deg), clean = felt + FRICTION;  // rubbing is wanted, not an error
    sum += (clean - table) * (clean - table);
    count++;
    csv.row(deg, table, clean);
  });
  return std::sqrt(sum / count);
}

/// Both sensors are wrong by a slow wave over their turn. The start-up check learns it.
void linearity() {
  std::puts("\nError of the sensors, and the force error of S1 and S10 it leaves");
  std::puts("sensor deg | lever angle wrong by: raw, learned | S1: raw, learned | S10: raw, learned, N");
  double angle = 0, force = 0;
  for (const double bend : {0.5, 1., 1.5, 2., 2.5, 3.}) {
    double wrong[2] = {}, s1[2], s10[2];
    for (const int learned : {0, 1}) {
      Sim a = make(S1, -38, bend * DEG), b = make(S10, -38, bend * DEG);
      if (!learned) a.rig.leverBend.clear(), b.rig.leverBend.clear();
      s1[learned] = sweep(S1, a, "sweep-any.csv"), s10[learned] = sweep(S10, b, "sweep-any.csv");
      a.rig.stop();
      a.p.noise = 0;
      for (double deg = -36; deg <= 36; deg++) {
        a.place(deg);
        a.rig.step(a.read());
        wrong[learned] = std::fmax(wrong[learned], std::fabs(a.rig.leverAngle / DEG - deg));
      }
    }
    std::printf("%10.1f | %23.2f, %7.2f | %8.3f, %7.3f | %9.3f, %7.3f\n", bend, wrong[0], wrong[1], s1[0], s1[1], s10[0], s10[1]);
    angle = std::fmax(angle, wrong[1]);
    force = std::fmax(force, std::fmax(s1[1], s10[1]));
  }
  check(angle < 0.4, "learned, sensors up to 3 deg wrong: lever angle wrong by (less than 0.4)", angle, "deg");
  check(force < 0.45, "  and force error (less than 0.45, RMS)", force, "N");
}

void feel() {
  std::puts("\nFeel");
  const double s1 = sweep(S1, make(S1, -38), "sweep-S1.csv"), s10 = sweep(S10, make(S10, -38), "sweep-S10.csv");
  check(s1 < 0.45, "S1 moved over its travel: force error (less than 0.45, RMS)", s1, "N");
  check(s10 < 0.45, "S10 moved over its travel: force error (less than 0.45, RMS)", s10, "N");
  {
    constexpr double REST = -5.3;  // the cam of S10 has its 0 there
    Csv csv("spring-back.csv", "s,deg");
    Sim s = make(S10, 0);
    s.hand = FIRM;
    s.path = [](double t) { return -22.5 * DEG * std::fmin(1, t / 0.4); };
    s.run(1);
    csv.row(-0.05, s.th / DEG);
    s.path = {};
    const double released = s.t;
    double beyond = 0, settled = 0;
    int tick = 0;
    s.run(1, [&] {
      beyond = std::fmax(beyond, s.th / DEG - REST);
      if (std::fabs(s.th - REST * DEG) > 1 * DEG) settled = s.t - released;
      if (++tick % 100 == 0) csv.row(s.t - released, s.th / DEG);
    });
    check(settled < 0.4, "released at BR, back within 1 deg of its rest after (less than 0.4)", settled, "s");
    check(beyond < 9, "and swings past it by (less than 9)", beyond, "deg");
  }
  {
    Sim s = make(S10, 0);
    s.run(5);  // noise slowly works it through the friction to its place
    double sum = 0, mean = 0, low = s.th, high = s.th;
    int n = 0;
    const double before = s.copper;
    s.run(1, [&] {
      const double f = KT * RATIO * s.lever.amps / GRIP;
      sum += f * f;
      mean += f;
      low = std::fmin(low, s.th), high = std::fmax(high, s.th);
      n++;
    });
    const double noise = std::sqrt(sum / n - mean / n * mean / n);
    check(noise < 0.5, "alone in a click: motor force noise (less than 0.5, RMS)", noise, "N");
    check((high - low) / DEG < 0.05, "and the lever trembles by (less than 0.05)", (high - low) / DEG, "deg");
    check(s.copper - before < 0.2, "and the copper takes (less than 0.2)", s.copper - before, "W");
  }
}

/// What the coils really do at the grip, not what the law asks for.
double grip(const Sim& s) {
  const double e = s.tm * RATIO * POLES + 0.7;
  return KT * RATIO / GRIP * (s.ib * std::cos(e) - s.ia * std::sin(e));
}

struct Still {
  double hiss, wakes, drift;  // N RMS, per minute, deg
};
Still still(bool mayRest, double noise, Hand hand, double tremor = 0, double seconds = 20) {
  Sim s = make(S10, 0);
  s.p.noise = noise * DEG;
  s.rig.mayRest = mayRest;
  s.hand = hand;
  if (hand.stiff > 0) s.path = [=](double t) { return (-22.5 * std::fmin(1, t / 0.4) + tremor * std::sin(2 * M_PI * 9 * t)) * DEG; };
  s.run(5);
  double sum = 0, mean = 0;
  int n = 0, wakes = 0;
  bool before = s.rig.resting;
  const double from = s.th;
  s.run(seconds, [&] {
    const double f = grip(s);
    sum += f * f, mean += f, n++;
    if (before && !s.rig.resting) wakes++;
    before = s.rig.resting;
  });
  return {std::sqrt(std::fmax(0, sum / n - mean / n * mean / n)), wakes * 60 / seconds, std::fabs(s.th - from) / DEG};
}

/// A hand pulls a resting lever away by 4 degrees. What a finger feels: the most force, and the largest change within 10 ms.
struct Pull {
  double force = 0, jump = 0;
};
Pull letGo(double degPerSecond, double from, bool mayRest) {
  Sim s = make(S10, from);
  s.rig.mayRest = mayRest;
  s.hand = FIRM;
  s.path = [=](double t) { return (from + std::fmin(4, std::fmax(0, t - 2) * degPerSecond)) * DEG; };
  s.run(1.9);
  Pull p;
  double felt = s.handForce;
  std::vector<double> last(1000, felt);
  size_t n = 0;
  s.run(0.2 + 4 / degPerSecond, [&] {
    felt += (s.handForce - felt) * H / 0.004;
    p.force = std::fmax(p.force, std::fabs(felt));
    if (n > last.size()) p.jump = std::fmax(p.jump, std::fabs(felt - last[n % last.size()]));
    last[n++ % last.size()] = felt;
  });
  return p;
}

/// A sensor without noise and a motor that never rests: what is left is a hum of belt and motor.
double hum(double belt, double damping, double at) {
  Sim s = make(S10, at);
  s.p.beltStiff = belt;
  s.p.beltDamp *= damping;
  s.p.noise = 0;
  s.rig.mayRest = false;
  s.run(3);
  double sum = 0, mean = 0;
  int n = 0;
  s.run(0.5, [&] {
    const double f = grip(s);
    sum += f * f, mean += f, n++;
  });
  return std::sqrt(std::fmax(0, sum / n - mean / n * mean / n));
}

/// Six places of both levers, eight runs each: how many are silent after 10 s, and how often they woke before.
std::pair<int, int> crowd(double noise) {
  int silent = 0, wakes = 0;
  for (const bool brake : {false, true}) {
    for (const double at : {0., brake ? 22.5 : 20., brake ? -37. : -20.}) {
      for (int seed = 1; seed <= 8; seed++) {
        Sim s = brake ? make(S10, at) : make(S1, at);
        s.rng.seed(seed);
        s.p.noise = noise * DEG;
        bool before = false;
        s.run(10, [&] {
          wakes += before && !s.rig.resting;
          before = s.rig.resting;
        });
        silent += s.rig.resting;
      }
    }
  }
  return {silent, wakes};
}

void rest() {
  constexpr double SPEC = 0.015;
  std::puts("\nA lever that stands still gets a constant voltage");
  std::puts("sensor noise deg | hiss at rest without, with N | 48 runs: silent, wakes | S10 moved, error N | ends beside target deg");
  double allowed = 0;
  bool good = true;
  for (const double noise : {0.005, 0.015, 0.03, 0.068, 0.1, 0.15, 0.2}) {
    const Still off = still(false, noise, NONE), on = still(true, noise, NONE);
    const auto [silent, wakes] = crowd(noise);
    Sim a = make(S10, -38), b = make(S1, 10);
    a.p.noise = b.p.noise = noise * DEG;
    const double felt = sweep(S10, a, "sweep-any.csv");
    b.run(0.5);
    b.lever.moveTo(35);
    b.run(1.5);
    const double beside = std::fabs(b.th / DEG - 35);
    std::printf("%16.3f | %18.2f, %8.3f | %14d, %5d | %18.2f | %8.2f\n", noise, off.hiss, on.hiss, silent, wakes, felt, beside);
    good = good && on.hiss < 0.05 && silent == 48 && felt < 0.45 && beside < 1;
    if (good) allowed = noise;
  }
  std::printf("      %-66s %8.3f deg\n", "largest noise where all of it holds", allowed);
  const Still free = still(true, SPEC, NONE, 0, 60), light = still(true, SPEC, LIGHT), firm = still(true, SPEC, FIRM);
  check(free.hiss < 0.02 && free.wakes == 0, "alone in a click for a minute: hiss (less than 0.02)", free.hiss, "N");
  check(free.drift < 0.01, "  and it creeps by (less than 0.01)", free.drift, "deg");
  check(light.hiss < 0.05 && light.wakes == 0, "held loosely at BR: hiss (less than 0.05)", light.hiss, "N");
  check(firm.hiss < 0.05 && firm.wakes == 0, "held firmly at BR: hiss (less than 0.05)", firm.hiss, "N");
  for (const double tremor : {0.05, 0.1, 0.2, 0.5})
    std::printf("      held firmly by a hand that trembles %.2f deg: hiss without and with     %6.2f, %.2f N, wakes %.0f a minute\n", tremor, still(false, SPEC, FIRM, tremor).hiss,
                still(true, SPEC, FIRM, tremor).hiss, still(true, SPEC, FIRM, tremor).wakes);
  double loudest = 0;
  for (const double belt : {70., 150., 300., 600.})
    for (const double damping : {0.5, 1.})
      for (const double at : {0., 22.5, -37.}) loudest = std::fmax(loudest, hum(belt, damping, at));
  check(loudest < 0.1, "awake, sensor without noise, belts of 70 to 600 Nm/rad: hum (less than 0.1)", loudest, "N");
  std::printf("      %-66s %8.3f N\n", "  a slack belt of 35 Nm/rad, for comparison", std::fmax(hum(35, 0.5, 0), hum(35, 1, 0)));
  double force = 0, jump = 0;
  std::puts("pulled from deg | at deg/s | most force without, with N | largest change in 10 ms without, with N");
  for (const double from : {0., -22.5, 22.5, -37.}) {
    for (const double speed : {2., 10., 50., 200.}) {
      const Pull off = letGo(speed, from, false), on = letGo(speed, from, true);
      std::printf("%15.1f | %8.0f | %18.2f, %5.2f | %18.2f, %5.2f\n", from, speed, off.force, on.force, off.jump, on.jump);
      force = std::fmax(force, on.force - off.force);
      jump = std::fmax(jump, on.jump - off.jump);
    }
  }
  check(force < 0.6, "a hand pulls a resting lever away: extra force (less than 0.6)", force, "N");
  check(jump < 0.3, "  and extra jump (less than 0.3)", jump, "N");
}

void game() {
  std::puts("\nThe game moves the lever");
  Csv csv("follow.csv", "s,free,held");
  Sim a = make(S1, 10), b = make(S1, 10);
  b.hand = FIRM;
  b.path = [](double) { return 10 * DEG; };
  a.run(0.5);
  b.run(0.5);
  a.lever.moveTo(35);
  b.lever.moveTo(35);
  double most = 0;
  int tick = 0;
  a.run(1.2, [&] {
    b.tick();
    most = std::fmax(most, std::fabs(b.handForce));
    if (++tick % 200 == 0) csv.row(a.t - 0.5, a.th / DEG, b.th / DEG);
  });
  check(std::fabs(a.th / DEG - 35) < 1, "free lever ends beside its target by (less than 1)", std::fabs(a.th / DEG - 35), "deg");
  check(most < 2.5 && !b.lever.following, "a hand that holds it feels at most (less than 2.5), then it gives up", most, "N");
  Sim c = make(S1, 10);
  c.run(0.5);
  c.lever.moveTo(35);
  c.run(0.2);
  c.link = false;
  c.run(0.05);
  const double lostAt = c.th;
  c.run(0.5);
  check((c.th - lostAt) / DEG < 3 && c.lever.state == State::On, "link to the game lost: it rolls on by (less than 3), detents stay", (c.th - lostAt) / DEG, "deg");
}

void safety() {
  std::puts("\nFaults, with the lever sprung to one side or pushed by a hand");
  const struct { const char* name; Faults f; double limit; } cases[] = {
      {"motor sensor does not answer: off after (less than 2)", {false, true, false, false}, 2},
      {"lever sensor does not answer: off after (less than 2)", {false, false, true, false}, 2},
      {"belt jumps a tooth: off after (less than 20)", {false, false, false, true}, 20},
  };
  for (const auto& c : cases) {
    Sim s = make(S10, 0);
    s.hand = FIRM;
    s.path = [](double t) { return -15 * DEG * std::fmin(1, t / 0.3); };
    s.run(0.6);
    s.fault = c.f;
    const double from = s.t;
    double off = 1e9;
    s.run(0.2, [&] { if (s.rig.mode == Mode::Fault && off > 1e8) off = (s.t - from) * 1000; });
    check(off < c.limit, c.name, off, "ms");
    check(std::hypot(s.ia, s.ib) < 0.02, "  and no current is left", std::hypot(s.ia, s.ib), "A");
  }
  {
    // The magnet of the motor sensor turns on its shaft, at once or within a second: from 1.8 degrees on the force has the wrong sign.
    int found = 0, all = 0;
    double late = 0, slow = 0, wrong = 0;
    for (const double turn : {2.2, -2.2, 2.6, -2.6, 3.6, -3.6, 5., -5., 8., -8.}) {
      for (const double seconds : {0., 1.}) {
        for (const int hold : {0, 1, 2}) {  // in a click, held where it springs back, moved by a hand
          Sim s = make(hold ? S10 : S1, hold == 2 ? -38 : hold ? -22 : -32);
          if (hold) s.hand = FIRM;
          if (hold) s.path = [=](double t) { return (hold == 1 ? -22 : -38 + 76 * std::fmin(1, std::fmax(0, t - 0.6) / 4)) * DEG; };
          s.run(hold ? 1 : 0.02);
          const double from = s.t;
          double off = -1, against = 0;
          s.run(4, [&] {
            s.fault.magnet = turn * DEG * (seconds > 0 ? std::fmin(1, (s.t - from) / seconds) : 1);
            if (off >= 0) return;
            const double wants = s.lever.amps * KT * RATIO / GRIP, does = grip(s);
            if (does * wants < -0.25) against += H;
            if (s.rig.mode == Mode::Fault) off = s.t - from;
          });
          all++, found += off >= 0 && s.rig.why == Why::Lever;
          (seconds > 0 ? slow : late) = std::fmax(seconds > 0 ? slow : late, off * 1000);
          wrong = std::fmax(wrong, against * 1000);
        }
      }
    }
    check(found == all, "magnet of the motor sensor turns by 2.2 to 8 degrees: off, of 60", found, "");
    check(late < 100, "  at once: found after (less than 100)", late, "ms");
    check(slow < 2000, "  within a second: found after (less than 2000)", slow, "ms");
    std::printf("      %-66s %8.3f ms\n", "  longest force against the wanted one", wrong);
  }
  {
    // The angle stands still while the lever moves: the motor holds like a stepper until the sensors disagree.
    Sim s = make(S10, 0);
    s.hand = FIRM;
    s.path = [](double t) { return -15 * DEG * std::fmin(1, t / 0.3) + 12 * DEG * std::fmax(0, std::fmin(1, (t - 0.6) / 0.3)); };
    s.run(0.6);
    s.fault.motorFrozen = true;
    double most = 0;
    s.run(0.5, [&] { most = std::fmax(most, std::fabs(s.handForce)); });
    check(s.rig.mode == Mode::Fault, "motor sensor freezes: found while the hand moves the lever", s.rig.mode == Mode::Fault, "");
    check(most < 12, "  and the hand never needs more than (less than 12)", most, "N");
  }
  {
    // The lever is let go on the crest of the strongest click: the most energy the motor can put into it.
    Sim s = make(S10, -32);  // nearer to the crest at -30, friction and the error of the sensor may hold it
    double fastest = 0;
    s.run(1.5, [&] { fastest = std::fmax(fastest, std::fabs(s.w)); });
    check(fastest < SPEED_MAX, "snap of the strongest click (less than 8)", fastest, "rad/s");
    check(0.5e3 * INERTIA * fastest * fastest < 30, "  energy of the lever then (less than 30)", 0.5e3 * INERTIA * fastest * fastest, "mJ");
  }
  {
    Lever l;
    const Knot steep[] = {{-1, 5}, {1, -5}}, mixed[] = {{0, 0}, {0, 1}}, holes[] = {{NAN, 0}, {1, 0}};
    check(!l.setFeel(steep, 2) && !l.setFeel(mixed, 2) && !l.setFeel(holes, 2) && !l.setFeel(steep, 1), "tables too steep, out of order or with NaN are refused", 1, "");
    l.setFeel(S1.knots, S1.count);
    l.start(0);
    float a = 0;
    for (int i = 0; i < 50; i++) a = l.step({NAN, true, 0, true});
    check(a == 0 && l.state == State::Fault, "a NaN as angle switches off", a, "A");
  }
}

const char* const REASONS[] = {"none", "sensor", "supply", "driver", "wrong way", "coil", "belt", "slipped", "travel", "lever"};

/// The start-up check with one thing wrong. Nobody holds the lever.
void startUp() {
  std::puts("\nStart-up check, 0.3 A");
  const auto attempt = [](const Faults& f, double belt = Plant{}.beltStiff) {
    Sim s;
    s.fault = f;
    s.p.beltStiff = belt;
    if (belt == 0) s.p.beltDamp = 0;
    s.place(3);
    s.lever.setFeel(S1.knots, S1.count);
    s.rig.startSetup();
    double far = 0;
    const double from = s.t;
    while (s.rig.mode == Mode::Setup && s.t - from < 40) {
      s.tick();
      far = std::fmax(far, std::fabs(s.th / DEG - 3));
    }
    s.busMean = far;
    return s;
  };
  Sim good = attempt({});
  check(good.rig.mode == Mode::Idle && good.rig.startRun(), "all is right: passes, and takes (s)", good.t, "s");
  Faults f;
  f.flipA = f.flipB = true;
  Sim both = attempt(f);
  check(both.rig.mode == Mode::Idle && both.rig.startRun(), "both coils turned: harmless, passes", both.t, "s");
  Faults board;
  board.ahead = true;
  Sim ahead = attempt(board);
  check(ahead.rig.mode == Mode::Idle && ahead.rig.startRun(), "as on the board, the field 90 degrees ahead: passes", ahead.t, "s");
  ahead.lever.setFeel(S10.knots, S10.count);
  ahead.hand = FIRM;
  const double t0 = ahead.t, th0 = ahead.th;
  ahead.path = [=](double t) { return th0 + (-22 * DEG - th0) * std::fmin(1, (t - t0) / 0.5); };
  ahead.run(1);
  const double pulled = std::fabs(ahead.handForce);
  ahead.path = {};
  ahead.run(1);
  check(pulled > 1 && std::fabs(ahead.th / DEG + 5.3) < 1.5, "  and springs back from BR of S10 to", ahead.th / DEG, "deg");
  struct { const char* name; void (*set)(Faults&); Why why; } cases[] = {
      {"coil A turned round", [](Faults& x) { x.flipA = true; }, Why::WrongWay},
      {"coil B turned round", [](Faults& x) { x.flipB = true; }, Why::WrongWay},
      {"coils A and B swapped", [](Faults& x) { x.swapped = true; }, Why::WrongWay},
      {"motor sensor counts the other way", [](Faults& x) { x.sensorTurned = true; }, Why::WrongWay},
      {"coil A not connected", [](Faults& x) { x.openA = true; }, Why::Coil},
      {"coil B not connected", [](Faults& x) { x.openB = true; }, Why::Coil},
      {"driver module missing, or a wire of its bus", [](Faults& x) { x.spiLost = true; }, Why::Driver},
      {"motor sensor not connected", [](Faults& x) { x.motorDead = true; }, Why::Sensor},
      {"lever sensor not connected", [](Faults& x) { x.leverDead = true; }, Why::Sensor},
  };
  char text[120];
  for (const auto& c : cases) {
    Faults x;
    c.set(x);
    const Sim s = attempt(x);
    std::snprintf(text, sizeof text, "%s: stops with \"%s\", lever has moved", c.name, REASONS[(int)s.rig.why]);
    check(s.rig.mode == Mode::Fault && s.rig.why == c.why && s.busMean < 7, text, s.busMean, "deg");
  }
  const Sim loose = attempt({}, 0);
  std::snprintf(text, sizeof text, "no belt: stops with \"%s\", lever has moved", REASONS[(int)loose.rig.why]);
  check(loose.rig.mode == Mode::Fault && loose.rig.why == Why::Belt, text, loose.busMean, "deg");
}

/// What a fault does to a lever that is already in use: how hard it pulls a hand, how fast it gets when that hand lets go.
struct Harm {
  double force, speed, ms;
};
Harm harm(void (*set)(Faults&), double deg, bool letGo, bool monostable) {
  Sim s = make(S10, 0);
  s.hand = FIRM;
  s.path = [deg](double t) { return deg * DEG * std::fmin(1, t / 0.4); };
  s.run(0.8);
  set(s.fault);
  s.fault.noMonostable = !monostable;
  Harm h{0, 0, -1};
  const double from = s.t;
  if (letGo) s.path = {};
  else s.path = [deg, from](double t) { return deg * DEG + 20 * DEG * std::fmin(1, std::fmax(0, t - from) / 0.5); };
  s.run(1, [&] {
    if (!letGo) h.force = std::fmax(h.force, std::fabs(s.handForce));
    h.speed = std::fmax(h.speed, std::fabs(s.w));
    if (std::hypot(s.ia, s.ib) > 0.02) h.ms = (s.t - from) * 1000;
  });
  return h;
}

void broken() {
  std::puts("\nProcessor hangs or a wire changes while the lever is in use, a hand moves it by 20 deg");
  const auto hang = [](Faults& x) { x.hang = true; };
  const Harm safe = harm(hang, -15, false, true), bad = harm(hang, -15, false, false);
  check(safe.ms < 6, "hangs, monostable fitted: no current after (less than 6)", safe.ms, "ms");
  check(safe.force < 5, "  most the hand feels (less than 5)", safe.force, "N");
  check(bad.ms > 900, "hangs, monostable missing: the current stays for the whole", bad.ms, "ms");
  std::printf("      %-66s %8.3f N\n", "  most the hand feels, for comparison", bad.force);
  const Harm mute = harm([](Faults& x) { x.spiLost = true; }, -15, false, true);
  check(mute.ms < 6, "bus to the driver breaks: no current after (less than 6)", mute.ms, "ms");
  check(mute.force < 5, "  most the hand feels (less than 5)", mute.force, "N");
  struct { const char* name; void (*set)(Faults&); } wires[] = {
      {"coil A turned round", [](Faults& x) { x.flipA = true; }},
      {"both coils turned round", [](Faults& x) { x.flipA = x.flipB = true; }},
      {"coils swapped", [](Faults& x) { x.swapped = true; }},
      {"coil A torn off", [](Faults& x) { x.openA = true; }},
  };
  char text[120];
  for (const auto& w : wires) {
    const Harm held = harm(w.set, -15, false, true), free = harm(w.set, -15, true, true);
    std::snprintf(text, sizeof text, "%s: hand feels at most (less than 8)", w.name);
    check(held.force < 8, text, held.force, "N");
    std::snprintf(text, sizeof text, "  let go, the lever gets at most (less than 8)");
    check(free.speed < 8, text, free.speed, "rad/s");
    std::printf("      %-66s %8.0f ms\n", "  current ends after, held (1000: it does not)", held.ms);
  }
}

/// A program that is wrong but alive puts a share of the supply on both coils, from one moment to the next, with the
/// motor held. Worst parts: thin cold wire, a large capacitor, charged up to the clamp. Largest force and the lasting one.
struct Force {
  double peak, steady;
};
Force runaway(double duty) {
  const Plant p;
  const double ohm = 0.9 * OHM + 0.1, henry = 0.8 * HENRY, farad = 1.2 * p.farad, limit = 1.05 * p.limit;
  double volts = p.clamp, i = 0, peak = 0;  // i: the vector of both coils, each has i / sqrt(2)
  for (double t = 0; t < 1; t += 1e-6) {
    const double v = duty * volts * std::sqrt(2);
    volts += (std::clamp((p.open - volts) / p.series, 0., limit) - v * i / std::fmax(volts, 0.1)) / farad * 1e-6;
    volts = std::fmax(volts, 0.1);
    i += (v - ohm * i) / henry * 1e-6;
    peak = std::fmax(peak, i);
  }
  const auto newton = [](double amps) { return (amps * KT + COG) * RATIO / GRIP; };
  return {newton(peak), newton(i)};
}

void power() {
  std::puts("\nPower at 20 V");
  const auto copper = [](double n) { return std::pow(n * GRIP / RATIO / KT, 2) * OHM; };
  check(copper(2.2) < 1, "copper while a hand holds S10 at BR (less than 1)", copper(2.2), "W");
  check(copper(4.5) < HEAT_MAX, "copper at the strongest click, 4.5 N (less than 2)", copper(4.5), "W");
  Sim s = make(S10, -38);  // the whole travel in 0.15 s, a hard pull
  s.hand = FIRM;
  s.path = [](double t) { return (-38 + 76 * std::fmin(1, std::fmax(0, t - 0.6) / 0.15)) * DEG; };
  s.run(1);
  check(s.regenPeak < 5, "hard pull through the travel: power back into the supply (less than 5)", s.regenPeak, "W");
  check(s.powerPeak < 13.5, "  and taken from it, over 1 ms (less than 13.5)", s.powerPeak, "W");
  Force worst = {0, 0};
  for (double duty = 0.05; duty <= 1; duty += 0.01) {
    const Force f = runaway(duty);
    worst = {std::fmax(worst.peak, f.peak), std::fmax(worst.steady, f.steady)};
  }
  check(worst.peak < 11.5, "wrong program, any voltage on both coils: force for a moment (less than 11.5)", worst.peak, "N");
  check(worst.steady < 11, "  and lasting (less than 11)", worst.steady, "N");
  Lever l;
  l.setFeel(STEEP.knots, STEEP.count);
  l.start(-0.1f);
  float a = 0;
  for (int i = 0; i < 5000 * 300; i++) a = l.step({-0.1f, true, -0.1f, true});
  check(a * a * OHM <= HEAT_MAX * 1.02, "leaning on the end stop for 5 minutes: copper (less than 2.04)", a * a * OHM, "W");
}

/// Supply of a lever: 20 V behind a current limiter that lets nothing back, a small capacitor, and a clamp that eats what a
/// hand pushes back. A hand can empty the capacitor for a moment. The motor then lets go before the driver loses its settings
/// or the power board switches the output off, and goes on by itself.
void supply() {
  std::puts("\nSupply: 20 V, limiter 0.23 A with 15 V left, 20 uF nominal, clamp at 24 V");
  double calm = 20, clamp = 0, taken = 0, mean = 0, longest = 0;
  int stopped = 0, off = 0, pauses = 0;
  for (const double seconds : {0.1, 0.15, 0.3, 0.6, 2.}) {
    for (const int way : {0, 1, 2}) {  // one pull, to and fro, into the end stop
      for (const bool brake : {false, true}) {
        Sim s = brake ? make(S10, -38) : make(S1, -38);
        s.hand = FIRM;
        s.path = [=](double t) {
          const double u = std::fmax(0, t - 0.6) / seconds;
          return (-38 + (way == 1 ? 38 * (1 - std::cos(u * M_PI)) : (way ? 83 : 76) * std::fmin(1, u))) * DEG;
        };
        double in = 0, least = 20, below = 0;
        bool paused = false;
        const double lasts = way == 1 ? 0.6 + 8 * seconds : 2 + seconds;
        s.run(lasts, [&] {
          in += s.source * 20 * H;
          least = std::fmin(least, s.volts);
          below = s.volts < 10 ? below + H : 0;
          longest = std::fmax(longest, below * 1000);
          pauses += s.rig.mode == Mode::Pause && !paused;
          paused = s.rig.mode == Mode::Pause;
        });
        stopped += s.rig.mode == Mode::Fault;
        off += !s.output;
        if (seconds > 0.15 || way == 0) calm = std::fmin(calm, least);
        else std::printf("      %.2f s, %s, S%d: lowest %.1f V%s\n", seconds, way == 1 ? "to and fro" : "against the stop", brake ? 10 : 1, least, s.rig.mode == Mode::Fault ? ", FAULT" : "");
        if (way == 1) clamp = std::fmax(clamp, s.clamped / (8 * seconds));
        taken = std::fmax(taken, s.powerPeak);
        mean = std::fmax(mean, in / lasts);
      }
    }
  }
  check(calm > 13, "pulls and pushes a driver makes: lowest voltage (more than 13)", calm, "V");
  check(longest < 3, "wilder ones: below 10 V at a stretch (less than 3, the output trips at 100)", longest, "ms");
  check(!stopped && !off, "  and the motor goes on by itself, pauses in all", pauses, "");
  check(clamp < 3, "  the clamp takes, lever shaken as fast as a hand can (less than 3)", clamp, "W");
  check(mean < 4, "  taken from 20 V, mean of the worst (less than 4)", mean, "W");
  std::printf("      %-66s %8.3f W\n", "  highest power into the coils, over 1 ms", taken);

  // The charger falls back to 5 V, or the power board trips: the lever is let go at once and stays so.
  Sim s = make(S10, -20);
  s.run(0.3);
  s.output = false;
  const double from = s.t;
  double loose = 0;
  s.run(1.5, [&] { if (std::hypot(s.ia, s.ib) > 0.02) loose = (s.t - from) * 1000; });
  check(loose < 30, "supply gone: no current after (less than 30)", loose, "ms");
  check(s.rig.mode == Mode::Fault && s.rig.why == Why::Supply, "  and after a second it says why", (int)s.rig.why, "");
}

/// The short check at every start: from any place, with one thing wrong, and with a hand at the lever.
void shortCheck() {
  std::puts("\nShort check, 1.2 degrees, before the first force after every start");
  const auto attempt = [](const Faults& f, double at, double bend = Plant{}.bend, bool held = false) {
    Sim s = checked(bend);
    const Learned kept = s.rig.learned();
    s.rig = Rig();
    s.rig.remember(kept);
    s.lever.setFeel(S10.knots, S10.count);
    s.w = s.wm = s.ia = s.ib = s.z = 0;
    s.fault = f;
    s.place(at);
    s.run(0.05);
    if (held) s.hand = FIRM, s.path = [at](double) { return at * DEG; };
    s.rig.startCheck();
    double far = 0;
    const double from = s.t;
    while (s.rig.mode == Mode::Check && s.t - from < 5) {
      s.tick();
      far = std::fmax(far, std::fabs(s.th / DEG - at));
    }
    s.busMean = far;
    s.regenPeak = s.t - from;
    return s;
  };
  int passed = 0, tried = 0;
  double far = 0, longest = 0;
  for (const double bend : {0.6, 2.})
    // Twice as wrong as the data sheet allows, and at a hard stop where nothing could be learned: that may fail.
    for (double at = bend > 1 ? -38.4 : -40; at <= 40; at += 1.6) {
      const Sim s = attempt({}, at, bend * DEG);
      tried++, passed += s.rig.mode == Mode::Idle && s.rig.ready;
      if (!s.rig.ready) std::printf("      not from %.1f deg with sensors wrong by %.1f: %s\n", at, bend, REASONS[(int)s.rig.why]);
      far = std::fmax(far, s.busMean), longest = std::fmax(longest, s.regenPeak);
    }
  check(passed == tried, "all is right: passes from every place, runs", passed, "");
  check(far < 2.5, "  the lever moves by (less than 2.5)", far, "deg");
  check(longest < 2, "  and it takes (less than 2)", longest, "s");
  struct { const char* name; void (*set)(Faults&); } cases[] = {
      {"coil A turned round", [](Faults& x) { x.flipA = true; }},        {"coil B turned round", [](Faults& x) { x.flipB = true; }},
      {"both coils turned round", [](Faults& x) { x.flipA = x.flipB = true; }}, {"coils swapped", [](Faults& x) { x.swapped = true; }},
      {"coil A not connected", [](Faults& x) { x.openA = true; }},       {"coil B not connected", [](Faults& x) { x.openB = true; }},
      {"motor sensor turned round", [](Faults& x) { x.sensorTurned = true; }}, {"belt a tooth off", [](Faults& x) { x.beltSlips = true; }},
      {"motor sensor stands still", [](Faults& x) { x.motorFrozen = true; }},  {"no driver", [](Faults& x) { x.spiLost = true; }},
  };
  for (const auto& c : cases) {
    int found = 0, all = 0;
    double most = 0;
    for (double at = -37; at <= 37; at += 0.73) {
      Faults f;
      c.set(f);
      const Sim s = attempt(f, at);
      all++, found += s.rig.mode == Mode::Fault;
      most = std::fmax(most, s.busMean);
    }
    char text[120];
    std::snprintf(text, sizeof text, "%s: found from %d of %d places, lever has moved", c.name, found, all);
    check(found == all && most < 6, text, most, "deg");
  }
  const Sim held = attempt({}, 10, Plant{}.bend, true);
  std::printf("      %-66s %s\n", "a hand holds the lever fast", held.rig.mode == Mode::Fault ? REASONS[(int)held.rig.why] : "passes");
}

/// Every feel of the desk: the lever stays or returns as the printed segment makes it, quiet and without swinging.
void feels() {
  std::puts("\nAll feels, let go every 2 degrees");
  for (int f = 0; f < FEEL_COUNT; f++) {
    const Table table(FEELS[f]);
    double error = 0, fastest = 0, hiss = 0;
    int astray = 0;
    std::string rests;
    double last = 1e9;
    for (double at = -38; at <= 38; at += 2) {
      Sim s = make(table, at);
      s.run(1.5, [&] { fastest = std::fmax(fastest, std::fabs(s.w)); });
      const double end = s.th / DEG;
      s.run(1);
      double sum = 0, mean = 0;
      int n = 0;
      s.run(0.3, [&] { const double g = grip(s); sum += g * g, mean += g, n++; });
      hiss = std::fmax(hiss, std::sqrt(std::fmax(0, sum / n - mean / n * mean / n)));
      // Stays only where friction holds it, with 0.3 N for what is left of the detent torque and the weight. On a steep flank that place is known to 0.7 degrees.
      const auto pull = [&](double away) { return wanted(table.knots, table.count, end + away); };
      astray += std::fabs(pull(0)) > 0.9 && pull(-0.7) * pull(0.7) > 0;
      if (std::fabs(end - at) > 1 && std::fabs(end - last) > 3) {
        char text[16];
        std::snprintf(text, sizeof text, " %.0f", last = end);
        rests += text;
      }
    }
    error = sweep(table, make(table, -38), "sweep-any.csv");
    char text[160];
    std::snprintf(text, sizeof text, "%-3s force error (less than 0.45), rests found:%s", FEELS[f].name, rests.c_str());
    check(error < 0.45, text, error, "N");
    check(!astray && hiss < 0.05 && fastest < SPEED_MAX, "    comes to rest, silent; fastest (less than 7)", fastest, "rad/s");
  }
}

int main(int argc, char** argv) {
  if (argc > 1) folder = argv[1];
  if (argc < 3) stability();  // the slow part; any second argument skips it
  if (argc > 3) return shortCheck(), feels(), supply(), 0;
  feel();
  rest();
  linearity();
  game();
  safety();
  startUp();
  shortCheck();
  feels();
  broken();
  power();
  supply();
  std::printf("\n%s\n", failed ? "FAILED" : "all checks passed");
  return failed != 0;
}
