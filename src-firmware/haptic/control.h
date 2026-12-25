// Control law of a lever whose detents, end stops and spring-back are made by a motor.
// Plain C++17 without hardware: the simulation, the tests and the Pico 2 run the same code.
//
// The RISC-V cores of the Pico 2 have no floating point unit: in the control loop there is no
// division, root or sine. With them one step took 324 us instead of the 200 there are.
#pragma once
#include <cmath>
#include <cstdint>

namespace haptic {

// Lever and drive. Sources in prototypes/haptic-lever/README.md.
constexpr float RAD = 0.01745329252f;
constexpr float GRIP = 0.105f;         // m from the axle to the middle of the grip
constexpr float RATIO = 3;             // belt: 80 degrees of lever are 240 of the motor, so its angle stays absolute
constexpr float KT = 0.3394f;          // Nm per A of current vector: 0.48 Nm with 1 A in both phases
constexpr float OHM = 3.9f;            // per phase
constexpr float HENRY = 8.9e-3f;       // per phase
constexpr int POLES = 50;              // pole pairs of a 1.8 degree stepper motor
constexpr float COG = 0.015f;          // Nm, detent torque of the motor without current
constexpr float INERTIA = 7.7e-4f;     // kg m2 at the axle, motor included
constexpr float MOTOR_SHARE = 0.067f;  // part of INERTIA that turns with the motor, before the belt
constexpr float WEIGHT = 0.097f;       // Nm, the lever lying flat: 0.104 with the T grip, 0.090 with the ball
constexpr float FRICTION = 0.6f;       // N at the grip, set with the spring plunger of the friction pad

// Limits
constexpr float FORCE_MAX = 8;         // N at the grip from the motor, whatever a table asks for
constexpr float SLOPE_MAX = 15;        // Nm/rad, steepest rising flank a table may have
constexpr float SPEED_MAX = 7;         // rad/s, from here on the motor does nothing: with turned coils it would drive instead of brake
constexpr float HEAT_MAX = 2;          // W in the copper, averaged over a minute
constexpr float RAMP_S = 0.3f;         // new forces fade in
constexpr float MISMATCH = 2 * RAD;    // between both sensors; one tooth of the belt is 6 degrees
constexpr float MISMATCH_S = 0.005f, LOST_S = 0.001f;

// Damping and following the game
constexpr float ZETA = 0.4f, DAMPING_MIN = 0.01f, FILTER = 600;  // -, Nm s/rad, rad/s
constexpr float FOLLOW_FORCE = 1.5f, FOLLOW_STIFF = 8, FOLLOW_SPEED = 60 * RAD, GIVE_WAY = 6 * RAD;

/// A lever feel is a list of points, like the points of a cam: force at the grip over the
/// angle, straight lines in between. A positive force pushes to larger angles.
struct Knot {
  float deg, newton;
};
constexpr int KNOTS_MAX = 40;

enum class State : uint8_t { Off, On, Fault };

struct Input {
  float motor;         // rad at the lever, from the sensor on the motor
  bool motorOk;
  float lever;         // rad, from the independent sensor on the axle, read at the same moment
  bool leverOk;
  bool linkOk = false;  // the game is there
};

inline float smaller(float a, float b) { return a < b ? a : b; }
inline float larger(float a, float b) { return a > b ? a : b; }

struct Lever {
  explicit Lever(float hertz = 5000)
      : dt(1 / hertz), rate(hertz), blend(FILTER / (hertz + FILTER)), fade(1 / (RAMP_S * hertz)), warm(1 / (60 * hertz)), followDamping(2 * ZETA * std::sqrt(FOLLOW_STIFF * INERTIA)) {}

  State state = State::Off;
  float angle = 0, speed = 0, heat = 0, amps = 0;
  bool following = false;
  float forceMax = FORCE_MAX;  // N, lower where the supply is weak

  /// Rejects a table that is not in order or too steep to be stable.
  bool setFeel(const Knot* k, int count) {
    if (count < 2 || count > KNOTS_MAX) return false;
    for (int i = 0; i + 1 < count; i++) {
      const float width = (k[i + 1].deg - k[i].deg) * RAD, rise = (k[i + 1].newton - k[i].newton) * GRIP;
      if (!(width > 0) || !(-rise / width <= SLOPE_MAX)) return false;
    }
    for (int i = 0; i < count; i++) {
      at[i] = k[i].deg * RAD;
      torque[i] = k[i].newton * GRIP;
      if (!i) continue;
      slope[i - 1] = (torque[i] - torque[i - 1]) / (at[i] - at[i - 1]);
      // Only a flank that pulls back swings, so only it is damped. Free travel stays light.
      damping[i - 1] = slope[i - 1] < 0 ? larger(DAMPING_MIN, 2 * ZETA * std::sqrt(-slope[i - 1] * INERTIA)) : DAMPING_MIN;
    }
    n = count;
    line = 0;
    ramp = 0;
    following = false;
    return true;
  }

