// The desk's logic, the haptic board's logic and the simulated lever together, over a bus made of bytes: pnpm test:firmware
#undef NDEBUG
#include "../../prototypes/haptic-lever/plant.h"
#include "../haptic/board.h"
#include "../haptic/driver.h"
#include <haptic_text.h>
#include <cassert>
#include <cstdio>
#include <cstring>

static LeverConfig leverOf(uint8_t feel, bool brake) {
  LeverConfig c;
  c.brake = brake;
  c.reset(Source::Module);
  c.feel = feel;
  // As on the desk: the raw angle falls away from the driver, and the travel crosses 0.
  c.set(CAL_LOW, brake ? 3490 : 316);
  if (!brake) c.set(CAL_NEUTRAL, 3951);
  c.set(CAL_HIGH, brake ? 316 : 3490);
  c.emergency = brake ? 0 : 145;
  return c;
}

/// One module with its motor, on one side of a desk.
struct Rigged {
  Sim sim;
  Board board;
  HapticBus::Target target;
  HapticBus::Status status;
  HapticBus::UpdateState update;
  HapticBus::Identity identity = HapticBus::sealed(HapticBus::IDENTITY, HapticBus::Identity{});
  bool seated = true, onBus = true, dead = false;
  int cutAfter = -1;  // bytes until the ribbon is pulled off
  uint32_t boardMs = 0, msAhead = 0;
  HapticBus::Control last;
  int steps = 0, saves = 0, controls = 0;
  std::vector<uint8_t> file;  // of an update
  uint32_t fileLength = 0;

  Rigged() {
    sim.volts = 0;
    sim.output = false;
    sim.brain = [this](const Raw& in) -> Coils {
      if (dead) return {};
      boardMs = (uint32_t)(sim.t * 1000) + msAhead;
      const Coils c = board.step(in, seated, boardMs);
      if (board.needDriver) board.driverIs(!sim.fault.spiLost);
      if (board.save) board.save = false, saves++;
      if (++steps % 25 == 0) status = board.status(seated);
      return c;
    };
  }
  Rigged(const Rigged&) = delete;

  void learn() {  // as from the flash
    static const Learned known = [] {
      Sim s;
      s.place(5);
      s.rig.startSetup();
      s.run(30);
      assert(s.rig.known);
      return s.rig.learned();
    }();
    board.rig.remember(known);
  }

  void end() {
    target.end(identity, status, update, [&](uint8_t reg, const uint8_t* data, int n) {
      HapticBus::Control c;
      HapticBus::FeelPart f;
      HapticBus::UpdatePart u;
      if (reg == HapticBus::CONTROL && HapticBus::read(reg, data, n, c)) board.take(c, boardMs), last = c, controls++;
      if (reg == HapticBus::FEEL && HapticBus::read(reg, data, n, f)) board.take(f);
      if (reg == HapticBus::UPDATE && HapticBus::read(reg, data, n, u)) takeUpdate(u);
    });
  }
  void takeUpdate(const HapticBus::UpdatePart& p) {
    HapticBus::UpdateState next = update;
    if (p.offset == HapticBus::UPDATE_BEGIN) {
      HapticBus::UpdateBegin b;
      memcpy(&b, p.data, sizeof(b));
      fileLength = b.length, file.clear(), next = {};
      board.updating = true;
    } else if (p.offset == next.next && next.next < fileLength) {
      for (int i = 0; i < p.BYTES && file.size() < fileLength; i++) file.push_back(p.data[i]);
      next.next = (uint32_t)file.size();
    }
    update = HapticBus::sealed(HapticBus::UPDATE, next);
  }

  // The bus, as the desk uses it
  bool byte(uint8_t b) {
    if (cutAfter == 0) return onBus = false;
    if (cutAfter > 0) cutAfter--;
    target.take(b);
    return true;
  }
  bool write(uint8_t reg, const void* data, int n) {
    if (!onBus || dead) return false;
    bool ok = byte(reg);
    for (int i = 0; ok && i < n; i++) ok = byte(((const uint8_t*)data)[i]);
    end();  // the STOP, or the next START after a cut
    return ok;
  }
  bool read(uint8_t reg, void* data, int n) {
    if (!onBus || dead || !byte(reg)) return false;
    end();
    for (int i = 0; i < n; i++) ((uint8_t*)data)[i] = target.give();
    return true;
  }
};

struct World {
  Rigged a, b;
  HapticDesk desk;
  HapticWorld w;
  LeverConfig cfg[2] = {leverOf(1, false), leverOf(10, true)};
  HapticGuard guard[2];
  int out[2] = {};
  bool swapped = false, second = false, noCable = false, shorted = false;
  bool mute = false;  // the power board does not answer and keeps its outputs as they are
  int switchedOn = 0;
  int slipped = 0;  // 0.01 degrees the magnet of the AS5600 turned on its axle
  uint32_t offAt = 0, offFor = 0;
  uint8_t outputs = 0;

  explicit World(double at = 0) {
    w.charger = w.allowed20V = true;
    drive(false);
    a.learn(), b.learn();
    a.sim.place(at);
  }
  void drive(bool on) { w.game = w.driven = on; }
  int raw(int i) { return HapticGuard::raw(cfg[i], (int)std::lround((i ? b : a).sim.th / DEG * 100) + (i ? 0 : slipped)); }

