// Tells the builder of a desk which part is wrong and what to do. No hardware, so it is tested on the PC.
#pragma once
#include <string>
#include <vector>
#include "haptic_text.h"
#include "inputs.h"
#include "texts.h"

/// Ok = measured and good. Try = the builder has to do or look at something. Warn = works, but not as it should.
enum class Verdict : uint8_t { Ok, Try, Warn, Bad };
enum class Part : uint8_t { Boards, Power, Levers, Buttons, Screen, Controller, Count };

struct Check {
  Part part;
  Verdict verdict;
  std::string name, value;  // `value` is what was measured, or where the part is
  const char* text;
  const char* fix = "";
  int lamp = -1;  // bit of the lamp in this button
};

/// Limits without a data sheet behind them, see prototypes/bringup/README.md. Set them from the first real desk.
namespace Limits {
constexpr int GAIN_MAX = 128, GAIN_EDGE = 16;  // the AS5600 has 0 to 128 at 3.3 V, the middle is best
constexpr int NOISE_ANGLE = 3, NOISE_POT = 64;  // raw steps between the highest and the lowest reading of a second
constexpr int LOST = 1000;                      // one failed reading in so many
constexpr int RATE = 950;                       // rounds of the controls in a second, 1000 are wanted
constexpr int RATE_WIDE = 200;                  // with several modules on one side: 100 kHz, and about 250 rounds with eight of them
constexpr uint32_t PAUSE_US = 1000000;          // longest round of the network and the screen
constexpr int MEMORY = 64 * 1024;               // the settings page alone needs about 50 KB while it is made
}

/// A button of the control panel, its place on the main board and its pin.
struct DeskButton {
  uint8_t bit;
  const char *name, *place;
};
constexpr DeskButton PANEL[] = {{ACKNOWLEDGE, "SHP and CA", "SW1, GP16"}, {HORN_1, "Horn 1", "SW2, GP17"},        {HORN_2, "Horn 2", "SW3, GP11"},
                                {SANDING, "Sand", "SW4, GP10"},           {ETCS, "ETCS", "SW5, GP13"},            {DOORS_LEFT, "Doors left", "SW6, GP18"},
                                {DOORS_CLOSE, "Close doors", "SW7, GP9"}, {DOORS_RIGHT, "Doors right", "SW8, GP8"}, {SPRING_BRAKE, "Spring brake", "SW9, GPA0"},
                                {RELEASE_BRAKE, "Release the brake", "SW10, GPA1"}, {CRUISE, "Cruise control", "SW11, GPA2"}, {SHUNTING, "Shunting mode", "SW12, GPA3"}};

class Diagnosis {
public:
  Diagnosis(const Config& config, const InputState& state, const Health& health, const SystemHealth& system) : c(config), s(state), h(health), sys(system) {
    checks.reserve(48);
    if (desk()) {
      boards();
      power();
    } else {
      panel();
    }
    for (int i = 0; i < LEVERS; i++) {
      if (c.levers[i].source != Source::Off) lever(i);
      if (c.levers[i].haptic()) motor(i);
    }
    if (desk()) spareSensors();
    buttons();
    if (desk()) add(Part::Screen, Verdict::Try, t("Display"), "480 × 320", "The desk cannot see its own display. Show the test picture and compare.",
                    "Good: a thin amber line along all four edges, then red, green, blue and white from the left, an even grey ramp, and no coloured dots in the fine patterns. Dark: wires 1, 2 and 8 of the display cable. Light without a picture: wires 3 to 7.");
    controller();
  }

  std::vector<Check> checks;

  int count(Verdict v) const {
    int n = 0;
    for (const Check& check : checks) n += check.verdict == v;
    return n;
  }

private:
  const Config& c;
  const InputState& s;
  const Health& h;
  const SystemHealth& sys;

  bool desk() const { return c.layout == Layout::Platform; }
  const char* t(const char* english) const { return Texts::text(english, c.language == Language::Polish); }
  void add(Part part, Verdict verdict, const std::string& name, const std::string& value, const char* text, const char* fix = "", int lamp = -1) {
    checks.push_back({part, verdict, name, value, *text ? t(text) : "", *fix ? t(fix) : "", lamp});
  }

