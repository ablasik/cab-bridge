#include "web.h"
#include <WebServer.h>
#include <WiFi.h>
#include <hardware/watchdog.h>
#include "app.h"
#include "display.h"
#include "polish.h"
#include "inputs.h"
#include "net.h"
#include "page.h"

namespace {

const char HEAD[] =
#include "head.html.h"
    ;
const char STYLES[] =
#include "web_art.h"
#include "desk.css.h"
    ;
const char HTMX[] =
#include "htmx.js.h"
    ;

/// The library waits up to 5 s for every single byte, so a slow or broken client could hold this core until the watchdog restarts the
/// desk. This one hangs up 8 s after the first byte: with one last wait of the library that is still less than WATCHDOG_MS.
struct Visitor : WiFiClient {
  static constexpr uint32_t PATIENCE_MS = 8000;
  Visitor(const WiFiClient& c) : WiFiClient(c) {}
  int available() override {
    const int n = WiFiClient::available();
    if (n > 0 && !came) came = true, sinceMs = millis();
    return late() ? 0 : n;
  }
  int read() override {
    const int c = late() ? -1 : WiFiClient::read();
    if (c >= 0) guard.feed(c);
    return guard.refused() ? -1 : c;
  }
  uint8_t connected() override { return !late() && WiFiClient::connected(); }
  size_t write(const uint8_t* data, size_t length) override { return late() ? 0 : WiFiClient::write(data, length); }

private:
  bool came = false;
  uint32_t sinceMs = 0;
  RequestGuard guard;
  bool late() {
    if (!guard.refused() && (!came || millis() - sinceMs < PATIENCE_MS)) return false;
    setTimeout(0);  // or every line that is still missing would take another wait
    return true;
  }
};
struct Reception : WiFiServer {
  using WiFiServer::WiFiServer;
  using ClientType = Visitor;
};
WebServerTemplate<Reception> server(80);

String jsonText(const char* text) {
  String out = "\"";
  for (; *text; text++) {
    const char c = *text;
    if (c == '"' || c == '\\') out += '\\';
    if ((uint8_t)c >= 0x20) out += c;
  }
  return out + '"';
}

/// Whether the browser asked for the desk by a name of its own. Another site can point its name at this address, and would then
/// count as the same site.
bool ourName() {
  String host = server.hostHeader();
  if (const int port = host.indexOf(':'); port >= 0) host = host.substring(0, port);
  bool ours = host == "192.168.7.1" || host == Net::SETUP_ADDRESS || host.equalsIgnoreCase(String(Net::HOST) + ".local");
#ifdef PICO_CYW43_SUPPORTED
  ours = ours || host == WiFi.localIP().toString();
#endif
  return ours;
}

/// Another site open in the browser can post a form here, but it cannot add this header.
bool fromConfigurator() {
  if (server.header("X-DragonBridge") == "1") return true;
  server.sendHeader("HX-Reswap", "none");  // or this text would take the place of the page
  server.send(403, "text/plain", "Use the configurator page");
  return false;
}

void sendConfig() {
  const Config& c = App::config;
  String j = "{\"board\":" + jsonText(App::boardName()) + ",\"version\":\"" FIRMWARE_VERSION "\"";
#ifdef PICO_CYW43_SUPPORTED
  j += ",\"hasWifi\":true";
#else
  j += ",\"hasWifi\":false";
#endif
  j += ",\"revision\":" + String(App::revision) + ",\"layout\":" + String((int)c.layout) + ",\"gamepad\":" + String(c.gamepad);
  j += ",\"brightness\":" + String(c.brightness) + ",\"dimLamps\":" + String(c.dimLamps) + ",\"glow\":" + String(c.glow) + ",\"volume\":" + String(c.volume);
  j += ",\"language\":" + String((int)c.language) + ",\"direction\":" + String((int)c.direction);
  j += ",\"ssid\":" + jsonText(c.ssid) + ",\"hasPass\":" + (c.pass[0] ? "true" : "false") + ",\"levers\":[";
  for (int i = 0; i < LEVERS; i++) {
    const LeverConfig& l = c.levers[i];
    if (i) j += ',';
    j += "{\"source\":" + String((int)l.source) + ",\"points\":" + String(l.points) + ",\"zone\":" + String(l.zone / 10.0f, 1) + ",\"emergency\":" + String(l.emergency / 10.0f, 1) + ",\"brake\":" + String((int)l.brake);
    j += ",\"low\":" + String(l.low) + ",\"neutral\":" + String(l.neutral) + ",\"high\":" + String(l.high) + ",\"feel\":" + String(l.feel)
         + ",\"strength\":" + String(l.strength) + ",\"damping\":" + String(l.damping) + "}";
  }
  server.send(200, "application/json", j + "]}");
}

// The LCD stores each Polish glyph in one byte. Encode before serializing JSON.
String lcdText(const char* label) {
  String utf8;
  while (*label) {
    const uint8_t c = *label++;
    if (c >= POLISH && c < POLISH + POLISH_LETTERS) {
      utf8 += POLISH_UTF8[2 * (c - POLISH)];
      utf8 += POLISH_UTF8[2 * (c - POLISH) + 1];
    } else utf8 += (char)(c < POLISH ? c : '?');
  }
  return jsonText(utf8.c_str());
}

void sendState() {
  const InputState s = Inputs::snapshot();
  String j = "{\"levers\":[";
  for (int i = 0; i < LEVERS; i++) {
    if (i) j += ',';
    j += "{\"value\":" + String(s.axes[i] == NO_AXIS ? OUT_CENTER : s.axes[i]) + ",\"raw\":" + String(s.raw[i]);
    j += ",\"status\":" + String((int)s.status[i]) + ",\"agc\":" + String(s.agc[i]);
    if (const Source source = App::config.levers[i].source; isModule(source)) j += ",\"motor\":" + String((int)s.motors[moduleOf(source)].state) + ",\"fault\":" + String((int)s.motors[moduleOf(source)].fault);
    if (const Source source = App::config.levers[i].source; isModule(source)) {
      const auto raw = s.motors[moduleOf(source)].temperature;
      if (raw) j += ",\"temperature\":" + String(Heat::celsius(raw));
    }
    j += "}";
  }
  char buttons[17];
  hexButtons(buttons, sizeof(buttons), s.buttons);
  j += "],\"buttons\":\"" + String(buttons) + "\"" + ",\"expander\":" + String(s.expander ? "true" : "false");
  j += ",\"menuTurn\":" + String(s.menuTurn) + ",\"lightTurn\":" + String(s.lightTurn) + ",\"knobPush\":" + String(s.knobPush);
  const auto screen = Display::vehicleRows();
  if (screen.count) {
    j += ",\"vehicle\":{\"selected\":" + String(screen.selected) + ",\"mode\":";
    j += screen.confirming ? "2" : screen.choosing ? "1" : "0";
    j += ",\"rows\":[";
    for (int i = 0; i < screen.count; ++i) {
      if (i) j += ',';
      j += "[" + lcdText(screen.rows[i].label) + "," + lcdText(screen.rows[i].value) + "]";
    }
    j += "]}";
  }
  j += ",\"customMask\":" + String(s.customMask) + ",\"trialMask\":" + String(s.trialMask);
  hexButtons(buttons, sizeof(buttons), s.lampBits);
  j += ",\"lights\":\"" + String(buttons) + "\",\"lost\":" + String(s.lost);
  j += ",\"playing\":" + String(Display::gameRuns() ? "true" : "false");
  j += ",\"weakFive\":" + String(s.weakFive ? "true" : "false") + ",\"lampShort\":" + String(s.lampShort ? "true" : "false");
  j += ",\"lampVolts\":" + String(s.lampVolts ? "true" : "false");
  j += ",\"lampSupply\":" + String(s.lampSupply ? "true" : "false") + ",\"powerBoard\":" + String(s.powerBoard ? "true" : "false") + ",\"portMv\":" + String(s.portMv) + ",\"modules\":" + String(s.modules);
  j += ",\"revision\":" + String(App::revision) + ",\"sweeping\":" + String(App::sweeping() ? "true" : "false");
  j += ",\"app\":" + String(Serial || Net::streamConnected() ? "true" : "false");
  j += ",\"wifi\":" + jsonText(Net::wifiStatus().c_str()) + "}";
  server.send(200, "application/json", j);
}

/// A percentage from the form in tenths. What does not fit becomes 255 and is refused.
uint8_t tenths(const String& name) { return constrain(lroundf(server.arg(name).toFloat() * 10), 0, 255); }

constexpr const char* PLAYING = "Close the game first: this changes what the lever does.";

/// Zones and type of one lever, applied at once. Everything else needs a restart, see save.
void saveLever() {
  if (!fromConfigurator()) return;
  const int lever = server.arg("lever").toInt();
  if (lever < 0 || lever >= LEVERS) {
    server.send(400, "text/plain", "Unknown lever");
    return;
  }
  // The form has the whole lever, so an old one would undo what was changed since. An older app does not say which it read.
  if (server.hasArg("revision") && server.arg("revision") != String(App::revision)) {
    server.send(409, "text/plain", "The settings of the desk have just changed. Try again.");
    return;
  }
  Config next = App::config;
  LeverConfig& l = next.levers[lever];
  l.zone = tenths("zone");
  l.emergency = next.layout == Layout::Platform ? tenths("emergency") : 0;
  const bool brake = server.arg("brake") == "1";
  if (brake != l.brake) l.setBrake(brake);
  l.normalizeCruise();
  // Another type starts without a calibration, and without its zone a lever has no emergency brake.
  const LeverConfig& before = App::config.levers[lever];
  if (Display::gameRuns() && (l.brake != before.brake || !l.emergency != !before.emergency)) {
    server.send(400, "text/plain", PLAYING);
    return;
  }
  if (const char* problem = next.problem()) {
    server.send(400, "text/plain", problem);
    return;
  }
  App::config = next;
  Inputs::setLever(lever, l);
  App::save();
  server.send(200, "text/plain", "OK");
}

// Only choose a built-in curve. No write can command a position or override a drive limit.
void saveHaptics() {
  if (!fromConfigurator()) return;
  if (server.arg("revision") != String(App::revision)) return server.send(409, "text/plain", "Reload settings");
  auto number = [](const char* key, int low, int high) {
    const String text = server.arg(key);
    const long n = text.toInt();
    return n >= low && n <= high && String(n) == text ? (int)n : -1;
  };
  const int i = number("lever", 0, LEVERS - 1), feel = number("feel", 0, FEEL_COUNT);
  const int strength = number("strength", 25, 100), damping = number("damping", 0, 100);
  if (i < 0 || feel < 0 || strength < 0 || damping < 0 || App::config.layout != Layout::Platform)
    return server.send(400, "text/plain", "Invalid haptics");
  if (Display::gameRuns() || App::sweeping()) return server.send(409, "text/plain", PLAYING);
  LeverConfig& l = App::config.levers[i];
  if (!isModule(l.source) || !l.fits(feel))
    return server.send(400, "text/plain", "Wrong lever");
  const InputState s = Inputs::snapshot();
  const MotorView& m = s.motors[moduleOf(l.source)];
  // A missing manual neutral blocks the axis, but the motor still needs its curve to locate the detent.
  const bool needsZero = !l.brake && !l.has(CAL_NEUTRAL) && s.status[i] == LeverStatus::NotCalibrated;
  if (feel && (!l.hasRange() || !Drive::goodTravel(l.low, l.high) || (s.status[i] != LeverStatus::Ok && !needsZero) ||
               !s.powerBoard || !s.lampSupply || s.lampShort || s.weakFive || m.fault != MotorFault::None ||
               m.state != MotorState::Running || !m.temperature || m.temperature >= Heat::FADE))
    return server.send(409, "text/plain", "Drive not ready");
  App::changeFeel(l, feel);
  l.strength = strength;
  l.damping = damping;
  Inputs::setLever(i, l);
  App::save();
  server.send(200, "text/plain", "OK");
}

/// An overlay never writes to the flash or changes the calibration.
void setCurve() {
  if (!fromConfigurator()) return;
  auto number = [](const char* key, int low, int high) {
    const String text = server.arg(key);
    const long n = text.toInt();
    return n >= low && n <= high && String(n) == text ? (int)n : -1;
  };
  const int i = number("lever", 0, LEVERS - 1);
  if (i < 0 || App::config.layout != Layout::Platform) return server.send(400, "text/plain", "Wrong lever");
  const String mode = server.arg("mode");
  if (mode == "stop") {
    Inputs::setCurve(i, nullptr);
    ++App::revision;  // invalidate any request prepared before Stop
    return server.send(200, "text/plain", "OK");
  }
  if (server.arg("revision") != String(App::revision)) return server.send(409, "text/plain", "Reload settings");
  if (mode != "apply" && mode != "trial") return server.send(400, "text/plain", "Invalid curve");
  if (Display::gameRuns() || App::sweeping() || App::config.gamepad || !(Serial || Net::streamConnected()))
    return server.send(409, "text/plain", "Drive not ready");
  const auto& l = App::config.levers[i];
  ForceCurve curve;
  curve.base = number("base", 1, FEEL_COUNT);
  curve.strength = number("strength", 25, 100);
  curve.damping = number("damping", 0, 100);
  curve.trial = mode == "trial";
  const String points = server.arg("points");
  if (points.length() > 1520 || points.length() != strlen(points.c_str()) || !curve.parse(points.c_str()) || !curve.fits(l)) return server.send(400, "text/plain", "Invalid curve");
  const InputState s = Inputs::snapshot();
  const MotorView& m = s.motors[moduleOf(l.source)];
  if (s.trialMask || !Drive::goodTravel(l.low, l.high) || s.status[i] != LeverStatus::Ok ||
      !s.powerBoard || !s.lampSupply || s.lampShort || s.weakFive || m.fault != MotorFault::None ||
      m.state != MotorState::Running || !m.temperature || m.temperature >= Heat::FADE ||
      (l.brake || l.cruiseFromStop() ? s.axes[i] != 0 : s.axes[i] != OUT_CENTER))
    return server.send(409, "text/plain", "Drive not ready");
  Inputs::setCurve(i, &curve);
  ++App::revision;
  server.send(200, "text/plain", "OK");
}

const char* calibrate() {
  const int lever = server.arg("lever").toInt();
  const String point = server.arg("point");
  if (lever < 0 || lever >= LEVERS) return "Unknown lever";
  if (Display::gameRuns()) return PLAYING;
  if (point == "reset") {
    App::resetLever(lever);
    return nullptr;
  }
  const CalPoint p = point == "low" ? CAL_LOW : point == "high" ? CAL_HIGH : CAL_NEUTRAL;
  if (p == CAL_NEUTRAL && point != "neutral") return "Unknown calibration point";
  switch (App::calibrate(lever, p)) {
    case App::Calibration::Stored: return nullptr;
    case App::Calibration::NoManualNeutral: return "This lever does not use a manual neutral point.";
    case App::Calibration::MissingStops: return "Store both end stops before neutral.";
    case App::Calibration::NeutralAtStop: return "Neutral is too close to an end stop.";
    case App::Calibration::Travel: return "Check the sensor and store both hard stops again.";
    default: return "The lever sensor does not answer";
  }
}

// ---- The page. htmx asks for parts of it and swaps them in.

/// The settings in use, in the language the page is shown in: a chosen one is not saved yet.
Config inUse() {
  Config c = App::config;
  if (server.hasArg("language")) c.language = server.arg("language") == "1" ? Language::English : Language::Polish;
  return c;
}

PageInfo pageInfo(bool networks = true) {
  const WifiView wifi = Net::wifi(networks);
  // Who comes over the setup network wants the Wi-Fi page.
  const int tab = server.hasArg("tab") ? constrain(server.arg("tab").toInt(), 0, 4) : wifi.setup ? 2 : 0;
  return {App::boardName(), FIRMWARE_VERSION, Serial || Net::streamConnected(), wifi, App::revision, tab, (int)server.arg("view").toInt()};
}

void sendHtml(const std::string& html, int code = 200) {
  server.sendHeader("Cache-Control", "no-store");
  server.send(code, "text/html; charset=utf-8", html.c_str());
}

/// One answer next to the save button.
void answer(const char* text, const char* look, const char* extra = "") {
  const Config c = inUse();
  const InputState s = Inputs::snapshot();
  const PageInfo info = pageInfo();
  sendHtml(Page(c, c, s, info).message(text, look, extra), !strcmp(look, "bad") ? 400 : 200);
}

void sendPage(const Config& shown, bool draft, const char* head = "") {
  // Networks are looked for by themselves, unless there is a connection.
  if (const WifiView w = Net::wifi(true); !draft && !w.connected && w.found.empty()) Net::scanWifi();
  const InputState s = Inputs::snapshot();
  const PageInfo info = pageInfo();
  sendHtml(head + Page(shown, App::config, s, info).all(draft, draft && server.arg("spoken") == String((int)shown.language)));
}

void sendWifi(bool choose) {
  const Config c = inUse();
  const InputState s = Inputs::snapshot();
  const PageInfo info = pageInfo();
  sendHtml(Page(c, c, s, info).wifi(choose));
}

void joinWifi() {
  if (!fromConfigurator()) return;
  const String ssid = server.arg("ssid"), pass = server.arg("pass");
  const char* problem = !ssid.length() || ssid.length() >= sizeof(Config::ssid)                   ? "The network name has 1 to 32 characters"
                        : pass.length() && (pass.length() < 8 || pass.length() >= sizeof(Config::pass)) ? "A Wi-Fi password has 8 to 63 characters"
                                                                                                  : nullptr;
  if (problem) return answer(problem, "bad");
  Net::joinWifi(ssid.c_str(), pass.c_str());
  answer("", "");  // the live part shows how it goes
}

void sendLive() {
  const Config c = inUse();
  const InputState s = Inputs::snapshot();
  const PageInfo info = pageInfo(false);
  // Changed on the screen or in DragonBridge: the page draws itself again, unless something in it is not saved yet.
  if (server.arg("revision") != String(App::revision)) server.sendHeader("HX-Trigger", "changed");
  sendHtml(Page(c, c, s, info).live());
}

/// Also asks the buses again, so that the next answer shows a repair.
void sendDiagnosis() {
  const Config c = inUse();
  const InputState s = Inputs::snapshot();
  const PageInfo info = pageInfo(false);
  sendHtml(Page(c, c, s, info).diagnosis(Inputs::health(), App::health()));
  Inputs::scanBuses();
}

/// The settings with the choices of the form, not checked yet.
Config fromForm() {
  Config next = App::config;
  next.layout = server.arg("layout") == "1" ? Layout::Platform : Layout::Panel;
  next.gamepad = server.arg("gamepad") == "1";
  next.language = server.arg("language") == "1" ? Language::English : Language::Polish;
  if (server.hasArg("brightness")) next.brightness = constrain(server.arg("brightness").toInt(), 0, 255);
  if (server.hasArg("volume")) next.volume = constrain(server.arg("volume").toInt(), 0, 255);
  if (server.hasArg("dimLamps")) next.dimLamps = server.arg("dimLamps") == "1";
  // The two layouts have different sensors: start from what each one has.
  if (next.layout == Layout::Platform) next.glow = server.arg("glow") == "1";
  const bool rewired = server.arg("was") != String((int)next.layout);
  Config fresh;
  fresh.defaults(next.layout);
  for (int i = 0; i < LEVERS; i++) {
    const String n(i);
    LeverConfig& l = next.levers[i];
    // A lever that is not in the form is not used.
    const Source source = rewired ? fresh.levers[i].source : (Source)constrain(server.arg("source" + n).toInt(), 0, 255);
    // Another lever gets the feel it usually has, not the one the form still shows.
    const bool turned = source != l.source || (server.arg("brake" + n) == "1") != l.brake;
    if (source != l.source) l.reset(source);
    if (!server.hasArg("source" + n)) continue;
    const bool brake = server.arg("brake" + n) == "1";
    if (brake != l.brake) l.setBrake(brake);
    l.zone = tenths("zone" + n);
    if (server.hasArg("feel" + n) && !turned) App::changeFeel(l, constrain(server.arg("feel" + n).toInt(), 0, 255));
    // The form still shows the zone of the feel before: only one that the user moved counts.
    const uint8_t emergency = tenths("emergency" + n);
    if (emergency != App::config.levers[i].emergency) l.emergency = emergency;
    l.normalizeCruise();
  }
  // Only the desk has a fixed emergency button for the end of a lever.
  if (next.layout != Layout::Platform) {
    for (LeverConfig& l : next.levers) l.emergency = 0;
  }
  next.direction = next.layout != Layout::Platform ? Source::Off : rewired ? fresh.direction : (Source)constrain(server.arg("direction").toInt(), 0, 255);
  return next;
}

void save() {
  if (!fromConfigurator()) return;
  if (Display::gameRuns()) return answer("Close the game first: the desk restarts after saving, and its levers look for their zero.", "bad");
  if (server.arg("revision") != String(App::revision)) return answer("The settings were changed on the screen or in DragonBridge. Reload the page and try again.", "bad");
  Config next = fromForm();
  const char* problem = next.problem();
  // The wrong wiring drives pins that are connected to ground.
  const bool desk = Inputs::snapshot().desk;
  if (!problem && next.layout != App::config.layout && desk != (next.layout == Layout::Platform)) {
    problem = desk ? "This is the main board of the modular desk, its wiring cannot be changed" : "The main board of the modular desk does not answer";
  }
  for (const LeverConfig& l : next.levers) {
    if (!problem && isModule(l.source) && !l.fits(l.feel)) problem = "This feel belongs to the other type of lever";
  }
  if (problem) return answer(problem, "bad");

  next.assigned = true;
  App::config = next;
  App::save();
  // Asks for the page until the controller is back.
  answer("Saved. The controller restarts.", "ok stay", " hx-get=\"/page\" hx-trigger=\"every 3s\" hx-target=\"#page\" hx-swap=\"outerHTML\"");
  App::restartSoon();
}

void storePoint() {
  if (!fromConfigurator()) return;
  // The button sends the whole form: a new sensor or type has no calibration yet.
  const int lever = constrain(server.arg("lever").toInt(), 0, LEVERS - 1);
  const LeverConfig& l = App::config.levers[lever];
  const String n(lever);
  if (server.arg("source" + n).toInt() != (int)l.source || (server.arg("brake" + n) == "1") != l.brake) return answer("Save the change first, then calibrate the lever.", "bad");
  if (server.hasArg("feel" + n) && server.arg("feel" + n).toInt() != l.feel) return answer("Save the change first, then calibrate the lever.", "bad");
  if (const char* problem = calibrate()) return answer(problem, "bad");
  const Config c = inUse();
  const InputState s = Inputs::snapshot();
  const PageInfo info = pageInfo();
  const Page page(c, c, s, info);
  // The rest of the form stays as it is, only its revision moves on.
  sendHtml(page.points(lever, true) + page.revision() + page.message("Stored", "ok"));
}

/// Over Wi-Fi the desk asks for its password. The app sends it in a header of its own, a browser asks the user.
bool allowed() {
  if (!ourName()) return server.send(403, "text/plain", "Open the desk by its own address"), false;
  if (Net::trusted(server.client().localIP(), server.client().remoteIP())) return true;
  if (sameKey(App::config.key, server.header("X-DragonBridge-Key").c_str())) return true;
  if (App::config.key[0] && server.authenticate(Net::USER, App::config.key)) return true;
  server.requestAuthentication(BASIC_AUTH, Net::USER, Texts::text("The name is dragonbridge. The password is on the screen of the desk, on the page Status.", App::config.language == Language::Polish));
  return false;
}

/// Every address of the server is behind the password, a new one too.
void on(const char* path, HTTPMethod method, void (*answer)()) {
  server.on(path, method, [answer] {
    if (allowed()) answer();
  });
}
void on(const char* path, void (*answer)()) { on(path, HTTP_GET, answer); }

}  // namespace