  void run(double seconds) {
    for (int ms = 0; ms < seconds * 1000; ms++) {
      w.now++;
      if (mute) w.allowed20V = false, w.outputs = 0;
      const uint8_t want = desk.power(w, second ? 1 | 1 << MODULES_PER_SIDE : 1);
      if (!(want & 1) && outputs & 1) offAt = w.now;
      if (want & 1 && !(outputs & 1)) offFor = w.now - offAt;
      for (int i = 0; i < 2 && !mute; i++) {  // the power board: asked again, an output that tripped comes back
        Rigged& r = swapped == (i == 0) ? b : a;
        if (!(want >> i & 1) || !w.charger || !w.allowed20V) r.sim.output = false;
        else if (!(outputs >> i & 1)) r.sim.output = !noCable, switchedOn++;
        if (shorted) r.sim.output = false;
      }
      if (!mute) outputs = want;
      if (!mute) w.outputs = (outputs & 1 && (noCable || (swapped ? b : a).sim.output) ? 1 : 0) | (outputs & 2 && (swapped ? a : b).sim.output ? 2 : 0);
      for (int i = 0; i < (second ? 2 : 1); i++) {
        const int m = i * MODULES_PER_SIDE;
        desk.modules[m].turn(i ? b : a, w, cfg[i].haptic(), desk.powered(m));
        desk.modules[m].compare(HapticGuard::angle(cfg[i], raw(i)), w.now);
        desk.modules[m].look(w, desk.powered(m), desk.isCrossed(), true);
        out[i] = guard[i].apply(cfg[i], raw(i), desk.motor(m, w.now));
      }
      for (int n = 0; n < 100; n++) {
        a.sim.tick();
        if (second) b.sim.tick();
      }
    }
  }
  HapticStatus is(int i = 0) const { return desk.modules[i * MODULES_PER_SIDE].view.status; }
  HapticBus::Reason why() const { return desk.modules[0].view.reason; }
  bool force() const { return std::hypot(a.sim.ia, a.sim.ib) > 0.02; }
  double at() const { return a.sim.th / DEG; }
  void hold(double deg) {
    a.sim.hand = FIRM;
    const double from = at(), t0 = a.sim.t;
    a.sim.path = [=](double t) { return (from + (deg - from) * std::fmin(1, (t - t0) / 0.4)) * DEG; };
  }
  void letGo() { a.sim.path = {}; }
};

static void is(const World& w, HapticStatus wanted, int line) {
  if (w.is() == wanted) return;
  std::printf("line %d: status %d, reason %d, wanted %d; lever at %.1f\n", line, (int)w.is(), (int)w.why(), (int)wanted, w.at());
  assert(false);
}
#define IS(world, wanted) is(world, HapticStatus::wanted, __LINE__)

static void bus() {
  using namespace HapticBus;
  // A write that is cut off, has a wrong byte or too many of them changes nothing.
  Rigged r;
  Control order;
  order.permission = Permission::Move, order.command = Command::Setup, order.sequence = 7;
  const Control c = sealed(CONTROL, order);
  for (int cut = 0; cut <= (int)sizeof(c); cut++) {
    r.onBus = true;
    r.cutAfter = cut;
    r.write(CONTROL, &c, sizeof(c));
    assert(r.controls == 0);
  }
  r.onBus = true, r.cutAfter = -1;
  for (int i = 0; i < (int)sizeof(c); i++) {
    uint8_t wrong[sizeof(c)];
    memcpy(wrong, &c, sizeof(c));
    wrong[i] ^= 4;
    r.write(CONTROL, wrong, sizeof(wrong));
  }
  r.write(FEEL, &c, sizeof(c));
  uint8_t longer[LONGEST + 20] = {};
  memcpy(longer, &c, sizeof(c));
  r.write(CONTROL, longer, sizeof(c) + 1);
  r.write(CONTROL, longer, sizeof(longer));
  assert(r.controls == 0);
  r.write(CONTROL, &c, sizeof(c));
  assert(r.controls == 1);

  // The status that is read is of one moment, also when a new one comes in between.
  Status before, after, got;
  before.lever = 1111, before.state = HapticBus::State::Running;
  after.lever = -2222, after.state = HapticBus::State::Fault;
  r.status = sealed(STATUS, before);
  r.target.take(STATUS);
  r.end();
  uint8_t bytes[sizeof(got)];
  for (int i = 0; i < (int)sizeof(got); i++) {
    if (i == 5) r.status = sealed(STATUS, after);
    bytes[i] = r.target.give();
  }
  memcpy(&got, bytes, sizeof(got));
  assert(intact(STATUS, got) && got.lever == 1111 && got.state == HapticBus::State::Running && r.target.give() == 0xFF);

  // A table arrives whole or not at all.
  FeelStore store;
  FeelPart part;
  part.count = 20;
  assert(!store.add(part));
  part.first = 16;
  assert(!store.add(part));  // the one in the middle is missing
  part.first = 8;
  assert(!store.add(part));
  part.first = 16;
  assert(store.add(part) && !store.add(part));
  part.first = 0, part.count = 200;
  assert(!store.add(part));
}

static void feels() {
  for (const Feel& f : FEELS) {
    const Table t(f);
    Lever l;
    assert(f.count <= KNOTS_MAX && l.setFeel(t.knots, t.count));
  }
  // Where the levers of LEVERS.md hold, and from where they spring back.
  const auto rest = [](int feel, int deg) { return FeelMap::rest(FEELS[feel - 1], deg * 100) / 100.; };
  assert(std::fabs(rest(10, -22) + 5) < 1.5 && std::fabs(rest(10, 13) + 5) < 1.5);  // BR and REL back to 0
  assert(rest(10, 24) > 22 && rest(10, -36) < -37);                                 // RP and EB hold
  assert(rest(1, 20) == 20 && rest(1, -20) == -20 && std::fabs(rest(1, 3)) < 1 && rest(1, -36) < -38);
  assert(std::fabs(rest(2, 25)) < 1.5 && std::fabs(rest(2, -25)) < 1.5 && rest(9, 25) < 1.5);
  // There and back between angle and reading.
  for (const LeverConfig& c : {leverOf(1, false), leverOf(10, true)}) {
    for (int a = -4000; a <= 4000; a += 100) assert(abs(HapticGuard::angle(c, HapticGuard::raw(c, a)) - a) <= 10);
    assert(HapticGuard::angle(c, c.brake ? c.high : c.low) == -HapticGuard::END);
  }
}

