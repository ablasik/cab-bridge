// What the controller notes about itself while it runs, for the diagnosis page. No hardware, so it is tested on the PC.
#pragma once
#include "config.h"
#include "protocol.h"

/// The raw readings of one lever sensor.
struct LeverWatch {
  static constexpr uint32_t WINDOW_MS = 1000;

  int at = 0, low = 0, high = 0;  // way since the start and its ends, in raw steps
  int last = -1;
  int noise = -1, quiet = -1;  // spread within the last second, and in the quietest one since the start
  uint32_t reads = 0, lost = 0;
  uint8_t magnet = 0;  // STATUS of the AS5600

  void add(Source source, int raw, uint32_t now) {
    if (last < 0) sinceMs = now;
    else at += rawDelta(source, last, raw);
    last = raw;
    reads++;
    if (at < low) low = at;
    if (at > high) high = at;
    if (at < windowLow) windowLow = at;
    if (at > windowHigh) windowHigh = at;
    if (now - sinceMs < WINDOW_MS) return;
    noise = windowHigh - windowLow;
    if (quiet < 0 || noise < quiet) quiet = noise;
    windowLow = windowHigh = at;
    sinceMs = now;
  }

private:
  int windowLow = 0, windowHigh = 0;
  uint32_t sinceMs = 0;
};

/// Which contacts ever closed and opened again, and which do not open.
struct PressWatch {
  static constexpr uint32_t STUCK_MS = 10000;

  uint64_t pressed = 0, worked = 0, stuck = 0;

  void update(uint64_t mask, uint32_t now) {
    worked |= pressed & ~mask;
    pressed = mask;
    held &= mask;
    stuck &= mask;
    if (now - sinceMs < STUCK_MS) return;
    stuck = held;
    held = mask;
    sinceMs = now;
  }

private:
  uint64_t held = ~0ull;  // closed since `sinceMs` without a break
  uint32_t sinceMs = 0;
};

/// How long the rounds of a core take, in microseconds.
struct LoopWatch {
  uint32_t average = 0, longest = 0, rate = 0;  // of the last full second, `rate` is rounds in it
  uint32_t worst = 0;                           // since the start

  void add(uint32_t us, uint32_t now) {
    sum += us;
    count++;
    if (us > most) most = us;
    if (us > worst) worst = us;
    if (now - sinceMs < 1000) return;
    average = sum / count;
    longest = most;
    rate = count * 1000 / (now - sinceMs);
    sum = count = most = 0;
    sinceMs = now;
  }

private:
  uint32_t sum = 0, count = 0, most = 0, sinceMs = 0;
};

/// Answers of one I2C bus to every address.
struct BusScan {
  static constexpr int FIRST = 0x08, LAST = 0x77;  // the others are reserved
  uint8_t answers[16] = {};
  bool sdaLow = false, sclLow = false;  // a line that stays at 0 V: every address would seem to answer

  bool has(int address) const { return !sdaLow && !sclLow && answers[address >> 3] >> (address & 7) & 1; }
  void set(int address) { answers[address >> 3] |= 1 << (address & 7); }
};

/// The knobs as contacts, in this order.
enum KnobPin : uint8_t { KNOB_MENU_A, KNOB_MENU_B, KNOB_MENU_SW, KNOB_LIGHT_A, KNOB_LIGHT_B, KNOB_LIGHT_SW };

/// From core 1.
struct Health {
  BusScan bus[2];
  bool scanned = false;
  uint8_t sensors = 0;  // bit per lever module whose angle sensor answered at the start
  LeverWatch levers[LEVERS];
  PressWatch buttons, knobs;
  LoopWatch loop;
  PortRegisters port;
  int lamp = -1;  // the one a test lights
};

/// Why the Pico started, as in arduino-pico.
enum class Restart : uint8_t { Unknown, PowerOn, RunPin, Software, Watchdog, Debugger, Glitch, Brownout };

/// From core 0.
struct SystemHealth {
  LoopWatch loop;
  int freeMemory = 0, memory = 0;
  Restart restart = Restart::Unknown;
};
