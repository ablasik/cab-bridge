#include "motor.h"
#include "../../src-firmware/haptic/board.h"
#include "../haptic-lever/plant.h"
#include <cstring>

struct Motor::State {
  Sim sim;
  Board board;
  HapticBus::Target target;
  HapticBus::Status status = HapticBus::sealed(HapticBus::STATUS, HapticBus::Status{});
  HapticBus::UpdateState update = HapticBus::sealed(HapticBus::UPDATE, HapticBus::UpdateState{});
  HapticBus::Identity identity;
  std::string file;
  uint32_t fileLength = 0, steps = 0;
  bool hung = false, complete = false;

  void end() {
    target.end(identity, status, update, [&](uint8_t reg, const uint8_t* data, int n) {
      const uint32_t ms = (uint32_t)(sim.t * 1000);
      HapticBus::Control c;
      HapticBus::FeelPart f;
      HapticBus::UpdatePart u;
      if (reg == HapticBus::CONTROL && HapticBus::read(reg, data, n, c)) board.take(c, ms);
      if (reg == HapticBus::FEEL && HapticBus::read(reg, data, n, f)) board.take(f);
      if (reg == HapticBus::UPDATE && HapticBus::read(reg, data, n, u)) take(u);
    });
  }
  void take(const HapticBus::UpdatePart& p) {
    HapticBus::UpdateState next = update;
    if (p.offset == HapticBus::UPDATE_BEGIN) {
      HapticBus::UpdateBegin b;
      memcpy(&b, p.data, sizeof(b));
      fileLength = b.length, file.clear(), next = {};
      board.updating = true;
    } else if (p.offset == next.next && next.next < fileLength) {
      file.append((const char*)p.data, std::min<size_t>(p.BYTES, fileLength - file.size()));
      next.next = (uint32_t)file.size();
      complete = next.next == fileLength;
    }
    update = HapticBus::sealed(HapticBus::UPDATE, next);
  }
};

Motor::Motor(double degrees, bool learned, bool newer) : s(new State) {
  State* me = s.get();
  if (newer) s->identity.protocol++;
  s->identity = HapticBus::sealed(HapticBus::IDENTITY, s->identity);
  s->sim.p.bend = 0;  // so that what the full check would learn is known
  s->sim.place(degrees);
  s->sim.volts = 0;
  s->sim.output = false;
  if (learned) {
    Learned l = {};
    l.zeroMotor = (uint16_t)s->sim.motorMagnet, l.zeroLever = (uint16_t)s->sim.leverMagnet, l.phase = (int16_t)(0.7 / TURN * COUNTS / POLES);
    s->board.rig.remember(l);
  }
  s->sim.brain = [me](const Raw& in) -> Coils {
    if (me->hung) return {};
    const Coils c = me->board.step(in, true, (uint32_t)(me->sim.t * 1000));
    if (me->board.needDriver) me->board.driverIs(true);
    me->board.save = false;
    if (++me->steps % 25 == 0) me->status = me->board.status(true);
    return c;
  };
}
Motor::~Motor() = default;

void Motor::run(double seconds, bool powered, bool asked) {
  if (!powered) s->sim.output = false;
  else if (asked) s->sim.output = true;
  s->sim.run(seconds);
}
double Motor::degrees() const { return s->sim.th / DEG; }
bool Motor::output() const { return s->sim.output; }
void Motor::hold(double to) {
  const double from = degrees(), t0 = s->sim.t;
  s->sim.hand = FIRM;
  s->sim.path = [=](double t) { return (from + (to - from) * std::min(1., (t - t0) / 0.15)) * DEG; };
}
void Motor::letGo() { s->sim.path = {}; }
void Motor::hang() { s->hung = true; }
void Motor::trip() { s->sim.output = false; }
bool Motor::answers() const { return !s->hung; }
void Motor::write(const std::string& bytes) {
  for (const char b : bytes) s->target.take((uint8_t)b);
  s->end();
}
std::string Motor::read(size_t length) {
  std::string out;
  while (out.size() < length) out += (char)s->target.give();
  return out;
}
std::string Motor::takeUpdate() {
  if (!s->complete) return {};
  s->complete = false;
  return s->file;
}
