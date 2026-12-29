// The settings page of the firmware on a PC, with made-up readings. `cargo tool settings-page` compiles and runs it.
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <malloc/malloc.h>
#include <new>
#include "../../src-firmware/firmware/page.h"

const char HEAD[] =
#include "../../src-firmware/firmware/head.html.h"
    ;

// Counts what the page takes from the memory while it is made.
static size_t inUse = 0, peak = 0, calls = 0;
void* operator new(size_t n) {
  void* p = malloc(n);
  if (!p) abort();
  inUse += malloc_size(p), calls++;
  if (inUse > peak) peak = inUse;
  return p;
}
void operator delete(void* p) noexcept {
  if (p) inUse -= malloc_size(p);
  free(p);
}
void operator delete(void* p, size_t) noexcept { operator delete(p); }

struct Desk {
  Config config;
  InputState state = {};
  Health health;
  SystemHealth system;

  /// fresh = just switched on, good = everything tried, faults = several parts broken, panel = the main board is dead.
  Desk(const std::string& scene) {
    config.defaults(Layout::Platform);
    config.assignModules(1 << 0 | 1 << 4);
    state.modules = 1 << 0 | 1 << 4, state.expander = state.desk = state.lampSupply = state.lampVolts = state.powerBoard = state.searched = true, state.portMv = 20010;
    for (int a : {0x20, 0x28, 0x38, 0x44, 0x45}) health.bus.set(a);
    health.scanned = true;
    for (int m : {0, 4}) state.motors[m].state = MotorState::Running, state.motors[m].temperature = 13216, state.motors[m].reads = 100000;
    for (int i = 0; i < 2; i++) {
      LeverConfig& l = config.levers[i];
      if (scene != "fresh") {
        l.set(CAL_LOW, 6223);
        if (!l.brake) l.set(CAL_NEUTRAL, 8192);
        l.set(CAL_HIGH, 10161);
      }
      state.status[i] = scene == "fresh" ? LeverStatus::NotCalibrated : LeverStatus::Ok, state.raw[i] = 8192, state.axes[i] = OUT_CENTER;
      LeverWatch& w = health.levers[i];
      w.noise = w.quiet = 1, w.reads = 100000, w.high = scene == "fresh" ? 1 : 3582;
    }
    if (scene != "fresh") health.buttons.worked = ~0ull, health.knobs.worked = 63;
    health.port.status[0] = 1, health.port.policy = 0x18, health.port.profiles = 2;
    for (int i = 0; i < 4; i++) health.port.request[i] = (300u << 10) >> 8 * i, health.port.second[i] = (400u << 10) >> 8 * i;
    health.loop.rate = 1000, health.loop.average = 420, health.loop.longest = 730, health.loop.worst = 940;
    system.loop.rate = 610, system.loop.average = 1600, system.loop.longest = 41000, system.loop.worst = 180000;
    system.freeMemory = 82000, system.memory = 418260, system.restart = Restart::PowerOn;
    if (scene == "faults") {
      state.motors[4] = {}, state.motors[4].fault = MotorFault::Silent, state.status[1] = LeverStatus::NoSensor;
      state.motors[0].state = MotorState::Resting, state.motors[0].fault = MotorFault::SensorBroken, state.motors[0].temperature = 20;
      health.bus.answers[0x45 >> 3] &= ~(1 << (0x45 & 7));
      health.buttons.stuck = 1ull << DOORS_LEFT, health.buttons.worked = ~(1ull << CRUISE), health.knobs.worked = 63 & ~(1u << KNOB_MENU_B);
      state.lampShort = true;
      system.restart = Restart::Brownout;
    }
    if (scene == "panel") {
      config.defaults(), state.desk = state.expander = state.lampSupply = false, state.modules = 0, state.portMv = 0;
      for (int i = 0; i < 3; i++) state.status[i] = LeverStatus::Ok, health.levers[i].high = 0, health.levers[i].quiet = 40;
      health.buttons = {};
    }
  }
};

int main(int argc, char** argv) {
  if (argc < 6) return 1;  // scene, part, language, tab, lamp
  Desk d(argv[1]);
  const std::string part = argv[2];
  d.config.language = atoi(argv[3]) ? Language::English : Language::Polish;
  d.health.lamp = atoi(argv[5]);
  WifiView wifi;
  wifi.possible = true;
  wifi.found = {{"Warsztat", -45, false}, {"DragonBridge_Lab", -68, false}, {"Gosc", -84, true}};
  if (std::string(argv[1]) == "faults") {
    wifi.failed = "Warsztat";
    wifi.problem = WifiProblem::WrongPassword;
  }
  const PageInfo info = {"Pico 2 W", "3.3.0", true, wifi, 1, atoi(argv[4]), 0};
  const Page page(d.config, d.config, d.state, info);
  if (part == "changed" && argc == 7) {
    const std::string form = std::string("&") + argv[6];
    const auto arg = [&](const char* name) {
      const std::string start = std::string("&") + name + "=";
      const size_t at = form.find(start);
      return at == std::string::npos ? "" : form.substr(at + start.size(), form.find('&', at + 1) - at - start.size());
    };
    fputs(page.changed(arg).c_str(), stdout);
    return 0;
  }
  if (part == "password" && argc == 7) {
    fputs(Page::passwordField(strstr(argv[6], "needed=1"), strstr(argv[6], "show=1")).c_str(), stdout);
    return 0;
  }
  const auto make = [&] { return part == "diagnosis" ? page.diagnosis(d.health, d.system) : part == "live" ? page.live() : page.all(false); };
  if (argc == 7) {
    inUse = peak = calls = 0;
    const size_t bytes = make().size(), most = peak, allocations = calls;
    const auto start = std::chrono::steady_clock::now();
    for (int i = 0; i < 1000; i++) make();
    const double us = std::chrono::duration<double, std::micro>(std::chrono::steady_clock::now() - start).count() / 1000;
    printf("%-10s %-8s %6zu bytes, %6zu bytes of memory at most, %5zu allocations, %5.0f us on this PC\n", part.c_str(), argv[1], bytes, most, allocations, us);
    return 0;
  }
  if (part == "all") fputs(HEAD, stdout);
  fputs(make().c_str(), stdout);
}
