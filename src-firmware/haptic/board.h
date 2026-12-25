// What a haptic board decides: when its motor may work, which check runs, what the bus gets to know. No hardware, so the
// tests, the simulation and the virtual desk run the same code as haptic.ino.
#pragma once
#include <cstddef>
#include <haptic_bus.h>  // in ../firmware, where the other side of the bus is
#include "rig.h"

namespace haptic {

/// What the board keeps in its flash.
struct Stored {
  static constexpr uint32_t MARK = 0x31504148;  // "HAP1"; another layout gets another number
  uint32_t mark = MARK;
  Learned learned = {};
  uint16_t crc = 0;

  void seal() { crc = sum(); }
  bool intact() const { return mark == MARK && crc == sum(); }
  uint16_t sum() const { return crc16((const char*)this, (int)offsetof(Stored, crc)); }
};

class Board {
 public:
  using State = HapticBus::State;
  using Reason = HapticBus::Reason;
  using Permission = HapticBus::Permission;

  Rig rig;
  bool needDriver = false;  // the driver got its supply: write its settings, then call driverIs()
  bool save = false;        // the full check has passed: store rig.learned() and clear this. The motor waits.
  bool updating = false;    // a new firmware comes in, the motor stays off
  bool unsaved = false;     // the flash did not take the last save
  bool alone = false;       // only the console sets it: the motor works without sensors and lever
  float aloneSpeed = 0;     // its electrical turns in a second

  /// The board started because its program hung.
  void restarted() { note = Reason::Restarted; }

  /// Something came over the bus, complete and with a right CRC. `ms` is the time of the control loop.
  void take(const HapticBus::Control& c, uint32_t ms) {
    control = c;
    heardMs = ms;
    heard = true;
  }
  /// The last part takes some hundred microseconds to work out: the coils keep their voltage for two steps more.
  void take(const HapticBus::FeelPart& part) {
    if (!feel.add(part)) return;
    Knot knots[KNOTS_MAX];
    for (int i = 0; i < feel.count; i++) knots[i] = {feel.points[i].deg / 100.f, feel.points[i].newton / 100.f};
    if (rig.lever.setFeel(knots, feel.count)) feelSum = HapticBus::feelCheck(feel.points, feel.count);
  }

  void driverIs(bool good) {
    needDriver = false;
    driver = good;
    if (!good) rig.halt(Why::Driver);
    else if (setupAfter && !save) rig.startSetup();  // not while the other core reads what the last one learned
    setupAfter = false;
  }

  /// One step of the control loop.
  Coils step(Raw in, bool seated, uint32_t ms) {
    steps++;
    if (ms - heardMs >= HapticBus::PERMISSION_MS) heard = false;  // for good: the clock wraps after 49.7 days
    const Permission allowed = heard && !updating ? control.permission : Permission::None;
    const bool wasSetup = rig.mode == Mode::Setup;
    in.link = control.position != HapticBus::NO_POSITION && allowed != Permission::None;

    // A driver without supply forgets its settings.
    const bool good = seated && in.volts > (powered ? SUPPLY_MIN - 2 : SUPPLY_GOOD);
    since = good == powered ? 0 : since + 1;
    if (since > (powered ? OFF_STEPS : ON_STEPS)) {
      powered = good, since = 0;
      needDriver = powered;
      driver = false;
      if (!powered) lostSupply();
    }
    // Every new order counts once, also one that came while the motor was off.
    if (heard && control.sequence != done) {
      done = control.sequence;
      obey(control.command, allowed);
    }
    if (needDriver || !powered) {
      follow(in);
      return {};
    }
    if (allowed == Permission::None || save) rig.stop();
    // Somebody drives: a lever that moves by itself would drive too.
    if (allowed != Permission::Move && (rig.mode == Mode::Setup || rig.mode == Mode::Check)) rig.stop();
    if (driver && rig.mode == Mode::Idle && !save && allowed != Permission::None && rig.known && rig.lever.hasFeel()) {
      if (rig.ready) rig.startRun();
      else if (allowed == Permission::Move) rig.startCheck();
    }
    alone = alone && allowed == Permission::Move;
    if (alone && driver) {
      rig.stop();
      return rig.alone(in, aloneSpeed);
    }
    if (rig.mode == Mode::Run) moveFor(control.position);

    const Coils out = rig.step(in);
    if (rig.mode == Mode::Fault) note = (Reason)rig.why;
    if (rig.mode == Mode::Run) note = Reason::None;
    if (wasSetup && rig.mode == Mode::Idle && rig.known) save = true;
    volts += (in.volts - volts) * 0.01f;
    return out;
  }

