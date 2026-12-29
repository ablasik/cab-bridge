// Session-only haptic overlay. Angles in centidegrees from the centre of
// travel, grip force in centinewtons. Never stored in the calibration record.
#pragma once
#include <initializer_list>
#include "lever.h"

struct ForceCurve {
  static constexpr int LIMIT = 80;
  struct Point { int16_t x, away, back; };
  Point points[LIMIT] = {};
  uint8_t count = 0, base = 0, strength = 0, damping = 0;
  bool trial = false;

  // Strict decimal fields. Reject empty fields, overflow and trailing data.
  static bool number(const char*& p, int16_t& out) {
    const bool neg = *p == '-';
    if (neg) ++p;
    const char* start = p;
    int n = 0;
    while (*p >= '0' && *p <= '9') {
      if (p - start == 4) return false;
      n = 10 * n + *p++ - '0';
    }
    out = neg ? -n : n;
    return p != start;
  }

  bool parse(const char* text) {
    count = 0;
    for (;;) {
      if (count >= LIMIT) return false;
      Point& p = points[count++];
      if (!number(text, p.x) || *text++ != ':' || !number(text, p.away) || *text++ != ':' || !number(text, p.back)) return false;
      if (!*text) return valid();
      if (*text++ != ',') return false;
    }
  }

  bool valid() const {
    if (count < 2 || count > LIMIT || points[0].x != -4444 || points[count - 1].x != 4444) return false;
    if (points[0].away < 0 || points[count - 1].back > 0) return false;
    for (int i = 0; i < count; ++i) {
      const auto& p = points[i];
      // The directional term may dissipate energy only. Keep both slopes
      // below the spring loop's flank limit on the restoring side.
      if (p.away < -600 || p.back > 600 || p.away > p.back || p.back - p.away > 300) return false;
      if (i) {
        const auto& q = points[i - 1];
        const int dx = p.x - q.x;
        if (dx <= 0) return false;
        for (int dy : {p.away - q.away, p.back - q.back})
          if (10 * dy < -24 * dx || 10 * dy > 38 * dx) return false;
      }
    }
    return true;
  }

  // Keep the factory static force through the two points either side of
  // neutral (OFF on the cruise lever, released end on a brake). Extra knots
  // inside the protected interval must lie on that same straight line.
  bool fits(const LeverConfig& lever) const {
    if (!valid() || !isModule(lever.source) || !lever.calibrated() || base != lever.feel || !base || base > FEEL_COUNT ||
        strength < 25 || strength > 100 || damping > 100) return false;
    const Feel& f = FEELS[base - 1];
    if (f.releasedAway != lever.brake) return false;
    // Retain every original point up to and including the far side of the
    // emergency ridge. A two-end brake reaches its final notch at -44 deg.
    const int zone = lever.emergency > f.emergency ? lever.emergency : f.emergency;
    if (zone || lever.brake) {
      const int last = -4444 + (zone > 145 ? zone : 145) * 9 + 200;
      for (int j = 0; j < f.count; ++j) {
        const auto& original = f.points[j];
        if (j >= count || points[j].x != original.deg || points[j].away != original.newton ||
            points[j].back != original.newton) return false;
        if (original.deg >= last) break;
      }
    }
    const int a = lever.brake ? 4444 : lever.cruiseFromStop() ? -4444 :
        ((int)lever.neutral - lever.middle()) * (lever.high > lever.low ? 36000 : -36000) / MODULE_TURN;
    int k = 1;
    while (k < f.count - 1 && f.points[k].deg < a) ++k;
    const auto& lo = f.points[k-1];
    const auto& hi = f.points[k];
    const int span = hi.deg - lo.deg;
    bool left = false, right = false;
    for (int i = 0; i < count; ++i) {
      const auto& p = points[i];
      if (p.x < lo.deg || p.x > hi.deg) continue;
      left |= p.x == lo.deg;
      right |= p.x == hi.deg;
      const int error = (p.away + p.back - 2 * lo.newton) * span - 2 * (hi.newton - lo.newton) * (p.x - lo.deg);
      if (abs(error) > span) return false;
    }
    return left && right;
  }

  // Continuous velocity blend through zero, no direction flip at a standstill.
  float force(float degrees, float radPerSecond) const {
    int l = 0, r = count - 1;
    const float x = degrees * 100;
    while (r - l > 1) {
      const int mid = (l + r) / 2;
      if (points[mid].x <= x) l = mid;
      else r = mid;
    }
    const Point& a = points[l];
    const Point& b = points[r];
    const float t = x <= a.x ? 0 : x >= b.x ? 1 : (x - a.x) / (b.x - a.x);
    const float away = a.away + (b.away - a.away) * t;
    const float back = a.back + (b.back - a.back) * t;
    // Maximum extra damping at the largest (3 N) gap is 0.066 Nms/rad.
    constexpr float blend = 2.4f;
    const float mix = radPerSecond > blend ? 1 : radPerSecond < -blend ? -1 : radPerSecond / blend;
    return (back + away + (away - back) * mix) * .005f;
  }
};
