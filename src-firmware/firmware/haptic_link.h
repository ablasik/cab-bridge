// The desk's side of the haptic levers: finds their boards, switches their 20 V, gives the permission to move, and says what
// counts as the position of a lever whose motor does not work. No hardware, so it is tested on the PC.
//
// The angle for the game always comes from the AS5600. A haptic board only ever makes forces.
#pragma once
#include <cstdlib>
#include "haptic_bus.h"
#include "lever.h"

/// What the user gets to know about the motor of a lever. The numbers go to the app.
enum class HapticStatus : uint8_t {
  None,          // printed detents, or no lever
  Running,
  Starting,      // on its way, nothing to do
  Checking,      // the lever moves by a degree
  SettingUp,     // the lever goes from stop to stop
  NeedsSetup,    // the user has to start the full check
  Parked,        // the check waits until nobody drives
  NoCharger,     // needs 20 V and 3 A
  NoPower,       // the output is on, but nothing arrives
  Silent,        // the board does not answer
  WrongVersion,  // it needs another firmware
  Fault,         // see the reason
  Unlike,        // its angle is not the one of the AS5600
  Crossed,       // the cables of LEVER 1 and LEVER 2 are swapped
  Updating,
  UpdateFailed,
  Announced,     // the full check begins in a moment
  Count
};

/// Of one lever module, for the screen, the web page and the app.
struct HapticView {
  HapticStatus status = HapticStatus::None;
  HapticBus::Reason reason = HapticBus::Reason::None;
  bool unsaved = false;      // works, but forgets the full check when it loses power
  bool oldFirmware = false;  // works, but the desk has another one for it
  uint8_t progress = 0;      // percent of an update
  uint32_t faults = 0;       // since the start
};

/// The table of a feel, as the desk needs it: where a lever would go that is let go of.
struct FeelMap {
  static constexpr int HOLDS = 65, STEP = 25;  // 0.01 N that friction holds for sure, 0.01 degrees

  static int force(const Feel& f, int deg) {
    if (deg <= f.points[0].deg) return f.points[0].newton;
    for (int i = 1; i < f.count; i++) {
      const FeelPoint &a = f.points[i - 1], &b = f.points[i];
      if (deg <= b.deg) return a.newton + (b.newton - a.newton) * (deg - a.deg) / (b.deg - a.deg);
    }
    return f.points[f.count - 1].newton;
  }
  static int rest(const Feel& f, int deg) {
    deg = deg < -4049 ? -4049 : deg > 4049 ? 4049 : deg;  // a lever on its stop springs back as well
    const int from = force(f, deg);
    if (abs(from) <= HOLDS) return deg;
    const int step = from > 0 ? STEP : -STEP;
    while (abs(deg) < 4050) {
      deg += step;
      const int now = force(f, deg);
      if ((now > 0) != (from > 0) || abs(now) <= HOLDS) break;
    }
    return deg;
  }
  /// Whether a hand has to bring the lever back from a brake position when the motor does not. A notch is not meant.
  static bool springs(const Feel& f) {
    for (int deg = -3500; deg < 0; deg += 500) {
      if (rest(f, deg) - deg > 1000) return true;
    }
    return false;
  }
};

/// Stands between the angle sensor and the game while a motor should hold the lever and does not.
class HapticGuard {
 public:
  /// Alive: the motor works. Doubt: something is wrong, but it may still pull. Off: no 20 V, so only a hand moves the lever.
  enum class Motor : uint8_t { Alive, Doubt, Off };
  static constexpr int END = 4050, TRAVEL = 2 * END;  // 0.01 degrees to a hard stop
  static constexpr int BY_HAND = 300;                 // so far a hand has to move it
  static constexpr int EDGE = 50;                     // where friction begins to hold is not known better, and one count of the sensor must not decide
  static constexpr int HOME = 100;                    // as close to where it springs back counts as there

