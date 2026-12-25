// Settings and actions shared by the web page, the display and the panel button. Core 0 only.
#pragma once
#include "config.h"
#include "health.h"

#define FIRMWARE_VERSION "2.3.0"

namespace App {
extern Config config;
/// Counts the saves from another number at every start, so an open web page notices settings changed elsewhere.
extern uint32_t revision;

const char* boardName();
void save();
/// Store a lever's current position as one end or as neutral.
bool calibrate(int lever, CalPoint point);
void resetLever(int lever);
/// Sweep every lever for five seconds and take the ends.
void startSweep();
bool sweeping();
/// What core 0 notes for the diagnosis page.
SystemHealth health();
/// Restart after the current web answer went out.
void restartSoon();
}