  static std::string hex(int address) {
    char text[8];
    snprintf(text, sizeof(text), "0x%02X", address);
    return text;
  }
  /// 9020 as "9.02".
  static std::string thousandths(int value) {
    char text[16];
    snprintf(text, sizeof(text), "%d.%02d", value / 1000, value % 1000 / 10);
    return text;
  }
  std::string moduleName(int m) const { return t(m < MODULES_PER_SIDE ? "Left side, module" : "Right side, module") + (" " + std::to_string(m % MODULES_PER_SIDE + 1)); }
  /// More than one module on a side.
  bool wide() const {
    uint8_t used = s.modules;
    for (const LeverConfig& l : c.levers) {
      if (isModule(l.source)) used |= 1u << moduleOf(l.source);
    }
    const int left = used & 0x0F, right = used >> 4;
    return desk() && ((left & (left - 1)) || (right & (right - 1)));
  }
  static int sideOf(int m) { return m / MODULES_PER_SIDE; }
  bool answers(int m) const { return h.bus[sideOf(m)].has(0x20 + m % MODULES_PER_SIDE); }
  bool remembers(int m) const { return h.bus[sideOf(m)].has(0x50 + m % MODULES_PER_SIDE); }
  static bool held(const BusScan& bus) { return bus.sdaLow || bus.sclLow; }
  /// Modules the settings use. The firmware keeps asking for them, so they work again when they answer late.
  uint8_t wanted() const {
    uint8_t modules = isModule(c.direction) ? 1u << moduleOf(c.direction) : 0;
    for (const LeverConfig& l : c.levers) modules |= isModule(l.source) ? 1u << moduleOf(l.source) : 0;
    return modules;
  }

  /// False when nothing can be said about the chips on it.
  bool line(int side, const char* name, const char* fix) {
    const BusScan& bus = h.bus[side];
    if (!held(bus)) return true;
    add(Part::Boards, Verdict::Bad, t(name), std::string(bus.sdaLow ? "SDA" : "SCL") + (side ? (bus.sdaLow ? ", GP6" : ", GP7") : (bus.sdaLow ? ", GP20" : ", GP21")) + " = 0 V", "This line does not leave 0 V, so no board on it can answer.",
        fix);
    return false;
  }

