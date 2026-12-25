// The control step as it would run on a RISC-V core of the Pico 2, for cycles.cpp. Not firmware: there is
// no hardware here. Built for this computer it prints the same sum, which proves that cycles.cpp calculates right.
#include "../../src-firmware/haptic/board.h"
#include <cstdio>
using namespace haptic;

#ifdef __riscv
static void tell(int what, float sum) {
  register int a0 asm("a0") = what;
  register float a1 asm("a1") = sum;
  asm volatile("ecall" : : "r"(a0), "r"(a1) : "memory");
}
#else
static void tell(int what, float sum) {
  if (what != 1 && what != 2) std::printf("%.3f\n", sum);
}
#endif

/// The motor follows the coils without any lag, as if the lever weighed nothing.
static int32_t follow(int32_t counts, const Coils& d) {
  if (!d.on) return counts;
  const float turn = std::atan2((float)d.b, (float)d.a) * (COUNTS / TURN);  // where the coils pull to within one electrical turn
  return counts + (int32_t)(int16_t)((int32_t)std::lround(turn) - counts * POLES) / POLES;
}

extern "C" [[gnu::used]] void run() {
  static Board board;
  constexpr int32_t STOP = (int32_t)(40.5f * 3 * COUNTS / 360);
  float sum = 0;
  int32_t motor = 0;
  uint32_t ms = 0;
  Coils d;
  const auto step = [&](bool timed) {
    const float supply = 0.025f + (float)(d.a * d.a + d.b * d.b) * (17.f / 65536 / OHM_ALL);  // what the coils take
    const Raw in = {(uint16_t)motor, (uint16_t)(motor / 3), true, true, true, 17, supply, true};
    if (timed) tell(1, sum);
    d = board.step(in, true, ms);
    if (timed) tell(2, sum);
    if (board.needDriver) board.driverIs(true);
    board.save = false;
    sum += d.a + 2 * d.b;
  };
  const Feel& feel = FEELS[4];  // S5 has the most points
  for (int first = 0; first < feel.count; first += HapticBus::FeelPart::POINTS) {
    HapticBus::FeelPart part;
    part.first = first, part.count = feel.count;
    for (int i = 0; i < part.POINTS && first + i < feel.count; i++) part.points[i] = feel.points[first + i];
    board.take(part);
  }
  HapticBus::Control order;
  order.permission = HapticBus::Permission::Move;
  board.take(order, 0);
  for (int i = 0; i < 1000; i++) step(false);  // the supply is there
  order.command = HapticBus::Command::Setup, order.sequence = 1;
  board.take(order, 0);
  for (int i = 0; i < 150000 && board.rig.mode != Mode::Fault && !(board.rig.known && board.rig.mode == Mode::Run); i++) {
    step(false);
    motor = follow(motor, d);
    motor = motor > STOP ? STOP : motor < -STOP ? -STOP : motor;
  }
  for (int i = 0; i < 4000 && board.rig.mode == Mode::Run; i++) {
    motor = -20000 + 10 * i;  // the whole travel, so every line of the table
    if (i == 0) board.rig.lever.start(-0.64f);
    if (i == 2000) order.position = 3000, board.take(order, 0);
    step(true);
  }
  tell(board.rig.mode == Mode::Run ? 0 : 3 + (int)board.rig.why, sum);
}

#ifdef __riscv
extern "C" [[gnu::naked]] void _start() {
  asm(".option push\n .option norelax\n la gp, __global_pointer$\n .option pop\n li sp, 0xffff0\n call run\n");
}
#else
int main() { run(); }
#endif