static void normal() {
  World w(20);
  w.run(4);
  IS(w, Running);
  assert(w.out[0] == w.raw(0));  // what the sensor sees goes to the game as it is
  // The notch at 0 is there.
  w.hold(3);
  w.run(1);
  w.letGo();
  w.run(1);
  assert(std::fabs(w.at()) < 0.8);
  // The game begins: the motor goes on.
  w.drive(true);
  w.run(1);
  IS(w, Running);
  // The desk is not heard any more: no force after the time of the permission, and no 20 V.
  w.a.onBus = false;
  w.run(0.4);
  assert(w.a.board.rig.mode == Mode::Idle && !w.force() && !w.desk.powered(0));
  IS(w, Silent);
  w.a.onBus = true;
  w.run(3);
  IS(w, Running);  // the wiring was proved, so no check is needed in the middle of a game
}

/// Nothing moves by itself while the game runs.
static void checks() {
  World w(20);
  w.drive(true);
  w.run(4);
  IS(w, Parked);
  assert(std::fabs(w.at() - 20) < 0.3);
  // The game starts in the middle of the short check, and later of the full one.
  w.drive(false);
  for (int i = 0; i < 50 && w.is() != HapticStatus::Checking; i++) w.run(0.05);
  IS(w, Checking);
  w.drive(true);
  w.run(0.1);
  assert(w.a.board.rig.mode == Mode::Idle);
  w.drive(false);
  w.run(3);
  IS(w, Running);
  w.desk.modules[0].setup(w.w.now);
  w.run(2.8);
  IS(w, Announced);
  assert(w.a.board.rig.mode != Mode::Setup);
  w.run(2);
  IS(w, SettingUp);
  w.drive(true);
  w.run(0.1);
  assert(w.a.board.rig.mode == Mode::Idle && !w.a.saves);
  const double left = w.at();
  w.run(1);
  IS(w, NeedsSetup);
  assert(std::fabs(w.at() - left) < 1.5);
  // An order given while somebody drives is not kept for later.
  w.desk.modules[0].setup(w.w.now);
  w.run(1);
  w.drive(false);
  w.run(2);
  IS(w, NeedsSetup);
  w.a.sim.place(3);
  w.desk.modules[0].setup(w.w.now);
  w.run(27);
  IS(w, Running);
  assert(w.a.saves == 1);
}

static void faults() {
  using HapticBus::Reason;
  {  // a hung board
    World w;
    w.run(4);
    w.a.dead = true;
    w.run(0.3);
    assert(!w.desk.powered(0));
    IS(w, Silent);
  }
  {  // it answers, but its control loop stands still: only the counter of its life tells
    World w;
    w.run(4);
    w.a.sim.brain = [](const Raw&) { return Coils{}; };
    w.run(0.4);
    assert(!w.desk.powered(0));
    IS(w, Silent);
  }
  {  // a sensor that fails for a moment is tried again after a pause without 20 V, three times in a minute
    World w;
    w.run(4);
    w.a.sim.fault.leverDead = true;
    w.run(0.2);
    assert(!w.desk.powered(0) && !w.force());
    w.a.sim.fault.leverDead = false;
    w.run(4);
    IS(w, Running);
    assert(w.offFor >= 500);
    w.a.sim.fault.leverDead = true;
    w.run(20);
    IS(w, Fault);
    assert(w.why() == Reason::Sensor && !w.desk.powered(0));
    w.a.sim.fault.leverDead = false;
    w.run(5);
    IS(w, Fault);
    w.desk.again(0);
    w.run(4);
    IS(w, Running);
  }
  {  // a wrong wire is not tried again
    World w(10);
    w.a.sim.fault.flipA = w.a.sim.fault.flipB = false;
    w.a.sim.fault.openA = true;
    w.run(8);
    IS(w, Fault);
    assert(!w.force());
  }
  {  // no driver module, no cable
    World w, x;
    w.a.seated = false;
    x.noCable = true;
    w.run(5);
    x.run(5);
    IS(w, NoPower);
    IS(x, NoPower);
  }
  {  // a hand holds the lever during the short check
    World w(20);
    w.hold(20);
    w.run(4);
    assert(w.a.board.rig.mode != Mode::Run);
    w.letGo();
    w.run(8);
    IS(w, Running);
  }
  {  // the magnet of the AS5600 slips: nobody knows which angle is right
    World w(20);
    w.run(4);
    w.slipped = 1200;
    w.run(1);
    IS(w, Unlike);
    assert(!w.desk.powered(0) && !w.force());
    w.run(5);
    IS(w, Unlike);
  }
}

static void supply() {
  {  // the charger falls back to 5 V in the middle of a game, and comes back
    World w(20);
    w.run(4);
    w.drive(true);
    w.run(0.5);
    w.w.charger = w.w.allowed20V = false;
    w.run(0.1);
    assert(!w.desk.powered(0) && !w.force());
    IS(w, NoCharger);
    w.run(1);
    w.w.charger = w.w.allowed20V = true;
    w.run(2);
    IS(w, Running);
  }
  {  // V20_OK decides as well
    World w;
    w.w.allowed20V = false;
    w.run(3);
    assert(!w.desk.powered(0));
  }
  {  // the output of the power board switched itself off
    World w;
    w.run(4);
    w.a.sim.output = false;
    w.run(0.5);
    assert(!w.desk.powered(0));
    w.run(4);
    IS(w, Running);
    assert(w.offFor >= 500);
  }
  {  // both levers, then with their cables swapped
    World w, x;
    w.second = x.second = x.swapped = true;
    w.run(6);
    x.run(6);
    assert(w.is(0) == HapticStatus::Running && w.is(1) == HapticStatus::Running);
    assert(x.is(0) == HapticStatus::Crossed && x.is(1) == HapticStatus::Crossed && !x.desk.powered(0) && !x.desk.powered(4));
    assert(x.a.board.rig.mode != Mode::Run && x.b.board.rig.mode != Mode::Run);
  }
}