  void boards() {
    if (!h.scanned) return add(Part::Boards, Verdict::Try, t("Boards"), "", "Looking for the boards.");
    const bool left = line(0, "Left ribbon", "Unplug the desk, take one board or sensor cable off this ribbon and start again. Repeat until it works: the last one has the short circuit. With none left take the power cable off J4 too and feed the Pico through its own socket: if it works now, it is the power board or its cable, if not, the main board."),
               right = line(1, "Right ribbon", "Unplug the desk, take one board or sensor cable off this ribbon and start again. Repeat until it works: the last one has the short circuit. With none left it is the main board.");
    if (left) {
      if (h.bus[0].has(0x27)) add(Part::Boards, Verdict::Ok, t("Main board"), "U1, 0x27", "Answers.");
      else add(Part::Boards, Verdict::Bad, t("Main board"), "U1, 0x27", "The expander of the main board does not answer. It has the lamps and four buttons.", "Check the solder joints of U1, R13 and R14 on the main board, and 3.3 V at U1.");
    }
    const uint8_t used = s.modules | wanted();
    for (int m = 0; m < MODULES; m++) {
      if (!(sideOf(m) ? right : left)) continue;
      const std::string where = hex(0x20 + m % MODULES_PER_SIDE);
      if (answers(m)) {
        if (!(used >> m & 1)) add(Part::Boards, Verdict::Warn, moduleName(m), where, "It did not answer at the start, so it is not used.", "Restart the desk.");
        else if (!(s.modules >> m & 1)) add(Part::Boards, Verdict::Warn, moduleName(m), where, "It did not answer at the start, but it works now.", "If this comes back, a contact is loose: check the plugs of the ribbon and the solder joints of J1 on the node board.");
        else if (!remembers(m)) add(Part::Boards, Verdict::Warn, moduleName(m), "U3, " + hex(0x50 + m % MODULES_PER_SIDE), "Works, but its memory does not answer. The firmware does not need it yet.", "Check the solder joints of U3 on the node board.");
        else add(Part::Boards, Verdict::Ok, moduleName(m), where, "Answers.");
      } else if (remembers(m)) {
        add(Part::Boards, Verdict::Bad, moduleName(m), "U1, " + where, "Its memory answers, its expander does not. So the ribbon and the DIP switch are right.", "Check the solder joints of U1 on the node board.");
      } else if (used >> m & 1) {
        add(Part::Boards, Verdict::Bad, moduleName(m), where, "Does not answer.", "Check the ribbon, with its red wire on pin 1, and the DIP switch of the node board: first module off, off, second on, off.");
      } else if (m % MODULES_PER_SIDE == 0) {
        // Settings that were never saved know only the modules that answered. A desk may have one side only, so this is no fault.
        add(Part::Boards, Verdict::Warn, moduleName(m), where, "The first module of this side does not answer. That is right only if you built none here.",
            "Check the ribbon, with its red wire on pin 1, and the DIP switch of the node board: first module off, off, second on, off.");
      }
    }
    for (int side = 0; side < 2; side++) {
      for (int a = BusScan::FIRST; a <= BusScan::LAST; a++) {
        const bool known = (a >= 0x20 && a <= 0x23) || (a >= 0x30 && a <= 0x33) || (a >= 0x50 && a <= 0x53) || a == 0x36 || (side == 0 && (a == 0x27 || a == 0x28 || a == 0x38));
        if (!known && h.bus[side].has(a)) add(Part::Boards, Verdict::Warn, t(side ? "Right ribbon" : "Left ribbon"), hex(a), "No board of the desk has this address.",
                                                a >= 0x50 && a <= 0x57 ? "It is the memory U3 of a node board: look for a solder bridge or a cold joint at its address pins 1 to 3."
                                                                       : "Look for a solder bridge or a cold joint at the address pins 15 to 17 of U1 on the boards of this ribbon.");
      }
    }
  }

  void power() {
    if (!h.scanned || held(h.bus[0])) return;
    const int vbus = s.portMv, current = h.port.milliamps();
    std::string value = thousandths(vbus) + " V";
    if (current) value += ", " + thousandths(current) + " A";
    const std::string name = t("Power board");
    auto bad = [&](const char* text, const char* fix) { add(Part::Power, Verdict::Bad, name, value, text, fix); };
    if (vbus > MAX_VBUS_MV) return bad("The voltage is higher than 20 V.", "Unplug the desk now and try another charger. If this stays, check R3 and R4 on the power board.");
    // The 3.3 V of the Pico feeds the controller as well, so it answers without a charger. But then nothing is attached.
    if (vbus < 1000 && !h.port.attached()) return bad("It has no voltage.", "Plug the charger into the socket of the power board, not into the Pico. Then check the fuse F1 and the power cable.");
    if (!h.bus[0].has(0x28)) return bad("It has voltage, but its USB-C controller does not answer.", "Check wires 7 and 8 of the power cable and the solder joints of U1 on the power board.");
    if (!h.port.isSetUp()) return bad("The memory of its USB-C controller is not written, so it does not ask for 20 V and 3 A.", "Unplug the USB-C cable and plug it in again. If this stays, check U1 on the power board.");
    if (vbus < 1000) return bad("Its USB-C controller works, but the voltage does not reach the Pico.", "Check wire 10 of the power cable, and R3 and R4 on the power board.");
    if (vbus < 4000 || (vbus > 5700 && vbus < MIN_VBUS_MV)) return bad("This is neither 5 V nor 20 V.", "Measure the voltage at C15 of the power board. If it is right there, check R3 and R4. If not, try another charger.");
    if (!fullPower(h.port, vbus)) add(Part::Power, Verdict::Warn, name, value, "The lamps stay dark with this charger.", "Use a USB-C charger with 20 V and 3 A (60 W or more) and a cable with USB-C at both ends, in the socket POWER.");
    else add(Part::Power, Verdict::Ok, name, value, "Enough for all lamps.");
    if (s.lampSupply) add(Part::Power, Verdict::Try, t("12 V for the lamps"), "GP12", "Switched on. The desk cannot measure it, so light a lamp below.", "All dark: measure pin 4 of J2 on the power board. Without 12 V check wire 9, then U4 and U3 there.");
  }

