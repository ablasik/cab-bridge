// Tells the builder of a desk which part is wrong and what to do. No hardware, so it is tested on the PC.
#pragma once
#include <string>
#include <vector>
#include "inputs.h"
#include "motor_text.h"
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
constexpr int NOISE_ANGLE = 3, NOISE_MODULE = 10, NOISE_POT = 64;  // raw steps between the highest and the lowest reading of a second
constexpr int LOST = 1000;                      // one failed reading in so many
constexpr int RATE = 950;                       // rounds of the controls in a second, 1000 are wanted
constexpr uint32_t PAUSE_US = 1000000;          // longest round of the network and the screen
constexpr int MEMORY = 64 * 1024;               // the settings page alone needs about 50 KB while it is made
}

/// A button of the control panel, its place on the main board and its pin.
struct DeskButton {
  uint8_t bit;
  const char *name, *place;
};
constexpr DeskButton PANEL[] = {{ACKNOWLEDGE, "SHP and CA", "SW1, GPA1"}, {HORN_1, "Horn 1", "SW2, GPA0"},        {HORN_2, "Horn 2", "SW3, GPB6"},
                                {SANDING, "Sand", "SW4, GPB5"},           {ETCS, "ETCS", "SW5, GPA3"},            {DOORS_LEFT, "Doors left", "SW6, GPA2"},
                                {DOORS_CLOSE, "Close doors", "SW7, GPB4"}, {DOORS_RIGHT, "Doors right", "SW8, GPB3"}, {SPRING_BRAKE, "Spring brake", "SW9, GPA5"},
                                {RELEASE_BRAKE, "Release the brake", "SW10, GPA6"}, {CRUISE, "Cruise control", "SW11, GPB0"}, {SHUNTING, "Shunting mode", "SW12, GPB1"}};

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
    }
    buttons();
    if (desk()) add(Part::Screen, Verdict::Try, t("Display"), "480 × 320", "The desk cannot see its own display. Show the test picture and compare.",
                    "Good: a thin amber line along all four edges, then red, green, blue and white from the left, an even grey ramp, and no coloured dots in the fine patterns. Dark: contacts 1, 2 and 9 of the wide ribbon, or the display cable. Light without a picture: contacts 3 to 8.");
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
  static bool held(const BusScan& bus) { return bus.sdaLow || bus.sclLow; }
  /// Modules the settings use.
  uint8_t wanted() const {
    uint8_t modules = isModule(c.direction) ? 1u << moduleOf(c.direction) : 0;
    for (const LeverConfig& l : c.levers) modules |= isModule(l.source) ? 1u << moduleOf(l.source) : 0;
    return modules;
  }
  bool present(int m) const { return s.motors[m].state != MotorState::Absent; }

  /// False when nothing can be said about the chips on the bus.
  bool line(const char* name, const char* fix) {
    if (!held(h.bus)) return true;
    add(Part::Boards, Verdict::Bad, t(name), std::string(h.bus.sdaLow ? "SDA, GP20" : "SCL, GP21") + " = 0 V", "This line does not leave 0 V, so no chip on it can answer.", fix);
    return false;
  }

  void boards() {
    if (!h.scanned) return add(Part::Boards, Verdict::Try, t("Boards"), "", "Looking for the boards.");
    if (line("Bus of the control module", "Unplug the desk, take the cable BUTTON PANEL off the main board and start again. If it works now, the short circuit is in that cable or on the panel, if not, on the main board.")) {
      static constexpr struct {
        int address;
        const char *name, *place, *text;
      } CHIPS[] = {{0x20, "Button panel", "U1, 0x20", "The chip that reads the twelve buttons does not answer."},
                   {0x44, "Button panel", "U2, 0x44", "The chip for the lamps of the left half does not answer."},
                   {0x45, "Button panel", "U3, 0x45", "The chip for the lamps of the right half does not answer."}};
      const bool dead = !h.bus.has(0x20) && !h.bus.has(0x44) && !h.bus.has(0x45);
      if (dead) add(Part::Boards, Verdict::Bad, t("Button panel"), "0x20, 0x44, 0x45", "None of its three chips answers.", "Check the cable between BUTTON PANEL of the main board and the panel. Its green lamp D11 shows whether it has 3.3 V.");
      for (const auto& chip : CHIPS) {
        if (dead) break;
        if (h.bus.has(chip.address)) add(Part::Boards, Verdict::Ok, t(chip.name), chip.place, "Answers.");
        else add(Part::Boards, Verdict::Bad, t(chip.name), chip.place, chip.text, "Check the solder joints of this chip on the panel.");
      }
      if (h.bus.has(0x38)) add(Part::Boards, Verdict::Ok, t("Main board"), "U8, 0x38", "Answers.");
      else add(Part::Boards, Verdict::Bad, t("Main board"), "U8, 0x38", "The chip that reports the state of the supply does not answer.", "Check the solder joints of U8 on the main board.");
      // The lamp chips also listen to an address for all of them until they are set up, and to one for a reset.
      for (int a = BusScan::FIRST; a <= BusScan::LAST; a++) {
        const bool known = a == 0x20 || a == 0x28 || a == 0x38 || a == 0x44 || a == 0x45 || a == 0x48 || a == 0x4B;
        if (!known && h.bus.has(a)) add(Part::Boards, Verdict::Warn, t("Bus of the control module"), hex(a), "No chip of the desk has this address.", "Look for a solder bridge or a cold joint at the address pins of the chips on the button panel.");
      }
    }
    modules();
  }

  void modules() {
    // Without 20 V they are dead, and that is said below.
    if (!s.lampSupply) return;
    if (!s.searched) return add(Part::Boards, Verdict::Try, t("Lever modules"), "", "Looking for the lever modules.");
    const uint8_t used = wanted();
    if (!(used | s.modules)) return add(Part::Boards, Verdict::Warn, t("Lever modules"), "", "No lever module answers.", MOTOR_TEXTS[(int)MotorFault::Silent].fix);
    for (int m = 0; m < MODULES; m++) {
      if (!hasPlace(m) || !((used | s.modules) >> m & 1)) continue;
      const MotorView& v = s.motors[m];
      std::string value = "RS-485";
      if (v.temperature) value += ", " + std::to_string(Heat::celsius(v.temperature)) + " °C";
      if (v.refused) value += ", " + std::to_string(v.refused);
      const MotorText& text = MOTOR_TEXTS[(int)(!present(m) && v.fault != MotorFault::Garbled ? MotorFault::Silent : v.fault)];
      const bool lost = present(m) && v.lost > 10 && v.lost > v.reads / Limits::LOST;
      if (!present(m)) add(Part::Boards, Verdict::Bad, moduleName(m), value, text.text, text.fix);
      else if (v.fault == MotorFault::Held || v.fault == MotorFault::Range) add(Part::Boards, Verdict::Try, moduleName(m), value, text.text, text.fix);
      else if (v.fault == MotorFault::Charger || v.fault == MotorFault::Restarted) add(Part::Boards, Verdict::Warn, moduleName(m), value, text.text, text.fix);
      else if (v.fault != MotorFault::None) add(Part::Boards, Verdict::Bad, moduleName(m), value, text.text, text.fix);
      else if (lost) add(Part::Boards, Verdict::Warn, moduleName(m), value, "Some answers of this module are lost.", "Check the plugs of the ribbon: a contact is loose.");
      else if (v.state == MotorState::Running) add(Part::Boards, Verdict::Ok, moduleName(m), value, text.text);
      else if (v.state == MotorState::Resting) add(Part::Boards, Verdict::Try, moduleName(m), value, "Answers, but no lever uses it. Choose it on the page Levers.");
      else add(Part::Boards, Verdict::Try, moduleName(m), value, "Its lever looks for its zero.");
    }
  }

  void power() {
    if (!h.scanned || held(h.bus)) return;
    const int vbus = s.portMv, current = h.port.milliamps();
    std::string value = thousandths(vbus) + " V";
    if (current) value += ", " + thousandths(current) + " A";
    const std::string name = t("Supply");
    auto bad = [&](const char* text, const char* fix) { add(Part::Power, Verdict::Bad, name, value, text, fix); };
    if (vbus > MAX_VBUS_MV) return bad("The voltage is higher than 20 V.", "Unplug the desk now and try another charger. If this stays, check R3 and R4 on the main board.");
    // The 3.3 V of the Pico feeds the controller as well, so it answers without a charger. But then nothing is attached.
    if (vbus < 1000 && !h.port.attached()) return bad("It has no voltage.", "Plug the charger into the socket POWER, not into the Pico. Then check the fuse F1 on the main board.");
    if (!h.bus.has(0x28)) return bad("It has voltage, but its USB-C controller does not answer.", "Check the solder joints of U1 on the main board.");
    if (!h.port.isSetUp()) return bad("The memory of its USB-C controller is not written, so it does not ask for 20 V.", "Unplug the USB-C cable and plug it in again. If this stays, check U1 on the main board.");
    if (vbus < 1000) return bad("Its USB-C controller works, but the voltage does not reach the Pico.", "Check R3 and R4 on the main board.");
    if (vbus < 4000 || (vbus > 5700 && vbus < MIN_VBUS_MV)) return bad("This is neither 5 V nor 20 V.", "Measure the voltage at C15 of the main board. If it is right there, check R3 and R4. If not, try another charger.");
    if (!fullPower(h.port, vbus)) add(Part::Power, Verdict::Warn, name, value, "Lamps, motors and the buttons of the lever modules stay off with this charger.", "Use a USB-C charger with 20 V and 1.5 A (30 W or more) and a cable with USB-C at both ends, in the socket POWER.");
    else add(Part::Power, Verdict::Ok, name, value, "Enough for lamps and motors.");
    if (s.weakFive) add(Part::Power, Verdict::Bad, t("5 V for the Pico"), "", "The converter for the 5 V does not hold its voltage. The Pico can stop at any moment.", "Do not drive with it. Unplug the ribbons and the button panel one after another. If it stays, check U2 on the main board.");
    if (s.lampShort) add(Part::Power, Verdict::Bad, t("12 V for the lamps"), "GP7", "Shorted or overloaded: the switch U4 limits the current.", "Unplug the ribbons and the button panel one after another. The last one has the short circuit. With none left check the main board.");
    else if (s.lampSupply && !s.lampVolts) add(Part::Power, Verdict::Bad, t("12 V for the lamps"), "GP7", "The converter for the 12 V does not run.", "Check U3 on the main board. Its green lamp 12V shows the same.");
    else if (s.lampSupply) add(Part::Power, Verdict::Try, t("12 V for the lamps"), "GP7", "Switched on. The desk cannot measure it behind the switch, so light a lamp below.", "All dark: measure pin 3 of BUS LEFT on the main board. Without 12 V check U4 there.");
  }

  void panel() {
    add(Part::Boards, Verdict::Try, t("Main board"), "0x28, 0x38", "The controller works as a button panel. That is wrong in a modular desk: its main board did not answer at the start.",
        h.scanned && held(h.bus) ? "Only for a modular desk: repair the line at 0 V first, then restart." : "Only for a modular desk: check the solder joints of U1, U8, R21 and R22 on the main board, then restart.");
    if (!h.scanned || !line("Bus of the control module", "Button panel: check the wires of the sensor and of the button module. Modular desk: unplug it and take the cable BUTTON PANEL off the main board. If it works now, the short circuit is in that cable or on the panel, if not, on the main board.")) return;
    if (s.expander) add(Part::Boards, Verdict::Ok, t("Button module"), "0x20", "Answers.");
  }

  void lever(int i) {
    const LeverConfig& l = c.levers[i];
    const LeverWatch& w = h.levers[i];
    const std::string name = t("Lever") + (" " + std::to_string(i + 1));
    auto say = [&](Verdict v, const std::string& value, const char* text, const char* fix = "") { add(Part::Levers, v, name, value, text, fix); };
    const std::string place = isModule(l.source) ? moduleName(moduleOf(l.source)) : "0x36";
    if (s.status[i] == LeverStatus::NoPower) return say(Verdict::Try, place, "Its module needs a charger with 20 V. Repair the supply first.");
    if (isModule(l.source) && s.status[i] == LeverStatus::NoSensor) return say(Verdict::Try, place, "Its module does not give an angle. Repair that first.");
    if (s.status[i] == LeverStatus::Searching) return say(Verdict::Try, place, "It looks for its zero. Keep your hands off it for some seconds.");
    if (s.status[i] == LeverStatus::NoSensor) return say(Verdict::Bad, place, "The angle sensor does not answer.", "Check the wires of the sensor: 3.3 V, GND, SDA on GP20, SCL on GP21.");
    if (s.status[i] == LeverStatus::NoMagnet) return say(Verdict::Bad, "", "The sensor works, but it sees no magnet.", "Push the magnet cap onto the axle up to its stop and tighten its screw. Look whether the magnet is in it.");

    const int range = rawRange(l.source), travel = w.high - w.low;
    const bool angle = isAngle(l.source), module = isModule(l.source);
    std::string value = angle ? std::string(t("magnet gain")) + " " + std::to_string(s.agc[i]) + ", " : "";
    value += std::string(t("noise")) + " " + (w.quiet < 0 ? "–" : std::to_string(w.quiet)) + ", " + t("travel") + " " + (angle || module ? std::to_string(travel * 360 / range) + "°" : std::to_string(travel * 100 / range) + " %");
    if (angle && w.magnet & 0x08) return say(Verdict::Warn, value, "The magnet is too strong or too close.", "Check the distance between the magnet and the sensor: the best gain is about 64.");
    if (angle && w.magnet & 0x10) return say(Verdict::Warn, value, "The magnet is too weak or too far away.", "Push the magnet cap onto the axle up to its stop and tighten its screw. The magnet has to be magnetised across its diameter.");
    if (w.lost > 10 && w.lost > w.reads / Limits::LOST) return say(Verdict::Warn, value, "Some readings fail.", "Check the plugs of the sensor cable: a contact is loose.");
    if (w.quiet > (angle ? Limits::NOISE_ANGLE : module ? Limits::NOISE_MODULE : Limits::NOISE_POT)) return say(Verdict::Warn, value, "The reading is restless. Let the lever rest for some seconds.", angle ? "If this stays, tighten the screw of the magnet cap." : module ? "If this stays, the motor swings: choose no force for this lever and look whether it ends." : "If this stays, check the three wires of the potentiometer.");
    if (angle && (s.agc[i] < Limits::GAIN_EDGE || s.agc[i] > Limits::GAIN_MAX - Limits::GAIN_EDGE)) return say(Verdict::Warn, value, "The magnet gain is close to its limit.", "Check the distance between the magnet and the sensor: the best gain is about 64.");
    if (travel < range / 20) return say(Verdict::Try, value, "Move this lever from end to end.", module ? "If nothing changes, the belt does not turn with the lever, or the plug ENCODER is loose." : "If nothing changes, the magnet does not turn with the axle, or the wiper of the potentiometer is not connected.");
    if (!l.calibrated()) return say(Verdict::Try, value, "Works. Store its range on the page Levers.");
    say(Verdict::Ok, value, "Works.");
  }

  void contact(const std::string& name, const std::string& place, const PressWatch& w, uint64_t bits, int lamp = -1, const char* action = "Press it.") {
    if (w.stuck & bits) add(Part::Buttons, Verdict::Bad, name, place, "Closed all the time.", "Look for a solder bridge at the part and at its plug, and for a wire to GND.", lamp);
    else if ((w.worked & bits) == bits) add(Part::Buttons, Verdict::Ok, name, place, "Works.", "", lamp);
    else if (w.worked & bits) add(Part::Buttons, Verdict::Bad, name, place, "Only one of its two contacts works.", "Check the solder joints of the knob and the wide ribbon between the main board and the knob board.");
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
      if (!hasPlace(m) || !present(m)) continue;
      const bool direction = c.direction == fromModule(m);
      static constexpr const char* DIRECTION[] = {"Direction forward", "Direction neutral", "Direction reverse"};
      for (int i = 0; i < CONTACTS; i++) {
        const int bit = contactBit(m, i, direction);
        contact(direction ? t(DIRECTION[i]) : moduleName(m), "SW" + std::to_string(3 - i), h.buttons, 1ull << bit, bit);
      }
    }
    contact(t("Menu knob, turn"), "GP2, GP1", h.knobs, 1u << KNOB_MENU_A | 1u << KNOB_MENU_B, -1, "Turn it.");
    contact(t("Menu knob, push"), "GP11", h.knobs, 1u << KNOB_MENU_SW);
    contact(t("Headlight knob, turn"), "GP9, GP8", h.knobs, 1u << KNOB_LIGHT_A | 1u << KNOB_LIGHT_B, -1, "Turn it.");
    contact(t("Headlight knob, push"), "GP6", h.knobs, 1u << KNOB_LIGHT_SW);
  }

  void controller() {
    const std::string us = " µs", ms = " ms";
    const LoopWatch &fast = h.loop, &slow = sys.loop;
    if (fast.rate) {
      const std::string value = std::to_string(fast.rate) + "/s, " + std::to_string(fast.average) + "–" + std::to_string(fast.longest) + us + ", max " + std::to_string(fast.worst) + us;
      if ((int)fast.rate < Limits::RATE) add(Part::Controller, Verdict::Warn, t("Core of the controls"), value, "The controls are read too slowly.", "Usually a chip does not answer in time. Repair the boards first.");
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
                    {Verdict::Bad, "The supply voltage broke down.", "Watch the green lamp 5V of the main board while the lamps are lit. Then try another cable and charger."}};
    const auto& r = RESTARTS[(int)sys.restart];
    add(Part::Controller, r.verdict, t("Last start"), "", r.text, r.fix);
  }
};
