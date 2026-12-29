#pragma once
#include "inputs.h"

namespace Sound {

/// The emergency brake at the end of a lever is the only one on a small desk: say so when it is off, or when no lever
/// has one. The last position of a train brake counts as well.
inline bool emergencyLost(const InputState& s, const Config& config, bool allowSearch = false) {
  bool any = false;
  for (int i = 0; i < LEVERS; i++) {
    const LeverConfig& cfg = config.levers[i];
    if (cfg.source == Source::Off || cfg.cruiseFromStop() || (!cfg.brake && !cfg.emergency)) continue;
    if (allowSearch && s.status[i] == LeverStatus::Searching) {
      any = true;
      continue;
    }
    const bool works = s.status[i] == LeverStatus::Ok && (cfg.brake || cfg.has(CAL_NEUTRAL));
    if (!cfg.brake && !works) return true;
    any |= works;
  }
  return !any;
}

// One bit for each missing module, each lever fault and each supply condition.
inline uint64_t faultKinds(const InputState& s, const Config& config) {
  constexpr int power = MODULES + 3 * LEVERS;
  static_assert(MODULES <= 8 && power + 4 <= 64);
  uint64_t faults = s.lost;
  for (int i = 0; i < LEVERS; i++) {
    const Source source = config.levers[i].source;
    if (source == Source::Off) continue;
    const uint64_t bit = uint64_t{1} << (MODULES + i);
    if (s.lampSupply && isModule(source) && s.motors[moduleOf(source)].fault != MotorFault::None) faults |= bit;
    if (s.status[i] == LeverStatus::Searching) continue;
    if (s.status[i] == LeverStatus::NoSensor || s.status[i] == LeverStatus::NoMagnet) faults |= bit << LEVERS;
    if (s.held[i]) faults |= bit << (2 * LEVERS);
  }
  if (s.lampShort) faults |= uint64_t{1} << power;
  if (s.weakFive) faults |= uint64_t{1} << (power + 1);
  if (!s.lampSupply) faults |= uint64_t{1} << (power + 2);
  if (emergencyLost(s, config, true)) faults |= uint64_t{1} << (power + 3);
  return faults;
}

}  // namespace Sound