  /// 0.01 degrees, as the haptic board counts them: positive away from the driver.
  static int angle(const LeverConfig& cfg, int raw) {
    const int span = rawDelta(cfg.source, cfg.low, cfg.high);
    const int at = span ? rawDelta(cfg.source, cfg.low, raw) * TRAVEL / span - END : 0;
    return cfg.brake ? -at : at;
  }
  static int raw(const LeverConfig& cfg, int angle) {
    const int span = rawDelta(cfg.source, cfg.low, cfg.high);
    return (cfg.low + ((cfg.brake ? -angle : angle) + END) * span / TRAVEL) & (rawRange(cfg.source) - 1);
  }

  /// The reading that counts instead of `now`. A position that would spring back counts as where it springs to if that is more
  /// brake or less power, so a hand can still brake. That lasts until the motor, once it works again, has brought the lever home: on
  /// its way there it would give power or release the brake. An emergency brake stays until a working motor or a hand has taken the lever
  /// out of it.
  int apply(const LeverConfig& cfg, int now, Motor motor) {
    const Feel* feel = cfg.haptic();
    if (!feel || !cfg.calibrated()) {
      held = away = false;
      return now;
    }
    const int lever = angle(cfg, now);
    // Towards the driver is more brake and less power, on both kinds of lever.
    int rest = FeelMap::rest(*feel, lever);
    if (motor != Motor::Alive && away && rest >= lever && home < lever && abs(lever - sprung) < EDGE) rest = home;
    else if (rest < lever) home = rest, sprung = lever;
    if (motor != Motor::Alive) away = rest < lever;
    else if (lever - rest <= HOME) away = false;
    if (away) now = raw(cfg, rest);
    const int at = angle(cfg, now);
    if (emergency(cfg, *feel, now, at)) {
      held = true, loose = motor == Motor::Off, from = lever;
      place = now;
      return now;
    }
    if (!held) return now;
    if (motor == Motor::Alive) held = false;
    if (motor != Motor::Off) loose = false;
    else if (!loose) loose = true, from = lever;
    else if (abs(lever - from) > BY_HAND) held = false;
    if (held && at < angle(cfg, place)) place = now;  // the hand brakes more
    return held ? place : now;
  }

 private:
  bool held = false, loose = false, away = false;
  int place = 0, from = 0;
  int home = 0, sprung = 0;  // where the lever would spring back to, and the last angle that did

  /// The last position of a brake, or the zone at the end of a drive lever.
  static bool emergency(const LeverConfig& cfg, const Feel& feel, int now, int at) {
    if (cfg.brake) return at < -3000 && FeelMap::rest(feel, at) < -3300;
    return cfg.atEmergency(now, false);
  }
};

/// Everything the desk knows, once a round.
struct HapticWorld {
  uint32_t now = 0;       // ms
  bool charger = false;   // a contract for 20 V and 3 A, and the voltage is there
  bool allowed20V = false;  // V20_OK of the power board
  uint8_t outputs = 0;    // bit per side: the output has its voltage
  bool game = true;       // it runs, so no lever may move by itself
  bool driven = true;     // the same, or a hand moves this lever
};

/// One haptic board. `Bus` has bool write(reg, data, length) and bool read(reg, data, length) for its address.
class HapticModule {
 public:
  using State = HapticBus::State;
  using Reason = HapticBus::Reason;

  static constexpr uint32_t PROBE_MS = 1000, POLL_MS = 20, LOST_MS = 250, SETUP_MS = 10000, ANNOUNCE_MS = 3000;
  static constexpr int RETRIES = 3;
  static constexpr uint32_t RETRY_WINDOW_MS = 60000, AGAIN_MS = 3000;

  bool present = false;  // answers with a protocol this firmware knows
  bool known = false;    // a haptic board was here since the start
  HapticBus::Identity identity;
  HapticBus::Status status;
  HapticView view;