  void panel() {
    add(Part::Boards, Verdict::Try, t("Main board"), "U1, 0x27", "The controller works as a button panel. That is wrong in a modular desk: its main board did not answer at the start.",
        h.scanned && held(h.bus[0]) ? "Only for a modular desk: repair the line at 0 V first, then restart." : "Only for a modular desk: check the solder joints of U1, R13 and R14 on the main board, then restart.");
    if (!h.scanned || !line(0, "Sensor cable or left ribbon", "Button panel: check the wires of the sensor and of the button module. Modular desk: unplug it and take one board after another off the left ribbon, then the power cable off J4, with the Pico fed through its own socket. The last one has the short circuit. With none left it is the main board.")) return;
    if (s.expander) add(Part::Boards, Verdict::Ok, t("Button module"), "0x20", "Answers.");
  }

  void lever(int i) {
    const LeverConfig& l = c.levers[i];
    const LeverWatch& w = h.levers[i];
    const std::string name = t("Lever") + (" " + std::to_string(i + 1));
    auto say = [&](Verdict v, const std::string& value, const char* text, const char* fix = "") { add(Part::Levers, v, name, value, text, fix); };
    const std::string place = isModule(l.source) ? moduleName(moduleOf(l.source)) : "0x36";
    // On a ribbon that hangs the status is the last one from before.
    if (isModule(l.source) && h.scanned && !answers(moduleOf(l.source))) return say(Verdict::Try, place, "Its module does not answer. Repair that first.");
    if (s.status[i] == LeverStatus::NoSensor) {
      return say(Verdict::Bad, place, "The angle sensor does not answer.", isModule(l.source) ? "Check the cable from J5 of the node board, and the solder joints of U1 on the sensor board and of Q1 and Q2 on the node board." : "Check the wires of the sensor: 3.3 V, GND, SDA on GP20, SCL on GP21.");
    }
    if (s.status[i] == LeverStatus::NoMagnet) return say(Verdict::Bad, "", "The sensor works, but it sees no magnet.", "Push the magnet cap onto the axle up to its stop and tighten its screw. Look whether the magnet is in it.");

    const int range = rawRange(l.source), travel = w.high - w.low;
    const bool angle = isAngle(l.source);
    std::string value = angle ? std::string(t("magnet gain")) + " " + std::to_string(s.agc[i]) + ", " : "";
    value += std::string(t("noise")) + " " + (w.quiet < 0 ? "–" : std::to_string(w.quiet)) + ", " + t("travel") + " " + (angle ? std::to_string(travel * 360 / range) + "°" : std::to_string(travel * 100 / range) + " %");
    if (angle && w.magnet & 0x08) return say(Verdict::Warn, value, "The magnet is too strong or too close.", "Check that the sensor board sits flat on its bracket and the magnet is a 6 × 2.5 mm one.");
    if (angle && w.magnet & 0x10) return say(Verdict::Warn, value, "The magnet is too weak or too far away.", "Push the magnet cap onto the axle up to its stop and tighten its screw. The magnet has to be magnetised across its diameter.");
    if (w.lost > 10 && w.lost > w.reads / Limits::LOST) return say(Verdict::Warn, value, "Some readings fail.", "Check the plugs of the sensor cable and of the ribbon: a contact is loose.");
    if (w.quiet > (angle ? Limits::NOISE_ANGLE : Limits::NOISE_POT)) return say(Verdict::Warn, value, "The reading is restless. Let the lever rest for some seconds.", angle ? "If this stays, tighten the screw of the magnet cap and check C1 and C2 on the sensor board." : "If this stays, check the three wires of the potentiometer.");
    if (angle && (s.agc[i] < Limits::GAIN_EDGE || s.agc[i] > Limits::GAIN_MAX - Limits::GAIN_EDGE)) return say(Verdict::Warn, value, "The magnet gain is close to its limit.", "Check the distance between the magnet and the sensor: the best gain is about 64.");
    if (travel < range / 20) return say(Verdict::Try, value, "Move this lever from end to end.", "If nothing changes, the magnet does not turn with the axle, or the wiper of the potentiometer is not connected.");
    if (!l.calibrated()) return say(Verdict::Try, value, "Works. Store its range on the page Levers.");
    say(Verdict::Ok, value, "Works.");
  }