  /// After power-up or a fault. The caller has checked both sensors.
  void start(float now) {
    state = State::On;
    angle = now;
    speed = ramp = lift = mismatch = lost = 0;
    following = false;
  }

  bool hasFeel() const { return n > 0; }
  bool fading() const { return ramp < 1; }

  /// The game moved its lever: go there, but let any hand win.
  void moveTo(float deg) {
    target = deg * RAD;
    setpoint = angle;
    following = state == State::On;
  }

  /// One step. Returns the motor current in A; 0 and state Fault mean: switch the driver off.
  float step(const Input& in) {
    amps = 0;
    if (state != State::On || !n) return 0;
    if (!check(in)) {
      state = State::Fault;
      following = false;
      return 0;
    }
    if (in.motorOk && in.leverOk) {
      // The belt and the light motor are a spring and a mass that ring at some hundred Hz. Weighted by
      // inertia, both angles together give the centre of mass, and that does not move when the belt rings.
      const float now = MOTOR_SHARE * in.motor + (1 - MOTOR_SHARE) * in.lever;
      speed += blend * ((now - angle) * rate - speed);
      angle = now;
    }

    // The line of the table this angle is on, looked for from the last one.
    while (line < n - 2 && angle > at[line + 1]) line++;
    while (line > 0 && angle < at[line]) line--;
    const int i = line;
    float t = angle <= at[0] ? torque[0] : angle >= at[n - 1] ? torque[n - 1] : torque[i] + slope[i] * (angle - at[i]);
    float b = damping[i];
    if (following && !in.linkOk) following = false;
    if (following) follow(t, b);

    if (ramp < 1) ramp = smaller(1, ramp + fade);
    if (lift < 1) lift = smaller(1, lift + fade);  // the weight does not wait when only the table fades in again
    const float limit = forceMax * GRIP;
    t = clamp(ramp * t, limit) - b * speed;
    t = clamp(t - lift * WEIGHT * angle, limit);  // sin(x) = x, 8 % off at 40 degrees
    t *= clamp01(4 - std::fabs(speed) * (4 / SPEED_MAX));  // full up to 5 rad/s, a click snaps with 4

    float a = t * (1 / (RATIO * KT));
    heat += (a * a * OHM - heat) * warm;
    if (heat > HEAT_MAX) a *= HEAT_MAX / heat;
    return amps = a;
  }

 private:
  float dt, rate, blend, fade, warm, followDamping;
  int n = 0, line = 0;
  float at[KNOTS_MAX], torque[KNOTS_MAX], slope[KNOTS_MAX], damping[KNOTS_MAX];
  float ramp = 0, lift = 0, target = 0, setpoint = 0, mismatch = 0, lost = 0;

  static float clamp(float x, float limit) { return smaller(limit, larger(-limit, x)); }
  static float clamp01(float x) { return smaller(1, larger(0, x)); }

  bool check(const Input& in) {
    lost = in.motorOk && in.leverOk ? 0 : lost + dt;
    // Written so that a NaN counts as a mismatch.
    const bool agree = !in.motorOk || !in.leverOk || std::fabs(in.motor - in.lever) < MISMATCH;
    mismatch = agree ? 0 : mismatch + dt;
    if (in.motorOk && in.leverOk && !(std::fabs(in.motor) < 3.2f)) return false;
    return lost < LOST_S && mismatch < MISMATCH_S;
  }

  /// Replaces the forces of the table while the lever travels.
  void follow(float& t, float& b) {
    const float way = target - setpoint, step = FOLLOW_SPEED * dt;
    setpoint = std::fabs(way) <= step ? target : setpoint + (way > 0 ? step : -step);
    const float error = setpoint - angle;
    if (std::fabs(error) > GIVE_WAY || (setpoint == target && std::fabs(error) < 0.5f * RAD)) {
      following = false;  // a hand holds it, or it has arrived
      ramp = 0;           // the table fades in again
      return;
    }
    const float rub = std::fabs(error) > 0.2f * RAD ? std::copysign(FRICTION * GRIP, error) : 0;
    t = clamp(FOLLOW_STIFF * error + rub, FOLLOW_FORCE * GRIP);
    b = followDamping;
  }
};

}  // namespace haptic