  /// The desk itself stands still while it writes its flash, so only questions without an answer count.
  bool fresh(uint32_t now) const { return present && !updating && (now - goodMs < LOST_MS || (heard && misses < 5)); }
  bool alive(uint32_t now) const { return fresh(now) && status.state == State::Running && !(status.flags & HapticBus::PAUSED) && !stopped(); }
  bool feelsSupply(uint32_t now) const { return fresh(now) && status.flags & HapticBus::SUPPLY; }
  /// The check moves the lever now, not a hand.
  bool moves(uint32_t now) const { return fresh(now) && (status.state == State::Checking || status.state == State::SettingUp); }
  bool settingUp(uint32_t now) const { return fresh(now) && status.state == State::SettingUp; }
  /// The motor has no current although it may have its 20 V. The board says so, or it is silent: without a word from the desk it
  /// makes no force after 0.3 s, and one that hangs loses its driver to the 74HC123.
  bool idle(uint32_t now) const { return fresh(now) ? status.state != State::Running && !moves(now) : wrongVersion || now - goodMs > 1000; }
  /// The motor must not work until the user says so.
  bool stopped() const { return unlike || gaveUp; }
  bool wantsPower(uint32_t now) const { return fresh(now) && !stopped() && !updating; }
  /// Its 20 V have to go off and on again.
  bool wantsRestart() const { return restart; }
  void restarted() { restart = false, clear = true; }
  /// The power board has switched its output off.
  void tripped(uint32_t now) {
    if (!tryAgain(now)) lastReason = Reason::Supply, view.faults++;
  }
  /// Its node board does not answer, so the ribbon is off or without power.
  void lost(uint32_t now) {
    present = false;
    if (updating && !movedMs) movedMs = now;
    if (updating && now - movedMs > 5000) endUpdate(true);
  }

  /// The user wants it to try again, or to run the full check.
  void again() {
    unlike = gaveUp = false;
    retries = 0;
    restart = true;
  }
  /// After a warning of three seconds, but soon or not at all: the lever must not begin to move minutes later.
  void setup(uint32_t now) {
    again();
    restart = false;
    setupWanted = true;
    setupMs = now;
  }
  void update(const uint8_t* file, uint32_t length) {
    if (!length || !known) return;
    image = file, imageLength = length;
    updating = true, updateFailed = false;
    offset = HapticBus::UPDATE_BEGIN;
    movedMs = 0;
  }

  /// Whether turn() would use the bus now, or may do so.
  bool asks(uint32_t now) const { return present || updating || first || now - probedMs >= PROBE_MS; }
  /// At most one transfer, and its answer. `powered` is whether its side has 20 V. True when the bus was used.
  template <class Bus> bool turn(Bus& bus, const HapticWorld& w, const Feel* feel, bool powered) {
    if (w.game || !w.charger || w.now - setupMs > SETUP_MS) setupWanted = false;
    if (updating) return updateRound(bus, w.now);
    if (!present) return probe(bus, w.now);
    if (w.now - askedMs < POLL_MS / 2) return false;
    askedMs = w.now;
    if ((tellNow = !tellNow)) return tell(bus, w, feel, powered);
    misses++;
    HapticBus::Status s;
    if (bus.read(HapticBus::STATUS, &s, sizeof(s)) && HapticBus::intact(HapticBus::STATUS, s)) take(s, w);
    // Also a board whose control loop stands still, or that started again.
    if (w.now - goodMs > PROBE_MS && misses >= 5) present = false, probedMs = w.now;
    return true;
  }

  /// The angle of the AS5600 against the one of the board, when the lever is calibrated.
  void compare(int desk, uint32_t now) {
    if (!alive(now) || abs(desk - status.lever) < 800) likeMs = now;
    else if (now - likeMs > 500) unlike = true, view.faults++;
  }

  void look(const HapticWorld& w, bool powered, bool crossed, bool lever) {
    const auto say = [&](HapticStatus s) { view.status = s; };
    view.reason = Reason::None;
    view.unsaved = fresh(w.now) && status.flags & HapticBus::UNSAVED;
    view.oldFirmware = known && identity.firmware != HapticBus::FIRMWARE;
    starting = starting && w.now < 3000;  // not again when the clock wraps
    if (updating) return say(HapticStatus::Updating);
    if (!known && !lever) return say(HapticStatus::None);
    if (updateFailed) return say(HapticStatus::UpdateFailed);
    if (wrongVersion) return say(HapticStatus::WrongVersion);
    if (!fresh(w.now)) return say(starting ? HapticStatus::Starting : HapticStatus::Silent);
    if (crossed) return say(HapticStatus::Crossed);
    if (unlike) return say(HapticStatus::Unlike);
    if (setupWanted && w.charger) return say(HapticStatus::Announced);
    if (gaveUp || status.state == State::Fault) {
      view.reason = gaveUp ? lastReason : status.reason;
      return say(HapticStatus::Fault);
    }
    if (!w.charger) return say(HapticStatus::NoCharger);
    switch (status.state) {
      case State::Off: return say(powered && w.now - poweredMs > 2000 ? HapticStatus::NoPower : HapticStatus::Starting);
      case State::NeedsSetup: return say(HapticStatus::NeedsSetup);
      case State::NeedsCheck: return say(w.driven ? HapticStatus::Parked : HapticStatus::Starting);
      case State::Checking: return say(HapticStatus::Checking);
      case State::SettingUp: return say(HapticStatus::SettingUp);
      case State::Running: return say(HapticStatus::Running);
      default: return say(HapticStatus::Starting);
    }
  }

