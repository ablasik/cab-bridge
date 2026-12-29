// The settings page as HTML, made here and swapped into the browser by htmx. No hardware, so it is tested on the PC.
#pragma once
#include <string>
#include "diagnosis.h"
#include "inputs.h"
#include "motor_text.h"
#include "texts.h"
#include "wifi.h"

/// What the page shows besides the settings and the inputs.
struct PageInfo {
  const char* board;
  const char* version;
  bool app;  // DragonBridge is connected
  WifiView wifi;
  uint32_t revision;
  int tab, view;  // open page and lever
};

class Page {
public:
  /// `shown` is what the form holds, `saved` what the controller works with.
  Page(const Config& shown, const Config& saved, const InputState& state, const PageInfo& info) : c(shown), saved(saved), s(state), info(info) {}

  /// The whole page. A draft holds choices that are not saved yet.
  std::string all(bool draft, bool keepWifi = false) const {
    const bool desk = c.layout == Layout::Platform;
    std::string h;
    h.reserve(24000);
    h += "<div id=\"page\" lang=\"" + std::string(c.language == Language::Polish ? "pl" : "en") +
         "\" hx-get=\"/page\" hx-trigger=\"changed[!document.querySelector('.dirty')] from:body\" hx-target=\"#page\" hx-swap=\"outerHTML\">";
    // The levers in use and one more to add. The button panel has three.
    std::string views;
    int shown[LEVERS], count = 0;
    bool spare = false;
    for (int i = 0; i < (desk ? LEVERS : PANEL_LEVERS); i++) {
      const bool off = c.levers[i].source == Source::Off;
      if (desk && off && spare) continue;
      spare |= off;
      shown[count++] = i;
    }
    int view = shown[0];
    for (int k = 0; k < count; k++) view = shown[k] == info.view ? info.view : view;
    for (int k = 0; k < count; k++) {
      const int i = shown[k];
      const std::string n = std::to_string(i);
      views += "<input type=\"radio\" name=\"view\" id=\"view" + n + "\" value=\"" + n + "\"" + (i == view ? " checked" : "") + " class=\"off\" aria-label=\"" + t("Lever") + " " + std::to_string(i + 1) + "\">";
    }
    // Outside the form: another lever on the page is no change.
    h += nav() + "<main>" + views + "<form id=\"form\" hx-post=\"/save\" hx-swap=\"none\">";
    h += revision(false) + hidden("was", (int)c.layout) + hidden("spoken", (int)c.language);

    h += "<div class=\"pane pane0\">";
    for (int k = 0; k < count; k++) h += lever(shown[k], shown, count);
    h += "</div>";

    h += "<div class=\"pane pane1 list\"><h2>" + t("Buttons") + "</h2>" + hint("Press a physical button to see its input number.") + modules() + buttons();
    if (desk) {
      h += "<div class=\"setting\"><h3>" + t("Lamp test") + "</h3>" + hint("Works without the game and ends by itself after two minutes. It needs the charger with 20 V.") + "<div class=\"row\">";
      h += lampTest(1, "One lamp") + lampTest(24, "All lamps") + lampTest(0, "End the test") + "</div></div>";
    }
    h += "</div>";

    h += "<div class=\"pane pane3 list\"><h2>" + t("Settings") + "</h2>" + hint("These changes take effect after saving and restarting the desk.");
    h += "<p class=\"board\">" + std::string(info.board) + " · " + t("firmware") + " " + info.version + "</p>";
    h += item("Language", "DragonBridge sets the language of the screen while it is connected.") + select("language", DRAFT) + option(0, c.language, "Polski") + option(1, c.language, "English") + "</select></label>";
    h += item("Wiring") + select("layout", DRAFT) + option(0, c.layout, t("Direct button panel")) + option(1, c.layout, t("Modular desk")) + "</select></label>";
    if (desk) {
      h += item("Direction buttons", "Lever modules are counted from the control module, as set on their switch MODULE NO.") + select("direction") + option(0, c.direction, t("Not used"));
      for (int m = 0; m < MODULES; m++) h += !hasPlace(m) ? "" : option((int)fromModule(m), c.direction, sourceName(fromModule(m)));
      h += "</select></label>" + level("Screen brightness", "brightness", c.brightness, 5, 5);
      h += level("Volume of the buzzer", "volume", c.volume, 0, 10, "It sounds with the lamps SHP and CA and at a new fault. 0 is silent.");
      h += item("Button lamps") + select("dimLamps") + option(0, c.dimLamps, t("Bright")) + option(1, c.dimLamps, t("Dim")) + "</select></label>";
      h += item("Night glow", "Buttons whose lamp is off glow faintly, to find them in the dark.") + "<input type=\"checkbox\" class=\"switch\" name=\"glow\" value=\"1\"" + std::string(c.glow ? " checked" : "") + "></label>";
    }
    h += item("USB gamepad", "For MaSzyna. Leave it off in SimRail: DragonBridge already controls the train there, and the game would get every input twice.") +
         "<input type=\"checkbox\" class=\"switch\" name=\"gamepad\" value=\"1\"" + std::string(c.gamepad ? " checked" : "") + "></label>";
    h += "<details class=\"adjust\"><summary>" + t("Firmware update") + "</summary><div>" + hint("The Pico restarts as a USB drive. Copy the new file onto it: dragonbridge-pico2w.uf2 for a Pico 2 W, dragonbridge-pico2.uf2 for a Pico 2. This needs a USB cable to a computer. To cancel, unplug the desk. If the desk stays dead because copying broke off: unplug the charger, leave the cable to the computer in DATA, open the desk, hold BOOTSEL on the Pico while you plug the charger into POWER, and copy the file again.") + "</div>";
    h += "<button type=\"button\" hx-post=\"/boot\" hx-swap=\"none\" hx-confirm=\"" + t("Restart as a USB drive? The controls stop until the new firmware is copied.") + "\">" + t("Restart") + "</button></details></div>";

    h += dirty(draft) + "<div class=\"savebar\" hx-post=\"/changed\" hx-trigger=\"input from:#form throttle:100ms\" hx-swap=\"none\" hx-sync=\"this:queue last\"><span role=\"status\">" + t("Unsaved changes") + "</span><button type=\"button\" hx-get=\"/page\" hx-target=\"#page\" hx-swap=\"outerHTML\">" + t("Undo") + "</button><button class=\"main\">" + t("Save and restart") + "</button></div></form>";
    if (info.wifi.possible) h += "<div class=\"pane pane2 list\">" + wifi(false, keepWifi) + "</div>";
    // Asks for its content only while it is open: that is as much work as the rest of the page.
    h += "<div class=\"pane pane4 list\" hx-get=\"/diagnosis\" hx-trigger=\"every 1s [document.getElementById('tab4').checked]\" hx-swap=\"innerMorph\"><h2>" + t("Diagnosis") + "</h2><p class=\"row\"><i class=\"spin\"></i>" + t("Looking for the boards.") + "</p></div>";
    return h + "</main><p id=\"message\" role=\"status\"></p></div>";
  }

