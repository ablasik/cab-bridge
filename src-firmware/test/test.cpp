// Runs on the PC: pnpm test:firmware
#undef NDEBUG
#include <cassert>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <initializer_list>
#include <iterator>
#include <regex>
#include <string>
#include <vector>
#include "../firmware/config.h"
#include "../firmware/diagnosis.h"
#include "../firmware/page.h"
#include "../firmware/picture.h"
#include "../firmware/protocol.h"
#include "../firmware/settings.h"
#include "../firmware/telemetry.h"

static LeverConfig lever(Source s, int low, int neutral, int high) {
  LeverConfig c;
  c.reset(s);
  c.set(CAL_LOW, low);
  c.set(CAL_NEUTRAL, neutral);
  c.set(CAL_HIGH, high);
  return c;
}

static void checkEnds(const LeverConfig& c) {
  assert(c.position(c.low) == 0);
  assert(c.position(c.neutral) == OUT_CENTER);
  assert(c.position(c.high) == OUT_MAX);
}

/// Position must never step back while the raw value walks from low to high.
static void checkMonotonic(const LeverConfig& c) {
  const int span = rawDelta(c.source, c.low, c.high), dir = span < 0 ? -1 : 1;
  int last = 0;
  for (int i = 0; i <= abs(span); i++) {
    const int raw = (c.low + dir * i) & (rawRange(c.source) - 1);
    const int p = c.position(raw);
    assert(p >= last && p <= OUT_MAX);
    last = p;
  }
  assert(last == OUT_MAX);
}

static bool has(const std::string& text, const char* part) { return text.find(part) != std::string::npos; }

static void checkPage() {
  Config saved;
  saved.defaults(Layout::Platform);
  strcpy(saved.pass, "secret-word"), strcpy(saved.key, "desk-key");
  saved.levers[0].set(CAL_LOW, 100), saved.levers[0].set(CAL_NEUTRAL, 500), saved.levers[0].set(CAL_HIGH, 900);
  InputState s = {};
  s.modules = 1, s.buttons = 1ull << 63, s.status[0] = LeverStatus::Ok;
  WifiView wifi;
  wifi.possible = true;
  wifi.problem = WifiProblem::WrongPassword, wifi.failed = "\"><script>&";
  wifi.found = tidy({{"far", -80, false}, {"", -30, false}, {"far", -90, false}, {wifi.failed, -50, false}, {"cafe", -60, true}});
  assert(wifi.found.size() == 3 && wifi.found[0].name == wifi.failed && wifi.found[2].rssi == -80);
  assert(WifiNetwork::bars(-50) == 4 && WifiNetwork::bars(-90) == 1);
  const PageInfo info = {"Pico 2 W", "1", false, wifi, 7, 0, 0};

  const std::string page = Page(saved, saved, s, info).all(false);
  assert(has(page, "value=\"&quot;&gt;&lt;script&gt;&amp;\"") && !has(page, "<script>") && !has(page, "secret-word"));
  assert(has(page, "name=\"revision\" id=\"revision\" value=\"7\"") && !has(page, "class=\"dirty\""));
  // The levers in use and one more, only with the sensors of this wiring.
  assert(has(page, "name=\"source1\"") && !has(page, "name=\"source2\"") && !has(page, "GP26"));
  // The network with the wrong password is open for another try. A connection hides the list.
  assert(has(page, "Złe hasło do sieci") && has(page, "<details name=\"network\" open>"));
  PageInfo online = info;
  online.wifi.problem = WifiProblem::None, online.wifi.connected = true, online.wifi.name = "cafe", online.wifi.address = "192.168.1.23";
  assert(!has(Page(saved, saved, s, online).wifi(false), "<details") && has(Page(saved, saved, s, online).wifi(true), "<details") && has(Page(saved, saved, s, online).wifi(false), "192.168.1.23"));
  assert(has(Page(saved, saved, s, online).wifi(false), "desk-key") && !has(page, "desk-key"));  // only with a home network it is needed
  // Nothing in the page itself may be swapped to another place.
  assert(!has(page, "hx-swap-oob"));

  // A draft with another sensor: the typed password stays in the browser, the lever cannot be calibrated yet.
  Config draft = saved;
  draft.levers[0].reset(fromModule(1)), draft.language = Language::English;
  const std::string changed = Page(draft, saved, s, info).all(true, true);
  assert(has(changed, "class=\"dirty\"") && has(changed, "hx-preserve") && has(changed, "Save the change first") && has(changed, "lang=\"en\""));
  assert(!has(changed, "\"point\":\"low\"") && has(page, "\"point\":\"low\"") && has(page, "Najpierw") == false);

  const std::string live = Page(saved, saved, s, info).live();
  assert(has(live, "id=\"value0\" hx-swap-oob") && !has(live, "value1") && has(live, "<span class=\"on\">63"));

  // Every sentence the page can show has a translation.
  const std::regex text("\"([A-Z][a-zA-Z0-9]+[^\"<>=\\\\]*)\"");
  for (const char* file : {"page.h", "web.cpp", "config.h", "diagnosis.h", "haptic_text.h"}) {
    std::ifstream in(std::string("src-firmware/firmware/") + file);
    const std::string source((std::istreambuf_iterator<char>(in)), {});
    assert(!source.empty());
    for (std::sregex_iterator i(source.begin(), source.end(), text), end; i != end; ++i) {
      const std::string found = (*i)[1];
      bool technical = false;
      for (const char* t : {"Polski", "English", "OK", "Wi-Fi", "Cache-Control", "HX-", "X-DragonBridge", "Use the configurator page", "SW", "GP", "U1, ", "U3, ", "J4, ", "SDA", "SCL", "ETCS"}) technical |= found.rfind(t, 0) == 0;
      if (!technical && !Texts::polish(found.c_str())) printf("%s: no translation of \"%s\"\n", file, found.c_str()), assert(false);
    }
  }
}

/// The display as the panel sees it: areas are written into it one after the other.
struct Panel {
  static constexpr int W = 480, H = 320;
  static constexpr double BITS_PER_MS = 15000;
  std::vector<uint16_t> pixels = std::vector<uint16_t>(W * H), shown = std::vector<uint16_t>(W * H, 1);
  std::vector<uint16_t> part = std::vector<uint16_t>(ChangedTiles<W, H>::BUFFER);
  ChangedTiles<W, H> tiles;
  int areas = 0;  // of the last picture

  void fill(int x, int y, int w, int h, uint16_t color) {
    for (int i = 0; i < w * h; i++) pixels[(y + i / w) * W + x + i % w] = color;
  }

  /// Sends the picture, checks that the panel shows it, and returns the milliseconds this takes: 11 bytes to set the window
  /// and 16 bits for each pixel.
  double send() {
    tiles.scan(pixels.data());
    Area a;
    double bits = 0;
    areas = 0;
    while (tiles.next(pixels.data(), a, part.data())) {
      assert(a.w > 0 && a.h > 0 && a.x >= 0 && a.y >= 0 && a.x + a.w <= W && a.y + a.h <= H && a.w * a.h <= tiles.BUFFER);
      for (int i = 0; i < a.w * a.h; i++) shown[(a.y + i / a.w) * W + a.x + i % a.w] = part[i];
      areas++;
      bits += 11 * 8 + 16 * a.w * a.h;
    }
    assert(shown == pixels);
    return bits / BITS_PER_MS;
  }
};