  void motor(int i) {
    const HapticText& text = hapticText(s.haptic[i]);
    if (!*text.text) return;
    const Verdict v = text.look == HapticLook::Good ? Verdict::Ok : text.look == HapticLook::Busy ? Verdict::Try : text.look == HapticLook::Warn ? Verdict::Warn : Verdict::Bad;
    std::string value = hex(HapticBus::ADDRESS + moduleOf(c.levers[i].source) % MODULES_PER_SIDE) + ", " + c.levers[i].haptic()->name;
    add(Part::Levers, v, std::string(t("Motor")) + " " + std::to_string(i + 1), value, text.text, text.fix);
  }

  /// What the levers in the settings do not say about the sensors.
  void spareSensors() {
    for (int m = 0; m < MODULES; m++) {
      if (!(s.modules >> m & 1)) continue;
      bool used = false;
      for (const LeverConfig& l : c.levers) used |= l.source == fromModule(m);
      if (used) continue;
      if (h.sensors >> m & 1) add(Part::Levers, Verdict::Try, moduleName(m), "0x36", "Its angle sensor works, but no lever uses it. Choose it on the page Levers.");
      else add(Part::Levers, Verdict::Try, moduleName(m), "0x36", "No angle sensor. That is right for a module with buttons only.", "With a lever in it: check the cable from J5 of the node board, then restart.");
    }
  }

  void contact(const std::string& name, const std::string& place, const PressWatch& w, uint64_t bits, int lamp = -1, const char* action = "Press it.") {
    if (w.stuck & bits) add(Part::Buttons, Verdict::Bad, name, place, "Closed all the time.", "Look for a solder bridge at the part and at its plug, and for a wire to GND.", lamp);
    else if ((w.worked & bits) == bits) add(Part::Buttons, Verdict::Ok, name, place, "Works.", "", lamp);
    else if (w.worked & bits) add(Part::Buttons, Verdict::Bad, name, place, "Only one of its two contacts works.", "Check the solder joints of the knob and the cable between J5 of the main board and the knob board.");
    else add(Part::Buttons, Verdict::Try, name, place, action, "", lamp);
  }

