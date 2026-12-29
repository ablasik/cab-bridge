// Settings and actions shared by the web page, the display and the panel button. Core 0 only.
#pragma once
#include "config.h"
#include "health.h"

#define FIRMWARE_VERSION "3.2.0"

namespace App {
extern Config config;
/// Counts the saves from another number at every start, so an open web page notices settings changed elsewhere.
extern uint32_t revision;

const char* boardName();
void save();
/// Store a lever's current position as one end or as neutral.
enum class Calibration { Stored, Sensor, NoManualNeutral, MissingStops, NeutralAtStop, Travel };
Calibration calibrate(int lever, CalPoint point);

/// Use the same centre and travel limits as the motor, before publishing the settings to core 1.
inline bool centerDrive(LeverConfig& l) {
  if (!l.centeredDrive() || !l.has(CAL_LOW) || !l.has(CAL_HIGH) || !Drive::goodTravel(l.low, l.high)) return false;
  l.set(CAL_NEUTRAL, l.middle());
  return true;
}

/// Strength or damping alone must not undo a custom neutral or emergency zone.
/// On a different curve the old detent no longer represents zero.
inline void changeFeel(LeverConfig& l, uint8_t feel) {
  if (l.feel == feel) return;
  l.setFeel(feel);
  if (!isModule(l.source) || l.brake) return;
  if (!centerDrive(l)) l.clearNeutral();
}
void resetLever(int lever);
/// Sweep every lever for five seconds and take the ends.
void startSweep();
bool sweeping();
/// What core 0 notes for the diagnosis page.
SystemHealth health();
/// Restart after the current web answer went out.
void restartSoon();
}