static void checkPicture() {
  Panel panel;
  const double whole = panel.send();  // black, but nobody knows what the panel shows after the start
  assert(whole > 163 && whole < 166 && panel.send() == 0);

  // One pixel anywhere, also in the corners, is seen and costs one tile.
  for (int at : {0, 479, 480 * 319, 480 * 320 - 1, 480 * 100 + 241}) {
    panel.pixels[at] ^= 0x0101;
    const double one = panel.send();
    assert(one > 0 && one < 0.2);
  }
  srand(1);
  for (int round = 0; round < 200; round++) {
    for (int i = rand() % 6; i >= 0; i--) {
      const int x = rand() % 480, y = rand() % 320;
      panel.fill(x, y, 1 + rand() % (480 - x), 1 + rand() % (320 - y), rand());
    }
    panel.send();
  }

  // The picture is cleared while tiles are still waiting, and drawn again as it was: nothing stays black on the panel.
  panel.fill(0, 0, 480, 320, 7);
  panel.tiles.scan(panel.pixels.data());
  const std::vector<uint16_t> before = panel.pixels;
  panel.fill(0, 0, 480, 320, 0);
  for (Area a; panel.tiles.next(panel.pixels.data(), a, panel.part.data());) {
    for (int i = 0; i < a.w * a.h; i++) panel.shown[(a.y + i / a.w) * 480 + a.x + i % a.w] = panel.part[i];
  }
  panel.pixels = before;
  panel.send();

  // The drive page as display.cpp lays it out: per gauge eight digits of 24 x 32 pixels at the right, and the end of a bar.
  auto drive = [&panel](int digits, int bar, uint16_t color) {
    for (int g = 0; g < Telemetry::GAUGES; g++) {
      const int y = 34 + g * 50;
      panel.fill(470 - digits * 24, y + 8, digits * 24, 32, color);
      panel.fill(200, y + 42, bar, 5, color);
    }
    return panel.send();
  };
  const double usual = drive(2, 10, 1);
  assert(panel.areas <= 6);  // the loop of the firmware runs once for each
  const double all = drive(8, 270, 2);
  printf("drive page at 15 MHz: %.1f ms when two digits of every gauge change, %.1f ms when all of them do, %.0f ms for a whole new picture\n", usual, all, whole);
  assert(usual < 12 && all < 40);  // the page is drawn every 33 ms, so only a change of everything takes a little longer
}

/// A finished desk with one lever on each side, everything used once.
struct Desk {
  Config config;
  InputState state = {};
  Health health;
  SystemHealth system;

  Desk() {
    config.defaults(Layout::Platform);
    config.assignModules(1 << 0 | 1 << 4);
    config.language = Language::English;
    state.modules = 1 << 0 | 1 << 4, state.expander = state.desk = state.lampSupply = state.powerBoard = true, state.portMv = 20010;
    for (int a : {0x20, 0x50, 0x36, 0x27, 0x28}) health.bus[0].set(a);
    for (int a : {0x20, 0x50}) health.bus[1].set(a);
    health.scanned = true, health.sensors = state.modules;
    for (int i = 0; i < 2; i++) {
      LeverConfig& l = config.levers[i];
      l.set(CAL_LOW, 100), l.set(CAL_NEUTRAL, 500), l.set(CAL_HIGH, 900);
      state.status[i] = LeverStatus::Ok, state.agc[i] = 64;
      health.levers[i].high = 900, health.levers[i].noise = health.levers[i].quiet = 1, health.levers[i].reads = 100000, health.levers[i].magnet = 0x20;
    }
    health.buttons.worked = ~0ull, health.knobs.worked = 63;
    health.port.status[0] = 1, health.port.policy = 0x18, health.port.profiles = 2;
    for (int i = 0; i < 4; i++) health.port.request[i] = (300u << 10) >> 8 * i, health.port.second[i] = (400u << 10) >> 8 * i;
    health.loop.rate = 1000, system.loop.rate = 500, system.freeMemory = 90000, system.memory = 425000, system.restart = Restart::PowerOn;
  }

  Diagnosis look() const { return Diagnosis(config, state, health, system); }
  /// The only fault or warning, with its text and what to do.
  Check only(Verdict verdict) const {
    const Diagnosis d = look();
    const bool one = d.count(Verdict::Bad) + d.count(Verdict::Warn) == 1 && d.count(verdict) == 1;
    for (const Check& c : d.checks) {
      if (!one && (c.verdict == Verdict::Bad || c.verdict == Verdict::Warn)) printf("%s, %s: %s\n", c.name.c_str(), c.value.c_str(), c.text);
    }
    assert(one);
    for (const Check& c : d.checks) {
      if (c.verdict == verdict) return c;
    }
    abort();
  }
};

static void remove(BusScan& bus, int address) { bus.answers[address >> 3] &= ~(1 << (address & 7)); }

