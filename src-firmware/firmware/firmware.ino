/**
 * DragonBridge controller firmware for Raspberry Pi Pico 2 and Pico 2 W, on their RISC-V cores.
 *
 * Core 0: web configurator, Wi-Fi, display, settings.
 * Core 1: levers, buttons and the USB report at 125 Hz.
 *
 * Build with `cargo tool firmware`, wiring and setup in docs/4-use.mdx. MIT license.
 */
#include <Arduino.h>
#include <hardware/flash.h>
#include <hardware/watchdog.h>
#include "app.h"
#include "display.h"
#include "inputs.h"
#include "net.h"
#include "settings.h"

namespace {

constexpr uint32_t WATCHDOG_MS = 15000;  // longer than a slow web request
constexpr uint32_t SWEEP_MS = 5000, HOLD_MS = 3000, RESTART_MS = 500;

LeverSweep sweeps[LEVERS];
uint32_t sweepStartMs = 0, heldSinceMs = 0, restartAtMs = 0;
bool sweepActive = false;
volatile bool ready = false;
SystemHealth systemHealth;

// Two copies in the space reserved for files (sketch.yaml), written in turn: when the power fails during a save, the
// other copy is still there. The last sector of the flash is not used, the update file for the RP2350 may erase it.
extern "C" uint8_t _FS_start;
int newest = 0;  // copy in use
uint32_t saves = 0;

const uint8_t* copy(int i) { return &_FS_start + i * FLASH_SECTOR_SIZE; }

bool loadSettings() {
  bool found = false;
  for (int i = 0; i < 2; i++) {
    Config c;
    if (!Settings::read(c, copy(i)) || (found && (int32_t)(Settings::age(copy(i)) - saves) < 0)) continue;
    App::config = c;
    saves = Settings::age(copy(i));
    newest = i;
    found = true;
  }
  return found;
}

/// The controls run until the last moment, and stop for the time the flash needs.
void feedWatchdog() {
  static uint32_t frames = 0, movedMs = 0;
  const uint32_t now = Inputs::snapshot().frames;
  if (now != frames) movedMs = millis();
  frames = now;
  if (millis() - movedMs < 1000) watchdog_update();  // both cores have to work
}

void sweepLoop() {
  const InputState s = Inputs::snapshot();
  for (int i = 0; i < LEVERS; i++) sweeps[i].update(App::config.levers[i].source, s.raw[i]);
  if (millis() - sweepStartMs < SWEEP_MS) return;
  sweepActive = false;
  for (int i = 0; i < LEVERS; i++) {
    LeverConfig& cfg = App::config.levers[i];
    if (cfg.source != Source::Off && sweeps[i].finish(cfg)) Inputs::setLever(i, cfg);
  }
  App::save();
}

/// The panel has no screen: hold its calibration button for three seconds instead.
void panelButton() {
  static bool used = false;  // one sweep for one push: a stuck button must not write the flash for ever
  if (App::config.layout != Layout::Panel || digitalRead(PanelPins::CALIBRATE)) {
    heldSinceMs = 0;
    used = false;
    return;
  }
  if (!heldSinceMs) heldSinceMs = millis();
  if (!used && !sweepActive && millis() - heldSinceMs >= HOLD_MS) used = true, App::startSweep();
}

/// Off in use, fast blink while sweeping, slow blink when a lever needs attention.
void statusLed() {
  const InputState s = Inputs::snapshot();
  bool problem = false;
  for (auto status : s.status) problem |= status > LeverStatus::Ok;
  const uint32_t period = sweepActive ? 100 : problem ? 500 : 0;
  // On the Pico 2 W the lamp hangs on the radio chip: ask it only for a change.
  static bool lit = false;
  const bool on = period && (millis() / period) % 2;
  if (on != lit) digitalWrite(LED_BUILTIN, lit = on);
}

/// A new desk takes the modules it finds as its levers, as soon as they have power. The next save makes that final.
void assignModules() {
  if (App::config.assigned || App::config.layout != Layout::Platform) return;
  const InputState s = Inputs::snapshot();
  if (!s.searched || !s.modules) return;
  App::config.assignModules(s.modules);
  for (int i = 0; i < LEVERS; i++) Inputs::setLever(i, App::config.levers[i]);
  Inputs::setDirection(App::config.direction);
  App::revision++;
}

}  // namespace

Config App::config;
uint32_t App::revision = 0;

const char* App::boardName() {
#ifdef PICO_CYW43_SUPPORTED
  return "Pico 2 W";
#else
  return "Pico 2";
#endif
}

