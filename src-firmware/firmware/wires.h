// What core 1 uses to reach the motor chips: RS-485 on both UARTs and the two reset lines. Everything above it is in motor.h.
#pragma once
#include "motor.h"

class DeskWires : public MotorWires {
public:
  void begin();
  void send(int side, const uint8_t* data, int n, bool fast) override;
  int receive(int side, uint8_t* data, int most) override;
  void run(int line, bool on) override;
  /// The flash is being written, so no program can be read from it: sends the prepared frames from RAM until `wanted` ends.
  void standStill(const volatile bool& wanted, volatile bool& standing);

  uint8_t frames[SIDES][MOTORS_PER_SIDE][Tmc::BYTES];
  int count[SIDES];

private:
  bool isFast[SIDES] = {};
};