  /// The answer to a change in the form: the save bar, and the numbers next to the sliders. `arg` reads the form.
  template <class Arg>
  std::string changed(Arg arg) const {
    std::string h = dirty(true, true);
    const auto number = [&](const std::string& name, bool whole) {
      const std::string value = arg(name.c_str());
      if (!value.empty()) h += output(name, whole ? std::to_string(atoi(value.c_str())) : tenths(lround(atof(value.c_str()) * 10)), true);
    };
    number("brightness", true);
    number("volume", true);
    for (int i = 0; i < LEVERS; i++) number("zone" + std::to_string(i), false), number("emergency" + std::to_string(i), false);
    return h;
  }

  /// The field for a Wi-Fi password. What is typed stays in the browser: only the type of the field is swapped.
  static std::string passwordField(bool needed, bool shown = false) {
    return "<input name=\"pass\" type=\"" + std::string(shown ? "text" : "password") + "\" minlength=\"8\" maxlength=\"63\" autocomplete=\"off\"" + (needed ? " required" : "") + ">";
  }

  /// The parts that move, several times a second.
  std::string live() const {
    std::string h;
    h.reserve(6000);
    h += link(true) + buttons(true) + modules(true);
    if (info.wifi.possible) h += wifiState(true);
    for (int i = 0; i < LEVERS; i++) {
      if (saved.levers[i].source != Source::Off) h += picture(i, true) + value(i, true) + track(i, true) + motor(i, true) + stale(i, true);
    }
    return h;
  }

  /// What is wrong with the hardware, faults first, then every check in the order of the first power-up.
  std::string diagnosis(const Health& health, const SystemHealth& system) const {
    static constexpr const char* PARTS[] = {"Boards", "Power", "Levers", "Buttons and lamps", "Screen", "Controller"};
    const Diagnosis d(c, s, health, system);
    const int bad = d.count(Verdict::Bad), warn = d.count(Verdict::Warn), open = d.count(Verdict::Try);
    std::string h;
    h.reserve(20000);
    h += "<h2>" + t("Diagnosis") + "</h2><p class=\"checks\" role=\"status\">";
    const auto number = [&](Verdict v, int n, const char* text) { h += "<span class=\"" + std::string(LOOKS[(int)v]) + "\">" + icon(v) + t(text) + ": <b class=\"num\">" + std::to_string(n) + "</b></span>"; };
    number(Verdict::Bad, bad, "faults");
    number(Verdict::Warn, warn, "warnings");
    number(Verdict::Try, open, "to try");
    number(Verdict::Ok, d.count(Verdict::Ok), "good");
    h += "</p>" + hint(bad ? "Repair the first fault, then look again: it can be the reason for the others. Unplug the desk before you touch a board."
                       : open || warn ? "No fault found so far. Try what is still open: the desk notices it by itself."
                                      : "Everything the desk can check is good.");
    if (bad || warn) {
      h += "<h3 class=\"part\">" + t("Repair first") + "</h3>";
      for (Verdict v : {Verdict::Bad, Verdict::Warn}) {
        for (const Check& check : d.checks) h += check.verdict == v ? row(check, health.lamp) : "";
      }
    }
    for (int p = 0; p < (int)Part::Count; p++) {
      bool first = true;
      for (const Check& check : d.checks) {
        if ((int)check.part != p || check.verdict == Verdict::Warn || check.verdict == Verdict::Bad) continue;
        if (first) {
          h += "<h3 class=\"part\">" + t(PARTS[p]) + "</h3>";
          if (p == (int)Part::Buttons && c.layout == Layout::Platform) h += hint("Press every button once. “Lamp” lights only the lamp of that button, for two minutes: the desk cannot see whether it is lit. If it stays dark, turn the button so that its + pin is at the printed +.");
        }
        first = false;
        h += row(check, health.lamp);
      }
    }
    return h;
  }