static void checkDiagnosis() {
  // Everything is good but what the desk cannot see: the display and the 12 V.
  const Desk good;
  const Diagnosis fine = good.look();
  assert(!fine.count(Verdict::Bad) && !fine.count(Verdict::Warn) && fine.count(Verdict::Try) == 2);

  // One fault each, and only that one is named.
  auto fault = [](Verdict verdict, const char* name, const char* value, const char* fix, auto breakIt) {
    Desk d;
    breakIt(d);
    const Check c = d.only(verdict);
    assert(has(c.name, name) && has(c.value, value) && has(c.fix, fix));
  };
  fault(Verdict::Bad, "Main board", "0x27", "U1, R13 and R14", [](Desk& d) { remove(d.health.bus[0], 0x27); });
  fault(Verdict::Bad, "Right side, module 1", "0x20", "solder joints of U1", [](Desk& d) { remove(d.health.bus[1], 0x20); });
  fault(Verdict::Bad, "Right side, module 1", "0x20", "ribbon", [](Desk& d) { d.health.bus[1] = {}; });
  fault(Verdict::Warn, "Left side, module 1", "0x50", "U3", [](Desk& d) { remove(d.health.bus[0], 0x50); });
  fault(Verdict::Warn, "Right side, module 2", "0x21", "Restart", [](Desk& d) { d.health.bus[1].set(0x21); });
  // Nothing saved yet: the settings come from the modules that answered, here only the left one.
  fault(Verdict::Warn, "Right side, module 1", "0x20", "ribbon", [](Desk& d) {
    d.config.defaults(Layout::Platform), d.config.assignModules(1 << 0), d.config.language = Language::English;
    d.config.levers[0].points = 7, d.config.levers[0].high = 900;
    d.state.modules = d.health.sensors = 1 << 0, d.health.bus[1] = {};
  });
  // In the settings, but silent at the start: the firmware asks again, so it works as soon as it answers.
  fault(Verdict::Warn, "Right side, module 1", "0x20", "loose", [](Desk& d) { d.state.modules = 1 << 0; });
  fault(Verdict::Warn, "Right ribbon", "0x54", "U3", [](Desk& d) { d.health.bus[1].set(0x54); });
  fault(Verdict::Warn, "Right ribbon", "0x26", "address pins", [](Desk& d) { d.health.bus[1].set(0x26); });
  // A line at 0 V makes every address answer: only the line is named, not the boards behind it.
  fault(Verdict::Bad, "Right ribbon", "SDA, GP6", "one board", [](Desk& d) { memset(d.health.bus[1].answers, 0xFF, 16), d.health.bus[1].sdaLow = true; });
  fault(Verdict::Bad, "Left ribbon", "SCL, GP21", "power cable off J4", [](Desk& d) { d.health.bus[0].sclLow = true; });

  fault(Verdict::Bad, "Power board", "23.00 V", "Unplug the desk now", [](Desk& d) { d.state.portMv = 23000; });
  fault(Verdict::Bad, "Power board", "0.00 V", "fuse F1", [](Desk& d) { remove(d.health.bus[0], 0x28), d.state.portMv = 0, d.health.port = {}; });
  // Only the Pico has power: the controller answers from its 3.3 V, but nothing is attached.
  fault(Verdict::Bad, "Power board", "0.00 V", "Plug the charger", [](Desk& d) { d.state.portMv = 0, d.health.port.status[0] = 0, d.health.port.policy = 0; });
  fault(Verdict::Bad, "Power board", "20.01 V", "wires 7 and 8", [](Desk& d) { remove(d.health.bus[0], 0x28), d.health.port = {}; });
  fault(Verdict::Bad, "Power board", "", "check U1", [](Desk& d) { d.health.port.profiles = 3; });
  fault(Verdict::Bad, "Power board", "", "R3 and R4", [](Desk& d) { d.state.portMv = 100; });
  fault(Verdict::Bad, "Power board", "9.00 V", "C15", [](Desk& d) { d.state.portMv = 9000; });
  fault(Verdict::Warn, "Power board", "5.00 V", "60 W", [](Desk& d) { d.state.portMv = 5000, d.health.port.policy = 0, d.state.lampSupply = false; });

  fault(Verdict::Bad, "Lever 2", "Right side, module 1", "J5", [](Desk& d) { d.state.status[1] = LeverStatus::NoSensor; });
  fault(Verdict::Bad, "Lever 1", "", "magnet cap", [](Desk& d) { d.state.status[0] = LeverStatus::NoMagnet; });
  fault(Verdict::Warn, "Lever 1", "", "sits flat", [](Desk& d) { d.health.levers[0].magnet = 0x28; });
  fault(Verdict::Warn, "Lever 1", "", "across its diameter", [](Desk& d) { d.health.levers[0].magnet = 0x30; });
  fault(Verdict::Warn, "Lever 1", "gain 120", "distance", [](Desk& d) { d.state.agc[0] = 120; });
  fault(Verdict::Warn, "Lever 1", "noise 9", "C1 and C2", [](Desk& d) { d.health.levers[0].quiet = 9; });
  fault(Verdict::Warn, "Lever 1", "", "loose", [](Desk& d) { d.health.levers[0].lost = 200; });

  fault(Verdict::Bad, "Doors left", "SW6, GP18", "solder bridge", [](Desk& d) { d.health.buttons.stuck = 1ull << DOORS_LEFT; });
  fault(Verdict::Bad, "Menu knob, turn", "GP22", "knob board", [](Desk& d) { d.health.knobs.worked &= ~(1ull << KNOB_MENU_B); });
  fault(Verdict::Warn, "Core of the controls", "700/s", "Repair", [](Desk& d) { d.health.loop.rate = 700; });
  fault(Verdict::Warn, "Free memory", "39 / 415 KB", "Restart", [](Desk& d) { d.system.freeMemory = 40000; });
  fault(Verdict::Bad, "Last start", "", "Note", [](Desk& d) { d.system.restart = Restart::Watchdog; });

  // Several modules on a side make the rounds longer, that is no fault.
  Desk wide;
  wide.state.modules |= 1 << 1, wide.health.sensors |= 1 << 1, wide.health.bus[0].set(0x21), wide.health.bus[0].set(0x51), wide.health.loop.rate = 300;
  assert(!wide.look().count(Verdict::Bad) && !wide.look().count(Verdict::Warn));
  wide.health.loop.rate = 150;
  assert(has(wide.only(Verdict::Warn).name, "Core of the controls"));

  // A dead module is one fault: its lever only points to it.
  Desk dead;
  dead.health.bus[1] = {}, dead.state.status[1] = LeverStatus::NoSensor;
  assert(has(dead.only(Verdict::Bad).name, "Right side, module 1"));

  // The same on a ribbon that hangs, although the status of the lever is still the old one.
  Desk hangs;
  hangs.health.bus[1].sdaLow = true;
  for (const Check& c : hangs.look().checks) assert(c.name != "Lever 2" || c.verdict == Verdict::Try);

  // The contacts of a module that came back late are on the page, those of a silent one are not.
  Desk late;
  const auto contacts = [&late] {
    int n = 0;
    for (const Check& c : late.look().checks) n += c.part == Part::Buttons && has(c.name, "Right side, module 1");
    return n;
  };
  late.state.modules = 1 << 0, late.health.buttons.worked = 0;
  assert(contacts() == 3);
  late.health.bus[1] = {};
  assert(contacts() == 0);

  // A fresh desk: nothing is wrong before something was tried, and every button and knob waits.
  Desk fresh;
  fresh.health.buttons = {}, fresh.health.knobs = {};
  for (LeverWatch& w : fresh.health.levers) w.high = 0;
  assert(!fresh.look().count(Verdict::Bad) && !fresh.look().count(Verdict::Warn) && fresh.look().count(Verdict::Try) == 2 + 2 + 12 + 3 + 3 + 4);

  // Without its expander a new desk starts as a button panel. The page has to say so.
  Desk panel;
  panel.config.defaults(), panel.config.language = Language::English, panel.state.desk = false, panel.state.status[1] = panel.state.status[2] = LeverStatus::Ok;
  const Diagnosis small = panel.look();
  assert(has(small.checks[0].fix, "Only for a modular desk") && small.checks[0].verdict == Verdict::Try);

  // With a short circuit on the bus the expander is not to blame, and the power board is on that bus as well.
  panel.health.bus[0].sdaLow = true;
  const Diagnosis shorted = panel.look();
  assert(has(shorted.checks[0].fix, "line at 0 V first") && has(shorted.checks[1].name, "left ribbon") && has(shorted.checks[1].fix, "power cable off J4"));

  // The pins on the page are those of the pin table.
  for (unsigned i = 0; i < sizeof(PlatformPins::BUTTONS); i++) {
    for (const DeskButton& b : PANEL) assert(b.bit != DESK_BUTTONS[i] || has(b.place, (", GP" + std::to_string(PlatformPins::BUTTONS[i])).c_str()));
  }
  for (int i = 0; i < 4; i++) {
    for (const DeskButton& b : PANEL) assert(1ull << b.bit != panelButtons(1 << i) || has(b.place, ("GPA" + std::to_string(i)).c_str()));
  }

  // Noise is the quietest second, so a hand on the lever does no harm. The way goes across 4095/0.
  LeverWatch watch;
  uint32_t ms = 0;
  for (; ms < 1500; ms++) watch.add(Source::Angle, (4000 + ms / 4) & 4095, ms);
  assert(watch.quiet > 200 && watch.high - watch.low == 374);
  for (; ms < 4500; ms++) watch.add(Source::Angle, 278 + ms % 2, ms);
  assert(watch.quiet == 1 && watch.noise == 1);

  // A contact counts once it closed and opened. Ten seconds without a break is too long, letting go ends that.
  PressWatch press;
  for (ms = 0; ms < 9000; ms++) press.update(0b11, ms);
  assert(!press.worked && !press.stuck);
  for (; ms < 21000; ms++) press.update(0b10, ms);
  assert(press.worked == 1 && press.stuck == 2);
  press.update(0, ms);
  assert(press.worked == 3 && !press.stuck);

  LoopWatch loop;
  for (ms = 1; ms <= 1000; ms++) loop.add(ms == 500 ? 900 : 100, ms);
  assert(loop.rate == 1000 && loop.average == 100 && loop.longest == 900);
  for (; ms <= 2000; ms++) loop.add(100, ms);
  assert(loop.longest == 100 && loop.worst == 900);

  // The page: faults on top, one lamp button per button, and the lit one switches off.
  Desk page;
  page.health.lamp = HORN_1, page.health.buttons.stuck = 1ull << DOORS_LEFT;
  WifiView wifi;
  const PageInfo info = {"Pico 2 W", "1", false, wifi, 7, 4, 0};
  const std::string html = Page(page.config, page.config, page.state, info).diagnosis(page.health, page.system);
  assert(has(html, "Repair first") && html.find("SW6, GP18") < html.find("Main board") && has(html, "{\"only\":3}") && !has(html, "{\"only\":8}") && has(html, "aria-pressed=\"true\""));
  page.config.language = Language::Polish;
  const std::string polish = Page(page.config, page.config, page.state, info).diagnosis(page.health, page.system);
  for (const char* english : {"Works", "Answers", "faults", "noise", "travel", "Lamp<", "module"}) assert(!has(polish, english));
}