/// What the game gets while the motor does not work.
static void position() {
  const LeverConfig brake = leverOf(10, true), drive = leverOf(1, false);
  using Motor = HapticGuard::Motor;
  {
    HapticGuard g;
    const auto at = [&](double a, Motor m) { return HapticGuard::angle(brake, g.apply(brake, HapticGuard::raw(brake, (int)std::lround(a * 100)), m)) / 100.; };
    assert(std::fabs(at(13, Motor::Alive) - 13) < 0.2);
    // REL counts as 0, but BR brakes for as long as a hand leaves the lever there.
    for (const Motor m : {Motor::Doubt, Motor::Off}) assert(std::fabs(at(13, m) + 5) < 1.5 && std::fabs(at(-22, m) + 22) < 0.2 && at(24, m) > 22);
    // Emergency. The board fails while its motor may still pull: the brake stays, wherever the lever goes.
    assert(at(-38, Motor::Alive) < -36);
    for (double a = -38; a < 20; a += 2) assert(at(a, Motor::Doubt) < -36);
    // Then the 20 V are off. The lever stands somewhere, and only a hand moves it from there.
    for (int i = 0; i < 100; i++) assert(at(24 + 0.005 * i, Motor::Off) < -36);
    assert(at(-4, Motor::Off) > -7);
    // A working motor lets go of it at once, as the printed lever does.
    assert(at(-38, Motor::Off) < -36 && at(-5, Motor::Alive) > -6);
  }
  {
    HapticGuard g;
    const auto at = [&](double a, Motor m) { return g.apply(drive, HapticGuard::raw(drive, (int)std::lround(a * 100)), m); };
    assert(drive.atEmergency(at(-38, Motor::Alive), false));
    assert(drive.atEmergency(at(-20, Motor::Doubt), false) && drive.atEmergency(at(-20, Motor::Off), false));
    assert(!drive.atEmergency(at(-15, Motor::Off), false));
    assert(drive.position(at(1, Motor::Off)) == OUT_CENTER && drive.position(at(30, Motor::Off)) > OUT_CENTER);
  }
  {  // a drive lever that springs back from both sides: no power, but its brake
    const LeverConfig both = leverOf(9, false);
    HapticGuard g;
    const auto at = [&](double a) { return HapticGuard::angle(both, g.apply(both, HapticGuard::raw(both, (int)std::lround(a * 100)), Motor::Off)) / 100.; };
    assert(std::fabs(at(20)) < 1.5 && std::fabs(at(-20) + 20) < 0.2);
  }
  assert(FeelMap::springs(FEELS[9]) && FeelMap::springs(FEELS[8]) && !FeelMap::springs(FEELS[0]));
  // Printed detents: nothing changes.
  LeverConfig printed = brake;
  printed.feel = 0;
  HapticGuard g;
  for (int raw = 0; raw < 4096; raw += 7) assert(g.apply(printed, raw, Motor::Off) == raw);
}

/// The motor works again while the lever stands where it springs back from: the way home is not for the game.
static void home() {
  using Motor = HapticGuard::Motor;
  for (const bool brake : {false, true}) {
    for (int feel = 1; feel <= FEEL_COUNT; feel++) {
      for (const bool turned : {false, true}) {  // calibrated the other way round as well
        LeverConfig c = leverOf((uint8_t)feel, brake);
        if (turned) std::swap(c.low, c.high);
        const auto raw = [&](int angle) { return HapticGuard::raw(c, angle); };
        const Feel& f = FEELS[feel - 1];
        for (const Motor off : {Motor::Off, Motor::Doubt}) {
          for (int from = -3800; from <= 3800; from += 200) {
            HapticGuard g;
            const int rest = FeelMap::rest(f, HapticGuard::angle(c, raw(from)));
            const bool emergency = HapticGuard::angle(c, g.apply(c, raw(from), off)) < -3000;
            for (int at = from, way = rest < from ? -50 : 50, n = abs(rest - from) / 50; n >= 0; n--, at += way) {
              const int got = HapticGuard::angle(c, g.apply(c, raw(at), Motor::Alive));
              if (rest < from && !emergency) assert(got <= rest + HapticGuard::HOME + 50);  // no power and no release on the way, but where friction holds it
              assert(got <= at + 20);
            }
          }
        }
        // At the edge of what friction holds one count more or less must not switch the power on and off.
        for (int at = -4000; at <= 4000; at += 5) {
          HapticGuard g;
          int before = HapticGuard::angle(c, g.apply(c, raw(at), Motor::Off)), jumps = 0;
          for (int i = 0; i < 12; i++) {
            const int now = HapticGuard::angle(c, g.apply(c, raw(at + (i % 2 ? -10 : 10)), Motor::Off));
            jumps += abs(now - before) > 100;
            before = now;
          }
          assert(jumps <= 1);
        }
        // On its stop a lever springs back as it does just in front of it.
        HapticGuard stop, before;
        assert(abs(HapticGuard::angle(c, stop.apply(c, raw(4050), Motor::Off)) - HapticGuard::angle(c, before.apply(c, raw(4020), Motor::Off))) <= 60);
        // Whatever a hand and the motor do: never less brake or more power than the lever says.
        HapticGuard g;
        std::mt19937 dice(feel);
        int at = 0;
        for (int i = 0; i < 20000; i++) {
          at = std::clamp(at + (int)(dice() % 401) - 200, -4000, 4000);
          const Motor m = (Motor)(i / 37 * 7 % 3);
          assert(HapticGuard::angle(c, g.apply(c, raw(at), m)) <= at + 20);
          if (c.atEmergency(raw(at), false)) assert(c.atEmergency(g.apply(c, raw(at), m), false));
        }
      }
    }
  }
  // With the real spring: the charger falls back to 5 V and comes back, and nobody touches the lever.
  World w(0);
  w.cfg[0] = leverOf(10, true);
  w.run(4);
  IS(w, Running);
  w.hold(13);
  w.run(1);
  const int released = w.out[0];
  w.w.charger = w.w.allowed20V = false;
  w.run(1);
  w.letGo();
  w.a.sim.hand = NONE;
  const int resting = HapticGuard::angle(w.cfg[0], w.out[0]);
  assert(w.at() > 8 && resting < 0 && released != w.out[0]);
  w.w.charger = w.w.allowed20V = true;
  for (int i = 0; i < 3000; i++) {
    w.run(0.001);
    assert(HapticGuard::angle(w.cfg[0], w.out[0]) <= resting + HapticGuard::HOME + 150);
  }
  IS(w, Running);
  assert(w.at() < -3 && w.out[0] == w.raw(0));  // and the lever counts again
}

