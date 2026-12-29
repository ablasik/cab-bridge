// Runs on the PC: cargo tool test-firmware
#undef NDEBUG
#include <cassert>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <initializer_list>
#include <iterator>
#include <map>
#include <regex>
#include <string>
#include <vector>
#include "../firmware/app.h"
#include "../firmware/config.h"
#include "../firmware/diagnosis.h"
#include "../firmware/page.h"
#include "../firmware/picture.h"
#include "../firmware/protocol.h"
#include "../firmware/settings.h"
#include "../firmware/sound.h"
#include "../firmware/alerts.h"
#include "../firmware/telemetry.h"

void checkMotors();  // motor.cpp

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

/// The buzzer: the safety systems come first, a song keeps its beat, and a fault is heard once.
static void checkSound() {
  static_assert(PlatformPins::BUZZER == 0 && PlatformPins::MENU_SW == 11, "main r9 pin assignments");
  Sound::Player p;
  const Tune& song = Sound::SONGS[0];
  uint32_t length = 0;
  for (const Tune& t : Sound::SONGS) {
    for (int i = 0; i < t.count; i++) assert(t.notes[i].hz >= 500 && t.notes[i].hz <= 4000 && t.notes[i].ms > Sound::GAP_MS);
  }
  for (int i = 0; i < song.count; i++) length += song.notes[i].ms;
  constexpr uint32_t START = UINT32_MAX - 1000;  // the clock wraps in the middle
  assert(!p.pitch(START, false, false));
  p.play(song, START);
  assert(p.pitch(START, false, false) == Sound::D6 && !p.pitch(START + Sound::QUARTER - 1, false, false) && p.pitch(START + Sound::QUARTER, false, false) == Sound::G6);
  assert(p.pitch(START + length - Sound::HALF, false, false) == Sound::G6 && p.playing(song));
  assert(!p.pitch(START + length, false, false) && !p.playing(song));
  p.play(song, 0);
  assert(p.pitch(10, true, true) == Sound::LOUDEST && !p.playing(song) && !p.pitch(20, false, false));
  assert(p.pitch(0, false, true) && !p.pitch(200, false, true) && p.pitch(400, false, true));

  Sound::FaultWatch w;
  const uint32_t late = Sound::FaultWatch::LASTS_MS;
  assert(!w.update(1, 0) && !w.update(0, late - 1) && !w.update(1, late) && !w.update(1, 2 * late - 1) && w.update(1, 2 * late) && !w.update(1, 9 * late));
  assert(!w.update(3, 10 * late) && w.update(3, 11 * late));                                                      // another one
  assert(!w.update(0, 12 * late) && !w.update(0, 13 * late) && !w.update(1, 14 * late) && w.update(1, 15 * late));  // gone and back

  // A noisy second input must not restart the first input's three-second timer.
  Sound::FaultWatch independent;
  int alerts = 0;
  for (uint32_t t = 0; t <= 10000; t += 100) {
    if (independent.update(1 | ((t / 1000) % 2) * 2, START + t)) {
      assert(t == late);
      ++alerts;
    }
  }
  assert(alerts == 1);

  // A fault arriving before or during a safety signal is still heard afterwards.
  for (bool shp : {false, true}) {
    Sound::Player alarm;
    alarm.play(Sound::FAULT_TUNE, 0);
    alarm.pitch(100, shp, !shp);
    alarm.play(song, 200);
    alarm.pitch(300, shp, !shp);
    assert(alarm.pitch(400, false, false) == Sound::FAULT[0].hz);
    assert(alarm.playing(Sound::FAULT_TUNE));
    alarm.play(Sound::SAMPLE_TUNE, 450);
    assert(alarm.playing(Sound::FAULT_TUNE));
    assert(alarm.pitch(1200, false, false) == 0);
    assert(alarm.pitch(1300, false, false) == 0);
  }

  Config config;
  config.defaults(Layout::Platform);
  config.levers[0].brake = true;
  InputState state{};
  state.lampSupply = true;
  state.status[0] = LeverStatus::Searching;
  assert(!Sound::faultKinds(state, config));
  state.lampShort = true;
  const auto lamp = Sound::faultKinds(state, config);
  state.lampShort = false;
  state.weakFive = true;
  const auto five = Sound::faultKinds(state, config);
  assert(lamp && five && !(lamp & five));
  state.lost = 2;
  assert(Sound::faultKinds(state, config) == (five | 2));
  state.status[0] = LeverStatus::NoSensor;
  assert(Sound::faultKinds(state, config) != (five | 2));
  for (uint32_t period : {4687u, 6944u, 9375u, 12500u, 37500u, 65535u}) {
    for (int v = 1; v <= 100; ++v) {
      const auto high = Sound::level(period, v);
      assert(high >= Sound::level(period, v - 1) && high > 0);
      assert(2 * high <= period);
      for (double r : {9.9, 10.1}) {
        const double current = 5.25 / (13 + r);
        assert(current * current * r * high / period < 0.262);
      }
    }
  }
  assert(Sound::level(6944, 1) > 0 && !Sound::level(0, 100));

  assert(Sound::level(10000, 0) == 0 && Sound::level(10000, 10) == 50 && Sound::level(10000, 100) == 5000);
  assert(Sound::level(65535, 100) == 32767);  // fits 32 bits
}

static void checkAutomaticNeutral() {
  LeverConfig c;
  c.reset(Source::Module);
  assert(!App::centerDrive(c));
  c.set(CAL_LOW, 5100);
  assert(!App::centerDrive(c));
  c.set(CAL_HIGH, 5100);
  assert(!App::centerDrive(c));
  for (int feel : {1, 6}) {
    c.setFeel(feel);
    for (bool reverse : {false, true}) {
      c.set(CAL_LOW, reverse ? 9039 : 5100);
      c.set(CAL_HIGH, reverse ? 5100 : 9039);
      assert(App::centerDrive(c));
      assert(c.neutral == 7069 && c.has(CAL_NEUTRAL) && c.position(c.neutral) == OUT_CENTER);
      assert(c.position(c.low) == 0 && c.position(c.high) == OUT_MAX);
    }
  }
  c.set(CAL_HIGH, c.low + 4000);
  assert(!App::centerDrive(c));
  c.set(CAL_HIGH, c.low + 3938);
  c.set(CAL_NEUTRAL, c.low + 1500);
  const int custom = c.neutral;
  for (int feel : {0, 5, 7, 8, 9}) {
    c.setFeel(feel);
    assert(c.needsNeutralPoint() && !App::centerDrive(c) && c.neutral == custom);
  }
  c.setFeel(1);
  c.brake = true;
  assert(!App::centerDrive(c) && !c.needsNeutralPoint());
  c.brake = false;
  c.source = Source::Angle;
  assert(!App::centerDrive(c));
}