  /// Wi-Fi works at once, without the save button. `choose` lists the networks although there is a connection, `keep`
  /// leaves the section in the browser as it is, with a password that is being typed.
  std::string wifi(bool choose, bool keep = false) const {
    const WifiView& w = info.wifi;
    // While the desk is searching the section asks again.
    std::string h = "<section id=\"wifi\" hx-target=\"#wifi\" hx-swap=\"outerHTML\"" + std::string(keep ? " hx-preserve" : "");
    if (w.scanning) h += " hx-get=\"/wifi" + std::string(choose ? "?choose=1" : "") + "\" hx-trigger=\"every 1s\"";
    h += "><h2>Wi-Fi</h2>" + wifiState();
    if (w.connected && !choose) return h + key() + "</section>";

    for (const WifiNetwork& n : w.found) h += network(n);
    if (w.found.empty() && !w.scanning) h += hint("No network found.");
    h += "<details name=\"network\"><summary>" + t("Other network") + "</summary>" + JOIN + "<label>" + t("Network name") + "<input type=\"text\" name=\"ssid\" maxlength=\"32\" autocomplete=\"off\" autocapitalize=\"off\" required></label>" + password(false, false) + "</form></details>";
    h += hint("Only 2.4 GHz networks are here, the Pico cannot use 5 GHz.");
    h += w.scanning ? "<p class=\"row\"><i class=\"spin\"></i>" + t("Looking for networks") + "</p>" : "<p><button type=\"button\" hx-post=\"/wifi/scan\" hx-target=\"#wifi\" hx-swap=\"outerHTML\">" + t("Search again") + "</button></p>";
    return h + "</section>";
  }

  /// The calibration of one lever.
  std::string points(int i, bool swap = false) const {
    static constexpr struct {
      const char *id, *drive, *brake;
      CalPoint bit;
    } POINTS[] = {{"low", "Braking", "Brake released", CAL_LOW}, {"high", "Driving", "Emergency brake", CAL_HIGH}, {"neutral", "Neutral", nullptr, CAL_NEUTRAL}};
    const LeverConfig& l = saved.levers[i];
    std::string h = "<div class=\"points\"" + id("points", i, swap) + ">";
    if (c.levers[i].source != l.source || c.levers[i].brake != l.brake) return h + "<span class=\"warn\">" + t("Save the change first, then calibrate the lever.") + "</span></div>";
    if (l.source == Source::Off) return h + "</div>";
    const int stored = l.has(CAL_LOW) + l.has(CAL_HIGH) + (l.needsNeutralPoint() && l.has(CAL_NEUTRAL));
    h += "<span class=\"progress num\">" + std::to_string(stored) + (l.needsNeutralPoint() ? " / 3" : " / 2") + "</span>";
    int number = 0;
    for (const auto& p : POINTS) {
      if (p.bit == CAL_NEUTRAL && !l.needsNeutralPoint()) continue;
      if (const char* name = l.cruiseFromStop() ? (p.bit == CAL_LOW ? "OFF" : "Maximum") : l.brake ? p.brake : p.drive) {
        const std::string label = "<span class=\"num\">" + std::to_string(++number) + "</span>" + t(name);
        h += point(i, p.id, label + "<span>" + t(l.has(p.bit) ? "Saved" : "Store point") + "</span>", l.has(p.bit));
      }
    }
    if (l.centeredDrive()) {
      if (l.has(CAL_LOW) && l.has(CAL_HIGH) && !Drive::goodTravel(l.low, l.high)) h += "<p class=\"warn\">" + t("Check the sensor and store both hard stops again.") + "</p>";
      else if (l.has(CAL_NEUTRAL)) {
        const bool middle = l.neutral == l.middle() && l.has(CAL_LOW) && l.has(CAL_HIGH);
        h += "<p data-neutral class=\"set zero\">" + t(middle ? "Automatic zero" : "Stored neutral") + "<b>" + std::to_string(l.neutral) + "</b></p>";
      }
    }
    return h + "</div>";
  }

  /// An answer next to the save button. `extra` holds more attributes.
  std::string message(const char* text, const char* look, const char* extra = "") const {
    return "<p id=\"message\" role=\"status\" class=\"" + std::string(look) + "\" hx-swap-oob=\"true\"" + extra + ">" + (*text ? t(text) : "") + "</p>";
  }

  /// The state of the settings the form was made from.
  std::string revision(bool swap = true) const {
    return "<input type=\"hidden\" name=\"revision\"" + id("revision", swap) + " value=\"" + std::to_string(info.revision) + "\">";
  }

  static std::string escape(const char* text) {
    std::string h;
    for (; *text; text++) {
      switch (*text) {
        case '&': h += "&amp;"; break;
        case '<': h += "&lt;"; break;
        case '>': h += "&gt;"; break;
        case '"': h += "&quot;"; break;
        default: h += *text;
      }
    }
    return h;
  }

private:
  /// A choice that changes what else the page offers: the controller draws the form again.
  static constexpr char DRAFT[] = " hx-post=\"/draft\" hx-target=\"#page\" hx-swap=\"outerHTML\"";