static void checkDoor() {
  const auto ip = [](uint32_t a, uint32_t b, uint32_t c, uint32_t d) { return a | b << 8 | c << 16 | d << 24; };
  const uint32_t usb = ip(192, 168, 7, 1), home = ip(192, 168, 1, 23);
  assert(ownNetwork(usb, usb, ip(192, 168, 7, 2), home) && ownNetwork(usb, usb, ip(192, 168, 7, 2), 0));
  assert(!ownNetwork(usb, home, ip(192, 168, 1, 5), home));   // over the home network
  assert(!ownNetwork(usb, usb, ip(192, 168, 1, 5), home));    // the same, sent to the address on the cable
  assert(!ownNetwork(usb, usb, ip(192, 168, 7, 5), ip(192, 168, 7, 40)));  // a home network with the same numbers

  assert(sameKey("abc", "abc") && !sameKey("abc", "abd") && !sameKey("abc", "ab") && !sameKey("abc", "abcd") && !sameKey("", ""));

  using Is = StreamDoor::Is;
  const auto say = [](const char* line, const char* key) {
    StreamDoor door;
    for (; *line; line++) door.feed(*line, key);
    return door.is();
  };
  char right[40];
  finishLine(right, sizeof(right), snprintf(right, sizeof(right), "$W,abcdefghjkmn"));
  assert(say(right, "abcdefghjkmn") == Is::Open && say(right, "abcdefghjkmm") == Is::Refused && say(right, "") == Is::Refused);
  assert(say("$W,abcdefghjkmn\n", "abcdefghjkmn") == Is::Refused && say("$W,abc", "abcdefghjkmn") == Is::Waiting);
  finishLine(right, sizeof(right), snprintf(right, sizeof(right), "$W,"));
  assert(say(right, "") == Is::Refused);  // no password yet: nobody gets in
  assert(say("GET / HTTP/1.1\r\n", "abcdefghjkmn") == Is::Refused);
  assert(say("a line without an end that is longer than any password", "abcdefghjkmn") == Is::Refused);
}