  HapticBus::Status status(bool seated) const {
    HapticBus::Status s;
    s.life = (uint8_t)(steps >> 7);  // 39 times a second
    s.state = state();
    s.reason = note;
    s.flags = (powered ? HapticBus::SUPPLY : 0) | (seated ? HapticBus::SEATED : 0) | (rig.known ? HapticBus::KNOWN : 0) | (rig.ready ? HapticBus::READY : 0) |
              (rig.mode == Mode::Run && rig.resting ? HapticBus::RESTING : 0) | (rig.mode == Mode::Pause ? HapticBus::PAUSED : 0) | (unsaved ? HapticBus::UNSAVED : 0);
    s.lever = centi(rig.leverAngle);
    s.motor = centi(rig.motorAngle);
    s.millivolts = (uint16_t)smaller(65535, larger(0, volts * 1000));
    s.feel = feelSum;
    s.sequence = done;
    return HapticBus::sealed(HapticBus::STATUS, s);
  }

  State state() const {
    if (updating) return State::Updating;
    if (rig.mode == Mode::Fault) return State::Fault;
    if (!powered) return State::Off;
    if (rig.mode == Mode::Setup || save) return State::SettingUp;
    if (rig.mode == Mode::Check) return State::Checking;
    if (rig.mode == Mode::Run || rig.mode == Mode::Pause) return State::Running;
    if (!rig.known) return State::NeedsSetup;
    return rig.ready || !rig.lever.hasFeel() ? State::Waiting : State::NeedsCheck;
  }

 private:
  static constexpr int ON_STEPS = (int)(0.1f * HERTZ), OFF_STEPS = (int)(0.02f * HERTZ);

  HapticBus::Control control;
  HapticBus::FeelStore feel;
  uint32_t heardMs = 0, steps = 0;
  bool heard = false, powered = false, driver = false;
  int since = 0;
  uint8_t done = 0;
  uint16_t feelSum = 0;
  int16_t wanted = HapticBus::NO_POSITION;
  float volts = 0;
  Reason note = Reason::None;

  static int16_t centi(float rad) { return (int16_t)smaller(18000, larger(-18000, rad * (100 / RAD))); }

  /// The wiring stays as proved, only the settings of the driver are gone.
  void lostSupply() {
    if (rig.mode == Mode::Run || rig.mode == Mode::Pause || rig.mode == Mode::Setup || rig.mode == Mode::Check) note = Reason::Supply;
    if (rig.mode == Mode::Fault && rig.why == Why::Supply) rig.clear();
    rig.stop();
  }

  void obey(HapticBus::Command command, Permission allowed) {
    if (command == HapticBus::Command::Clear) {
      rig.clear();
      needDriver = powered;
    }
    if (command == HapticBus::Command::Setup && allowed == Permission::Move && powered) {
      rig.clear();
      setupAfter = needDriver = true;
    }
  }

  /// Keeps the angles up to date while the motor is off.
  void follow(const Raw& in) {
    if (rig.mode != Mode::Fault) rig.stop();
    rig.step(in);
    volts += (in.volts - volts) * 0.01f;
  }

  void moveFor(int16_t position) {
    if (position == wanted) return;
    wanted = position;
    if (position != HapticBus::NO_POSITION) rig.lever.moveTo(smaller(37, larger(-37, position / 100.f)));
  }

  bool setupAfter = false;
};

}  // namespace haptic