static void checkFeelChanges() {
  for (bool reverse : {false, true}) {
    const int low = reverse ? 10236 : 6414, high = reverse ? 6414 : 10236;
    for (int previous : {5, 7}) {
      auto drive = lever(Source::Module, low, low + (high - low) / 5, high);
      drive.setFeel(previous);
      assert(drive.position(drive.middle()) > OUT_CENTER);
      App::changeFeel(drive, 1);
      assert(drive.neutral == 8325 && drive.position(8325) == OUT_CENTER);
      assert(drive.emergency == 145 && drive.atEmergency(low, false));
      drive.emergency = 101;
      App::changeFeel(drive, 1);
      assert(drive.emergency == 101 && drive.neutral == 8325);
      App::changeFeel(drive, 6);
      assert(drive.neutral == 8325 && drive.emergency == 0 && !drive.atEmergency(low, true));
    }
    for (int feel : {5, 7, 8, 9}) {
      auto drive = lever(Source::Module, low, 8325, high);
      LeverFilter filter;
      assert(filter.update(drive, high) == OUT_MAX);
      App::changeFeel(drive, feel);
      assert(drive.hasRange() && !drive.calibrated() && !drive.has(CAL_NEUTRAL));
      assert(drive.emergency == (feel == 8 ? 145 : 0));
      for (int sample : {low, 8325, high}) {
        assert(drive.position(sample) == OUT_CENTER && !drive.atEmergency(sample, true));
        assert(filter.update(drive, sample) == OUT_CENTER && filter.held && !filter.emergency);
      }
      drive.set(CAL_NEUTRAL, high);
      assert(!drive.calibrated() && drive.position(high) == OUT_CENTER);
      drive.set(CAL_NEUTRAL, 8300);
      assert(drive.calibrated() && drive.position(8300) == OUT_CENTER);
      App::changeFeel(drive, feel);
      assert(drive.neutral == 8300 && drive.calibrated());
      App::changeFeel(drive, feel == 5 ? 7 : 5);
      assert(drive.hasRange() && !drive.calibrated() && !drive.has(CAL_NEUTRAL));
      App::changeFeel(drive, 6);
      assert(drive.neutral == 8325 && drive.calibrated());
    }
  }
  for (int span : {0, 3400, 4000}) {
    auto shortRange = lever(Source::Module, 5000, 6100, 5000 + span);
    shortRange.setFeel(5);
    App::changeFeel(shortRange, 1);
    assert(!shortRange.has(CAL_NEUTRAL) && !shortRange.calibrated());
  }
  LeverConfig brake;
  brake.brake = true;
  brake.reset(Source::Module);
  brake.set(CAL_LOW, 5100);
  brake.set(CAL_HIGH, 9038);
  App::changeFeel(brake, 2);
  assert(brake.calibrated() && !brake.has(CAL_NEUTRAL) && brake.position(brake.high) == OUT_MAX);
}