/// Found by a review: each of these was wrong once.
static void reviewed() {
  using HapticBus::Reason;
  const auto emergency = [](World& w) { return w.cfg[0].atEmergency(w.out[0], false); };
  for (const int what : {0, 1, 2}) {  // the desk starts in a game with the lever in the emergency brake, and the motor cannot work yet
    World w(-38);
    w.drive(true);
    if (what == 1) w.a.board.rig.known = false;
    if (what == 2) w.noCable = true;
    w.run(4);
    assert(emergency(w));
    w.hold(20);
    w.run(1);
    assert(!emergency(w));
  }
  {  // the charger comes back within the ten seconds: the lever does not start to sweep then
    World w(0);
    w.run(4);
    w.desk.modules[0].setup(w.w.now);
    w.run(1);
    w.w.charger = w.w.allowed20V = false;
    w.run(6);
    w.w.charger = w.w.allowed20V = true;
    for (int i = 0; i < 50; i++) {
      w.run(0.1);
      assert(w.a.board.rig.mode != Mode::Setup);
    }
  }
  {  // a full check without a charger is forgotten, not kept until there is one
    World w(20);
    w.w.charger = false;
    w.run(2);
    w.desk.modules[0].setup(w.w.now);
    w.run(15);
    w.w.charger = true;
    w.run(6);
    IS(w, Running);
    assert(std::fabs(w.at() - 20) < 2);
  }
  {  // the user moves the lever to its middle and starts the check at once
    World w(3);
    w.run(4);
    w.w.driven = true;
    w.desk.modules[0].setup(w.w.now);
    w.run(4);
    IS(w, Announced);
    w.w.driven = false;
    w.run(2);
    IS(w, SettingUp);
  }
  {  // an update of levers that were running
    World w;
    w.second = true;
    w.run(6);
    std::vector<uint8_t> image(60000, 7);  // longer than an output has to be off
    w.desk.modules[0].update(image.data(), (uint32_t)image.size());
    w.hold(20);
    w.run(10);
    assert(w.a.file == image);
    w.a.board.updating = false;
    w.letGo();
    w.run(5);
    assert(w.is(0) == HapticStatus::Running && w.is(1) == HapticStatus::Running);
  }
  {  // a short circuit at the output
    World w;
    w.run(4);
    w.shorted = true;
    w.switchedOn = 0;
    w.run(30);
    IS(w, Fault);
    assert(w.why() == Reason::Supply && w.switchedOn <= 3 && !w.desk.powered(0));
  }
  {  // a program that hangs again and again
    World w;
    w.run(4);
    for (int i = 0; i < 4; i++) {
      w.a.board = Board();
      w.a.learn();
      w.a.board.restarted();
      w.run(4);
    }
    IS(w, Fault);
    assert(w.why() == Reason::Restarted && !w.desk.powered(0));
  }
  for (const double seconds : {0.3, 0.8, 5.}) {  // the power board does not answer for a while and leaves its outputs on: no cable is swapped
    World w(20);
    w.run(4);
    w.mute = true;
    w.run(0.1);
    assert(!w.desk.powered(0) && !w.force());
    w.run(seconds);
    assert(!w.desk.isCrossed());
    w.mute = false, w.w.allowed20V = true;
    w.run(3);
    IS(w, Running);
  }
  {  // the ribbon is off: no 20 V for a side where nobody answers
    World w;
    w.run(4);
    w.desk.modules[0].lost(w.w.now);
    w.a.onBus = false;
    w.run(0.1);
    assert(!w.desk.powered(0));
  }
}