  const Config& c;
  const Config& saved;
  const InputState& s;
  const PageInfo& info;

  std::string t(const char* english) const {
    return Texts::text(english, c.language == Language::Polish);
  }
  std::string hint(const char* english) const { return "<p class=\"hint\">" + t(english) + "</p>"; }
  static std::string hidden(const char* name, uint32_t value) { return "<input type=\"hidden\" name=\"" + std::string(name) + "\" value=\"" + std::to_string(value) + "\">"; }
  /// The id keeps the keyboard focus when the form is drawn again.
  static std::string select(const std::string& name, const char* extra = "") { return "<select id=\"" + name + "\" name=\"" + name + "\"" + extra + ">"; }
  template <class T>
  static std::string option(int value, T chosen, const std::string& name, bool possible = true) {
    return "<option value=\"" + std::to_string(value) + "\"" + (value == (int)chosen ? " selected" : "") + (possible ? "" : " disabled") + ">" + name + "</option>";
  }
  /// Class and pictogram of a Verdict.
  static constexpr const char* LOOKS[] = {"ok", "try", "warn", "bad"};
  static std::string icon(Verdict v) {
    static constexpr const char* PATHS[] = {"<circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"m8 12 3 3 5-6\"/>", "<circle cx=\"12\" cy=\"12\" r=\"9\" stroke-dasharray=\"3 4\"/>",
                                            "<path d=\"M12 3 2 20h20zM12 10v4M12 17h.01\"/>", "<circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"m9 9 6 6M15 9l-6 6\"/>"};
    return "<svg viewBox=\"0 0 24 24\" aria-hidden=\"true\">" + std::string(PATHS[(int)v]) + "</svg>";
  }

  /// One check: the part, what was measured, what that means and what to do.
  std::string row(const Check& check, int litLamp) const {
    const std::string look = LOOKS[(int)check.verdict];
    std::string h = "<div class=\"check-row " + look + "\">" + icon(check.verdict) + "<div><b>" + check.name + "</b> <span class=\"hint num\">" + check.value + "</span><p>" + check.text + "</p>";
    if (*check.fix) h += "<p class=\"hint\">" + std::string(check.fix) + "</p>";
    if (check.part == Part::Screen) h += "<button type=\"button\" hx-post=\"/picture\" hx-swap=\"none\">" + t("Test picture") + "</button>";
    h += "</div>";
    if (check.lamp >= 0) {
      const bool lit = check.lamp == litLamp;
      h += "<button type=\"button\" aria-pressed=\"" + std::string(lit ? "true" : "false") + "\" aria-label=\"" + t("Lamp") + ", " + check.name + ", " + check.value + "\" hx-post=\"/lamps\" hx-swap=\"none\" hx-vals='" + (lit ? "{\"count\":0}" : "{\"only\":" + std::to_string(check.lamp) + "}") + "'>" + t("Lamp") + "</button>";
    }
    return h + "</div>";
  }

  static constexpr char JOIN[] = "<form hx-post=\"/wifi/join\" hx-swap=\"none\">";

  /// The password of the desk itself.
  std::string key() const {
    return "<h3>" + t("Password of the desk") + "</h3><p>" + t("Name") + ": <b>dragonbridge</b>, " + t("password") + ": <b>" + escape(saved.key) + "</b></p>" +
           hint("A browser on your Wi-Fi asks for both. DragonBridge learns the password by itself when the DATA cable is plugged in once.") +
           "<p><button type=\"button\" hx-post=\"/wifi/key\" hx-target=\"#wifi\" hx-swap=\"outerHTML\" hx-confirm=\"" + t("Make a new password? Every computer that uses Wi-Fi then needs the DATA cable once more.") + "\">" + t("New password") + "</button></p>";
  }

  static std::string bars(int rssi) {
    const int n = WifiNetwork::bars(rssi);
    std::string h = "<span class=\"signal\" aria-hidden=\"true\">";
    for (int i = 1; i <= 4; i++) h += i <= n ? "<i class=\"on\"></i>" : "<i></i>";
    return h + "</span>";
  }

  std::string password(bool open, bool needed = true) const {
    if (open) return "<div class=\"row\"><button class=\"main\">" + t("Connect") + "</button><span class=\"hint\">" + t("This network has no password.") + "</span></div>";
    return "<label>" + t("Password") + passwordField(needed) + "</label><div class=\"row\"><button class=\"main\">" + t("Connect") +
           "</button><label class=\"check\"><input type=\"checkbox\" name=\"show\" value=\"1\" hx-get=\"/wifi/password?needed=" + (needed ? "1" : "0") + "\" hx-target=\"previous [name=pass]\" hx-swap=\"outerMorph\"> " + t("Show the password") + "</label></div>";
  }

  /// One line of the list. It opens to ask for the password.
  std::string network(const WifiNetwork& n) const {
    const WifiView& w = info.wifi;
    const bool wrong = w.problem == WifiProblem::WrongPassword && w.failed == n.name && !w.joining;
    std::string h = "<details name=\"network\"" + std::string(wrong ? " open" : "") + "><summary>" + bars(n.rssi) + "<span class=\"name\">" + escape(n.name.c_str()) + "</span>";
    if (w.connected && w.name == n.name) h += "<span class=\"ok\">" + t("Connected") + "</span>";
    h += n.open ? "<span class=\"hint\">" + t("no password") + "</span>" : std::string("<svg viewBox=\"0 0 24 24\" aria-hidden=\"true\"><rect x=\"4\" y=\"11\" width=\"16\" height=\"10\" rx=\"2\"/><path d=\"M8 11V7a4 4 0 0 1 8 0v4\"/></svg>");
    return h + "</summary>" + JOIN + "<input type=\"hidden\" name=\"ssid\" value=\"" + escape(n.name.c_str()) + "\">" + password(n.open) + "</form></details>";
  }