  uint32_t poweredMs = 0;  // when its side was switched on

 private:
  uint32_t goodMs = 0, askedMs = 0, probedMs = 0, likeMs = 0, faultMs = 0, firstRetryMs = 0, movedMs = 0, setupMs = 0;
  bool tellNow = false, wrongVersion = false, unlike = false, gaveUp = false, restart = false, clear = false, setupWanted = false, first = true, starting = true;
  uint8_t sequence = 0, life = 0;
  HapticBus::Command command = HapticBus::Command::None;
  Reason lastReason = Reason::None;
  int retries = 0, feelAt = 0, misses = 0;
  bool heard = false;

  bool updating = false, updateFailed = false, updateAsk = false;
  const uint8_t* image = nullptr;
  uint32_t imageLength = 0, offset = 0;

  template <class Bus> bool probe(Bus& bus, uint32_t now) {
    if (!first && now - probedMs < PROBE_MS) return false;
    first = false;
    probedMs = now;
    HapticBus::Identity i;
    if (!bus.read(HapticBus::IDENTITY, &i, sizeof(i)) || !HapticBus::intact(HapticBus::IDENTITY, i) || i.mark != 'H') return true;
    identity = i;
    known = true;
    wrongVersion = i.protocol != HapticBus::PROTOCOL;
    present = !wrongVersion;
    if (i.firmware == HapticBus::FIRMWARE) updateFailed = false;  // only the answer was lost
    goodMs = now - LOST_MS, misses = 0, heard = false;  // it still has to say how it is
    status = {};
    order(HapticBus::Command::None);
    return true;
  }

  void take(const HapticBus::Status& s, const HapticWorld& w) {
    if (s.life == life) return;
    life = s.life;
    goodMs = w.now;
    misses = 0, heard = true;
    const bool before = status.state == State::Fault, knew = status.reason == Reason::Restarted;
    status = s;
    // It hung and goes on by itself, but not again and again.
    if (s.state != State::Fault && s.reason == Reason::Restarted && !knew) {
      view.faults++, lastReason = s.reason;
      tryAgain(w.now);
    }
    if (s.state != State::Fault) return;
    if (!before) {
      faultMs = w.now;
      view.faults++;
      lastReason = s.reason;
    }
    retry(w);
  }

  /// A fault that may pass is tried again: by itself three times in a minute, with the 20 V off in between. The others would only
  /// come back, and a full check moves the lever, so they wait for the user.
  void retry(const HapticWorld& w) {
    if (restart || clear || setupWanted || command != HapticBus::Command::None) return;
    // A hand held the lever during the short check.
    if (status.reason == Reason::Slipped && status.flags & HapticBus::KNOWN) {
      if (w.now - faultMs > AGAIN_MS) clear = true, faultMs = w.now;
      return;
    }
    const bool passing = status.reason == Reason::Sensor || status.reason == Reason::Supply || status.reason == Reason::Driver || status.reason == Reason::Restarted;
    if (!passing) gaveUp = true;
    else if (tryAgain(w.now)) restart = true;
  }

  /// Three times in a minute, then only when the user wants it.
  bool tryAgain(uint32_t now) {
    if (now - firstRetryMs > RETRY_WINDOW_MS) firstRetryMs = now, retries = 0;
    if (retries++ >= RETRIES) gaveUp = true;
    return !gaveUp;
  }