  void buttons() {
    if (!desk()) {
      for (unsigned i = 0; i < sizeof(PanelPins::BUTTONS); i++) contact(t("Button") + (" " + std::to_string(i)), "GP" + std::to_string(PanelPins::BUTTONS[i]), h.buttons, 1ull << i);
      for (int i = 16; s.expander && i < 30; i++) contact(t("Button") + (" " + std::to_string(i)), i < 23 ? "GPA" + std::to_string(i - 16) : "GPB" + std::to_string(i - 23), h.buttons, 1ull << i);
      return;
    }
    for (const DeskButton& b : PANEL) contact(t(b.name), b.place, h.buttons, 1ull << b.bit, b.bit);
    for (int m = 0; m < MODULES; m++) {
      if (!(s.modules >> m & 1) && !(wanted() >> m & 1 && answers(m))) continue;
      const bool direction = c.direction == fromModule(m);
      static constexpr const char* DIRECTION[] = {"Direction forward", "Direction neutral", "Direction reverse"};
      for (int i = 0; i < CONTACTS; i++) {
        const int bit = contactBit(m, i, direction);
        // The second plug of a node board is free on the desk, so its contacts count only once they are used.
        if (i >= 3 && !((h.buttons.worked | h.buttons.stuck) >> bit & 1)) continue;
        contact(direction && i < 3 ? t(DIRECTION[i]) : moduleName(m), (i < 3 ? "SW" + std::to_string(3 - i) + ", " : std::string("J4, ")) + "GPA" + std::to_string(i), h.buttons, 1ull << bit, bit);
      }
    }
    contact(t("Menu knob, turn"), "GP22, GP19", h.knobs, 1u << KNOB_MENU_A | 1u << KNOB_MENU_B, -1, "Turn it.");
    contact(t("Menu knob, push"), "GP15", h.knobs, 1u << KNOB_MENU_SW);
    contact(t("Headlight knob, turn"), "GP27, GP26", h.knobs, 1u << KNOB_LIGHT_A | 1u << KNOB_LIGHT_B, -1, "Turn it.");
    contact(t("Headlight knob, push"), "GP14", h.knobs, 1u << KNOB_LIGHT_SW);
  }

  void controller() {
    const std::string us = " µs", ms = " ms";
    const LoopWatch &fast = h.loop, &slow = sys.loop;
    if (fast.rate) {
      const std::string value = std::to_string(fast.rate) + "/s, " + std::to_string(fast.average) + "–" + std::to_string(fast.longest) + us + ", max " + std::to_string(fast.worst) + us;
      if ((int)fast.rate < (wide() ? Limits::RATE_WIDE : Limits::RATE)) add(Part::Controller, Verdict::Warn, t("Core of the controls"), value, "The controls are read too slowly.", "Usually a chip does not answer in time. Repair the boards first.");
      else add(Part::Controller, Verdict::Ok, t("Core of the controls"), value, "Fast enough.");
    }
    if (slow.rate) {
      const std::string value = std::to_string(slow.rate) + "/s, " + std::to_string(slow.average / 1000) + "–" + std::to_string(slow.longest / 1000) + ms + ", max " + std::to_string(slow.worst / 1000) + ms;
      if (slow.longest > Limits::PAUSE_US) add(Part::Controller, Verdict::Warn, t("Core of the screen and the network"), value, "It stops for more than a second.", "Close other browser windows with this page. If it stays, try without Wi-Fi.");
      else add(Part::Controller, Verdict::Ok, t("Core of the screen and the network"), value, "Fast enough.");
    }
    const std::string memory = std::to_string(sys.freeMemory / 1024) + " / " + std::to_string(sys.memory / 1024) + " KB";
    if (sys.freeMemory < Limits::MEMORY) add(Part::Controller, Verdict::Warn, t("Free memory"), memory, "Little memory is left, the settings page may stay empty.", "Restart the desk and look at this number again. If it falls with time, that is a fault of the firmware.");
    else add(Part::Controller, Verdict::Ok, t("Free memory"), memory, "Enough.");

    static constexpr struct {
      Verdict verdict;
      const char *text, *fix;
    } RESTARTS[] = {{Verdict::Try, "The Pico does not know why.", ""},
                    {Verdict::Ok, "The power was switched on.", ""},
                    {Verdict::Ok, "The RUN pin was pulled low.", ""},
                    {Verdict::Ok, "The settings or an update asked for it.", ""},
                    {Verdict::Bad, "The firmware hung for 15 seconds.", "Note what you did before it. If it comes back, unplug one board after another until it stays away."},
                    {Verdict::Ok, "A debugger asked for it.", ""},
                    {Verdict::Bad, "A spike on the 3.3 V supply.", "Look for a loose plug and a short circuit on the 3.3 V wires."},
                    {Verdict::Bad, "The supply voltage broke down.", "Measure pin 1 of J2 on the power board while the lamps are lit: 4.7 to 5.3 V. Then try another cable and charger."}};
    const auto& r = RESTARTS[(int)sys.restart];
    add(Part::Controller, r.verdict, t("Last start"), "", r.text, r.fix);
  }
};