  /// One sentence: connected, connecting, or what went wrong and what to do.
  std::string wifiState(bool swap = false) const {
    const WifiView& w = info.wifi;
    std::string h = "<div" + id("wifistate", swap) + " role=\"status\">";
    const std::string name = " <b>" + escape(w.name.c_str()) + "</b>";
    if (w.joining) return h + "<p class=\"row\"><i class=\"spin\"></i>" + t("Connecting to") + name + "</p></div>";
    if (w.connected) {
      h += "<p class=\"row\">" + (w.rssi ? bars(w.rssi) : "") + "<span class=\"ok\">" + t("Connected to") + name + "</span> <span class=\"hint num\">" + escape(w.address.c_str()) + "</span></p>";
      h += w.setup ? "<p class=\"warn\">" + t("Done. Connect this phone to the same network and open http://dragonbridge.local. The desk now ends its own network.") + "</p>"
                   : hint("This page is now also at http://dragonbridge.local, and DragonBridge can connect without a cable.");
      if (!w.setup) h += "<p class=\"row\"><button type=\"button\" hx-get=\"/wifi?choose=1\" hx-target=\"#wifi\" hx-swap=\"outerHTML\">" + t("Change the network") + "</button>" +
                          "<button type=\"button\" hx-post=\"/wifi/forget\" hx-target=\"#wifi\" hx-swap=\"outerHTML\" hx-confirm=\"" + t("Forget this network? DragonBridge then needs the cable.") + "\">" + t("Forget") + "</button></p>";
      return h + "</div>";
    }
    if (w.problem != WifiProblem::None) {
      const char* text = w.problem == WifiProblem::WrongPassword ? "Wrong password for" : w.problem == WifiProblem::NotFound ? "Not in range:" : "No answer, check the password of";
      return h + "<p class=\"bad\">" + t(text) + " <b>" + escape(w.failed.c_str()) + "</b></p></div>";
    }
    return h + hint(w.name.empty() ? "Choose your network to use the desk without a cable to the computer." : "Not connected, the desk keeps trying.") + "</div>";
  }

  static std::string id(const char* name, int i, bool swap) { return " id=\"" + std::string(name) + std::to_string(i) + "\"" + (swap ? " hx-swap-oob=\"outerMorph\"" : ""); }
  static std::string id(const char* name, bool swap) { return " id=\"" + std::string(name) + "\"" + (swap ? " hx-swap-oob=\"outerMorph\"" : ""); }
  static std::string tenths(int value) { return std::to_string(value / 10) + "." + std::to_string(value % 10); }

  std::string sourceName(Source source) const {
    switch (source) {
      case Source::Off: return t("Not used");
      case Source::PotGp26: return t("Potentiometer on GP26");
      case Source::PotGp27: return t("Potentiometer on GP27");
      case Source::PotGp28: return t("Potentiometer on GP28");
      case Source::Angle: return t("AS5600 on GP20 and GP21");
      default: break;
    }
    const int m = moduleOf(source);
    return t(m < MODULES_PER_SIDE ? "Left side, module" : "Right side, module") + " " + std::to_string(m % MODULES_PER_SIDE + 1) + (s.modules >> m & 1 ? "" : " (" + t("not found") + ")");
  }

  /// Name, pages and what is connected.
  std::string nav() const {
    static constexpr const char* TABS[][2] = {
        {"Levers", "<circle cx=\"12\" cy=\"5\" r=\"3\"/><path d=\"M12 8v9M5 21v-2a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v2z\"/>"},
        {"Buttons", "<circle cx=\"7\" cy=\"7\" r=\"3\"/><circle cx=\"17\" cy=\"7\" r=\"3\"/><circle cx=\"7\" cy=\"17\" r=\"3\"/><circle cx=\"17\" cy=\"17\" r=\"3\"/>"},
        {"Wi-Fi", "<path d=\"M2 9a15 15 0 0 1 20 0M5.5 13a10 10 0 0 1 13 0M9 16.5a5 5 0 0 1 6 0M12 20h.01\"/>"},
        {"Settings", "<path d=\"M4 7h10M18 7h2M4 17h2M10 17h10\"/><circle cx=\"16\" cy=\"7\" r=\"2\"/><circle cx=\"8\" cy=\"17\" r=\"2\"/>"},
        {"Tests", "<path d=\"M3 12h4l3 8 4-16 3 8h4\"/>"}};
    std::string h = "<header><h1>DragonBridge</h1>" + link() + "</header><nav class=\"tabs\">";
    for (int i = 0; i < 5; i++) {
      if (i == 2 && !info.wifi.possible) continue;
      const std::string n = std::to_string(i);
      h += "<label class=\"tab\"><input type=\"radio\" name=\"tab\" id=\"tab" + n + "\" value=\"" + n + "\"" + (i == info.tab ? " checked" : "") + "><svg viewBox=\"0 0 24 24\" aria-hidden=\"true\">" + TABS[i][1] + "</svg>" + t(TABS[i][0]) + "</label>";
    }
    return h + "</nav>";
  }