/// A board on its own: 20 V that stay on, and somebody who writes to it, so nothing but the board itself can take the force away.
struct Alone {
  Rigged r;
  HapticBus::Control order;
  uint32_t ms = 0;
  bool worked = false;  // since somebody cleared this
  Alone() {
    r.learn();
    r.sim.volts = 18, r.sim.output = true;
    r.sim.place(20);
    const Feel& f = FEELS[2];  // notches everywhere, and none of them at 20 degrees
    for (int first = 0; first < f.count; first += HapticBus::FeelPart::POINTS) {
      HapticBus::FeelPart part;
      part.first = (uint8_t)first, part.count = (uint8_t)f.count;
      for (int i = 0; i < part.POINTS && first + i < f.count; i++) part.points[i] = f.points[first + i];
      part = HapticBus::sealed(HapticBus::FEEL, part);
      r.write(HapticBus::FEEL, &part, sizeof(part));
    }
    order.permission = HapticBus::Permission::Move;
    run(3, true);
    assert(runs());
  }
  void run(double seconds, bool allow) {
    for (int i = 0; i < seconds * 1000; i++, ms++) {
      const HapticBus::Control c = HapticBus::sealed(HapticBus::CONTROL, order);
      if (allow && ms % 20 == 0) r.write(HapticBus::CONTROL, &c, sizeof(c));
      for (int n = 0; n < 100; n++) r.sim.tick(), worked |= runs();
    }
  }
  bool runs() const { return r.board.rig.mode == Mode::Run; }
};

/// Each of these limits is guarded by something else as well on a whole desk, so here it stands alone.
static void limits() {
  {  // no force without a word from the desk
    Alone a;
    a.run(0.25, false);
    assert(a.runs());
    a.run(0.1, false);
    assert(!a.runs() && a.r.sim.output && !a.r.sim.coils.on);
    // Also not for a moment when the clock comes round after 49.7 days.
    a.r.msAhead = -350u;
    a.run(0.2, false);
    assert(!a.runs());
    a.r.msAhead = 0;
    a.run(0.1, true);
    assert(a.runs());
  }
  {  // none while a new firmware comes in
    Alone a;
    a.r.board.updating = true;
    a.run(0.05, true);
    assert(!a.runs() && !a.r.sim.coils.on);
  }
  {  // 8 N at the grip, whatever a table asks for
    Lever l;
    const Knot steep[] = {{-40, -20}, {40, 20}};
    assert(l.setFeel(steep, 2));
    for (const float side : {-1.f, 1.f}) {
      const float at = side * 35 * RAD;
      l.start(at);
      for (int i = 0; i < HERTZ; i++) l.step({at, true, at, true});
      const float force = std::fabs(l.amps) * (KT * RATIO / GRIP);
      assert(force > 6 && force < FORCE_MAX * 1.001f);
    }
  }
  {  // a hand holds the lever against all of its force: the coils take no more than the supply can give, so its voltage stays
    Sim s;
    s.place(5);
    s.rig.startSetup();
    s.run(30);
    const Knot flat[] = {{-40, 8}, {40, 8}};
    assert(s.rig.known && s.lever.setFeel(flat, 2) && s.rig.startRun());
    s.hand = FIRM;
    const double from = s.th;
    s.path = [=](double) { return from; };
    s.run(2, [&] { assert(s.rig.mode == Mode::Run && s.volts > SUPPLY_MIN + 0.5); });
  }
  for (const double turn : {-8., -3.6, -2.2, 2.2, 3.6, 8.}) {  // the magnet of the motor sensor turns on its shaft: the coils would push the wrong way
    World w(20);
    w.run(4);
    IS(w, Running);
    w.a.sim.fault.magnet = turn * DEG;
    w.run(0.3);
    IS(w, Fault);
    assert(w.why() == HapticBus::Reason::Disagree && !w.force() && !w.desk.powered(0));
    w.run(10);
    IS(w, Fault);  // only the user can end it
  }
  {  // the magnet turns while the motor is off, for a moment or for longer: no force afterwards
    Alone a;
    a.r.sim.output = false, a.r.sim.volts = 11;  // the supply sinks
    while (a.r.board.rig.mode == Mode::Run) a.run(0.001, true);
    assert(a.r.board.rig.mode == Mode::Pause);
    a.r.sim.fault.magnet = 5 * DEG;
    a.r.sim.output = true;
    a.worked = false;
    a.run(0.3, true);
    assert(!a.worked && a.r.board.rig.mode == Mode::Fault && a.r.board.rig.why == Why::Lever);

    Alone b;  // the wiring is proved, so no short check comes in between
    b.order.permission = HapticBus::Permission::None;
    b.run(0.1, true);
    assert(!b.runs() && b.r.board.rig.ready);
    b.r.sim.fault.magnet = 5 * DEG;
    b.run(0.05, true);
    b.order.permission = HapticBus::Permission::Run;
    b.worked = false;
    b.run(0.1, true);
    assert(!b.worked && b.r.board.rig.mode == Mode::Fault && !b.r.sim.coils.on);
    // The fault asks for a new proof, and the check finds the magnet before it moves anything. Without the fault it passes.
    assert(!b.r.board.rig.ready);
    b.order.permission = HapticBus::Permission::Move, b.order.command = HapticBus::Command::Clear, b.order.sequence++;
    b.run(0.1, true);
    assert(b.r.board.rig.mode == Mode::Fault && b.r.board.rig.why == Why::Lever);
    b.r.sim.fault.magnet = 0;
    b.order.sequence++;
    b.run(0.2, true);
    assert(b.r.board.rig.mode == Mode::Check);
    b.run(3, true);
    assert(b.runs());
  }
  {  // a turned magnet that is found while the motor works is forgotten when it is right again
    Alone a;
    a.r.sim.fault.magnet = 8 * DEG;
    a.run(0.1, true);
    assert(!a.runs());
    a.r.sim.fault.magnet = 0;
    a.order.command = HapticBus::Command::Clear, a.order.sequence++;
    a.run(3, true);
    assert(a.runs());
  }
  for (const double belt : {70., 600.}) {  // the softest and the stiffest belt that are allowed, under all the force there is: no false alarm
    Sim s;
    s.p.beltStiff = belt;
    s.place(5);
    s.rig.startSetup();
    s.run(30);
    s.hand = FIRM;
    const double from = s.th;
    s.path = [=](double) { return from; };
    for (const float force : {8.f, -8.f}) {
      const Knot flat[] = {{-40, force}, {40, force}};
      s.rig.stop();
      assert(s.rig.known && s.lever.setFeel(flat, 2) && s.rig.startRun());
      s.run(2, [&] { assert(s.rig.mode == Mode::Run); });
    }
  }
  {  // three steps in a row above 28 V let the motor go, two do not
    Rig r;
    Rigged known;
    known.learn();
    r.remember(known.board.rig.learned());
    Raw in = {};
    in.motorOk = in.leverOk = in.driverOk = in.link = true, in.volts = 17;
    r.startSetup();
    assert(r.step(in).on);
    in.volts = 28.1f;
    assert(r.step(in).on && r.step(in).on);
    in.volts = 17;
    assert(r.step(in).on);
    in.volts = 28.1f;
    assert(r.step(in).on && r.step(in).on && !r.step(in).on && r.why == Why::Supply);
  }
  {  // the full check only with the permission to move, and what was learned stays
    Alone a;
    a.order.permission = HapticBus::Permission::Run, a.order.command = HapticBus::Command::Setup, a.order.sequence++;
    a.run(0.2, true);
    assert(a.r.board.rig.known && a.r.board.rig.mode != Mode::Setup);
  }
  {  // one order is one full check, however often the desk repeats it
    Alone a;
    a.r.sim.place(3);
    a.order.command = HapticBus::Command::Setup, a.order.sequence++;
    a.run(30, true);
    assert(a.runs() && a.r.saves == 1);
  }
  {  // no new full check while the other core writes what the last one learned
    Alone a;
    a.r.board.save = true;
    a.r.sim.brain = [&a](const Raw& in) {
      const Coils c = a.r.board.step(in, true, a.r.boardMs = (uint32_t)(a.r.sim.t * 1000));
      if (a.r.board.needDriver) a.r.board.driverIs(true);
      return c;
    };
    a.order.command = HapticBus::Command::Setup, a.order.sequence++;
    a.run(0.2, true);
    assert(a.r.board.rig.known && a.r.board.save);
  }
  {  // a motor counts as working only when its board says so and nobody has stopped it
    World w(20);
    w.run(4);
    w.a.sim.fault.leverDead = true;
    for (int i = 0; i < 300; i++) {
      w.run(0.001);
      assert(w.desk.modules[0].status.state == HapticBus::State::Running || !w.desk.modules[0].alive(w.w.now));
    }
    World x(20);
    x.run(4);
    x.slipped = 1200;
    while (x.is() != HapticStatus::Unlike) x.run(0.001);
    assert(!x.desk.modules[0].alive(x.w.now));
  }
  {  // a game that begins ends an announced full check for good
    World w(3);
    w.run(4);
    w.desk.modules[0].setup(w.w.now);
    w.run(1);
    IS(w, Announced);
    w.drive(true);
    w.run(0.1);
    w.drive(false);
    w.run(5);
    IS(w, Running);
    assert(w.a.board.rig.known);
  }
  {  // the order for the outputs: a lost one again after 50 ms, one that arrived every second
    OutputOrder o;
    assert(o.due(0, 0));
    o.wrote(0, 1000, true);
    assert(!o.due(0, 1999) && o.due(0, 2000) && o.due(1, 1001));
    o.wrote(1, 1001, false);
    assert(!o.due(1, 1050) && o.due(1, 1051));
  }
  {  // no permission for a side without its 20 V
    Rigged r;
    HapticModule m;
    HapticWorld w;
    w.charger = w.allowed20V = true, w.game = w.driven = false;
    for (int i = 0; i < 1500; i++) {
      w.now++;
      m.turn(r, w, &FEELS[0], false);
      for (int n = 0; n < 100; n++) r.sim.tick();
    }
    assert(m.fresh(w.now) && r.controls > 10 && r.last.permission == HapticBus::Permission::None);
  }
  {  // no permission for a board whose loop stands still, also when its side has its 20 V for another one
    Rigged r;
    HapticModule m;
    HapticWorld w;
    w.charger = w.allowed20V = true, w.game = w.driven = false;
    const auto run = [&](double seconds) {
      for (int i = 0; i < seconds * 1000; i++) {
        w.now++;
        m.turn(r, w, &FEELS[0], true);
        for (int n = 0; n < 100; n++) r.sim.tick();
      }
    };
    run(1.5);
    assert(m.fresh(w.now) && r.last.permission == HapticBus::Permission::Move);
    r.sim.brain = [](const Raw&) { return Coils{}; };
    run(0.4);
    assert(m.present && !m.fresh(w.now) && r.last.permission == HapticBus::Permission::None);
  }
}