int main() {
  checkDoor();
  checkPicture();
  checkPage();
  checkDiagnosis();
  // Potentiometer both ways, magnet falling towards throttle, magnet across 4095/0.
  for (const LeverConfig& c : {lever(Source::PotGp26, 1000, 7000, 15000), lever(Source::PotGp26, 15000, 7000, 1000),
                               lever(Source::Angle, 2500, 2045, 1590), lever(Source::Angle, 300, 3940, 3485)}) {
    checkEnds(c);
    checkMonotonic(c);
  }

  // The neutral zone is as wide as set: zero power at its edge, the first power right after it.
  LeverConfig wide = lever(Source::Angle, 2500, 2045, 1590);
  for (int zone : {0, 15, 62, MAX_ZONE}) {
    wide.zone = zone;
    const int edge = 910 * zone / 1000;
    assert(wide.position(2045 - edge) == OUT_CENTER && wide.position(2045 + edge) == OUT_CENTER);
    assert(wide.position(2045 - edge - 1) > OUT_CENTER && wide.position(2045 + edge + 1) < OUT_CENTER);
    checkEnds(wide);
    checkMonotonic(wide);
  }
  // Wider than the way to one end: the zone shrinks, neutral stays neutral.
  LeverConfig close = lever(Source::Angle, 2500, 2430, 1590);
  close.zone = MAX_ZONE;
  checkEnds(close);
  checkMonotonic(close);
  wide.reset(Source::Angle);
  assert(wide.zone == MAX_ZONE && wide.points == 0);

  // Impuls: upright is off, 40 degrees each way, a ridge at 29.5 on the brake side, then emergency.
  for (int low : {2500, 300}) {
    const int neutral = (low - 455) & 4095, high = (low - 910) & 4095;
    LeverConfig impuls = lever(Source::Angle, low, neutral, high);
    impuls.zone = 70;
    assert(!impuls.atEmergency(low, false));
    impuls.emergency = 145;
    checkEnds(impuls);
    checkMonotonic(impuls);
    auto at = [&](double degrees) { return (int)(neutral + degrees * 4096 / 360 + 4096.5) & 4095; };
    assert(impuls.position(at(5.5)) == OUT_CENTER && impuls.position(at(-5.5)) == OUT_CENTER);
    assert(impuls.position(at(27.9)) == 0 && impuls.position(at(27)) > 0);  // full service before the ridge stops the lever
    assert(!impuls.atEmergency(at(30.5), false) && !impuls.atEmergency(at(32.5), false) && impuls.atEmergency(at(33.6), false) && impuls.atEmergency(at(40), false));
    assert(impuls.atEmergency(at(33), true) && !impuls.atEmergency(at(32.4), true));
    LeverFilter pushed;
    for (int i = 0; i < 200; i++) pushed.update(impuls, at(39));
    assert(pushed.emergency && pushed.out == 0);
    for (int i = 0; i < 200; i++) pushed.update(impuls, at(20));
    assert(!pushed.emergency && pushed.out > 0);
    impuls.reset(Source::Angle);
    assert(impuls.emergency == 145 && !impuls.atEmergency(at(40), true));
  }

  // The desk itself: stops at 40.3 degrees, the ridge holds the lever from 28.9 on, its crest is at 33.8.
  LeverConfig desk = lever(Source::Angle, 3000, 3000 - 459, 3000 - 917);
  desk.zone = 70, desk.emergency = 145;
  auto brakeAt = [&](double degrees) { return (int)(3000 - 459 + degrees * 4096 / 360 + 0.5); };
  assert(desk.position(brakeAt(28.5)) == 0 && !desk.atEmergency(brakeAt(33.0), false) && desk.atEmergency(brakeAt(33.5), false));

  // Past the stops it stays at the ends, also across the wrap.
  assert(lever(Source::Angle, 300, 3940, 3485).position(340) == 0);
  assert(lever(Source::Angle, 300, 3940, 3485).position(3440) == OUT_MAX);

  // No calibration, or both ends at one place: neutral, never throttle.
  LeverConfig none;
  none.reset(Source::Angle);
  assert(none.position(1234) == OUT_CENTER);
  assert(lever(Source::Angle, 100, 100, 100).position(100) == OUT_CENTER);
  none.reset(Source::PotGp26);
  assert(none.position(0) == 0 && none.position(16383) == OUT_MAX);

  // The filter settles on the target through the wrap and ignores one count of noise.
  const LeverConfig wrap = lever(Source::Angle, 300, 3940, 3485);
  LeverFilter f;
  f.update(wrap, 100);
  for (int i = 0; i < 200; i++) f.update(wrap, 4000);
  assert(abs(rawDelta(Source::Angle, f.raw(Source::Angle), 4000)) <= 1);
  LeverFilter still;
  const LeverConfig pot = lever(Source::PotGp26, 0, 8000, 16383);
  still.update(pot, 12000);
  const int rest = still.out;
  for (int i = 0; i < 100; i++) assert(still.update(pot, 12000 + i % 2) == rest);

  // A magnet resting between two steps keeps one output, also at 4095/0, and still follows a move.
  for (int low : {3700, 4095}) {
    LeverFilter between;
    const int first = between.update(wrap, low);
    for (int i = 0; i < 1000; i++) assert(between.update(wrap, (low + i % 2) & 4095) == first);
    for (int i = 0; i < 200; i++) between.update(wrap, (low - 3) & 4095);
    assert(between.out != first);
  }

  // A lost sensor takes the power away, and gives it back only after neutral. A brake stays.
  LeverFilter lost;
  auto settle = [&](int raw) {
    for (int i = 0; i < 200; i++) lost.update(wrap, raw);
    return lost.out;
  };
  assert(settle(3485) == OUT_MAX);
  lost.lose(wrap);
  assert(lost.out == OUT_CENTER && settle(3485) == OUT_CENTER);
  assert(settle(3940) == OUT_CENTER && settle(3485) == OUT_MAX);
  assert(settle(300) == 0);
  lost.lose(wrap);
  assert(lost.out == 0 && settle(300) == 0);

  // Moved to full throttle while the sensor was away: no power on the way back either. Half way is not enough.
  assert(settle(3940) == OUT_CENTER);
  lost.lose(wrap);
  assert(settle(3485) == OUT_CENTER && settle(3700) == OUT_CENTER && settle(3940) == OUT_CENTER && settle(3485) == OUT_MAX);
  // The calibration ends at full throttle.
  LeverConfig fresh;
  fresh.reset(Source::Angle);
  LeverFilter storing;
  storing.update(fresh, 3485);
  fresh.set(CAL_LOW, 300), fresh.set(CAL_NEUTRAL, 3940), fresh.set(CAL_HIGH, 3485);
  for (int i = 0; i < 200; i++) assert(storing.update(fresh, 3485) == OUT_CENTER);
  for (int i = 0; i < 200; i++) storing.update(fresh, 3940);
  for (int i = 0; i < 200; i++) storing.update(fresh, 3485);
  assert(storing.out == OUT_MAX);
  // Without a neutral point there is no safe position, so the lever is not reported at all.
  LeverConfig ends = wrap;
  ends.points = CAL_LOW | CAL_HIGH;
  LeverFilter single;
  assert(!single.known);
  single.update(ends, 3485);
  assert(single.known);
  single.lose(ends);
  assert(!single.known);

  settle(300);
  // A brake has two ends and no neutral: a lost sensor must not release it, also right after a change of type.
  LeverConfig brake = wrap;
  brake.setBrake(true);
  assert(brake.points == 0 && brake.feel == 0);
  LeverConfig motor = wrap;
  motor.feel = 1;
  motor.setBrake(true);
  assert(motor.feel == 10);
  brake.set(CAL_LOW, 300);
  brake.set(CAL_HIGH, 3485);
  checkMonotonic(brake);
  assert(settle(3485) == OUT_MAX);
  lost.lose(wrap);
  assert(settle(3485) == OUT_CENTER);  // still held as a drive lever
  for (int i = 0; i < 200; i++) lost.update(brake, 3485);
  assert(lost.out == OUT_MAX);
  lost.lose(brake);
  assert(lost.out == OUT_MAX && lost.update(brake, 3485) == OUT_MAX);

  // Sweep: ends found in any order across the wrap; hardly moved means no change.
  LeverConfig swept;
  swept.reset(Source::Angle);
  LeverSweep sweep;
  sweep.begin(4000);
  for (int raw : {4090, 100, 300, 50, 3900, 3485, 3700}) sweep.update(Source::Angle, raw);
  assert(sweep.finish(swept) && swept.low == 300 && swept.high == 3485);
  // A calibrated lever keeps its direction and its neutral point, whatever way it is mounted.
  LeverConfig turned = lever(Source::PotGp26, 15000, 7000, 1000);
  sweep.begin(8000);
  for (int raw : {900, 15100, 8000}) sweep.update(Source::PotGp26, raw);
  assert(sweep.finish(turned) && turned.low == 15100 && turned.high == 900 && turned.points == 7 && turned.position(7000) == OUT_CENTER);
  turned.neutral = 15500;
  sweep.begin(8000);
  for (int raw : {900, 15100, 8000}) sweep.update(Source::PotGp26, raw);
  assert(sweep.finish(turned) && turned.points == 5);
  assert(lever(Source::Angle, 100, 100, 150).position(150) == OUT_CENTER);  // noise is no travel
  sweep.begin(500);
  sweep.update(Source::Angle, 510);
  assert(!sweep.finish(swept) && swept.low == 300);

  // Settings survive flash, damage is found, impossible pins are refused.
  Config a, b;
  a.defaults();
  assert(!a.problem());
  strcpy(a.ssid, "depot");
  a.levers[7].set(CAL_NEUTRAL, 0x1234);
  assert(!a.levers[0].brake && a.levers[7].brake);
  uint8_t flash[Settings::SIZE] = {};
  const int used = Settings::write(a, flash);
  assert(used < Settings::SIZE / 2 && Settings::read(b, flash));
  assert(!strcmp(b.ssid, "depot") && b.levers[0].high == 16383 && b.levers[7].neutral == 0x1234 && b.levers[7].points == CAL_NEUTRAL && b.levers[7].brake && !b.levers[0].brake);
  flash[used - 1] ^= 1;
  assert(!Settings::read(b, flash));
  memset(flash, 0xFF, sizeof(flash));
  assert(!Settings::read(b, flash));

  // Written by an older version without the last two lever fields, and by a newer one with an unknown
  // record: what is known stays, the rest is default.
  const uint8_t other[] = {200, 3, 1, 2, 3, Settings::BRIGHTNESS, 1, 55, Settings::LEVER, 8, 6, 7, 1, 2, 3, 4, 5, 6};
  memcpy(flash, Settings::MARK, 4);
  flash[4] = sizeof(other), flash[5] = 0;
  memcpy(flash + Settings::HEADER, other, sizeof(other));
  const uint32_t sum = Settings::checksum(flash + Settings::HEADER - 4, sizeof(other) + 4);
  for (int i = 0; i < 4; i++) flash[6 + i] = sum >> 8 * i;
  memcpy(flash + Settings::HEADER, other, sizeof(other));
  assert(Settings::read(b, flash));
  assert(b.brightness == 55 && b.levers[0].source == fromModule(0) && b.levers[0].high == 0x0605 && b.levers[0].zone == LeverConfig().zone);

  // Every setting comes back, and the numbers of the records never change.
  static_assert(Settings::LAYOUT == 1 && Settings::GAMEPAD == 2 && Settings::BRIGHTNESS == 3 && Settings::LANGUAGE == 4 && Settings::DIRECTION == 5 && Settings::SSID == 6 &&
                    Settings::PASSWORD == 7 && Settings::KEY == 8 && Settings::LEVER == 32,
                "an update must find the settings");
  Config every;
  every.layout = Layout::Platform, every.gamepad = 1, every.brightness = 35, every.language = Language::English, every.direction = fromModule(3);
  strcpy(every.ssid, "depot"), strcpy(every.pass, "12345678"), strcpy(every.key, "abcdefghjkmn");
  for (int i = 0; i < LEVERS; i++) {
    LeverConfig& l = every.levers[i];
    l.source = fromModule(i), l.points = 7 - i % 2, l.low = 1000 + i, l.neutral = 2000 + i, l.high = 3000 + i, l.zone = 20 + i, l.emergency = 100 + i, l.brake = i % 2;
  }
  uint8_t again[Settings::SIZE] = {}, first[Settings::SIZE] = {};
  const int length = Settings::write(every, first, 0x01020304);
  assert(Settings::age(first) == 0x01020304 && Settings::read(b, first));
  assert(Settings::write(b, again, 0x01020304) == length && !memcmp(first, again, length));
  assert(!strcmp(b.key, "abcdefghjkmn") && !strcmp(b.pass, "12345678") && b.gamepad == 1 && b.levers[6].high == 3006 && b.levers[7].brake && b.levers[5].emergency == 105);
  first[11] ^= 1;  // the count decides which copy is newer, so it is protected as well
  assert(!Settings::read(b, first));
  assert(!Config().gamepad);

  // A value from a newer firmware or another wiring costs the calibration, but not the network.
  every.levers[0].zone = MAX_ZONE + 1;
  assert(every.problem());
  every.repair(Layout::Platform);
  assert(!every.problem() && !strcmp(every.ssid, "depot") && !strcmp(every.pass, "12345678") && !strcmp(every.key, "abcdefghjkmn") && every.brightness == 35 && every.language == Language::English && !every.levers[0].points);
  every.levers[0].zone = 0, every.levers[0].emergency = MAX_EMERGENCY + 1;
  assert(every.problem());

  // The longest names and all levers still fit.
  Config full;
  full.defaults(Layout::Platform);
  memset(full.key, 'x', sizeof(full.key) - 1);
  memset(full.ssid, 'x', 32);
  memset(full.pass, 'y', 63);
  assert(Settings::write(full, flash) < Settings::SIZE && Settings::read(b, flash) && strlen(b.pass) == 63);

  a.levers[1].reset(Source::PotGp26);
  assert(a.problem());
  a.levers[1].reset(fromModule(0));
  assert(a.problem());
  a.defaults(Layout::Platform);
  assert(!a.problem() && a.layout == Layout::Platform && a.levers[0].emergency);
  a.levers[1].reset(fromModule(0));  // the module of lever 1
  assert(a.problem());
  a.levers[1].reset(fromModule(MODULES - 1));
  assert(!a.problem());

  a.defaults();
  a.levers[3].reset(Source::Angle);  // the button panel has three levers
  assert(a.problem());

  // One module on the right only, then one on each side: drive lever left, brake right.
  a.defaults(Layout::Platform);
  a.assignModules(1 << 4);
  assert(!a.problem() && a.levers[0].source == fromModule(4) && a.direction == fromModule(4) && a.levers[1].source == Source::Off);
  a.assignModules(0xFF);
  assert(!a.problem() && a.levers[7].source == fromModule(7));
  a.defaults(Layout::Platform);
  assert(a.levers[0].emergency == 145);
  a.assignModules(1 << 0 | 1 << 4);
  assert(!a.problem() && moduleOf(a.levers[0].source) == 0 && moduleOf(a.levers[1].source) == 4 && a.direction == fromModule(0));
  a.levers[1].reset(Source::PotGp28);  // that pin reads the USB-C port
  assert(a.problem());

  assert(crc16("123456789", 9) == 0x29B1);  // the value every description of this CRC gives
  // Same frame as the parser test in src-tauri/src/serial/protocol.rs expects.
  char frame[FRAME_SIZE];
  const int axes[] = {8192, 4096, NO_AXIS};
  const int n = formatFrame(frame, sizeof(frame), axes, 3, 1ull << 59 | 0xFFFF0000u);
  assert(!strcmp(frame, "$A,8192,4096,-1|B,08000000FFFF0000|C,7F72\n") && n == (int)strlen(frame));
  const int widest[] = {16383, 16383, 16383, 16383, 16383, 16383, 16383, 16383, 16383};
  assert(formatFrame(frame, sizeof(frame), widest, 9, ~0ull) < FRAME_SIZE - 1);

  // Module inputs close up over the two pins that cannot be inputs.
  assert(moduleInputs(0x0001) == 1 && moduleInputs(0x0040) == 1 << 6);
  assert(moduleInputs(0x0100) == 1 << 7 && moduleInputs(0x4000) == 1 << 13);
  assert(moduleInputs(0x8080) == 0);

  // Every button of the desk has one pin, one bit and one lamp, and none is the emergency brake.
  static_assert(sizeof(DESK_BUTTONS) == sizeof(PlatformPins::BUTTONS), "a pin for every button");
  uint64_t wired = panelButtons(0xFF);
  assert(wired == 0xFull << 60 && panelButtons(1) == 1ull << SPRING_BRAKE && panelButtons(8) == 1ull << SHUNTING);
  for (uint8_t bit : DESK_BUTTONS) wired |= 1ull << bit;
  assert(__builtin_popcountll(wired) == 12 && !(wired & 1u << EMERGENCY) && ETCS == 11);
  assert(lampOutputs(wired) == 0xFFF0 && lampOutputs(~wired) == 0);
  assert(lampOutputs(1u << DOORS_LEFT) == 0x100 && lampOutputs(1u << DOORS_RIGHT) == 0x8000 && lampOutputs(1u << ACKNOWLEDGE) == 0x400);
  assert(lampOutputs(1ull << SPRING_BRAKE) == 0x10 && lampOutputs(1ull << SHUNTING) == 0x80);

  // Direction has fixed bits on any module, every other contact its own. The lamps go the same way back.
  assert(moduleButtons(0b111, 4, false) == 7ull << 36);  // three buttons on the first module on the right
  assert(moduleButtons(0b000101, 0, true) == 0b101 && moduleButtons(0b000101, 7, true) == 0b101);
  assert(moduleButtons(0b000101, 0, false) == 0b101u << 12 && moduleButtons(0b100000, 7, false) == 1ull << 59);
  assert(moduleOutputs(0b010, 3, true, true) == 0b101 && moduleOutputs(1ull << 59, 7, false, false) == 0b1000000);
  for (int m = 0; m < MODULES; m++) {
    for (int pressed = 0; pressed < 64; pressed++) assert(moduleOutputs(moduleButtons(pressed, m, m == 2), m, m == 2, false) == pressed << 1);
  }
  // The lamp test: first the control module, then the buttons of the modules, and only as many as asked for.
  assert(testLamps(0, 0xFF, 0) == 0 && testLamps(1, 0, -1) == 1ull << SPRING_BRAKE);
  assert(testLamps(24, 0, -1) == (wired & ~7ull) && testLamps(15, 1 << 0 | 1 << 4, 0) == (wired | 7));
  assert(testLamps(18, 1 << 0 | 1 << 4, 0) == (wired | 7 | 7ull << 36));
  for (int n = 0; n <= MAX_LAMPS; n++) assert(__builtin_popcountll(testLamps(n, 0xFF, 2)) == n);
  // Lamps beyond the limit go dark, the highest bits first.
  assert(limitLamps(~0ull) == 0xFFFFFF && limitLamps(0x848) == 0x848);

  // The lamps need two answers that agree: the USB-C controller and the measured voltage.
  assert(vbusFromPin(2564) > 19950 && vbusFromPin(2564) < 20050);
  PortRegisters port;
  assert(!fullPower(port, 20000));  // a silent controller
  auto profile = [&port](int count, int millivolts) {
    port.profiles = count;
    for (int i = 0; i < 4; i++) port.second[i] = ((uint32_t)(millivolts / 50) << 10 | 300) >> 8 * i;
  };
  // The bits are those of the request: 10 mA steps from bit 10 on.
  auto contract = [&port](int milliamps) {
    const uint32_t request = 2u << 28 | (uint32_t)(milliamps / 10) << 10 | 300;
    port.status[0] = 1, port.status[3] = 3, port.policy = 0x18;
    for (int i = 0; i < 4; i++) port.request[i] = request >> 8 * i;
    assert(port.milliamps() == milliamps);
  };
  contract(3000);
  profile(3, 20000);
  assert(!fullPower(port, 20000));  // a new one, before its memory is written
  profile(2, 15000);
  assert(!fullPower(port, 20000));
  profile(2, 20000);
  assert(fullPower(port, 20000));
  for (int vbus : {0, 5000, 9000, 12000, 15800, 22100}) assert(!fullPower(port, vbus));
  // A good charger stays good: 5 % less or more, 1 V lost in the cable at 3 A, and the worst error of the reading.
  for (double source : {19.0, 20.0, 21.0}) {
    for (double loss : {0.0, 1.0}) {
      for (double error : {0.963, 1.0, 1.037}) assert(fullPower(port, (source - loss) * 1000 * error));
    }
  }
  contract(3250);
  assert(fullPower(port, 20000));
  contract(2250);
  assert(!fullPower(port, 20000));
  contract(3000);
  port.policy = 0;  // 5 V from a computer, whatever current it announces
  assert(port.milliamps() == 0 && !fullPower(port, 5000) && !fullPower(port, 20000));

  // The memory of the controller: two profiles, 5 V 1.5 A and 20 V 3 A, and all the current the charger has.
  const uint8_t *third = PD_MEMORY[0], *fourth = PD_MEMORY[1];
  assert((third[2] >> 1 & 3) == 2 && third[2] >> 4 == 5 && (third[4] & 15) == 11);
  static constexpr uint8_t MEMORY[] = {0x00, 0x19, 0x54, 0xAF, 0xFB, 0x35, 0x5F, 0x00, 0x00, 0x64, 0x90, 0x21, 0x43, 0x00, 0x50, 0xFB};
  assert(!memcmp(PD_MEMORY, MEMORY, sizeof(MEMORY)));  // written into the chip: change it only on purpose
  assert(((fourth[1] << 2 | fourth[0] >> 6) * 50) == 20000 && (fourth[6] & 0x10));

  // The answer has to last before the lamps go on, and they go off soon after it is gone, or at once.
  Settled supply;
  uint32_t ms = 0;
  auto hold = [&](bool reading, uint32_t time) {
    for (const uint32_t end = ms + time; ms < end; ms++) supply.update(reading, ms);
    return supply.on;
  };
  assert(!hold(false, 1000) && !hold(true, 150) && !hold(false, 5) && !hold(true, 150));
  assert(hold(true, 100) && hold(false, 15) && hold(true, 5) && hold(false, 15) && !hold(false, 20));
  assert(hold(true, 300));
  supply.drop(ms);
  assert(!supply.on && !hold(true, 150) && hold(true, 100));

  // Contacts: 20 ms without a change, however long a pass takes, and with modules read in turn a second reading.
  auto pressed = [](int ms, int modules, int bounces) {
    Debounce contact;
    int time = 0;
    for (int i = 0; i < bounces; i++) assert(!contact.update(i % 2 ? 0 : 4, ms, modules));
    for (; !contact.update(4, ms, modules); time += ms) {}
    return time + ms;
  };
  assert(pressed(1, 0, 6) == 20 && pressed(1, 8, 6) == 20 && pressed(3, 0, 6) == 21 && pressed(3, 8, 6) == 27 && pressed(500, 0, 0) == 500);

  // Time of one pass, from the bits on the wires: a start, nine bits per byte, a stop. The ribbons are used one after the other.
  auto writes = [](int n) { return n * (3 * 9 + 2); };
  auto reads = [](int bytes) { return (3 + bytes) * 9 + 3; };
  auto pass = [&](int left, int right, bool haptic = false) {
    const auto hz = [&](int n) { return busHz(n, haptic); };
    double us = 200;  // for everything else
    for (int n : {left, right}) {
      if (n) us += (writes(n > 1 ? 2 : 0) + reads(3)) * 1e6 / hz(n);  // one sensor off, the next one on, its angle
    }
    const double contacts = reads(1) * 1e6 / hz(left > right ? left : right);
    const double panel = reads(1) / 4.0, port = (5 * reads(4) + 2 * reads(1)) / 10.0;
    us += contacts + (panel + port) * 1e6 / hz(left);
    return us < 1000 ? 1.0 : us / 1000;
  };
  assert(busHz(0, false) == 400000 && busHz(1, false) == 400000 && busHz(2, false) == 100000 && busHz(4, false) == 100000);
  assert(busHz(1, true) == 100000 && busHz(4, true) == 100000);
  assert(pass(1, 1) == 1.0);
  const double four = pass(4, 0), eight = pass(4, 4);
  printf("levers: every %.1f ms with four modules on one side, every %.1f ms with four on both; buttons of a module every %.1f ms\n", 4 * four, 4 * eight, 8 * eight);
  assert(4 * four < 9.5 && 4 * eight < 14);
  // What can come on top in one pass with eight modules: new lamps everywhere, one of them repeats its outputs, both sensors
  // are checked, the main board repeats its own.
  const double longest = eight + (writes(8 + 3) + 4 * reads(1) + writes(5)) / 100.0;
  assert(longest < 11 && 8 * REPEAT_GAP_MS < 1000);
  // Haptic boards add one transfer to a pass. Each is asked in turn, so its permission comes every second time.
  const auto bits = [](int bytes) { return (2 + bytes) * 9 + 2; };  // address, register, data
  const double status = (bits(0) + 1 + 9 * (1 + (int)sizeof(HapticBus::Status))) / 100.0, control = bits(sizeof(HapticBus::Control)) / 100.0;
  const double feel = bits(sizeof(HapticBus::FeelPart)) / 100.0, update = bits(sizeof(HapticBus::UpdatePart)) / 100.0;
  assert(feel < 4.5 && update < 4.5);  // the timeout of a whole transfer is 5 ms
  const double pair = pass(1, 1, true), many = pass(4, 4, true);
  printf("with haptic boards: levers every %.1f ms with one module on each side, every %.1f ms with eight; permission every %.0f and %.0f ms\n", pair + status, 4 * (many + status), std::fmax(20, 4 * pair + 2 * (status + control)), 16 * many + 8 * (status + control));
  assert(pair + status < 5 && 4 * (many + status) < 25 && 16 * many + 8 * (status + control) < HapticBus::PERMISSION_MS / 2);
  assert(longest + feel < 15);

  // 125 reports a second all the same, and none made up for after a stop.
  Rhythm reports(8);
  int count = 0;
  double clock = 5000;
  for (int i = 0; clock < 15000; i++) {
    count += reports.due((uint32_t)clock);
    clock += i % 300 ? eight : longest;
  }
  assert(count >= 1249 && count <= 1251);
  count = 0;
  for (uint32_t ms = 60000; ms < 61000; ms++) count += reports.due(ms);
  assert(count == 125);
  Rhythm over(8);  // the clock starts again at 0
  over.dueMs = 0u - 500;
  count = 0;
  for (uint32_t ms = 0u - 500; ms != 500; ms++) count += over.due(ms);
  assert(count == 125);
  Rhythm late(8);  // the first call comes with any clock
  assert(late.due(0u - 15000) && !late.due(0u - 15000) && late.due(0u - 14992));
  // A port that lowers its offer is obeyed within the 60 ms of USB-C: the longest way to the next reading, then DROP_MS and
  // the pass that ends it.
  for (PortRead what : {PortRead::Status, PortRead::Request}) {
    int gap = 0, last = -1;
    for (int i = 0; i < 2 * PORT_TURNS; i++) {
      if (PORT_ROUND[i % PORT_TURNS] != what) continue;
      if (last >= 0 && i - last > gap) gap = i - last;
      last = i;
    }
    assert(gap == 5 && (gap - 1) * eight + longest + Settled::DROP_MS + eight < 60);
  }

  // One click per detent both ways, none for a bounce or for turning back half way.
  Encoder knob;
  auto turn = [&knob](std::initializer_list<int> states) {
    int clicks = 0;
    for (int state : states) clicks += knob.update(state >> 1, state & 1);
    return clicks;
  };
  const int right = turn({1, 0, 2, 3});
  assert(abs(right) == 1 && turn({2, 0, 1, 3}) == -right);
  assert(turn({1, 3, 1, 3}) == 0 && turn({1, 0, 1, 3}) == 0 && turn({1, 0, 2, 0, 2, 3}) == right);
  // A quick turn, seen only before each transfer. The longest one has 66 bits and takes 0.66 ms, with the rest of the pass less
  // than 1 ms. Eight turns a second, one state in four half as long as the others.
  auto spin = [](double turnsPerSecond, double gapMs) {
    Encoder fast;
    int clicks = 0;
    const double detent = 1000 / turnsPerSecond / 24;
    for (double t = 0; t < 24 * detent + gapMs; t += gapMs) {
      const double part = t / detent - (int)(t / detent);
      const int state = t >= 24 * detent ? 3 : part < 0.145 ? 1 : part < 0.43 ? 0 : part < 0.715 ? 2 : 3;
      clicks += fast.update(state >> 1, state & 1);
    }
    return abs(clicks);
  };
  assert(spin(1, 0.9) == 24 && spin(3, 0.9) == 24 && spin(8, 0.9) == 24);
  assert(spin(3, 7) < 24);  // a knob read once in the longest pass would lose clicks
  assert(knobValue(0, 8) == 0 && knobValue(7, 8) == OUT_MAX);

  // Same lines as the test in src-tauri/src/serial/telemetry.rs.
  Telemetry tele;
  auto send = [&tele](const char* data, int damage, uint32_t now) {
    char line[160];
    snprintf(line, sizeof(line), "%s|C,%04X\n", data, crc16(data, strlen(data)) ^ damage);
    for (const char* p = line; *p; p++) tele.feed(*p, now);
  };
  send("$G,0,833,0,5.0 bar,Brake Pipe", 0, 1000);
  send("$L,7,1,r,A name that is too long", 0, 2000);
  assert(tele.known() == (1u | 1u << 10) && tele.gauges[0].permille == 833);
  assert(!strcmp(tele.gauges[0].name, "Brake Pipe") && !strcmp(tele.gauges[0].text, "5.0 bar"));
  assert(tele.warnings[7].on && strlen(tele.warnings[7].name) == sizeof(tele.warnings[7].name) - 1);
  send("$G,1,500,0,1 bar,Damaged", 1, 2000);
  send("$G,3,500,0,1 bar,No such slot", 0, 2000);
  send("$G,-1,500,0,1 bar,No such slot", 0, 2000);
  send("$G,1,5", 0, 2000);
  send("$G,1,500,0,1 bar,xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx", 0, 2000);
  assert(tele.known() == (1u | 1u << 10));
  tele.expire(4500);
  assert(tele.known() == 1u << 10);

  // Same lines as the test in src-tauri/src/serial/menu.rs.
  send("$M,0,p,0,On,Heating", 0, 5000);
  send("$M,1,p,1,,Decouple", 0, 5000);
  send("$M,2,e,0,Slow,Wiper", 0, 5000);
  send("$M,4,e,0,Slow,After a gap", 0, 5000);
  send("$M,32,p,0,,No such slot", 0, 5000);
  assert(tele.controlCount() == 3);
  assert(!tele.controls[0].choice && !strcmp(tele.controls[0].value, "On"));
  assert(tele.controls[1].confirm && !tele.controls[1].value[0] && !strcmp(tele.controls[1].label, "Decouple"));
  assert(tele.controls[2].choice);
  send("$N,Lights: Shunting", 0, 5000);
  assert(tele.noticeNew && !strcmp(tele.notice, "Lights: Shunting"));
  send("$N,Hamulec pociagu: Hamowanie nagle", 0, 5000);
  assert(!strcmp(tele.notice, "Hamulec pociagu: Hamowanie nagle"));
  // Polish letters are one byte each, also where the text is cut.
  send("$M,0,e,0,Tył,Światła żółć ĄŻ długie", 0, 5000);
  const char* label = tele.controls[0].label;
  assert(strlen(label) == 16 && (uint8_t)label[0] == POLISH + 15 && label[1] == 'w');
  assert((uint8_t)label[13] == POLISH + 9 && (uint8_t)label[14] == POLISH + 17);
  assert(strlen(tele.controls[0].value) == 3 && (uint8_t)tele.controls[0].value[2] == POLISH + 3);
  send("$N,č€ż", 0, 5000);
  assert(tele.notice[0] == '?' && tele.notice[1] == '?' && (uint8_t)tele.notice[2] == POLISH + 8 && !tele.notice[3]);
  assert(tele.language == -1);
  send("$T,en", 0, 5000);
  assert(tele.language == 1);
  send("$T,de", 0, 5000);
  assert(tele.language == 1);
  send("$T,pl", 0, 5000);
  assert(tele.language == 0);

  tele.expire(9000);
  assert(tele.controlCount() == 0);

  // Same lines as the test in src-tauri/src/serial/telemetry.rs. Lamps go dark without the app.
  send("$B,00000848", 0, 5000);
  assert(tele.lamps(5000) == 0x848 && tele.lamps(9000) == 0);
  send("$B,0800000000000848", 0, 5000);
  assert(tele.lamps(5000) == (1ull << 59 | 0x848));
  send("$K,8", 0, 5000);
  send("$K,1", 0, 5000);
  assert(tele.knobPositions == 8);

  puts("firmware logic: ok");
}