  std::string level(const char* title, const char* name, int value, int low, int step, const char* help = nullptr) const {
    return item(title, help) + "<span class=\"level\">" + slider(name, value, low, 100, step) + output(name, std::to_string(value)) + " %</span></label>";
  }

  /// Start of a setting with its control on the right.
  std::string item(const char* title, const char* text = nullptr) const { return "<label class=\"item\"><span><h3>" + t(title) + "</h3>" + (text ? hint(text) : "") + "</span>"; }

  std::string link(bool swap = false) const {
    return "<span" + fresh("link", swap) + "><span" + (info.app ? " class=\"ok\"" : "") + ">" + t(info.app ? "App connected" : "App disconnected") + "</span><span class=\"bad lost\">" + t("Controller does not answer") + "</span></span>";
  }
  /// Dims the lever when no answer comes any more.
  static std::string stale(int i, bool swap = false) { return "<i" + fresh("stale" + std::to_string(i), swap) + " class=\"stale lost\"></i>"; }
  /// A new element with every answer, so that its animation `lost` starts again and only ends without one.
  static std::string fresh(const std::string& name, bool swap) { return " id=\"" + name + "\"" + (swap ? " hx-swap-oob=\"true\"" : ""); }

  /// The save bar shows after it while something is not saved.
  static std::string dirty(bool yes, bool swap = false) { return "<i" + id("dirty", swap) + (yes ? " class=\"dirty\"" : "") + "></i>"; }
  static std::string output(const std::string& name, const std::string& value, bool swap = false) { return "<output" + id(("out-" + name).c_str(), swap) + " class=\"num\">" + value + "</output>"; }

  /// What the lever does now, and its settings next to it.
  std::string lever(int i, const int* all, int count) const {
    const LeverConfig& l = c.levers[i];
    const std::string n = std::to_string(i);
    const bool desk = c.layout == Layout::Platform, used = saved.levers[i].source != Source::Off && saved.levers[i].source == l.source && saved.levers[i].brake == l.brake;
    std::string h = "<div class=\"lever lever" + n + "\"><div class=\"views\">";
    for (int k = 0; k < count; k++) h += "<label class=\"view\" for=\"view" + std::to_string(all[k]) + "\">" + (c.levers[all[k]].source == Source::Off ? "+ " + t("Add") : t("Lever") + " " + std::to_string(all[k] + 1)) + "</label>";
    h += "</div><section class=\"stage\">" + picture(i) + value(i);
    if (used) {
      h += "<div class=\"range\">" + track(i) + "<div class=\"ends\"><span>" + t(l.cruiseFromStop() ? "OFF" : l.brake ? "Brake released" : "Braking") +
           "</span><span>" + t(l.cruiseFromStop() ? "Maximum" : l.brake ? "Emergency brake" : "Driving") + "</span></div></div>";
    }
    h += stale(i) + "</section><aside>";

    if (used) {
      h += "<section class=\"calibration\"><h2><svg aria-hidden=\"true\" viewBox=\"0 0 24 24\"><circle cx=\"12\" cy=\"12\" r=\"8\"/><circle cx=\"12\" cy=\"12\" r=\"3\"/><path d=\"M12 1v4m0 14v4M1 12h4m14 0h4\"/></svg>" + t("Calibration") + "</h2>" +
           hint(l.cruiseFromStop() ? "Store OFF at the low stop, then maximum at the opposite stop."
                        : l.brake ? "Move to each stop in order. Each press saves a point immediately."
                        : l.centeredDrive() ? "Store both hard stops. Neutral is calculated halfway between them. Each press saves immediately."
                                           : "Store both ends first. Then store the actual neutral detent. Each press saves immediately.") +
           points(i) + "</section>";
    } else if (l.source != Source::Off) {
      h += "<div class=\"setting\">" + points(i) + "</div>";
    }
    h += "<details class=\"adjust\"" + std::string(used ? "" : " open") + "><summary><svg aria-hidden=\"true\" viewBox=\"0 0 24 24\"><path d=\"M3 7h3m5 0h10M3 17h10m5 0h3\"/><circle cx=\"8.5\" cy=\"7\" r=\"2.5\"/><circle cx=\"15.5\" cy=\"17\" r=\"2.5\"/></svg>" + t("Module, type and response") + "</summary>";
    // Only a stored neutral position has a zone around it. The other values stay in the form, or saving would lose them.
    const char* zones = "setting neutral-only";
    h += setting("Neutral zone", "As wide as the notch, so that power starts at its edge.", "zone" + n, l.zone, zones) + slider("zone" + n, l.zone, 0, MAX_ZONE) + "</label>";
    h += setting("Travel past full braking", "The emergency brake acts in the last 60 % of it. 0 is without an emergency brake.", "emergency" + n, l.emergency, desk ? zones : "setting panel-hidden") + slider("emergency" + n, l.emergency, 0, MAX_EMERGENCY) + "</label>";
    h += "<label class=\"setting\"" + std::string(l.source == Source::Off ? " hidden" : "") + "><h3>" + t("Type") + "</h3>" + hint("Changing it clears the stored range. A lever with neutral gives no power when its sensor fails, any other stays where it was.");
    h += select("brake" + n) + option(0, l.brake, t(l.cruiseFromStop() ? "Cruise control" : "Driving, with a neutral position")) + option(1, l.brake, t("Train brake or other, two ends")) + "</select></label>";
    if (isModule(l.source)) {
      h += "<label class=\"setting\"><h3>" + t("Feel of the lever") + "</h3>" + hint("Its motor imitates this lever. It needs the range between the two hard stops. Another feel also sets the travel past full braking.") + select("feel" + n) + option(0, l.feel, t("No force"));
      for (int f = 1; f <= FEEL_COUNT; f++) if (l.fits(f) || f == l.feel) h += option(f, l.feel, c.language == Language::Polish ? FEELS[f - 1].polish : FEELS[f - 1].english);
      h += "</select></label>";
    }

    h += "<label class=\"setting\"><h3>" + t(desk ? "Lever module" : "Sensor") + "</h3>" + select("source" + n, DRAFT);
    for (int v = 0; v < (int)Source::Count; v++) {
      const Source source = (Source)v;
      if (Config::sourceAllowed(c.layout, source)) h += option(v, l.source, sourceName(source));
    }
    h += "</select></label>";
    h += "</details>";
    if (used) {
      h += motor(i);
      h += "<div class=\"setting\"><button type=\"button\" class=\"bad\" hx-post=\"/point\" hx-swap=\"none\" hx-confirm=\"" +
           t("Clear all stored points for this lever?") + "\" hx-vals='{\"lever\":" + n + ",\"point\":\"reset\"}'>" + t("Clear the range") + "</button></div>";
    }
    return h + "</aside></div>";
  }