static void versions() {
  std::vector<uint8_t> image(5000);
  for (size_t i = 0; i < image.size(); i++) image[i] = (uint8_t)(i * 7 + (i >> 8));
  const auto with = [](int protocol, int firmware) {
    HapticBus::Identity i;
    i.protocol = (uint8_t)protocol, i.firmware = (uint16_t)firmware;
    return HapticBus::sealed(HapticBus::IDENTITY, i);
  };
  {
    World w;
    w.a.identity = with(HapticBus::PROTOCOL + 1, 9);
    w.run(4);
    IS(w, WrongVersion);
    assert(!w.desk.powered(0) && w.a.controls == 0);
    // The desk brings it to its own version, although the board leaves the ribbon for its flash and a part gets lost.
    w.desk.modules[0].update(image.data(), (uint32_t)image.size());
    w.run(0.1);
    IS(w, Updating);
    w.a.onBus = false;
    w.run(0.12);
    w.a.onBus = true;
    w.a.cutAfter = 20;
    w.run(0.01);
    w.a.onBus = true, w.a.cutAfter = -1;
    w.run(2);
    assert(w.a.file == image);
    w.a.identity = with(HapticBus::PROTOCOL, HapticBus::FIRMWARE);
    w.a.board.updating = false;
    w.run(5);
    IS(w, Running);
    // The board goes away for good in the middle.
    w.desk.modules[0].update(image.data(), (uint32_t)image.size());
    w.run(0.05);
    w.a.onBus = false;
    w.run(6);
    IS(w, UpdateFailed);
    assert(!w.desk.powered(0));
  }
  World w;  // another firmware with the same protocol works
  w.a.identity = with(HapticBus::PROTOCOL, 99);
  w.run(4);
  assert(w.is() == HapticStatus::Running && w.desk.modules[0].view.oldFirmware);
}

