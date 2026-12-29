// Lever maths without hardware, so it can be tested on a PC.
#pragma once
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include "feels.h"

constexpr int OUT_MAX = 16383;   // protocol range, 14 bits
constexpr int OUT_CENTER = 8192;

/// Lever modules of the desk, counted from the control module: numbers 0 to 3 on the left ribbon, 4 to 7 on the right one. The
/// boards have reset lines for two on each side. The other numbers stay free, so that settings and profiles keep their meaning.
constexpr int MODULES = 8, MODULES_PER_SIDE = 4, PLACES_PER_SIDE = 2;
constexpr bool hasPlace(int module) { return module >= 0 && module < MODULES && module % MODULES_PER_SIDE < PLACES_PER_SIDE; }

/// Stored in the settings and used by the configurator, so a number never changes its meaning. From
/// Module on there is one value per lever module.
enum class Source : uint8_t { Off, PotGp26, PotGp27, PotGp28, Angle, Module = 6, Count = Module + MODULES };

inline bool isModule(Source s) { return s >= Source::Module && s < Source::Count; }
inline int moduleOf(Source s) { return (int)s - (int)Source::Module; }
inline Source fromModule(int module) { return (Source)((int)Source::Module + module); }

/// An AS5600 on the button panel. The encoder of a lever module counts through its whole travel and never starts again at 0.
inline bool isAngle(Source s) { return s == Source::Angle; }
inline bool isPot(Source s) { return s >= Source::PotGp26 && s <= Source::PotGp28; }

/// Teeth of the belt wheels of a lever module. Everything about force, speed and angle follows from these two.
constexpr int ROTOR_TEETH = 64, MOTOR_TEETH = 16;
/// Raw steps in one turn of the lever by the encoder in its motor, which has 4000 of its own.
constexpr int ENCODER_STEPS = 4000, MODULE_TURN = ENCODER_STEPS * ROTOR_TEETH / MOTOR_TEETH;

/// Potentiometers are oversampled to 14 bits. The AS5600 has 12 bits per turn.
inline int rawRange(Source s) { return isAngle(s) ? 4096 : isModule(s) ? MODULE_TURN : 16384; }

/// Signed way from one raw value to another. An angle takes the short way round, because the
/// magnet is glued at a random angle and the travel may cross 4095/0.
inline int rawDelta(Source s, int from, int to) {
  int d = to - from;
  if (isAngle(s)) {
    if (d > 2048) d -= 4096;
    if (d < -2048) d += 4096;
  }
  return d;
}

enum CalPoint : uint8_t { CAL_LOW = 1, CAL_NEUTRAL = 2, CAL_HIGH = 4 };

constexpr int MAX_ZONE = 150, MAX_EMERGENCY = 250;
/// Percent of the travel past full service that presses the emergency brake. The rest is room for the
/// full service detent, so full service alone never does.
constexpr int EMERGENCY_SHARE = 60;

struct LeverConfig {
  Source source = Source::Off;
  uint8_t points = 0;  // CalPoint bits that are set
  uint16_t low = 0;    // full brake end
  uint16_t neutral = 0;
  uint16_t high = 0;   // full throttle end
  uint8_t zone = 15;   // neutral zone on each side, 0.1 % of the travel: as wide as the detent
  uint8_t emergency = 0;  // travel past full service, 0.1 %, with the emergency brake at its end, 0 = none
  bool brake = false;  // train brake or another lever with two ends and no neutral position
  uint8_t strength = 100, damping = 0;  // percent of the curve and of the damper compensation withheld
  uint8_t feel = 0;    // desk: which lever its motor imitates, a number of feels.h, 0 = no force

  bool has(CalPoint p) const { return points & p; }
  /// From 90 degrees on two zero marks of the encoder could lie in the travel, so the angle could be a turn of the motor off:
  /// such ends count for nothing, and the lever gives no position.
  bool hasRange() const {
    return has(CAL_LOW) && has(CAL_HIGH) && !(isModule(source) && abs(high - low) >= MODULE_TURN / 4);
  }
  // The motor needs both stops to produce the detent. A module drive must also have
  // a usable neutral before its axis may reach USB or DragonBridge.
  bool calibrated() const {
    if (!hasRange()) return false;
    if (!isModule(source) || brake) return true;
    if (cruiseFromStop()) return abs(high - low) >= MODULE_TURN / 50;
    if (!has(CAL_NEUTRAL)) return false;
    const int span = abs(high - low), n = high > low ? neutral - low : low - neutral;
    return n - 1 > span / 100 + emergencyEnd(span) && n + 1 < span - span / 100;
  }