  /// Start of a setting with a slider below, in tenths of a percent.
  std::string setting(const char* title, const char* text, const std::string& name, int value, const char* classes) const {
    return "<label class=\"" + std::string(classes) + "\"" + "><span class=\"head\"><h3>" + t(title) + "</h3><b>" + output(name, tenths(value)) + " %</b></span>" + hint(text);
  }
  /// `value`, `min` and `max` are tenths when there is no step.
  static std::string slider(const std::string& name, int value, int min, int max, int step = 0) {
    const auto number = [&](int v) { return step ? std::to_string(v) : tenths(v); };
    return "<input type=\"range\" name=\"" + name + "\" min=\"" + number(min) + "\" max=\"" + number(max) + "\" step=\"" + (step ? std::to_string(step) : "0.1") + "\" value=\"" + number(value) + "\">";
  }

  /// Place of a raw value between the stored ends in tenths of a percent, -1 without them.
  static int place(const LeverConfig& l, int raw) {
    const int span = rawDelta(l.source, l.low, l.high);
    if (!l.calibrated() || !span) return -1;
    const int at = rawDelta(l.source, l.low, raw) * 1000 / span;
    return at < 0 ? 0 : at > 1000 ? 1000 : at;
  }
  int now(int i) const { return s.status[i] == LeverStatus::Ok ? place(saved.levers[i], s.raw[i]) : -1; }

  /// The lever from the side. It leans like the real one: only the angle is sent again.
  std::string picture(int i, bool swap = false) const {
    const int at = now(i);
    // The brake's released end is away from the driver, opposite to a drive lever's low end.
    const int angle = at < 0 ? 0 : (at - 500) * (saved.levers[i].brake ? -88 : 88) / 1000;
    return "<div" + id("angle", i, swap) + " class=\"angle" + (at < 0 ? " away" : "") +
           "\" aria-hidden=\"true\" style=\"--angle:" + std::to_string(angle) + "deg\"></div>";
  }

  /// The same words as in the app: how much, and what that means.
  std::string value(int i, bool swap = false) const {
    static constexpr const char* STATUS[][2] = {{"Choose a sensor to add this lever.", "hint"}, {"", ""}, {"Sensor not found, see Diagnosis", "bad"}, {"Magnet not found, see Diagnosis", "bad"}, {"Needs calibration", "warn"}, {"Looks for its zero, let go of it", "warn"}, {"No 20 V for its motor", "bad"}};
    static_assert(sizeof(STATUS) / sizeof(STATUS[0]) == (int)LeverStatus::Count, "one for each");
    const LeverConfig& l = saved.levers[i];
    std::string h = "<div" + id("value", i, swap) + " class=\"value\">";
    if (now(i) < 0) {
      const auto& [text, look] = STATUS[s.status[i] == LeverStatus::Ok ? (int)LeverStatus::NotCalibrated : (int)s.status[i]];
      h += "<b>\u2013</b><span class=\"" + std::string(look) + "\">" + t(text) + "</span>";
      if (s.status[i] == LeverStatus::NotCalibrated) h += "<p class=\"hint num\">" + t("Sensor") + " " + std::to_string(s.raw[i]) + "</p>";
      return h + "</div>";
    }
    const int out = s.axes[i] == NO_AXIS ? OUT_CENTER : s.axes[i];
    const char* text = "";
    int percent = out * 100 / OUT_MAX;
    if (l.cruiseFromStop()) {
      if (out <= OUT_CENTER) return h + "<b>OFF</b><span>" + t("Cruise control") + "</span></div>";
      percent = l.cruisePercent(out);
      text = "Cruise control";
    } else if (l.atEmergency(s.raw[i], false)) {
      text = "Emergency braking", percent = 100;
    } else if (l.has(CAL_NEUTRAL)) {
      percent = abs(out - OUT_CENTER) * 100 / (OUT_CENTER - 1);
      text = abs(out - OUT_CENTER) <= 1 ? "Neutral zone" : out > OUT_CENTER ? "Driving" : "Braking";
    }
    h += "<b>" + std::to_string(percent) + " %</b><span>" + (*text ? t(text) : "") + "</span>";
    if (!l.brake && !l.cruiseFromStop() && l.has(CAL_NEUTRAL)) {
      const int delta = rawDelta(l.source, l.neutral, s.raw[i]) * (rawDelta(l.source, l.low, l.high) < 0 ? -1 : 1);
      const int gap = abs(delta);
      h += "<p class=\"offset\">";
      if (!gap) h += t("Exactly at zero");
      else {
        const int angle = (gap * 3600 + MODULE_TURN / 2) / MODULE_TURN;
        h += t("To zero") + " ";
        if (isModule(l.source) && angle) {
          std::string degrees = tenths(angle);
          if (c.language == Language::Polish) degrees[degrees.size() - 2] = ',';
          h += degrees + "°";
        } else h += std::to_string(gap) + " " + t("counts");
        h += " · " + t(delta > 0 ? "toward braking" : "toward drive");
      }
      h += "</p>";
    }
    h += "<p class=\"hint num\">" + t("Sensor") + " " + std::to_string(s.raw[i]);
    if (s.agc[i]) h += ", " + t("magnet gain") + " " + std::to_string(s.agc[i]);
    return h + "</p></div>";
  }

