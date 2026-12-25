// Settings kept in flash, and the pin table of each layout.
#pragma once
#include <cstddef>
#include <cstdint>
#include <cstring>
#include "lever.h"

constexpr int LEVERS = 8;  // one per lever module, the button panel has three
constexpr int PANEL_LEVERS = 3;

enum class Layout : uint8_t { Panel, Platform, Count };
enum class Language : uint8_t { Polish, English };  // of the screen

/// Direct GPIO panel (Eaton M22 buttons). The order is the button number in the protocol.
namespace PanelPins {
constexpr uint8_t BUTTONS[] = {2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 16, 18, 19};
constexpr uint8_t CALIBRATE = 17;
}

/// Main board of the modular desk, hardware/platform/WIRING.md. The button order is in protocol.h.
namespace PlatformPins {
constexpr uint8_t BUTTONS[] = {18, 9, 8, 16, 10, 17, 11, 13};
constexpr uint8_t MENU_A = 22, MENU_B = 19, LIGHT_A = 27, LIGHT_B = 26;
constexpr uint8_t MENU_SW = 15, LIGHT_SW = 14;
constexpr uint8_t TFT_BL = 0, TFT_RST = 1, TFT_SCK = 2, TFT_MOSI = 3, TFT_DC = 4, TFT_CS = 5;
constexpr uint8_t SDA1 = 6, SCL1 = 7;
constexpr uint8_t LAMP_SUPPLY = 12;  // high = 12 V on
constexpr uint8_t VBUS_SENSE = 28;   // voltage at the USB-C socket through 68k and 10k
}

constexpr uint8_t SDA0 = 20, SCL0 = 21;  // both layouts

struct Config {
  Layout layout = Layout::Panel;
  uint8_t gamepad = 0;
  uint8_t brightness = 80;  // percent
  Language language = Language::Polish;
  LeverConfig levers[LEVERS];
  Source direction = Source::Off;  // desk: lever module with the direction buttons
  char ssid[33] = "";
  char pass[64] = "";
  char key[13] = "";  // what the desk itself asks for on Wi-Fi, made at the first start with a radio

  void defaults(Layout wiring = Layout::Panel) {
    *this = Config();
    layout = wiring;
    for (int i = 1; i < LEVERS; i++) levers[i].brake = true;  // the first one drives
    if (wiring == Layout::Platform) {
      // The Impuls lever: detent 5.6 degrees to each side, emergency brake behind a ridge.
      levers[0].reset(Source::Module);
      direction = Source::Module;
      levers[0].zone = 70;
      levers[0].emergency = 145;
      return;
    }
    levers[0].reset(Source::PotGp26);
    levers[1].reset(Source::PotGp27);
    levers[2].reset(Source::PotGp28);
  }

  /// First start of a desk: the modules with an angle sensor become the levers, from the left.
  void assignModules(uint8_t sensors) {
    if (!sensors) return;
    int lever = 0;
    for (int i = 0; i < MODULES; i++) {
      if (!(sensors & 1u << i)) continue;
      if (lever == 0) direction = fromModule(i);
      levers[lever++].reset(fromModule(i));
    }
  }

  /// A lever whose haptic board was seen for the first time: it imitates the levers of the Impuls until the user chooses. From
  /// then on the desk knows that its notches need the motor. `boards` has a bit per module. True when something changed.
  bool adoptMotors(uint8_t boards) {
    bool changed = false;
    for (LeverConfig& l : levers) {
      if (l.feel || !isModule(l.source) || !(boards >> moduleOf(l.source) & 1)) continue;
      l.feel = l.usualFeel();
      changed = true;
    }
    return changed;
  }

  /// Defaults, but with what has nothing to do with the levers: a value this firmware does not know, or another
  /// wiring, must not cost the user the network.
  void repair(Layout wiring) {
    const Config old = *this;
    defaults(wiring);
    gamepad = old.gamepad;
    if (old.brightness <= 100) brightness = old.brightness;
    language = old.language;
    memcpy(ssid, old.ssid, sizeof(ssid));
    memcpy(pass, old.pass, sizeof(pass));
    memcpy(key, old.key, sizeof(key));
  }

  /// Whether the pins of a lever sensor are free in this setup.
  static bool sourceAllowed(Layout layout, Source s) {
    if (s >= Source::Count) return false;
    if (s == Source::Off) return true;
    return isPot(s) || s == Source::Angle ? layout == Layout::Panel : isModule(s) && layout == Layout::Platform;
  }

  /// First problem as text, or nullptr.
  const char* problem() const {
    if (layout >= Layout::Count) return "Unknown layout";
    if (brightness > 100) return "Brightness is 0 to 100";
    for (int i = 0; i < LEVERS; i++) {
      if (levers[i].zone > MAX_ZONE) return "The neutral zone is 0 to 15 %";
      if (levers[i].emergency > MAX_EMERGENCY) return "The emergency brake zone is 0 to 25 %";
      if (levers[i].feel > FEEL_COUNT) return "No such feel";
      if (!sourceAllowed(layout, levers[i].source)) return "That lever sensor's pins are taken in this layout";
      if (layout == Layout::Panel && i >= PANEL_LEVERS && levers[i].source != Source::Off) return "The button panel has three levers";
      for (int j = 0; j < i; j++) {
        if (levers[i].source != Source::Off && levers[i].source == levers[j].source) return "Two levers use the same sensor";
      }
    }
    if (direction != Source::Off && !(layout == Layout::Platform && isModule(direction))) return "The direction buttons need a lever module";
    return nullptr;
  }
};