  // S1 and S6 have their drive detent at exactly zero degrees in the force table.
  // Other feels can be asymmetric. The encoder index alone never defines neutral.
  bool centeredDrive() const { return isModule(source) && !brake && (feel == FEEL_DRIVE || feel == 6); }
  // S4 has a single OFF detent at the low stop. It has no central notch.
  bool cruiseFromStop() const { return isModule(source) && !brake && feel == 4; }
  bool needsNeutralPoint() const { return !brake && !centeredDrive() && !cruiseFromStop(); }
  void clearNeutral() {
    points &= ~CAL_NEUTRAL;
    neutral = 0;
  }
  void normalizeCruise() {
    if (!cruiseFromStop()) return;
    clearNeutral();
    emergency = 0;
  }
  int cruisePercent(int value) const {
    return value <= OUT_CENTER ? 0 : (value - OUT_CENTER) * 100 / (OUT_MAX - OUT_CENTER);
  }
  int middle() const { return (low + high) / 2; }

  /// The levers of the Impuls, until the user chooses.
  uint8_t usualFeel() const { return !isModule(source) ? 0 : brake ? FEEL_BRAKE : FEEL_DRIVE; }

  /// The table of a brake is the mirror of one for driving: on the other kind of lever its forces would push the wrong way.
  bool fits(uint8_t f) const { return !f || (f <= FEEL_COUNT && FEELS[f - 1].releasedAway == brake); }

  /// Another feel brings its own emergency brake zone: the end of most levers is a normal position.
  void setFeel(uint8_t f) {
    if (f == feel) return;
    feel = f;
    if (f && f <= FEEL_COUNT) emergency = FEELS[f - 1].emergency;
    normalizeCruise();
  }

  /// A potentiometer works without calibration, a magnet does not.
  void reset(Source s) {
    const uint8_t width = zone, last = emergency, before = feel;
    const bool ends = brake;
    *this = LeverConfig();
    source = s;
    zone = width;
    emergency = last;
    brake = ends;
    feel = before;
    setFeel(usualFeel());
    if (isPot(s)) {
      high = 16383;
      points = CAL_LOW | CAL_HIGH;
    }
  }

  /// The ends of a brake mean something else, so it has to be calibrated again.
  void setBrake(bool b) {
    brake = b;
    reset(source);
  }

  void set(CalPoint p, uint16_t raw) {
    (p == CAL_LOW ? low : p == CAL_HIGH ? high : neutral) = raw;
    points |= p;
  }

  /// Raw value to 0..16383. Without a usable calibration the lever rests at neutral, never at
  /// full throttle.
  int position(int raw) const {
    if (!calibrated()) return OUT_CENTER;
    int span = rawDelta(source, low, high);
    int p = rawDelta(source, low, raw);
    int n = rawDelta(source, low, neutral);
    if (span < 0) {
      span = -span;
      p = -p;
      n = -n;
    }
    if (span < rawRange(source) / 50) return OUT_CENTER;

    // Leave 1% at both ends so noise cannot keep a lever off its stop.
    const int margin = span / 100;
    // With an emergency zone, full service is reached just before it.
    const int lo = margin + emergencyEnd(span), hi = span - margin;
    if (p <= lo) return 0;
    if (p >= hi) return OUT_MAX;

    // Dragon 2 offBelow maps 0..8192 to OFF. Use the entire active stroke for 0..120.
    if (cruiseFromStop()) return OUT_CENTER + 1 + (p - lo) * (OUT_MAX - OUT_CENTER - 1) / (hi - lo);
    if (has(CAL_NEUTRAL) && n - 1 > lo && n + 1 < hi) {
      int dead = span * zone / 1000;
      if (dead >= n - lo) dead = n - lo - 1;
      if (dead >= hi - n) dead = hi - n - 1;
      if (abs(p - n) <= dead) return OUT_CENTER;
      if (p < n) return (p - lo) * OUT_CENTER / (n - dead - lo);
      return OUT_CENTER + (p - n - dead) * (OUT_MAX - OUT_CENTER) / (hi - n - dead);
    }
    return (int)((int64_t)(p - lo) * OUT_MAX / (hi - lo));
  }

  /// Whether the lever is pushed well past full service. `was` is the last answer: leaving the zone takes
  /// half a percent more than entering it.
  bool atEmergency(int raw, bool was) const {
    const int span = abs(rawDelta(source, low, high)), end = emergencyEnd(span) * EMERGENCY_SHARE / 100;
    if (!calibrated() || end == 0) return false;
    const int way = rawDelta(source, low, raw), p = rawDelta(source, low, high) < 0 ? -way : way;
    return p < end + (was ? span / 200 : 0);
  }

private:
  /// Only a drive lever has the zone, and that one has a neutral point.
  int emergencyEnd(int span) const { return !cruiseFromStop() && has(CAL_NEUTRAL) ? span * emergency / 1000 : 0; }
};