static void checkCruiseFromStop() {
  for (int travel : {3911, 3938}) {
    for (int direction : {-1, 1}) {
      auto cruise = lever(Source::Module, 8100, 8100 + direction * 8, 8100 + direction * travel);
      App::changeFeel(cruise, 4);
      assert(cruise.cruiseFromStop() && cruise.calibrated() && !cruise.needsNeutralPoint());
      assert(!cruise.has(CAL_NEUTRAL) && !cruise.emergency);
      assert(cruise.position(cruise.low) == 0 && cruise.position(cruise.low + direction * 18) == 0);
      assert(cruise.position(cruise.high) == OUT_MAX && !cruise.atEmergency(cruise.low, true));
      int previous = 0;
      for (int i = 0; i <= travel; i++) {
        const int value = cruise.position(cruise.low + i * direction);
        assert(value >= previous && (i <= travel / 100 ? value == 0 : value > OUT_CENTER));
        previous = value;
      }
      assert(abs(cruise.cruisePercent(cruise.position(cruise.middle())) - 50) <= 1);
      LeverFilter f;
      f.update(cruise, cruise.high);
      f.lose(cruise);
      assert(f.held && f.out == 0 && f.update(cruise, cruise.high) == 0);
      for (int i = 0; i < 200; i++) f.update(cruise, cruise.low);
      assert(!f.held && f.out == 0);
      for (int i = 0; i < 200; i++) f.update(cruise, cruise.high);
      assert(f.out == OUT_MAX);
      App::changeFeel(cruise, 7);
      assert(cruise.needsNeutralPoint() && !cruise.calibrated());
    }
  }

  Config c;
  c.defaults(Layout::Platform);
  auto& cruise = c.levers[0];
  cruise.setFeel(4);
  cruise.set(CAL_LOW, 5100);
  assert(!cruise.calibrated());
  cruise.set(CAL_HIGH, 9038);
  // A stale pre-update neutral in the OFF detent must not mask the axis or simulate a brake.
  cruise.set(CAL_NEUTRAL, 5110);
  cruise.emergency = 145;
  InputState state = {};
  state.status[0] = state.status[1] = LeverStatus::Ok;
  state.lampSupply = true;
  assert(Sound::emergencyLost(state, c));  // cruise alone cannot provide the emergency brake
  c.levers[1].brake = true;
  c.levers[1].reset(fromModule(4));
  assert(!Sound::emergencyLost(state, c));
  assert(!cruise.atEmergency(cruise.low, false));
  Config loaded;
  uint8_t bytes[Settings::SIZE] = {};
  Settings::write(c, bytes);
  assert(Settings::read(loaded, bytes));
  const auto& stored = loaded.levers[0];
  assert(stored.calibrated() && stored.points == (CAL_LOW | CAL_HIGH) && !stored.emergency);
  state.raw[0] = stored.low;
  state.axes[0] = 0;
  PageInfo info = {"Pico 2 W", "3.2.0", true, {}, 1, 0, 0};
  Page page(loaded, loaded, state, info);
  const auto controls = page.points(0);
  assert(has(controls, "OFF") && has(controls, "Maksimum") && !has(controls, "data-neutral"));
  assert(has(page.live(), "<b>OFF</b>") && !has(page.live(), "zero-mark"));
  loaded.language = Language::English;
  assert(has(page.points(0), "Maximum"));
}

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
  std::vector<WifiNetwork> many;
  for (int i = 0; i < 20; i++) many.push_back({"net" + std::to_string(i), -90 + i, false});
  assert(tidy(many).size() == 8 && tidy(many)[0].name == "net19");  // the strongest
  assert(WifiNetwork::bars(-50) == 4 && WifiNetwork::bars(-90) == 1);
  const PageInfo info = {"Pico 2 W", "1", false, wifi, 7, 0, 0};

  const std::string page = Page(saved, saved, s, info).all(false);
  assert(has(page, "value=\"&quot;&gt;&lt;script&gt;&amp;\"") && !has(page, "<script>") && !has(page, "secret-word"));
  assert(has(page, "name=\"revision\" id=\"revision\" value=\"7\"") && !has(page, "class=\"dirty\""));
  // The levers in use and one more, only with the sensors of this wiring.
  assert(has(page, "name=\"source1\"") && !has(page, "name=\"source2\"") && !has(page, "GP26"));
  assert(has(page, "class=\"points\"") && has(page, "class=\"level\"") && has(page, "class=\"adjust\""));
  assert(has(page, "Usunąć wszystkie zapisane punkty tej dźwigni?"));
  assert(has(page, "Pulpit sam wyznaczy zero") && !has(page, "\"point\":\"neutral\""));
  Config manual = saved;
  manual.levers[0].setFeel(5);
  const auto points = Page(manual, manual, s, info).points(0);
  assert(has(points, "\"point\":\"neutral\"") && points.find("\"high\"") < points.find("\"neutral\""));
  Config centered = saved;
  auto& drive = centered.levers[0];
  drive.set(CAL_LOW, 5100);
  drive.set(CAL_HIGH, 9038);
  assert(App::centerDrive(drive));
  InputState at = s;
  at.raw[0] = drive.neutral;
  assert(has(Page(centered, centered, at, info).live(), "Dokładnie na zerze"));
  at.raw[0] = drive.neutral + 100;
  assert(has(Page(centered, centered, at, info).live(), "Do zera 2,3° · w stronę hamowania"));
  std::swap(drive.high, drive.low);
  assert(has(Page(centered, centered, at, info).live(), "w stronę jazdy"));
  Config differentType = saved;
  differentType.levers[0].brake = !saved.levers[0].brake;
  assert(!has(Page(differentType, saved, s, info).points(0), "hx-post"));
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
  draft.levers[0].reset(fromModule(4)), draft.language = Language::English;
  const std::string changed = Page(draft, saved, s, info).all(true, true);
  assert(has(changed, "class=\"dirty\"") && has(changed, "hx-preserve") && has(changed, "Save the change first") && has(changed, "lang=\"en\""));
  assert(!has(changed, "\"point\":\"low\"") && has(page, "\"point\":\"low\"") && has(page, "Najpierw") == false);

  const std::string live = Page(saved, saved, s, info).live();
  assert(has(live, "id=\"value0\" hx-swap-oob") && !has(live, "value1") && has(live, "<span class=\"on\">63"));

  // A change in the form shows the save bar and the numbers of the sliders that were sent, as numbers whatever was sent.
  const std::map<std::string, std::string> form = {{"zone0", "1.5"}, {"emergency0", "2"}, {"volume", "30"}, {"brightness", "<b>"}};
  const std::string answer = Page(saved, saved, s, info).changed([&](const char* name) { return form.count(name) ? form.at(name) : std::string(); });
  assert(has(answer, "id=\"dirty\" hx-swap-oob=\"outerMorph\" class=\"dirty\"") && has(answer, "id=\"out-zone0\"") && has(answer, ">1.5</output>") && has(answer, ">2.0</output>") && has(answer, ">30</output>"));
  assert(!has(answer, "out-zone1") && !has(answer, "<b>") && has(page, "id=\"out-zone0\"") && has(page, "id=\"out-volume\""));
  assert(has(Page::passwordField(true, true), "type=\"text\"") && has(Page::passwordField(true, true), "required") && has(Page::passwordField(false), "type=\"password\""));
  // The page works through htmx alone, without scripts of its own.
  const std::regex script("<script(?! src=)|[^a-z-]on[a-z]+=|hx-on|js:|javascript:");
  for (const char* file : {"page.h", "web.cpp", "head.html.h"}) {
    std::ifstream in(std::string("src-firmware/firmware/") + file);
    const std::string source((std::istreambuf_iterator<char>(in)), {});
    assert(!source.empty() && !std::regex_search(source, script));
  }

  // Every sentence the page can show has a translation.
  const std::regex text("\"([A-Z][a-zA-Z0-9]+[^\"<>=\\\\]*)\"");
  for (const char* file : {"page.h", "web.cpp", "config.h", "diagnosis.h", "motor_text.h"}) {
    std::ifstream in(std::string("src-firmware/firmware/") + file);
    const std::string source((std::istreambuf_iterator<char>(in)), {});
    assert(!source.empty());
    for (std::sregex_iterator i(source.begin(), source.end(), text), end; i != end; ++i) {
      const std::string found = (*i)[1];
      bool technical = false;
      for (const char* t : {"Polski", "English", "OK", "Wi-Fi", "Cache-Control", "HX-", "X-DragonBridge", "Use the configurator page", "SW", "GP", "U1, ", "U2, ", "U3, ", "U8, ", "RS-485", "SDA", "SCL", "ETCS"}) technical |= found.rfind(t, 0) == 0;
      if (!technical && !Texts::polish(found.c_str())) printf("%s: no translation of \"%s\"\n", file, found.c_str()), assert(false);
    }
  }
  // Saving restarts the desk, and then its levers move by themselves: not while the game runs.
  std::ifstream web("src-firmware/firmware/web.cpp");
  const std::string server((std::istreambuf_iterator<char>(web)), {}), save = server.substr(server.find("\nvoid save() {"));
  assert(save.find("gameRuns()") < save.find("App::config = next"));

  // A gamepad report the PC is not ready for is not lost: the next one has it.
  GamepadReport pad;
  int stick[AXES] = {5};
  assert(!pad.due(stick, 0, false) && pad.due(stick, 0, true) && !pad.due(stick, 0, true) && !pad.due(stick, 1, false) && pad.due(stick, 1, true));
  pad.forget();
  assert(!pad.due(stick, 1, false) && pad.due(stick, 1, true) && !pad.due(stick, 1, true));

  // What the motors say fits behind "Dźwignia 1: " on the screen.
  const auto letters = [](const char* text) {
    int n = 0;
    for (; *text; text++) n += (*text & 0xC0) != 0x80;
    return n;
  };
  for (const MotorText& m : MOTOR_TEXTS) assert(letters(m.polish) <= 25 && letters(m.english) <= 25);
  for (const Feel& f : FEELS) assert(letters(f.polish) <= 22 && letters(f.english) <= 22);

  // The motor of a lever: its feel in the form, its fault with what to do, live as well.
  assert(has(page, "name=\"feel0\"") && has(page, "S1 Impuls, jazda</option>") && has(page, "Silnik jest wyłączony") && has(page, "name=\"glow\"") && has(page, "name=\"volume\"") && has(page, "Głośność brzęczyka"));
  s.motors[0].state = MotorState::Resting, s.motors[0].fault = MotorFault::SensorBroken;
  const std::string broken = Page(saved, saved, s, info).live();
  assert(has(broken, "id=\"motor0\" hx-swap-oob") && has(broken, "czujnika temperatury") && has(broken, "MOTOR TEMP"));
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

  // The selection moves by one row. Include the scroll thumb and position counter.
  panel.fill(8, 34, 456, 34, 1);
  panel.fill(8, 70, 456, 34, 2);
  panel.fill(471, 34, 4, 90, 1);
  panel.fill(382, 296, 84, 20, 1);
  const double selection = panel.send();
  assert(selection < 55);
  printf("controls at 15 MHz: %.1f ms for a selection, %.0f ms for a whole new picture\n", selection, whole);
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
    state.modules = 1 << 0 | 1 << 4, state.expander = state.desk = state.lampSupply = state.lampVolts = state.powerBoard = state.searched = true, state.portMv = 20010;
    for (int a : {0x20, 0x28, 0x38, 0x44, 0x45}) health.bus.set(a);
    health.scanned = true;
    for (int m : {0, 4}) state.motors[m].state = MotorState::Running, state.motors[m].temperature = 13216, state.motors[m].reads = 100000;
    for (int i = 0; i < 2; i++) {
      LeverConfig& l = config.levers[i];
      l.set(CAL_LOW, 6400), l.set(CAL_NEUTRAL, 8192), l.set(CAL_HIGH, 9982);
      state.status[i] = LeverStatus::Ok;
      health.levers[i].high = 3582, health.levers[i].noise = health.levers[i].quiet = 1, health.levers[i].reads = 100000;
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
  fault(Verdict::Bad, "Main board", "0x38", "U8", [](Desk& d) { remove(d.health.bus, 0x38); });
  fault(Verdict::Bad, "Button panel", "U1, 0x20", "solder joints", [](Desk& d) { remove(d.health.bus, 0x20); });
  fault(Verdict::Bad, "Button panel", "U3, 0x45", "solder joints", [](Desk& d) { remove(d.health.bus, 0x45); });
  fault(Verdict::Bad, "Button panel", "0x20, 0x44, 0x45", "cable", [](Desk& d) { for (int a : {0x20, 0x44, 0x45}) remove(d.health.bus, a); });
  fault(Verdict::Warn, "Bus of", "0x26", "address pins", [](Desk& d) { d.health.bus.set(0x26); });
  // A line at 0 V makes every address answer: only the line is named, not the chips behind it.
  fault(Verdict::Bad, "Bus of", "SDA, GP20", "BUTTON PANEL", [](Desk& d) { memset(d.health.bus.answers, 0xFF, 16), d.health.bus.sdaLow = true; });
  fault(Verdict::Bad, "Bus of", "SCL, GP21", "BUTTON PANEL", [](Desk& d) { d.health.bus.sclLow = true; });

  // Every fault of a motor has its own verdict, with the module it belongs to.
  auto motor = [&fault](Verdict verdict, MotorFault why, const char* fix) {
    fault(verdict, "Right side, module 1", "RS-485", fix, [why](Desk& d) { d.state.motors[4].fault = why, d.state.motors[4].state = MotorState::Resting; });
  };
  motor(Verdict::Bad, MotorFault::Driver, "plug MOTOR");
  motor(Verdict::Bad, MotorFault::SensorBroken, "MOTOR TEMP");
  motor(Verdict::Bad, MotorFault::SensorShorted, "MOTOR TEMP");
  motor(Verdict::Bad, MotorFault::MotorHot, "cool down");
  motor(Verdict::Bad, MotorFault::ChipHot, "cool down");
  motor(Verdict::Bad, MotorFault::NoZeroMark, "one tooth");
  motor(Verdict::Bad, MotorFault::Refused, "number");
  motor(Verdict::Warn, MotorFault::Charger, "45 W");
  fault(Verdict::Warn, "Left side, module 1", "RS-485", "loose", [](Desk& d) { d.state.motors[0].lost = 200; });
  // A lost module is one fault: its lever only points to it.
  fault(Verdict::Bad, "Right side, module 1", "RS-485", "ribbon", [](Desk& d) { d.state.motors[4] = {}, d.state.motors[4].fault = MotorFault::Silent, d.state.status[1] = LeverStatus::NoSensor; });
  fault(Verdict::Bad, "Right side, module 1", "RS-485", "switch MODULE NO", [](Desk& d) { d.state.motors[4] = {}, d.state.motors[4].fault = MotorFault::Garbled, d.state.status[1] = LeverStatus::NoSensor; });
  // Without 20 V the modules are dead, and only the charger is to blame.
  fault(Verdict::Warn, "Supply", "5.00 V", "30 W", [](Desk& d) {
    d.state.portMv = 5000, d.health.port.policy = 0, d.state.lampSupply = d.state.lampVolts = false;
    for (int i : {0, 1}) d.state.motors[i * 4] = {}, d.state.status[i] = LeverStatus::NoPower;
  });

  fault(Verdict::Bad, "Supply", "23.00 V", "Unplug the desk now", [](Desk& d) { d.state.portMv = 23000; });
  fault(Verdict::Bad, "Supply", "0.00 V", "fuse F1", [](Desk& d) { remove(d.health.bus, 0x28), d.state.portMv = 0, d.health.port = {}; });
  // Only the Pico has power: the controller answers from its 3.3 V, but nothing is attached.
  fault(Verdict::Bad, "Supply", "0.00 V", "Plug the charger", [](Desk& d) { d.state.portMv = 0, d.health.port.status[0] = 0, d.health.port.policy = 0; });
  fault(Verdict::Bad, "Supply", "20.01 V", "joints of U1", [](Desk& d) { remove(d.health.bus, 0x28), d.health.port = {}; });
  fault(Verdict::Bad, "Supply", "", "check U1", [](Desk& d) { d.health.port.profiles = 3; });
  fault(Verdict::Bad, "Supply", "", "R3 and R4", [](Desk& d) { d.state.portMv = 100; });
  fault(Verdict::Bad, "Supply", "9.00 V", "C15", [](Desk& d) { d.state.portMv = 9000; });
  fault(Verdict::Bad, "12 V for the lamps", "GP7", "last one", [](Desk& d) { d.state.lampShort = true; });
  fault(Verdict::Bad, "5 V for the Pico", "", "U2", [](Desk& d) { d.state.weakFive = true; });
  fault(Verdict::Bad, "12 V for the lamps", "GP7", "U3", [](Desk& d) { d.state.lampVolts = false; });

  // The angle sensor of the button panel.
  auto magnet = [&fault](Verdict verdict, const char* value, const char* fix, auto breakIt) {
    fault(verdict, "Lever 1", value, fix, [&breakIt](Desk& d) {
      d.config.levers[0].source = Source::Angle, d.state.agc[0] = 64, d.health.levers[0].magnet = 0x20, d.health.levers[0].high = 900;
      breakIt(d);
    });
  };
  magnet(Verdict::Bad, "0x36", "GP20", [](Desk& d) { d.state.status[0] = LeverStatus::NoSensor; });
  magnet(Verdict::Bad, "", "magnet cap", [](Desk& d) { d.state.status[0] = LeverStatus::NoMagnet; });
  magnet(Verdict::Warn, "", "distance", [](Desk& d) { d.health.levers[0].magnet = 0x28; });
  magnet(Verdict::Warn, "", "across its diameter", [](Desk& d) { d.health.levers[0].magnet = 0x30; });
  magnet(Verdict::Warn, "gain 120", "distance", [](Desk& d) { d.state.agc[0] = 120; });
  magnet(Verdict::Warn, "noise 9", "magnet cap", [](Desk& d) { d.health.levers[0].quiet = 9; });
  magnet(Verdict::Warn, "", "loose", [](Desk& d) { d.health.levers[0].lost = 200; });
  fault(Verdict::Warn, "Lever 1", "noise 12", "swings", [](Desk& d) { d.health.levers[0].quiet = 12; });

  fault(Verdict::Bad, "Doors left", "SW6, GPA2", "solder bridge", [](Desk& d) { d.health.buttons.stuck = 1ull << DOORS_LEFT; });
  fault(Verdict::Bad, "Menu knob, turn", "GP2", "knob board", [](Desk& d) { d.health.knobs.worked &= ~(1ull << KNOB_MENU_B); });
  fault(Verdict::Warn, "Core of the controls", "700/s", "Repair", [](Desk& d) { d.health.loop.rate = 700; });
  fault(Verdict::Warn, "Free memory", "39 / 415 KB", "Restart", [](Desk& d) { d.system.freeMemory = 40000; });
  fault(Verdict::Bad, "Last start", "", "Note", [](Desk& d) { d.system.restart = Restart::Watchdog; });

  // The contacts of a module are on the page while it answers.
  Desk late;
  const auto contacts = [&late] {
    int n = 0;
    for (const Check& c : late.look().checks) n += c.part == Part::Buttons && has(c.name, "Right side, module 1");
    return n;
  };
  assert(contacts() == 3);
  late.state.motors[4] = {};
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
  panel.health.bus.sdaLow = true;
  const Diagnosis shorted = panel.look();
  assert(has(shorted.checks[0].fix, "line at 0 V first") && has(shorted.checks[1].name, "Bus of") && has(shorted.checks[1].fix, "BUTTON PANEL off"));

  // The pins on the page are those of the pin table.
  for (int i = 0; i < 16; i++) {
    for (const DeskButton& b : PANEL) assert(b.bit != PANEL_CONTACTS[i] || has(b.place, ((i < 8 ? ", GPA" : ", GPB") + std::to_string(i % 8)).c_str()));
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
  assert(has(html, "Repair first") && html.find("SW6, GPA2") < html.find("Main board") && has(html, "{\"only\":3}") && !has(html, "{\"only\":8}") && has(html, "aria-pressed=\"true\""));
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

  const auto refused = [](const std::string& request) {
    RequestGuard guard;
    for (const char c : request) guard.feed(c);
    return guard.refused();
  };
  assert(refused("POST / HTTP/1.1\r\nContent-Type: Multipart/form-data; boundary=x\r\n") && refused("mmultipart/"));
  assert(!refused("POST /save HTTP/1.1\r\nContent-Type: application/x-www-form-urlencoded\r\n\r\na=1&b=2&c=multi"));
  assert(!refused(std::string(200, '&')) && refused(std::string(201, '&')));

  uint8_t packet[60] = {};
  packet[12] = 8, memcpy(packet + 30, &usb, 4);
  assert(isFor(usb, packet, sizeof(packet)) && !isFor(home, packet, sizeof(packet)) && !isFor(usb, packet, 33));
  packet[13] = 6;  // ARP
  assert(!isFor(usb, packet, sizeof(packet)));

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
  checkMotors();
  checkDoor();
  checkPicture();
  checkSound();
  checkAutomaticNeutral();
  checkFeelChanges();
  checkCruiseFromStop();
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

  // The feel brings the emergency brake zone: only the levers of the Impuls and the Elf have one at their end.
  LeverConfig feels;
  feels.reset(Source::Module);
  assert(feels.feel == FEEL_DRIVE && feels.emergency == 145);
  for (int f = 1; f <= FEEL_COUNT; f++) {
    feels.setFeel(f);
    assert(feels.emergency == (f == 1 || f == 8 ? 145 : 0));
  }
  feels.setFeel(8), feels.emergency = 100;
  feels.setFeel(8);  // nothing new: what the user set stays
  assert(feels.emergency == 100);
  feels.setFeel(6);
  feels.reset(feels.source);  // back to the Impuls, with its zone
  assert(feels.feel == FEEL_DRIVE && feels.emergency == 145);
  feels.setBrake(true);
  assert(feels.feel == FEEL_BRAKE && feels.emergency == 0);
  feels.setBrake(false);
  assert(feels.feel == FEEL_DRIVE && feels.emergency == 145);

  // The desk itself: stops at 44.3 degrees, the ridge holds the lever from 31.8 on, its crest is at 37.2.
  LeverConfig desk = lever(Source::Angle, 3000, 3000 - 504, 3000 - 1008);
  desk.zone = 70, desk.emergency = 145;
  auto brakeAt = [&](double degrees) { return (int)(3000 - 504 + degrees * 4096 / 360 + 0.5); };
  assert(desk.position(brakeAt(31.3)) == 0 && !desk.atEmergency(brakeAt(36.3), false) && desk.atEmergency(brakeAt(36.8), false));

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
  assert(brake.points == 0);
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

  // The encoder of a lever module counts through the travel without a wrap, in either direction.
  static_assert(MODULE_TURN == 16000, "4000 steps of the motor, 64 to 16 teeth");
  for (const LeverConfig& c : {lever(fromModule(0), 6400, 8192, 9982), lever(fromModule(4), 9982, 8192, 6400), lever(fromModule(0), 4700, 6491, 8283)}) {
    checkEnds(c);
    const int span = c.high - c.low;
    int last = 0;
    for (int i = 0; i <= abs(span); i++) {
      const int p = c.position(c.low + (span < 0 ? -i : i));
      assert(p >= last);
      last = p;
    }
    assert(last == OUT_MAX && c.position(c.low - span) == 0);
  }
  assert(rawDelta(fromModule(0), 11000, 5000) == -6000 && !isAngle(fromModule(0)));

  // Ends 90 degrees apart or more are ambiguous on a lever module: no position, no power. Shorter ones only cost the feel.
  const int quarter = MODULE_TURN / 4;
  for (int high : {5000 + quarter, 5000 + quarter + 44}) {
    assert(!lever(fromModule(0), 5000, 7000, high).calibrated() && !lever(fromModule(0), high, 7000, 5000).calibrated());
    assert(lever(fromModule(0), 5000, 7000, high).position(high) == OUT_CENTER);
  }
  assert(lever(fromModule(0), 5000, 7000, 5000 + quarter - 1).calibrated() && lever(Source::PotGp26, 0, 8000, 16383).calibrated());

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
  a.levers[0].strength = 24;
  assert(a.problem());
  a.levers[0].strength = 70;
  a.levers[0].damping = 101;
  assert(a.problem());
  a.levers[0].damping = 45;
  strcpy(a.ssid, "depot");
  a.levers[7].set(CAL_NEUTRAL, 0x1234);
  assert(!a.levers[0].brake && a.levers[7].brake);
  uint8_t flash[Settings::SIZE] = {};
  const int used = Settings::write(a, flash);
  assert(used < Settings::SIZE / 2 && Settings::read(b, flash));
  assert(!strcmp(b.ssid, "depot") && b.levers[0].high == 16383 && b.levers[7].neutral == 0x1234 && b.levers[7].points == CAL_NEUTRAL && b.levers[7].brake && !b.levers[0].brake);
  assert(b.levers[0].strength == 70 && b.levers[0].damping == 45);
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
  assert(b.brightness == 55 && b.levers[0].source == fromModule(0) && b.levers[0].zone == LeverConfig().zone && b.assigned);
  // Its range came from the sensor of the boards before the motors: gone, and the lever has the feel of its type.
  assert(!b.levers[0].points && !b.levers[0].high && b.levers[0].feel == FEEL_DRIVE);

  // Every setting comes back, and the numbers of the records never change.
  static_assert(Settings::LAYOUT == 1 && Settings::GAMEPAD == 2 && Settings::BRIGHTNESS == 3 && Settings::LANGUAGE == 4 && Settings::DIRECTION == 5 && Settings::SSID == 6 &&
                    Settings::PASSWORD == 7 && Settings::KEY == 8 && Settings::DIM_LAMPS == 9 && Settings::GLOW == 10 && Settings::ASSIGNED == 11 && Settings::VOLUME == 12 && Settings::LEVER == 32,
                "an update must find the settings");
  Config every;
  every.layout = Layout::Platform, every.gamepad = 1, every.brightness = 35, every.dimLamps = 1, every.glow = 1, every.volume = 30, every.assigned = true, every.language = Language::English, every.direction = fromModule(5);
  strcpy(every.ssid, "depot"), strcpy(every.pass, "12345678"), strcpy(every.key, "abcdefghjkmn");
  for (int i = 0; i < LEVERS; i++) {
    LeverConfig& l = every.levers[i];
    l.source = hasPlace(i) ? fromModule(i) : Source::PotGp26, l.feel = i, l.points = 7 - i % 2, l.low = 1000 + i, l.neutral = 2000 + i, l.high = 3000 + i, l.zone = 20 + i, l.emergency = 100 + i, l.brake = i % 2;
  }
  every.levers[4].normalizeCruise();
  uint8_t again[Settings::SIZE] = {}, first[Settings::SIZE] = {};
  const int length = Settings::write(every, first, 0x01020304);
  assert(Settings::age(first) == 0x01020304 && Settings::read(b, first));
  assert(Settings::write(b, again, 0x01020304) == length && !memcmp(first, again, length));
  assert(!strcmp(b.key, "abcdefghjkmn") && !strcmp(b.pass, "12345678") && b.gamepad == 1 && b.dimLamps == 1 && b.glow == 1 && b.volume == 30 && b.assigned && b.direction == fromModule(5) && b.levers[4].feel == 4 && b.levers[6].high == 3006 && b.levers[7].brake && b.levers[5].emergency == 105);
  // The same desk as firmware 2.3.0 stored it, 11 bytes for each lever and modules in places that are gone: the levers keep type and
  // zones, but nothing of the old range, and no motor gets a force from it.
  {
    uint8_t old[Settings::SIZE] = {};
    int n = Settings::HEADER;
    for (uint8_t value : {Settings::LAYOUT + 0, 1, 1, Settings::DIRECTION + 0, 1, (int)fromModule(2)}) old[n++] = value;
    for (int i = 0; i < 4; i++) {
      for (int value : {Settings::LEVER + i, 11, (int)fromModule(i * 2), 7, 0xE8, 3, 0xD0, 7, 0xB8, 11, 70, 145, i % 2}) old[n++] = value;
    }
    memcpy(old, Settings::MARK, 4), old[4] = n - Settings::HEADER;
    const uint32_t sum = Settings::checksum(old + Settings::HEADER - 4, n - Settings::HEADER + 4);
    for (int i = 0; i < 4; i++) old[6 + i] = sum >> 8 * i;
    Config from;
    assert(Settings::read(from, old) && !from.problem() && from.direction == Source::Off);
    assert(from.levers[0].source == fromModule(0) && from.levers[0].zone == 70 && from.levers[0].emergency == 145 && !from.levers[0].points && from.levers[0].feel == FEEL_DRIVE);
    assert(from.levers[2].source == fromModule(4) && !from.levers[2].brake && !from.levers[2].points && from.levers[1].source == Source::Off && from.levers[3].source == Source::Off);
  }
  first[11] ^= 1;  // the count decides which copy is newer, so it is protected as well
  assert(!Settings::read(b, first));
  assert(!Config().gamepad);

  // A value from a newer firmware or another wiring costs the calibration, but not the network.
  for (LeverConfig& l : every.levers) l.source = Source::Off;
  every.levers[0].feel = FEEL_COUNT + 1;
  assert(every.problem());
  every.levers[0].feel = 0;
  assert(!every.problem());
  every.levers[0].zone = MAX_ZONE + 1;
  assert(every.problem());
  every.repair(Layout::Platform);
  assert(!every.problem() && !strcmp(every.ssid, "depot") && !strcmp(every.pass, "12345678") && !strcmp(every.key, "abcdefghjkmn") && every.brightness == 35 && every.dimLamps && every.glow && every.volume == 30 && every.language == Language::English && !every.levers[0].points);
  every.volume = 101;
  assert(every.problem());
  every.volume = 0;
  assert(!every.problem());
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
  a.levers[1].reset(fromModule(5));
  assert(!a.problem() && a.levers[1].feel == FEEL_BRAKE);
  a.levers[1].reset(fromModule(MODULES - 1));  // a side has reset lines for two
  assert(a.problem());

  a.defaults();
  a.levers[3].reset(Source::Angle);  // the button panel has three levers
  assert(a.problem());

  // One module on the right only, then one on each side: drive lever left, brake right.
  a.defaults(Layout::Platform);
  a.assignModules(1 << 4);
  assert(!a.problem() && a.levers[0].source == fromModule(4) && a.direction == fromModule(4) && a.levers[1].source == Source::Off);
  a.assignModules(0x33);
  assert(!a.problem() && a.levers[3].source == fromModule(5) && a.levers[4].source == Source::Off && a.assigned);
  a.defaults(Layout::Platform);
  assert(a.levers[0].emergency == 145);
  a.assignModules(1 << 0 | 1 << 4);
  assert(!a.problem() && moduleOf(a.levers[0].source) == 0 && moduleOf(a.levers[1].source) == 4 && a.direction == fromModule(0));
  a.levers[1].reset(Source::PotGp28);  // that pin reads the USB-C port
  assert(a.problem());

  assert(crc16("123456789", 9) == 0x29B1);  // the value every description of this CRC gives
  // Same frame as the parser test in crates/bridge/src/serial/protocol.rs expects.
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

  // Every button of the desk has one contact, one bit and one lamp, and none is the emergency brake.
  const uint64_t wired = panelButtons(0xFFFF);
  assert(__builtin_popcountll(wired) == 12 && !(wired & 1u << EMERGENCY) && ETCS == 11);
  assert(__builtin_popcount(panelLamps(~0ull)) == 12 && panelLamps(wired) == panelLamps(~0ull) && !panelLamps(~wired));
  assert(panelButtons(1) == 1ull << HORN_1 && panelButtons(1 << 8) == 1ull << CRUISE && !panelButtons(1 << 4 | 1 << 7 | 1 << 10 | 1 << 15));  // GPA7 and GPB7 are outputs only
  assert(panelLamps(1ull << RELEASE_BRAKE) == 1 && panelLamps(1ull << SPRING_BRAKE) == 1 << 7 && panelLamps(1ull << SHUNTING) == 1 << 8 && panelLamps(1ull << CRUISE) == 1 << 15);

  // Direction has fixed bits on any module, every other contact its own. The lamps go the same way back.
  assert(moduleButtons(0b111, 4, false) == 7ull << 36);  // three buttons on the first module on the right
  assert(moduleButtons(0b101, 0, true) == 0b101 && moduleButtons(0b101, 5, true) == 0b101 && moduleButtons(0b101, 0, false) == 0b101u << 12);
  for (int m = 0; m < MODULES; m++) {
    for (int pressed = 0; pressed < 8; pressed++) assert(moduleLamps(moduleButtons(pressed, m, m == 1), m, m == 1) == pressed);
  }
  // The lamp test: first the control module, then the buttons of the modules, and only as many as asked for.
  assert(testLamps(0, 0xFF, 0) == 0 && testLamps(1, 0, -1) == 1ull << SPRING_BRAKE);
  assert(testLamps(24, 0, -1) == (wired & ~7ull) && testLamps(15, 1 << 0 | 1 << 4, 0) == (wired | 7));
  assert(testLamps(18, 1 << 0 | 1 << 4, 0) == (wired | 7 | 7ull << 36));
  for (int n = 0; n <= MAX_LAMPS; n++) assert(__builtin_popcountll(testLamps(n, 0x33, 1)) == n);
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
  contract(1500);
  assert(fullPower(port, 20000));  // 30 W
  contract(1350);
  assert(!fullPower(port, 20000));  // 27 W
  assert(motorsFor(1490) == 0 && motorsFor(1500) == 2 && motorsFor(2250) == 3 && motorsFor(3000) == 4);
  // Never more than the charger promised, whatever the voltage: at 20 V every motor has its full 7 W.
  for (int mv = MIN_VBUS_MV; mv <= MAX_VBUS_MV; mv += 100) {
    for (int ma : {1500, 2250, 3000}) {
      const int motors = motorsFor(ma);
      const float volt = mv / 1000.f, watt = fminf(Drive::WATT_MAX, motorWatts(ma, mv, motors));
      assert(watt > 5 && 11.5f / 0.85f / volt + motors * (watt / volt + 0.04f) <= (ma < FUSE_MA ? ma : FUSE_MA) / 1000.f + 1e-4f && 2 * (watt / volt + 0.04f) <= 0.791f);
      if (mv >= 20000 && motors < 4) assert(watt == Drive::WATT_MAX);
    }
  }
  assert(motorWatts(1500, 17000, 2) < 5.5f && motorWatts(1500, 20000, 0) == 0);
  contract(3000);
  port.policy = 0;  // 5 V from a computer, whatever current it announces
  assert(port.milliamps() == 0 && !fullPower(port, 5000) && !fullPower(port, 20000));

  // The memory of the controller: two profiles, 5 V 1.5 A and 20 V 1.5 A, and all the current the charger has.
  const uint8_t *third = PD_MEMORY[0], *fourth = PD_MEMORY[1];
  assert((third[2] >> 1 & 3) == 2 && third[2] >> 4 == 5 && (third[4] & 15) == 5);
  static constexpr uint8_t MEMORY[] = {0x00, 0x19, 0x54, 0xAF, 0xF5, 0x35, 0x5F, 0x00, 0x00, 0x64, 0x90, 0x21, 0x43, 0x00, 0x50, 0xFB};
  assert(!memcmp(PD_MEMORY, MEMORY, sizeof(MEMORY)));  // written into the chip: change it only on purpose
  assert(((fourth[1] << 2 | fourth[0] >> 6) * 50) == 20000 && (fourth[6] & 0x10));

  // A short counts only with several bright lamps and when it lasts: the switch reports an empty line the same way.
  LampShort lamps;
  uint32_t at = 0;
  auto see = [&](uint8_t pins, int lit, uint32_t time) {
    for (const uint32_t end = at + time; at < end; at += 10) lamps.update(pins, lit, at);
    return lamps.on;
  };
  constexpr uint8_t FINE = BOARD_12V | BOARD_FAULT, FAULT = BOARD_12V;
  assert(!see(FINE, 12, 2000) && !see(FAULT, 1, 2000) && !see(FAULT, 0, 2000) && !see(FAULT, 12, 300) && !see(FINE, 12, 100));
  assert(!see(FAULT, 12, 300) && see(FAULT, 12, 300));
  assert(see(FINE, 0, 2000) && !see(FINE, 12, 600));  // dark lamps prove nothing

  // The 5 V: one bad reading is none, two are, and a dip stays to be seen. A 5 V charger proves nothing.
  WeakFive five;
  assert(!five.update(0, 5000, 0) && !five.update(0, 5000, 10) && !five.update(0, 20000, 20) && !five.update(BOARD_5V, 20000, 30));
  assert(!five.update(0, 20000, 40) && five.update(0, 20000, 50) && five.update(BOARD_5V, 20000, 60));
  assert(five.update(BOARD_5V, 20000, 49 + WeakFive::KEEP_MS) && !five.update(BOARD_5V, 20000, 50 + WeakFive::KEEP_MS));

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

  // Contacts: 20 ms without a change, however long a pass takes.
  auto pressed = [](int ms, int bounces) {
    Debounce contact;
    int time = 0;
    for (int i = 0; i < bounces; i++) assert(!contact.update(i % 2 ? 0 : 4, ms));
    for (; !contact.update(4, ms); time += ms) {}
    return time + ms;
  };
  assert(pressed(1, 6) == 20 && pressed(3, 6) == 21 && pressed(500, 0) == 500);

  // Time of one pass, from the bits on the I2C wires at 400 kHz: a start, nine bits per byte, a stop.
  auto writes = [](int bytes) { return ((2 + bytes) * 9 + 2) / 400.0; };
  auto reads = [](int bytes) { return ((3 + bytes) * 9 + 3) / 400.0; };
  // The contacts of the panel, one group of the port, and what comes once a second: both lamp chips and the setup of the contacts.
  const double usual = 0.2 + reads(2) + reads(4), longest = usual + 2 * writes(14) + writes(14);
  printf("controls: a pass of the loop with I2C takes %.2f ms, once a second %.2f ms\n", usual, longest);
  assert(usual < 1 && longest < 2);
  // 125 reports a second all the same, and none made up for after a stop.
  Rhythm reports(8);
  int count = 0;
  double clock = 5000;
  for (int i = 0; clock < 15000; i++) {
    count += reports.due((uint32_t)clock);
    clock += i % 300 ? 1.0 : longest;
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
    assert(gap == 5 && (gap - 1) * 1.0 + longest + Settled::DROP_MS + 1.0 < 60);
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

  // A game counts as running for a minute after DragonBridge fell silent, but not once it says there is none.
  Telemetry game;
  assert(!game.playing(1000));
  auto say = [&game](const char* data, uint32_t now) {
    char line[32];
    snprintf(line, sizeof(line), "%s|C,%04X\n", data, crc16(data, strlen(data)));
    for (const char* p = line; *p; p++) game.feed(*p, now);
  };
  say("$S,1", 1000);
  assert(game.playing(2000) && game.playing(50000) && !game.playing(70000));
  say("$B,0000000000000000", 10000);
  assert(!game.playing(10500));

  // Same lines as the test in crates/bridge/src/serial/telemetry.rs.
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

  // Same lines as the test in crates/bridge/src/serial/menu.rs.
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

  // Same lines as the test in crates/bridge/src/serial/telemetry.rs. Lamps go dark without the app.
  send("$B,00000848", 0, 5000);
  assert(tele.lamps(5000) == 0x848 && tele.lamps(9000) == 0);
  send("$B,0800000000000848", 0, 5000);
  assert(tele.lamps(5000) == (1ull << 59 | 0x848));
  send("$K,8", 0, 5000);
  send("$K,1", 0, 5000);
  assert(tele.knobPositions == 8);

  puts("firmware logic: ok");
}