void App::save() {
  static_assert(Settings::SIZE % FLASH_PAGE_SIZE == 0, "the flash is written in pages");
  static uint8_t data[Settings::SIZE];
  memset(data, 0xFF, sizeof(data));
  revision++;
  Settings::write(config, data, saves + 1);
  const int next = 1 - newest;
  const uint32_t offset = (uintptr_t)copy(next) - XIP_BASE;
  const bool controls = Inputs::pause();
  noInterrupts();
  if (!controls) rp2040.idleOtherCore();
  flash_range_erase(offset, FLASH_SECTOR_SIZE);
  flash_range_program(offset, data, sizeof(data));
  if (!controls) rp2040.resumeOtherCore();
  interrupts();
  if (controls) Inputs::resume();
  if (memcmp(copy(next), data, sizeof(data))) return;  // the old copy stays in use, the next save tries again
  newest = next;
  saves++;
}

App::Calibration App::calibrate(int lever, CalPoint point) {
  const InputState s = Inputs::snapshot();
  auto next = config.levers[lever];
  if (next.source == Source::Off || (s.status[lever] != LeverStatus::Ok && s.status[lever] != LeverStatus::NotCalibrated)) return Calibration::Sensor;
  if (point == CAL_NEUTRAL) {
    if (!next.needsNeutralPoint()) return Calibration::NoManualNeutral;
    if (isModule(next.source) && !next.hasRange()) return Calibration::MissingStops;
  }
  next.set(point, s.raw[lever]);
  next.normalizeCruise();
  if (next.centeredDrive()) {
    // Replacing the first stop may invalidate an older pair. Allow the other stop to be captured next.
    if (!centerDrive(next) && next.has(CAL_LOW) && next.has(CAL_HIGH)) {
      if (point == CAL_HIGH) return Calibration::Travel;
      next.points = CAL_LOW;
    }
  }
  if (isModule(next.source) && point == CAL_NEUTRAL && !next.calibrated()) return Calibration::NeutralAtStop;
  config.levers[lever] = next;
  Inputs::setLever(lever, config.levers[lever]);
  save();
  return Calibration::Stored;
}

void App::resetLever(int lever) {
  config.levers[lever].reset(config.levers[lever].source);
  Inputs::setLever(lever, config.levers[lever]);
  save();
}

void App::startSweep() {
  const InputState s = Inputs::snapshot();
  for (int i = 0; i < LEVERS; i++) sweeps[i].begin(s.raw[i]);
  sweepStartMs = millis();
  sweepActive = true;
}

bool App::sweeping() { return sweepActive; }

SystemHealth App::health() {
  systemHealth.freeMemory = rp2040.getFreeHeap();
  systemHealth.memory = rp2040.getTotalHeap();
  return systemHealth;
}

void App::restartSoon() { restartAtMs = (millis() + RESTART_MS) | 1; }  // 0 means never

void setup() {
  static_assert((int)Restart::Brownout == RP2040::BROWNOUT_RESET && (int)Restart::Watchdog == RP2040::WDT_RESET, "the same list");
  systemHealth.restart = (Restart)rp2040.getResetReason();  // starting the watchdog changes the answer
  App::revision = rp2040.hwrand32() >> 2;  // a page or an app from before the restart must not fit by chance
  // The two layouts use the same pins in opposite directions, so the board itself decides.
  const bool desk = Inputs::findDesk(), stored = loadSettings();
  if (!stored || App::config.problem() || (desk && App::config.layout != Layout::Platform)) App::config.repair(desk ? Layout::Platform : Layout::Panel);
  pinMode(LED_BUILTIN, OUTPUT);

  Serial.begin(115200);
  Inputs::begin(App::config);
  ready = true;
  Net::begin();
  if (App::config.layout == Layout::Platform) Display::begin();
  rp2040.wdt_begin(WATCHDOG_MS);
}

void loop() {
  static uint32_t lastUs = micros();
  const uint32_t us = micros();
  systemHealth.loop.add(us - lastUs, millis());
  lastUs = us;
  feedWatchdog();
  if (sweepActive) sweepLoop();
  panelButton();
  assignModules();
  Net::loop();
  if (App::config.layout == Layout::Platform) {
    Display::loop();
    Inputs::curveHeartbeat(Serial || Net::streamConnected(), !Display::gameRuns() && !sweepActive);
  } else {
    Display::listen();  // no screen, but whether a game runs counts here too
  }
  statusLed();
  if (restartAtMs && (int32_t)(millis() - restartAtMs) > 0) rp2040.reboot();
}

void setup1() {
  while (!ready) delay(1);
}

void loop1() { Inputs::loop(); }