/// Smoothing in raw units (works across the 4095/0 wrap), then hysteresis on the output. In whole numbers: the
/// RISC-V cores have no unit for floating point.
struct LeverFilter {
  static constexpr int32_t ONE = 1 << 16;
  static constexpr int32_t KEEP = ONE * 92 / 100;  // of the old value each millisecond, about 12 ms in all
  static constexpr int HYSTERESIS = 16;

  int32_t smooth = 0;  // in 1/ONE of a raw step
  int step = 0;  // raw step in use
  int out = OUT_CENTER;
  bool emergency = false;
  bool started = false;
  bool known = false;  // `out` is a position of the lever, not only the value to start from
  bool held = false;  // no power until the lever was at neutral again

  int raw(Source s) const {
    const int r = (smooth + ONE / 2) >> 16;
    return isAngle(s) ? r & 4095 : r;
  }

  /// `ticks` is the time since the last sample in milliseconds.
  int update(const LeverConfig& cfg, int sample, int ticks = 1) {
    if (!started) {
      smooth = sample * ONE;
      step = sample;
      started = known = true;
    }
    int32_t keep = ONE;
    for (int i = 0; i < ticks && keep; i++) keep = (int64_t)keep * KEEP >> 16;
    smooth += (int64_t)(ONE - keep) * distance(cfg.source, smooth, sample * ONE) >> 16;
    if (isAngle(cfg.source)) smooth &= 4096 * ONE - 1;
    // One step of the AS5600 is more than HYSTERESIS on the output, so hold the step itself.
    if (abs(distance(cfg.source, step * ONE, smooth)) > ONE) step = raw(cfg.source);
    emergency = cfg.atEmergency(step, emergency);
    // The calibration ends at full throttle: no power before the lever was at neutral.
    if (!cfg.calibrated()) {
      held = true;
      return out = OUT_CENTER;
    }
    const int next = cfg.position(step);
    if (held && cfg.cruiseFromStop() && next != 0) return out = 0;
    if (held && cfg.has(CAL_NEUTRAL)) {
      if (next > OUT_CENTER) return out;
    }
    held = false;
    const bool exact = next == 0 || next == OUT_CENTER || next == OUT_MAX;
    if (exact || abs(next - out) >= HYSTERESIS) out = next;
    return out;
  }

  /// The sensor is gone: a drive lever gives no power any more, a brake stays as it was.
  void lose(const LeverConfig& cfg) {
    if (cfg.brake) return;
    started = false;  // the next reading counts at once, a glide would pass neutral
    if (cfg.cruiseFromStop()) {
      out = 0;
      held = true;
      return;
    }
    if (!cfg.has(CAL_NEUTRAL)) {
      known = false;  // no safe position: DragonBridge switches the power off
      return;
    }
    if (out > OUT_CENTER) out = OUT_CENTER;
    held = true;
  }

private:
  /// Like rawDelta, for values between two steps.
  static int32_t distance(Source s, int32_t from, int32_t to) {
    int32_t d = to - from;
    if (isAngle(s)) {
      if (d > 2048 * ONE) d -= 4096 * ONE;
      if (d < -2048 * ONE) d += 4096 * ONE;
    }
    return d;
  }
};

/// Calibration by moving a lever from end to end.
struct LeverSweep {
  int last = 0, travel = 0, min = 0, max = 0, start = 0;

  void begin(int raw) {
    start = last = raw;
    travel = min = max = 0;
  }

  void update(Source s, int raw) {
    travel += rawDelta(s, last, raw);
    last = raw;
    if (travel < min) min = travel;
    if (travel > max) max = travel;
  }

  /// False when the lever hardly moved: keep the old calibration then.
  bool finish(LeverConfig& cfg) const {
    if (max - min < rawRange(cfg.source) / 20) return false;
    // A calibrated lever keeps its direction. Otherwise the raw angle falls towards throttle, with DIR on GND.
    const bool rises = cfg.has(CAL_LOW) && cfg.has(CAL_HIGH) ? rawDelta(cfg.source, cfg.low, cfg.high) > 0 : !isAngle(cfg.source);
    const int mask = isAngle(cfg.source) ? 4095 : 0xFFFF;
    cfg.low = (start + (rises ? min : max)) & mask;
    cfg.high = (start + (rises ? max : min)) & mask;
    const int span = rawDelta(cfg.source, cfg.low, cfg.high), n = rawDelta(cfg.source, cfg.low, cfg.neutral);
    const bool between = (n > 0) == (span > 0) && abs(n) < abs(span);
    cfg.points = CAL_LOW | CAL_HIGH | (between ? cfg.points & CAL_NEUTRAL : 0);
    return true;
  }
};
