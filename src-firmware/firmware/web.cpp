#include "web.h"
#include <WebServer.h>
#include <WiFi.h>
#include <hardware/watchdog.h>
#include "app.h"
#include "display.h"
#include "inputs.h"
#include "net.h"
#include "page.h"

namespace {

const char HEAD[] =
#include "head.html.h"
    ;
const char HTMX[] =
#include "htmx.js.h"
    ;

WebServer server(80);

String jsonText(const char* text) {
  String out = "\"";
  for (; *text; text++) {
    const char c = *text;
    if (c == '"' || c == '\\') out += '\\';
    if ((uint8_t)c >= 0x20) out += c;
  }
  return out + '"';
}

/// Another site open in the browser can post a form here, but it cannot add this header. A site that points its own
/// name at this address could, but its name is not ours.
bool fromConfigurator() {
  String host = server.hostHeader();
  if (const int port = host.indexOf(':'); port >= 0) host = host.substring(0, port);
  bool ours = host == "192.168.7.1" || host == Net::SETUP_ADDRESS || host.equalsIgnoreCase(String(Net::HOST) + ".local");
#ifdef PICO_CYW43_SUPPORTED
  ours = ours || host == WiFi.localIP().toString();
#endif
  if (ours && server.header("X-DragonBridge") == "1") return true;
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
  j += ",\"brightness\":" + String(c.brightness);
  j += ",\"language\":" + String((int)c.language) + ",\"direction\":" + String((int)c.direction);
  j += ",\"ssid\":" + jsonText(c.ssid) + ",\"hasPass\":" + (c.pass[0] ? "true" : "false") + ",\"levers\":[";
  for (int i = 0; i < LEVERS; i++) {
    const LeverConfig& l = c.levers[i];
    if (i) j += ',';
    j += "{\"source\":" + String((int)l.source) + ",\"points\":" + String(l.points) + ",\"zone\":" + String(l.zone / 10.0f, 1) + ",\"emergency\":" + String(l.emergency / 10.0f, 1) + ",\"brake\":" + String((int)l.brake) + ",\"feel\":" + String((int)l.feel);
    j += ",\"low\":" + String(l.low) + ",\"neutral\":" + String(l.neutral) + ",\"high\":" + String(l.high) + "}";
  }
  j += "],\"feels\":[";
  for (const Feel& f : FEELS) j += (&f == FEELS ? "" : ",") + jsonText(f.name);
  server.send(200, "application/json", j + "]}");
}

void sendState() {
  const InputState s = Inputs::snapshot();
  String j = "{\"levers\":[";
  for (int i = 0; i < LEVERS; i++) {
    if (i) j += ',';
    j += "{\"value\":" + String(s.axes[i] == NO_AXIS ? OUT_CENTER : s.axes[i]) + ",\"raw\":" + String(s.raw[i]);
    j += ",\"status\":" + String((int)s.status[i]) + ",\"agc\":" + String(s.agc[i]);
    const HapticView& v = s.haptic[i];
    j += ",\"motor\":" + String((int)v.status) + ",\"motorReason\":" + String((int)v.reason) + ",\"motorProgress\":" + String((int)v.progress);
    if (App::config.levers[i].haptic()) {
      const HapticText& text = hapticText(v);
      const bool polish = App::config.language == Language::Polish;
      String orders;
      if (offersAgain(v)) orders += ",\"again\"";
      if (offersSetup(v)) orders += ",\"setup\"";
      if (offersUpdate(v)) orders += ",\"update\"";
      String now = Texts::text(text.text, polish);
      if (lacksSpring(App::config.levers[i], v)) now += String(" ") + Texts::text(NO_SPRING, polish);
      if (v.unsaved) now += String(" ") + Texts::text(UNSAVED, polish);
      j += ",\"motorLook\":" + String((int)text.look) + ",\"motorText\":" + jsonText(now.c_str()) + ",\"motorFix\":" + jsonText(Texts::text(text.fix, polish));
      j += ",\"motorOrders\":[" + orders.substring(1) + "]";
    }
    j += "}";
  }
  char buttons[17];
  hexButtons(buttons, sizeof(buttons), s.buttons);
  j += "],\"buttons\":\"" + String(buttons) + "\"" + ",\"expander\":" + String(s.expander ? "true" : "false");
  j += ",\"lampSupply\":" + String(s.lampSupply ? "true" : "false") + ",\"powerBoard\":" + String(s.powerBoard ? "true" : "false") + ",\"portMv\":" + String(s.portMv) + ",\"modules\":" + String(s.modules);
  j += ",\"revision\":" + String(App::revision) + ",\"sweeping\":" + String(App::sweeping() ? "true" : "false");
  j += ",\"app\":" + String(Serial || Net::streamConnected() ? "true" : "false");
  j += ",\"wifi\":" + jsonText(Net::wifiStatus().c_str()) + "}";
  server.send(200, "application/json", j);
}

/// A percentage from the form in tenths. What does not fit becomes 255 and is refused.
uint8_t tenths(const String& name) { return constrain(lroundf(server.arg(name).toFloat() * 10), 0, 255); }

/// The type and the feel of a lever. With another type the form still has the feel of the old one: only a new choice counts.
void setKind(LeverConfig& l, bool brake, int feel) {
  const int old = l.feel;
  if (brake != l.brake) l.setBrake(brake);
  // An app that read the settings before the haptic board was found still says 0.
  if (l.feel && feel && feel != old) l.feel = constrain(feel, 1, 255);
}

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
  setKind(l, server.arg("brake") == "1", server.arg("feel").toInt());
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

/// Store a position of a lever or reset it. Returns the problem, or nullptr.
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
  const bool ok = (p != CAL_NEUTRAL || point == "neutral") && App::calibrate(lever, p);
  return ok ? nullptr : "The lever sensor does not answer";
}