void Web::begin() {
  on("/", [] { sendPage(App::config, false, HEAD); });
  on("/desk.css", [] {
    server.sendHeader("Cache-Control", "no-cache");
    server.send_P(200, "text/css; charset=utf-8", STYLES);
  });
  on("/htmx-4.0.2.js", [] {
    server.sendHeader("Cache-Control", "public, max-age=31536000, immutable");
    server.send_P(200, "text/javascript", HTMX);
  });
  on("/page", HTTP_GET, [] { sendPage(App::config, false); });
  on("/live", HTTP_GET, sendLive);
  on("/draft", HTTP_POST, [] {
    if (fromConfigurator()) sendPage(fromForm(), true);
  });
  on("/changed", HTTP_POST, [] {
    if (!fromConfigurator()) return;
    const Config c = inUse();
    const InputState s = Inputs::snapshot();
    const PageInfo info = pageInfo(false);
    sendHtml(Page(c, c, s, info).changed([](const char* name) { return std::string(server.arg(name).c_str()); }));
  });
  on("/save", HTTP_POST, save);
  on("/point", HTTP_POST, storePoint);
  on("/wifi", HTTP_GET, [] {
    const bool choose = server.arg("choose") == "1";
    if (choose && Net::wifi(true).found.empty()) Net::scanWifi();
    sendWifi(choose);
  });
  on("/wifi/password", HTTP_GET, [] { sendHtml(Page::passwordField(server.arg("needed") == "1", server.arg("show") == "1")); });
  on("/wifi/scan", HTTP_POST, [] {
    if (!fromConfigurator()) return;
    Net::scanWifi();
    sendWifi(true);
  });
  on("/wifi/join", HTTP_POST, joinWifi);
  on("/wifi/forget", HTTP_POST, [] {
    if (!fromConfigurator()) return;
    Net::forgetWifi();
    Net::scanWifi();
    sendWifi(false);
  });
  on("/wifi/key", HTTP_POST, [] {
    if (!fromConfigurator()) return;
    Net::newKey();
    sendWifi(false);
  });
  on("/lamps", HTTP_POST, [] {
    if (!fromConfigurator()) return;
    if (server.hasArg("only")) Inputs::lightLamp(constrain(server.arg("only").toInt(), 0, 63));
    else Inputs::startLampTest(constrain(server.arg("count").toInt(), 0, MAX_LAMPS));
    answer("", "");
  });
  on("/diagnosis", HTTP_GET, sendDiagnosis);
  on("/picture", HTTP_POST, [] {
    if (!fromConfigurator()) return;
    Display::testPicture();
    answer("The desk shows the picture for a minute, or until you use a knob.", "ok");
  });
  on("/boot", HTTP_POST, [] {
    if (!fromConfigurator()) return;
    answer("The Pico is now a USB drive", "ok");
    delay(200);
    watchdog_disable();  // it must not end the update
    rp2040.rebootToBootloader();
  });

  // For the app, crates/bridge/src/commands/controller.rs.
  on("/api/config", HTTP_GET, sendConfig);
  on("/api/state", HTTP_GET, sendState);
  on("/api/curve", HTTP_POST, setCurve);
  on("/api/haptics", HTTP_POST, saveHaptics);
  on("/api/test-lamps", HTTP_POST, [] {
    if (!fromConfigurator()) return;
    const String enabled = server.arg("enabled");
    if (enabled != "1" && enabled != "0") return server.send(400, "text/plain", "Invalid test");
    if (enabled == "1") {
      const InputState s = Inputs::snapshot();
      if (Display::gameRuns() || App::sweeping() || !s.lampSupply || s.lampShort || s.weakFive || App::config.layout != Layout::Platform)
        return server.send(409, "text/plain", "Lamp test unavailable");
    }
    Inputs::startLampTest(enabled == "1" ? MAX_LAMPS : 0);
    server.send(200, "text/plain", "OK");
  });
  on("/api/lever", HTTP_POST, saveLever);
  on("/api/calibrate", HTTP_POST, [] {
    if (!fromConfigurator()) return;
    const char* problem = calibrate();
    server.send(problem ? 400 : 200, "text/plain", problem ? problem : "OK");
  });
  server.collectHeaders("X-DragonBridge", "X-DragonBridge-Key");
  server.begin();
}

void Web::loop() { server.handleClient(); }