/// The answers of the driver module, as its registers.
static void driver() {
  struct Chip {
    uint32_t reg[128] = {}, last = 0;
    uint8_t flags = 1;
    int broken = -1;  // a register that does not take its value
    Chip() { reg[4] = 0x30000000; }
    Answer operator()(uint8_t address, uint32_t data) {
      const Answer a = {flags, last};
      const uint8_t at = address & 0x7F;
      if (address & DRV_WRITE) {
        if (at == 1) flags = 0;
        if (at != broken) reg[at] = data;
        last = data;
      } else last = reg[at];
      return a;
    }
  };
  Chip good, bad, old;
  assert(startDriver([&](uint8_t a, uint32_t d) { return good(a, d); }));
  bad.broken = 0;
  assert(!startDriver([&](uint8_t a, uint32_t d) { return bad(a, d); }));
  old.reg[4] = 0x21000000;
  assert(!startDriver([&](uint8_t a, uint32_t d) { return old(a, d); }));
  // No module: the pull-up makes ones. A line that is stuck low makes zeros.
  assert(!startDriver([](uint8_t, uint32_t) { return Answer{0xFF, 0xFFFFFFFF}; }));
  assert(!startDriver([](uint8_t, uint32_t) { return Answer{0, 0}; }));
  assert(driverRepeats({0, 5}, 5) && !driverRepeats({0, 6}, 5) && !driverRepeats({1, 5}, 5) && !driverRepeats({2, 5}, 5));
  assert(!driverRepeats({0xFF, 0xFFFFFFFF}, 0xFFFFFFFF));  // even if these were the voltages
}

static void flash() {
  Stored s;
  Rigged r;
  r.learn();
  s.learned = r.board.rig.learned();
  s.seal();
  assert(s.intact());
  s.learned.motor[60] ^= 1;
  assert(!s.intact());
}

/// Every text that tells the user to run the full check stands where the user can start it.
static void orders() {
  for (int st = 0; st < (int)HapticStatus::Count; st++) {
    for (int r = 0; r < (int)HapticBus::Reason::Count; r++) {
      HapticView v;
      v.status = (HapticStatus)st, v.reason = (HapticBus::Reason)r;
      if (strstr(hapticText(v).fix, "full check")) assert(offersSetup(v));
      if (needsSetup(v)) assert(offersSetup(v) && strstr(hapticText(v).fix, "full check"));
      else if (v.status == HapticStatus::Fault) assert(!strstr(hapticText(v).fix, "full check"));
    }
  }
}

/// The motor on the bench without sensors and lever: only with leave to move, and never with a lost supply.
/// A flash that did not take the full check is told to the user, not only to the console.
static void unsaved() {
  World w(0);
  w.run(4);
  IS(w, Running);
  assert(!w.desk.modules[0].view.unsaved);
  w.a.board.unsaved = true;
  w.run(0.5);
  IS(w, Running);
  assert(w.desk.modules[0].view.unsaved);
}

static void motorAlone() {
  Rigged r;
  r.sim.fault.motorDead = r.sim.fault.leverDead = true;
  r.sim.volts = 20;
  const auto run = [&](HapticBus::Permission p, float seconds) {
    Coils out;
    for (int i = 0; i < seconds * 20; i++) {
      HapticBus::Control c;
      c.permission = p;
      r.board.take(c, r.boardMs);
      r.board.alone = true;
      for (int k = 0; k < 250; k++) out = r.board.step({9000, 41000, false, false, true, (float)r.sim.volts, 0.02f}, true, r.boardMs = ++r.steps / 5);
      if (r.board.needDriver) r.board.driverIs(true);
    }
    return out;
  };
  const Coils still = run(HapticBus::Permission::Move, 1);
  assert(still.on && std::hypot(still.a, still.b) * r.sim.volts / 256 > 0.9 && std::hypot(still.a, still.b) * r.sim.volts / 256 < 1.8);
  // Nothing to hear: not one bit changes, though the supply and its reading tremble.
  for (int i = 0; i < 40; i++) {
    r.sim.volts = 20 + 0.02 * (i % 7);
    const Coils later = run(HapticBus::Permission::Move, 0.05);
    assert(later.a == still.a && later.b == still.b);
  }
  r.sim.volts = 17;  // another supply, the same current
  assert(run(HapticBus::Permission::Move, 0.1).a != still.a);
  r.board.aloneSpeed = 1;
  assert(std::abs(run(HapticBus::Permission::Move, 0.25).a - still.a) > 5);
  assert(!run(HapticBus::Permission::Run, 0.1).on && !run(HapticBus::Permission::None, 0.1).on);
  assert(run(HapticBus::Permission::Move, 0.1).on);
  r.sim.volts = 5;
  assert(!run(HapticBus::Permission::Move, 0.1).on);
}

int main() {
  orders();
  motorAlone();
  unsaved();
  bus();
  feels();
  position();
  home();
  flash();
  driver();
  normal();
  checks();
  faults();
  supply();
  reviewed();
  limits();
  versions();
  puts("haptic levers: ok");
}