/// Asks the motor of a lever for something. Returns the problem, or nullptr.
const char* orderMotor() {
  const int lever = server.arg("lever").toInt();
  const String what = server.arg("order");
  if (lever < 0 || lever >= LEVERS) return "Unknown lever";
  if (!App::config.levers[lever].feel) return "This lever has no motor";
  const auto order = what == "setup" ? Inputs::HapticOrder::Setup : what == "update" ? Inputs::HapticOrder::Update : Inputs::HapticOrder::Again;
  const HapticView v = Inputs::snapshot().haptic[lever];
  if (order == Inputs::HapticOrder::Setup && !offersSetup(v)) return "The motor cannot do that now";
  if (Inputs::orderHaptic(lever, order)) return nullptr;
  return order == Inputs::HapticOrder::Update ? "Close the game first: the motor is off during its update." : "Close the game first: the lever would move by itself.";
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
  // The two layouts have different sensors: start from what each one has.
  const bool rewired = server.arg("was") != String((int)next.layout);
  Config fresh;
  fresh.defaults(next.layout);
  for (int i = 0; i < LEVERS; i++) {
    const String n(i);
    LeverConfig& l = next.levers[i];
    // A lever that is not in the form is not used.
    const Source source = rewired ? fresh.levers[i].source : (Source)constrain(server.arg("source" + n).toInt(), 0, 255);
    if (source != l.source) l.reset(source);
    if (!server.hasArg("source" + n)) continue;
    setKind(l, server.arg("brake" + n) == "1", server.arg("feel" + n).toInt());
    l.zone = tenths("zone" + n);
    l.emergency = tenths("emergency" + n);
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
  if (server.arg("revision") != String(App::revision)) return answer("The settings were changed on the screen or in DragonBridge. Reload the page and try again.", "bad");
  Config next = fromForm();
  const char* problem = next.problem();
  // The wrong wiring drives pins that are connected to ground.
  const bool desk = Inputs::snapshot().desk;
  if (!problem && next.layout != App::config.layout && desk != (next.layout == Layout::Platform)) {
    problem = desk ? "This is the main board of the modular desk, its wiring cannot be changed" : "The main board of the modular desk does not answer";
  }
  if (problem) return answer(problem, "bad");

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
  on("/htmx-4.0.2.js", [] {
    server.sendHeader("Cache-Control", "public, max-age=31536000, immutable");
    server.send_P(200, "text/javascript", HTMX);
  });
  on("/page", HTTP_GET, [] { sendPage(App::config, false); });
  on("/live", HTTP_GET, sendLive);
  on("/draft", HTTP_POST, [] {
    if (fromConfigurator()) sendPage(fromForm(), true);
  });
  on("/save", HTTP_POST, save);
  on("/point", HTTP_POST, storePoint);
  on("/wifi", HTTP_GET, [] {
    const bool choose = server.arg("choose") == "1";
    if (choose && Net::wifi(true).found.empty()) Net::scanWifi();
    sendWifi(choose);
  });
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
  on("/motor", HTTP_POST, [] {
    if (!fromConfigurator()) return;
    const char* problem = orderMotor();
    answer(problem ? problem : "", problem ? "bad" : "");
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

  // For the app, src-tauri/src/commands/controller.rs.
  on("/api/config", HTTP_GET, sendConfig);
  on("/api/state", HTTP_GET, sendState);
  on("/api/lever", HTTP_POST, saveLever);
  on("/api/calibrate", HTTP_POST, [] {
    if (!fromConfigurator()) return;
    const char* problem = calibrate();
    server.send(problem ? 400 : 200, "text/plain", problem ? problem : "OK");
  });
  on("/api/motor", HTTP_POST, [] {
    if (!fromConfigurator()) return;
    const char* problem = orderMotor();
    server.send(problem ? 400 : 200, "text/plain", problem ? problem : "OK");
  });
  server.collectHeaders("X-DragonBridge", "X-DragonBridge-Key");
  server.begin();
}

void Web::loop() { server.handleClient(); }