  void order(HapticBus::Command c) {
    command = c;
    sequence++;
  }

  template <class Bus> bool tell(Bus& bus, const HapticWorld& w, const Feel* feel, bool powered) {
    if (feel && fresh(w.now) && status.feel != HapticBus::feelCheck(feel->points, feel->count) && !(feelTurn = !feelTurn)) {
      HapticBus::FeelPart part;
      if (feelAt >= feel->count) feelAt = 0;
      part.first = (uint8_t)feelAt, part.count = (uint8_t)feel->count;
      for (int i = 0; i < part.POINTS && feelAt + i < feel->count; i++) part.points[i] = feel->points[feelAt + i];
      part = HapticBus::sealed(HapticBus::FEEL, part);
      feelAt = bus.write(HapticBus::FEEL, &part, sizeof(part)) ? feelAt + part.POINTS : 0;
      return true;
    }
    if (status.sequence == sequence) {  // the last order was done, or is there to be forgotten
      if (clear) clear = false, order(HapticBus::Command::Clear);
      else if (setupWanted && !w.driven && w.now - setupMs >= ANNOUNCE_MS && status.flags & HapticBus::SUPPLY) setupWanted = false, order(HapticBus::Command::Setup);
      else command = HapticBus::Command::None;
    }
    HapticBus::Control c;
    // Without the angle of a lever there is no feel to give, and nobody would look after it.
    const bool may = feel && powered && w.charger && !stopped() && fresh(w.now);
    c.permission = !may ? HapticBus::Permission::None : w.driven ? HapticBus::Permission::Run : HapticBus::Permission::Move;
    c.command = command;
    c.sequence = sequence;
    c = HapticBus::sealed(HapticBus::CONTROL, c);
    bus.write(HapticBus::CONTROL, &c, sizeof(c));
    return true;
  }
  bool feelTurn = false;

  /// Sends the parts one after the other and waits for each. The board is off the ribbon while it writes its flash.
  template <class Bus> bool updateRound(Bus& bus, uint32_t now) {
    if (!movedMs) movedMs = now, updateAsk = false;
    if (now - movedMs > 5000) return endUpdate(true);
    if (updateAsk) {
      HapticBus::UpdateState s;
      if (now - askedMs < 1) return false;
      if (!bus.read(HapticBus::UPDATE, &s, sizeof(s)) || !HapticBus::intact(HapticBus::UPDATE, s)) return true;
      if (s.failed) return endUpdate(true);
      const uint32_t wanted = offset == HapticBus::UPDATE_BEGIN ? 0 : offset + HapticBus::UpdatePart::BYTES < imageLength ? offset + HapticBus::UpdatePart::BYTES : imageLength;
      if (s.next == wanted) {
        offset = wanted;
        movedMs = now;
        view.progress = (uint8_t)((uint64_t)offset * 100 / imageLength);
        updateAsk = false;
        if (offset == imageLength) return endUpdate(false);
      } else if (now - askedMs > 300) {
        updateAsk = false;  // it did not get the part
      }
      return true;
    }
    HapticBus::UpdatePart part;
    part.offset = offset;
    if (offset == HapticBus::UPDATE_BEGIN) {
      const HapticBus::UpdateBegin begin = {imageLength, HapticBus::imageSum(image, (int)imageLength)};
      memcpy(part.data, &begin, sizeof(begin));
    } else {
      memcpy(part.data, image + offset, imageLength - offset < part.BYTES ? imageLength - offset : part.BYTES);
    }
    part = HapticBus::sealed(HapticBus::UPDATE, part);
    updateAsk = bus.write(HapticBus::UPDATE, &part, sizeof(part));
    askedMs = now;
    return true;
  }
  bool endUpdate(bool failed) {
    updating = false;
    updateFailed = failed;
    present = wrongVersion = false;
    return false;
  }
};

/// When the order for both outputs goes to the power board: a new one at once, a lost one soon, but a silent board must not take the
/// time of the levers. Again every second, as the chip forgets it with its supply.
class OutputOrder {
 public:
  static constexpr uint32_t REPEAT_MS = 1000, LOST_MS = 50;
  bool due(uint8_t wanted, uint32_t now) const { return wanted != written || now - writtenMs >= (ok ? REPEAT_MS : LOST_MS); }
  void wrote(uint8_t wanted, uint32_t now, bool good) { written = wanted, writtenMs = now, ok = good; }

