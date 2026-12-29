// Settings kept in flash, and the pin table of each layout.
#pragma once
#include <cstddef>
#include <cstdint>
#include <cstring>
#include "lever.h"

constexpr int LEVERS = 8;  // in the protocol. The desk has room for four, the button panel for three
constexpr int PANEL_LEVERS = 3;

enum class Layout : uint8_t { Panel, Platform, Count };
enum class Language : uint8_t { Polish, English };  // of the screen

/// Direct GPIO panel (Eaton M22 buttons). The order is the button number in the protocol.
namespace PanelPins {
constexpr uint8_t BUTTONS[] = {2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 16, 18, 19};
constexpr uint8_t CALIBRATE = 17;
}

/// Main board of the modular desk, hardware/platform/WIRING.md.
namespace PlatformPins {
constexpr uint8_t MENU_A = 2, MENU_B = 1, LIGHT_A = 9, LIGHT_B = 8;
constexpr uint8_t MENU_SW = 11, LIGHT_SW = 6;
constexpr uint8_t BUZZER = 0;  // a PWM slice of its own: GP1, the other pin of the slice, only reads
constexpr uint8_t TFT_BL = 10, TFT_CS = 19, TFT_DC = 13, TFT_SCK = 26, TFT_MOSI = 27;  // SPI1
constexpr uint8_t TX[] = {16, 4}, RX[] = {17, 5}, DE[] = {18, 3};  // RS-485 of the left side on UART0, of the right side on UART1
constexpr uint8_t RUN[] = {14, 15};  // high = the first, the second module of both sides may run
constexpr uint8_t PANEL_INT = 22;    // low = a contact of the button panel changed
constexpr uint8_t SD_DO = 12;        // data from the microSD card, which shares SPI1 with the screen
constexpr uint8_t LAMP_EN = 7;       // high = 12 V on, switched 200 times a second to dim them
constexpr uint8_t VBUS_SENSE = 28;   // voltage at the USB-C socket through 68k and 10k
}

constexpr uint8_t SDA0 = 20, SCL0 = 21;  // both layouts

struct Config {
  Layout layout = Layout::Panel;
  uint8_t gamepad = 0;
  uint8_t brightness = 80;  // of the screen, percent
  uint8_t dimLamps = 0;     // desk: the button lamps get their 12 V only a part of the time
  uint8_t glow = 0;         // desk: idle lamps glow faintly
  uint8_t volume = 50;      // desk: of the buzzer, percent, 0 = silent
  Language language = Language::Polish;
  LeverConfig levers[LEVERS];
  Source direction = Source::Off;  // desk: lever module with the direction buttons
  bool assigned = false;           // desk: the levers know their modules
  char ssid[33] = "";
  char pass[64] = "";
  char key[13] = "";  // what the desk itself asks for on Wi-Fi, made at the first start with a radio

  void defaults(Layout wiring = Layout::Panel) {
    *this = Config();
    layout = wiring;
    for (int i = 1; i < LEVERS; i++) levers[i].brake = true;  // the first one drives
    if (wiring == Layout::Platform) {
      // The Impuls lever: detent 6.2 degrees to each side. Its emergency brake zone comes with its feel.
      levers[0].reset(Source::Module);
      direction = Source::Module;
      levers[0].zone = 70;
      return;
    }
    levers[0].reset(Source::PotGp26);
    levers[1].reset(Source::PotGp27);
    levers[2].reset(Source::PotGp28);
  }

  /// First start of a desk: the modules it found become the levers, from the left.
  void assignModules(uint8_t found) {
    if (!found) return;
    int lever = 0;
    for (int i = 0; i < MODULES; i++) {
      if (!(found & 1u << i)) continue;
      if (lever == 0) direction = fromModule(i);
      levers[lever++].reset(fromModule(i));
    }
    assigned = true;
  }

  /// Defaults, but with what has nothing to do with the levers: a value this firmware does not know, or another
  /// wiring, must not cost the user the network.
  void repair(Layout wiring) {
    const Config old = *this;
    defaults(wiring);
    gamepad = old.gamepad;
    if (old.brightness <= 100) brightness = old.brightness;
    dimLamps = old.dimLamps;
    glow = old.glow;
    if (old.volume <= 100) volume = old.volume;
    language = old.language;
    memcpy(ssid, old.ssid, sizeof(ssid));
    memcpy(pass, old.pass, sizeof(pass));
    memcpy(key, old.key, sizeof(key));
  }

  /// Whether the pins of a lever sensor are free in this setup.
  static bool sourceAllowed(Layout layout, Source s) {
    if (s >= Source::Count) return false;
    if (s == Source::Off) return true;
    return isPot(s) || s == Source::Angle ? layout == Layout::Panel : isModule(s) && hasPlace(moduleOf(s)) && layout == Layout::Platform;
  }

  /// First problem as text, or nullptr.
  const char* problem() const {
    if (layout >= Layout::Count) return "Unknown layout";
    if (brightness > 100) return "Brightness is 0 to 100";
    if (volume > 100) return "The volume is 0 to 100";
    for (int i = 0; i < LEVERS; i++) {
      if (levers[i].zone > MAX_ZONE) return "The neutral zone is 0 to 15 %";
      if (levers[i].emergency > MAX_EMERGENCY) return "The emergency brake zone is 0 to 25 %";
      if (levers[i].strength < 25 || levers[i].strength > 100 || levers[i].damping > 100) return "Invalid haptics";
      if (levers[i].feel > FEEL_COUNT) return "No such feel";
      if (!sourceAllowed(layout, levers[i].source)) return "That lever sensor's pins are taken in this layout";
      if (layout == Layout::Panel && i >= PANEL_LEVERS && levers[i].source != Source::Off) return "The button panel has three levers";
      for (int j = 0; j < i; j++) {
        if (levers[i].source != Source::Off && levers[i].source == levers[j].source) return "Two levers use the same sensor";
      }
    }
    if (direction != Source::Off && !(isModule(direction) && sourceAllowed(layout, direction))) return "The direction buttons need a lever module";
    return nullptr;
  }
};