  /// What the motor of a lever does, and what to do about it.
  std::string motor(int i, bool swap = false) const {
    const Source source = saved.levers[i].source;
    if (!isModule(source)) return "";
    const MotorView& v = s.motors[moduleOf(source)];
    const MotorText& m = motorText(v);
    std::string h = "<div class=\"setting\"" + id("motor", i, swap) + "><h3>" + t("Motor") + "</h3>";
    if (v.fault == MotorFault::None) {
      h += "<p>" + t(v.state == MotorState::Running ? m.text : "The motor is off.");
      if (v.temperature) h += " <span class=\"num\">" + std::to_string(Heat::celsius(v.temperature)) + " °C</span>";
      return h + "</p></div>";
    }
    return h + "<p class=\"bad\">" + t(m.text) + (v.refused ? " (" + std::to_string(v.refused) + ")" : "") + "</p>" + (*m.fix ? hint(m.fix) : "") + "</div>";
  }

  /// The travel with its zones and the lever in it.
  std::string track(int i, bool swap = false) const {
    const LeverConfig& l = saved.levers[i];
    const bool centered = !l.cruiseFromStop() && l.has(CAL_NEUTRAL);
    const int at = now(i), middle = centered ? place(l, l.neutral) : 0;
    std::string h = "<div" + id("track", i, swap) + " class=\"track\" aria-hidden=\"true\">";
    const auto part = [&](const char* look, int left, int width) { h += "<i class=\"" + std::string(look) + "\" style=\"left:" + tenths(left < 0 ? 0 : left) + "%;width:" + tenths(width) + "%\"></i>"; };
    if (centered && middle >= 0) {
      part("zone", middle - l.zone, 2 * l.zone);
      part("zero-mark", middle, 0);
    }
    if (at >= 0 && middle >= 0) part("live", at < middle ? at : middle, abs(at - middle));
    if (centered && l.emergency) part("stop", 0, l.emergency * EMERGENCY_SHARE / 100);
    if (at >= 0) h += "<i class=\"now\" style=\"left:" + tenths(at) + "%\"></i>";
    return h + "</div>";
  }

  static std::string point(int i, const char* name, const std::string& text, bool stored) {
    return "<button type=\"button\" hx-post=\"/point\" hx-swap=\"none\" hx-vals='{\"lever\":" + std::to_string(i) + ",\"point\":\"" + name + "\"}'" + (!strcmp(name, "neutral") ? std::string(" data-neutral") : "") + (stored ? " class=\"set\"" : "") + ">" + text + "</button>";
  }

  std::string buttons(bool swap = false) const {
    std::string h = "<div" + id("buttons", swap) + ">";
    for (int i = 0; i < 64; i++) h += (s.buttons >> i & 1 ? "<span class=\"on\">" : "<span>") + std::to_string(i) + "</span>";
    return h + "</div>";
  }

  std::string modules(bool swap = false) const {
    const char* text = saved.layout != Layout::Platform ? (s.expander ? "Button module found." : "No button module found.")
                       : !s.expander                    ? "The button panel does not answer, see Diagnosis."
                       : !s.powerBoard                  ? "The power chip of the main board does not answer. Unplug the USB-C cable and plug it in again."
                       : s.lampSupply                   ? "The charger feeds lamps and motors."
                                      : "Lamps, motors and the buttons of the lever modules need a USB-C charger with 20 V and 1.5 A (30 W or more).";
    return "<p" + id("modules", swap) + (s.expander && (!s.desk || (s.lampSupply && s.powerBoard)) ? " class=\"ok\">" : " class=\"warn\">") + t(text) + "</p>";
  }

  std::string lampTest(int count, const char* name) const {
    return "<button type=\"button\" hx-post=\"/lamps\" hx-swap=\"none\" hx-vals='{\"count\":" + std::to_string(count) + "}'>" + t(name) + "</button>";
  }
};