 private:
  uint8_t written = 0xFF;
  uint32_t writtenMs = 0;
  bool ok = false;
};

/// Both sides with their 20 V.
class HapticDesk {
 public:
  static constexpr uint32_t OFF_MS = 600, SETTLE_MS = 700, TRIP_MS = 100;

  HapticModule modules[MODULES];

  /// Outputs of the power board to switch on, bit 0 is LEVER 1 on the left side. `levers` has a bit per module whose lever has a feel.
  uint8_t power(const HapticWorld& w, uint8_t levers) {
    if (!begun) begun = true, sides[0].changedMs = sides[1].changedMs = w.now;  // the outputs may be on from before a restart
    if (!w.allowed20V) deniedMs = w.now;
    for (int side = 0; side < 2; side++) {
      Side& s = sides[side];
      bool wanted = false, again = false;
      for (int i = 0; i < MODULES_PER_SIDE; i++) {
        HapticModule& m = modules[side * MODULES_PER_SIDE + i];
        if (!(levers >> (side * MODULES_PER_SIDE + i) & 1)) continue;
        wanted |= m.wantsPower(w.now);
        again |= m.wantsRestart();
        // Its 20 V come while its own output is off: from the other one.
        // Not while the power board is silent or has just come back: its outputs may still be as they were.
        if (!s.on && w.now - s.changedMs > OFF_MS && w.now - deniedMs > OFF_MS && m.feelsSupply(w.now)) crossed = true;
      }
      // The power board switches an output off that was pulled down, and waits until it is asked again.
      if (!s.on || w.now - s.changedMs < SETTLE_MS || w.outputs >> side & 1) s.goodMs = w.now;
      const bool tripped = s.on && w.now - s.goodMs > TRIP_MS;
      for (int i = 0; tripped && i < MODULES_PER_SIDE; i++) {
        if (levers >> (side * MODULES_PER_SIDE + i) & 1) modules[side * MODULES_PER_SIDE + i].tripped(w.now);
      }
      const Side& other = sides[1 - side];
      const bool turn = !other.on || w.now - other.changedMs > SETTLE_MS;  // one after the other shows which cable is where
      const bool on = wanted && w.charger && w.allowed20V && !crossed && !again && !tripped && (s.on || (turn && w.now - s.changedMs >= OFF_MS));
      if (on == s.on) {
        if (again && !on && w.now - s.changedMs >= OFF_MS) restarted(side);
        continue;
      }
      s.on = on;
      s.changedMs = w.now;
      for (int i = 0; i < MODULES_PER_SIDE; i++) modules[side * MODULES_PER_SIDE + i].poweredMs = w.now;
    }
    return sides[0].on | sides[1].on << 1;
  }

  bool powered(int module) const { return sides[module / MODULES_PER_SIDE].on; }
  /// No coil has a current: its 20 V are off for a while, or its board does nothing with them.
  bool dead(int module, uint32_t now) const { return powered(module) ? modules[module].idle(now) : now - sides[module / MODULES_PER_SIDE].changedMs > 50; }
  HapticGuard::Motor motor(int module, uint32_t now) const {
    return modules[module].alive(now) && powered(module) ? HapticGuard::Motor::Alive : dead(module, now) ? HapticGuard::Motor::Off : HapticGuard::Motor::Doubt;
  }
  bool isCrossed() const { return crossed; }
  void again(int module) {
    crossed = false;
    modules[module].again();
  }

 private:
  struct Side {
    bool on = false;
    uint32_t changedMs = 0, goodMs = 0;
  } sides[2];
  bool crossed = false, begun = false;
  uint32_t deniedMs = 0;

  void restarted(int side) {
    for (int i = 0; i < MODULES_PER_SIDE; i++) {
      if (modules[side * MODULES_PER_SIDE + i].wantsRestart()) modules[side * MODULES_PER_SIDE + i].restarted();
    }
  }
};
