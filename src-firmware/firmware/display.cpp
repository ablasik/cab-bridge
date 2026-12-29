#include "display.h"
#include <Adafruit_ST7796S.h>
#include <SPI.h>
#include <hardware/pwm.h>
#include "app.h"
#include "inputs.h"
#include "motor_text.h"
#include "net.h"
#include "picture.h"
#include "polish.h"
#include "protocol.h"
#include "sound.h"
#include "alerts.h"
#include "telemetry.h"
#include "ips.h"

namespace {

using namespace PlatformPins;

/// In the byte order of the panel, so the picture goes out as it is.
constexpr uint16_t color565(uint16_t c) { return c << 8 | c >> 8; }
using namespace Ips;
constexpr uint16_t BLACK = 0, WHITE = 0xFFFF, NAVY = paper, RED = danger, AMBER = warning;
constexpr int FOOT = 282;
constexpr uint32_t REFRESH_MS = 33;
constexpr uint32_t SPI_HZ = 15000000;  // the ST7796S allows one bit every 66 ns
constexpr int WIDTH = 480, HEIGHT = 320, TOP = 62;
constexpr int LINE = 38;  // characters across the screen

enum Page { VEHICLE, STATUS, LEVER, INPUTS, SETTINGS, PAGES };
constexpr const char* TITLES[][PAGES] = {{"Funkcje", "Stan", "Dźwignie", "Przyciski", "Ustawienia"},
                                         {"Controls", "Status", "Levers", "Buttons", "Settings"}};
constexpr const char* STATUS_TEXT[][(int)LeverStatus::Count] = {{"wył.", "ok", "czujnik?", "magnes?", "kalibruj", "szuka zera", "brak 20 V"},
                                                                {"off", "ok", "no sensor", "no magnet", "calibrate", "finds zero", "no 20 V"}};

class Screen : public GFXcanvas16 {
public:
  Screen() : GFXcanvas16(::WIDTH, ::HEIGHT, false) {}
  bool begin() { return buffer = (uint16_t*)malloc(::WIDTH * ::HEIGHT * 2); }
};

struct Panel : Adafruit_ST7796S {
  Panel() : Adafruit_ST7796S(&SPI1, TFT_CS, TFT_DC, -1) {}  // its reset pin has a capacitor on the main board
  void begin(uint32_t) override { Adafruit_ST7796S::begin(SPI_HZ); }  // init() would send its commands at 32 MHz
} panel;
Screen tft;
Canvas ui{tft};

/// Send the parts that changed, in the background. True when the panel shows the whole picture.
bool flush() {
  static ChangedTiles<WIDTH, HEIGHT> tiles;
  static uint16_t part[tiles.BUFFER];  // goes out while the next one is not prepared yet
  static bool scanned = false, busy = false;
  if (busy) {
    if (!SPI1.finishedAsync()) return false;
    panel.endWrite();
    busy = false;
  }
  if (!scanned) tiles.scan(tft.getBuffer());
  Area area;
  scanned = tiles.next(tft.getBuffer(), area, part);
  if (!scanned) return true;
  panel.startWrite();
  panel.setAddrWindow(area.x, area.y, area.w, area.h);
  busy = SPI1.transferAsync(part, nullptr, area.w * area.h * 2);
  if (!busy) {  // no free DMA channel
    SPI1.transfer(part, nullptr, area.w * area.h * 2);
    panel.endWrite();
  }
  return false;
}

Telemetry telemetry;
Page page = VEHICLE;
bool inMenu = false;  // the knob moves through the items of a page, not through the pages
int item = 0;
int calLever = -1, calStep = 0;  // calibration in progress
LeverConfig beforeCal;           // the lever as it was, for cancelling
bool editing = false;  // the knob changes the value of the item
Source choice = Source::Off;  // module being chosen
bool choiceBrake = false;     // kind of lever being chosen
int choiceFeel = 0;           // feel being chosen
bool showSetup = false;  // how to enter the home network from a phone
int control = 0;  // selected on the controls page
bool choosing = false, confirming = false;
char asked[sizeof(Telemetry::Control::label)] = "";  // function that is being chosen or confirmed
uint32_t noticeMs = 0;
uint32_t drawnMs = 0;
uint32_t pictureMs = 0;  // start of the test picture, 0 = none
bool languageSaved = true;
uint32_t languageMs = 0;  // when DragonBridge last changed the language in the flash
bool pictureWanted = false;
const char* notice = "";

/// A line of the settings. The first four exist once per lever.
enum Item : uint8_t { CALIBRATE, MODULE, KIND, FEEL, DIRECTION, LANGUAGE, BRIGHTNESS, VOLUME, LAMPS, GLOW, GAMEPAD, WIFI, SONG, RESTART };
struct Line {
  Item item;
  int lever;  // or the number of the song
};

/// Lines for the levers in use and one more, so another lever can be added.
int settingsLines(Line* out) {
  int n = 0, spare = -1;
  for (int i = 0; i < LEVERS; i++) {
    if (App::config.levers[i].source != Source::Off) out[n++] = {CALIBRATE, i};
  }
  for (int i = 0; i < LEVERS; i++) {
    if (App::config.levers[i].source != Source::Off) out[n++] = {MODULE, i};
    else if (spare < 0) out[n++] = {MODULE, spare = i};
  }
  for (int i = 0; i < LEVERS; i++) {
    if (App::config.levers[i].source != Source::Off) out[n++] = {KIND, i};
  }
  for (int i = 0; i < LEVERS; i++) {
    if (App::config.levers[i].source != Source::Off) out[n++] = {FEEL, i};
  }
  for (Item item : {DIRECTION, LANGUAGE, BRIGHTNESS, VOLUME, LAMPS, GLOW, GAMEPAD, WIFI}) out[n++] = {item, 0};
  for (int i = 0; i < Sound::SONG_COUNT; i++) out[n++] = {SONG, i};
  out[n++] = {RESTART, 0};
  return n;
}
constexpr int MAX_LINES = 4 * LEVERS + 9 + Sound::SONG_COUNT;

int language() { return (int)App::config.language; }
/// The text in the language of the screen.
const char* tr(const char* polish, const char* english) { return App::config.language == Language::Polish ? polish : english; }

bool resting = false;  // the screen is dark, nobody uses the desk
uint32_t usedMs = 0;   // when somebody last did
bool brightnessSaved = true;
uint32_t brightnessMs = 0;

void backlight() { analogWrite(TFT_BL, resting ? 0 : App::config.brightness * 255 / 100); }

void changeBrightness(int steps) {
  App::config.brightness = constrain(App::config.brightness + steps * 5, 5, 100);
  backlight();
}

Sound::Player player;
Sound::FaultWatch faultWatch;

constexpr uint32_t SOUND_DIVIDER = 8;  // reaches down to 286 Hz

/// Core 0 sets the pitch, the PWM makes the tone alone.
void sound() {
  static uint16_t last = 0;
  static uint8_t lastVolume = 0;
  const auto &shp = telemetry.warnings[0], &ca = telemetry.warnings[1];
  const uint16_t hz = player.pitch(millis(), shp.known && shp.on, ca.known && ca.on);
  const uint8_t volume = App::config.volume;
  if (hz == last && volume == lastVolume) return;
  last = hz;
  lastVolume = volume;
  const uint32_t period = hz ? F_CPU / SOUND_DIVIDER / hz : 0;
  if (hz) pwm_set_wrap(pwm_gpio_to_slice_num(BUZZER), period - 1);
  pwm_set_gpio_level(BUZZER, Sound::level(period, volume));
}

void beginSound() {
  const uint slice = pwm_gpio_to_slice_num(BUZZER);
  pwm_set_clkdiv_int_frac(slice, SOUND_DIVIDER, 0);
  pwm_set_gpio_level(BUZZER, 0);
  pwm_set_enabled(slice, true);
  gpio_set_function(BUZZER, GPIO_FUNC_PWM);
}

void changeVolume(int steps) {
  App::config.volume = constrain(App::config.volume + steps * 10, 0, 100);
  player.play(Sound::SAMPLE_TUNE, millis());
}

/// The charger is read a moment after the start.
bool weakCharger(const InputState& s) { return !s.lampSupply && millis() > 3000; }

const char* weakChargerText(const InputState& s) {
  return s.powerBoard ? tr("Za słaba ładowarka", "Charger too weak") : tr("Układ zasilania nie odpowiada", "Power chip does not answer");
}

const char* weakChargerHelp(const InputState& s) {
  return s.powerBoard ? tr("Potrzeba USB-C 30 W, 20 V", "Needs USB-C 30 W, 20 V") : tr("Odłącz USB-C i podłącz znowu", "Unplug USB-C, then plug it in");
}

/// The first control that does not work as the driver expects, or does not yet. A brake without its sensor stays where it was.
bool controlFault(const InputState& s, char* out, int size) {
  for (int m = 0; m < MODULES; m++) {
    if (!(s.lost >> m & 1)) continue;
    snprintf(out, size, m < MODULES_PER_SIDE ? tr("Lewy moduł %d nie działa", "Left module %d does not work") : tr("Prawy moduł %d nie działa", "Right module %d does not work"), m % MODULES_PER_SIDE + 1);
    return true;
  }
  for (int i = 0; i < LEVERS; i++) {
    if (App::config.levers[i].source == Source::Off) continue;
    // What its motor says names the fault better than the lever that has no angle because of it.
    const MotorView motor = isModule(App::config.levers[i].source) ? s.motors[moduleOf(App::config.levers[i].source)] : MotorView{};
    if (s.lampSupply && motor.fault != MotorFault::None) {
      snprintf(out, size, "%s %d: %s", tr("Dźwignia", "Lever"), i + 1, tr(motorText(motor).polish, motorText(motor).english));
      return true;
    }
    if (s.status[i] == LeverStatus::Searching) {
      snprintf(out, size, tr("Dźwignia %d szuka zera, puść ją", "Lever %d finds its zero, let go"), i + 1);
      return true;
    }
    const bool broken = s.status[i] == LeverStatus::NoSensor || s.status[i] == LeverStatus::NoMagnet;
    if (!broken && !s.held[i]) continue;
    if (!broken && App::config.levers[i].cruiseFromStop())
      snprintf(out, size, tr("Tempomat %d ustaw na OFF", "Set cruise lever %d to OFF"), i + 1);
    else snprintf(out, size, broken ? tr("Dźwignia %d nie działa!", "Lever %d does not work!") : tr("Dźwignię %d ustaw na 0", "Move lever %d to 0"), i + 1);
    return true;
  }
  return false;
}

/// The line on top: the page, or what is more important now. The rest of the screen stays live.
void drawTop(const InputState& s, bool again = false) {
  constexpr uint32_t SHOW_MS = 2000;
  static char drawn[LINE + 2] = "";
  static uint16_t drawnBack = 0;
  char line[LINE + 2] = "";
  uint16_t back = NAVY;
  // Each warning takes its turn with the title of the page.
  const char* turns[7] = {nullptr};
  int count = 1;
  char fault[LINE + 2];
  if (controlFault(s, fault, sizeof(fault))) turns[count++] = fault;
  if (s.weakFive) turns[count++] = tr("Awaria zasilania 5 V", "Fault of the 5 V supply");
  if (s.lampShort) turns[count++] = tr("Zwarcie zasilania lampek", "Short in the lamp supply");
  if (Sound::emergencyLost(s, App::config)) turns[count++] = tr("Brak hamulca nagłego!", "No emergency brake!");
  if (weakCharger(s)) {
    turns[count++] = weakChargerText(s);
    turns[count++] = weakChargerHelp(s);
  }
  const char* warning = turns[millis() / SHOW_MS % count];
  if (telemetry.noticeNew) {
    telemetry.noticeNew = false;
    noticeMs = millis();
  }
  if (noticeMs && millis() - noticeMs > SHOW_MS) noticeMs = 0;

  // Cab indications stay on the monitor. Reserve this line for the desk itself.
  if (noticeMs) {
    copyText(line, sizeof(line), telemetry.notice);
    back = WHITE;
  } else if (warning) {
    copyText(line, sizeof(line), warning);
    back = RED;
  } else {
    copyText(line, sizeof(line), TITLES[language()][page]);
  }
  if (!again && back == drawnBack && !strcmp(line, drawn)) return;
  strcpy(drawn, line);
  drawnBack = back;
  ui.box(0, 0, WIDTH, TOP, paper);
  if (back == NAVY) {
    ui.picture<480, 62>(0, 0, night);
    ui.label(18, 23, 222, line, font26, ink);
    for (int i = 0; i < PAGES; ++i) ui.box(19 + i * 22, 46, 16, 4, i == page ? accent : quiet, 2);
  } else {
    ui.draw(back == RED ? Alert24 : Light24, 16, 18, back == RED ? danger : accent);
    ui.label(52, 30, 416, line, font19, back == RED ? danger : ink);
    ui.box(0, 60, WIDTH, 2, back == RED ? danger : accent);
  }
}

void frame() {
  tft.fillScreen(BLACK);
  drawTop(Inputs::snapshot(), true);
}

/// Colours in a known order, a line along each edge, and fine patterns that show errors on the cable.
void drawTestPicture() {
  constexpr uint16_t COLORS[] = {color565(0xF800), color565(0x07E0), color565(0x001F), WHITE};
  constexpr const char* NAMES[][4] = {{"CZERWONY", "ZIELONY", "NIEBIESKI", "BIAŁY"}, {"RED", "GREEN", "BLUE", "WHITE"}};
  constexpr int W = WIDTH / 4, BARS = 120, MIDDLE = 210;
  tft.fillScreen(BLACK);
  for (int i = 0; i < 4; i++) {
    char name[12];
    copyText(name, sizeof(name), NAMES[language()][i]);
    tft.fillRect(i * W, 0, W, BARS, COLORS[i]);
    ui.label(i * W, BARS / 2, W, name, font19, i == 2 ? WHITE : BLACK, 1);
  }
  for (int x = 0; x < WIDTH; x++) {
    const uint8_t v = x * 255 / (WIDTH - 1);
    tft.drawFastVLine(x, BARS, MIDDLE - BARS, color565((v & 0xF8) << 8 | (v & 0xFC) << 3 | v >> 3));
  }
  for (int y = MIDDLE; y < HEIGHT; y++) {
    for (int x = 0; x < WIDTH; x++) {
      if (x < WIDTH / 2 ? (x + y) & 1 : x & 1) tft.drawPixel(x, y, WHITE);
    }
  }
  tft.drawRect(0, 0, WIDTH, HEIGHT, AMBER);
}

int percent(const LeverConfig& cfg, int value) {
  if (cfg.cruiseFromStop()) return cfg.cruisePercent(value);
  return cfg.has(CAL_NEUTRAL) ? (value - OUT_CENTER) * 100 / (OUT_CENTER - 1) : value * 100 / OUT_MAX;
}

void body() { ui.box(0, TOP, WIDTH, HEIGHT - TOP, paper); }

void footer(const char* hint, uint16_t color = secondary) {
  ui.box(0, FOOT, WIDTH, HEIGHT - FOOT, surface);
  ui.label(18, 301, 444, hint, font16, color);
}

void actions(const Mask& first, const char* left, const Mask& second, const char* right, int at = 0, int count = 0) {
  ui.box(0, FOOT, WIDTH, HEIGHT - FOOT, surface);
  ui.draw(first, 15, 291, accent);
  ui.label(43, 301, 142, left, font16, ink);
  ui.draw(second, 192, 291, accent);
  ui.label(220, 301, 166, right, font16, ink);
  if (count) {
    char position[18];
    snprintf(position, sizeof(position), "%d / %d", at + 1, count);
    ui.label(386, 301, 76, position, font16, secondary, 2);
  }
}

void navigation() {
  actions(Turn20, tr("Zmień stronę", "Change page"), Hold20, tr("Funkcje", "Controls"));
}

void drawSetup(int y) {
  if (!Net::setupPassword()) return;
  ui.label(22, y, 440, tr("Ustaw Wi-Fi telefonem", "Set up Wi-Fi by phone"), font19, accent);
  ui.label(22, y + 29, 430, Net::SETUP_NAME, font22, ink);
  ui.label(22, y + 58, 140, tr("Hasło", "Password"), font19, secondary);
  ui.label(162, y + 58, 290, Net::setupPassword(), font19, ink);
  ui.label(22, y + 87, 140, tr("Adres", "Address"), font19, secondary);
  ui.label(162, y + 87, 290, Net::SETUP_ADDRESS, font19, ink);
}

struct Symbol {
  const Mask &small, &large;
};

// A custom profile may use any wording. Only the icon is inferred, never the action.
Symbol symbol(const Telemetry::Control& c) {
  const char* label = c.label;
  if (strstr(label, "Tempomat") || strstr(label, "Cruise")) return {Dial24, Dial48};
  if (strstr(label, "anto")) return {Panto24, Panto48};
  if (strstr(label, "Wiper") || strstr(label, "Wycier")) return {Wiper24, Wiper48};
  if (strstr(label, "light") || strstr(label, "wiat") || strstr(label, "Lamp")) return {Light24, Light48};
  if (strstr(label, "Cab") || strstr(label, "kabin")) return {Cab24, Cab48};
  if (strstr(label, "brake") || strstr(label, "Ham.")) return {Brake24, Brake48};
  if (c.confirm) return {Alert24, Alert48};
  if (c.choice) return {Adjust24, Adjust48};
  return c.value[0] ? Symbol{Toggle24, Toggle48} : Symbol{Pulse24, Pulse48};
}

void scrollThumb(int first, int rows, int count) {
  if (count <= rows) return;
  const int track = FOOT - TOP - 14;
  ui.box(473, TOP + 7, 3, track, border);
  ui.box(473, TOP + 7 + track * first / count, 3, track * rows / count, accent);
}

constexpr int VISIBLE = 5;
int firstControl(int count) {
  // Move the highlight within a group before replacing the list over SPI.
  return min(control / VISIBLE * VISIBLE, max(count - VISIBLE, 0));
}

void drawControls() {
  telemetry.expire(millis());
  const int count = telemetry.controlCount();
  body();
  if (!count) {
    inMenu = choosing = confirming = false;
    control = 0;
    const bool empty = telemetry.playing(millis());
    const bool linked = Serial || Net::streamConnected();
    const char* title = empty ? tr("Brak funkcji", "No controls") : linked ? tr("Czekam na SimRail", "Waiting for SimRail")
                                                                        : tr("Czekam na DragonBridge", "Waiting for DragonBridge");
    const char* hint = empty ? tr("Sprawdź Ekran w DragonBridge", "Check Screen in DragonBridge")
                        : linked ? tr("Włącz External input w SimRail", "Enable External input in SimRail")
                                 : tr("Połącz pulpit w aplikacji", "Connect the desk in the app");
    const bool setup = Net::setupPassword() && !empty;
    const int y = setup ? 92 : 153;
    ui.draw(empty ? Adjust48 : Link48, 20, y - 10, accent);
    ui.label(86, y, 380, title, font26, ink);
    ui.label(86, y + 31, 380, hint, font19, secondary);
    if (setup) drawSetup(164);
    navigation();
    return;
  }
  control = min(control, count - 1);
  const auto& current = telemetry.controls[control];
  if ((choosing || confirming) && strcmp(asked, current.label)) choosing = confirming = false;
  if (choosing || confirming) {
    const auto color = confirming ? warning : accent;
    ui.box(18, 80, 68, 68, surface, 14);
    ui.draw(confirming ? Alert48 : symbol(current).large, 28, 90, color);
    ui.label(104, 96, 358, confirming ? tr("Potwierdź polecenie", "Confirm command") : tr("Wybierz wartość", "Choose a value"), font19, color);
    ui.label(104, 130, 358, current.label, font32, ink);
    if (choosing) {
      ui.box(18, 167, 444, 92, focus, 14);
      ui.label(30, 213, 420, !strcmp(current.value, "?") ? "..." : current.value, font48, ink, 1);
    } else {
      ui.label(20, 198, 440, tr("Wysłać polecenie do SimRail?", "Send command to SimRail?"), font26, ink);
      ui.label(20, 238, 440, tr("Przytrzymaj MENU, aby anulować", "Hold MENU to cancel"), font19, secondary);
    }
    if (confirming) actions(Press20, tr("Wyślij", "Send"), Hold20, tr("Anuluj", "Cancel"));
    else {
      actions(Turn20, tr("Zmień", "Change"), Press20, current.confirm ? tr("Dalej", "Next") : tr("Wyślij", "Send"));
      ui.draw(Hold20, 334, 291, accent);
      ui.label(362, 301, 100, tr("Anuluj", "Cancel"), font16, ink);
    }
    return;
  }
  const int first = firstControl(count);
  for (int row = 0; row < min(VISIBLE, count); row++) {
    const auto& c = telemetry.controls[first + row];
    const bool selected = inMenu && first + row == control;
    const int y = 86 + row * 43;
    if (selected) {
      ui.box(9, y - 20, 456, 40, focus, 9);
      ui.box(10, y - 11, 4, 22, accent, 2);
    } else if (row && (!inMenu || first + row - 1 != control)) ui.box(60, y - 22, 400, 1, border);
    ui.draw(symbol(c).small, 23, y - 12, selected ? accent : secondary);
    ui.label(61, y, 248, c.label, font22, ink);
    const bool unknown = !strcmp(c.value, "?");
    const char* value = !c.value[0] ? tr("Impuls", "Pulse") : unknown ? (c.choice ? tr("Ustaw", "Set") : tr("Przełącz", "Toggle")) : c.value;
    ui.label(312, y, 115, value, font19, unknown || !c.value[0] ? secondary : accent, 2);
    if (c.choice || c.confirm) ui.draw(Arrow20, 436, y - 10, c.confirm ? warning : accent);
#ifdef DRAGON_SCREEN_TRACE
    if (selected) {
      tft.setCursor(59, y);
      tft.print(">");
    }
#endif
  }
  scrollThumb(first, VISIBLE, count);
  if (inMenu) {
    const char* act = current.choice ? tr("Ustaw", "Set value") : current.confirm ? tr("Dalej", "Next") : tr("Wykonaj", "Apply");
    actions(Press20, act, Hold20, tr("Wróć do stron", "Leave list"), control, count);
  } else actions(Press20, tr("Wybierz", "Select"), Turn20, tr("Zmień stronę", "Change page"), control, count);
}

int leversInUse() {
  int n = 0;
  for (const LeverConfig& l : App::config.levers) n += l.source != Source::Off;
  return n;
}

void statusLine(int row, const Mask& icon, const char* title, const char* value, uint16_t color) {
  const int y = 85 + row * 43;
  if (row) ui.box(60, y - 22, 400, 1, border);
  ui.draw(icon, 21, y - 12, secondary);
  ui.label(60, y, 150, title, font19, secondary);
  ui.label(215, y, 247, value, font19, color, 2);
}

void drawStatus(const InputState& s) {
  body();
  const bool linked = Serial || Net::streamConnected();
  statusLine(0, Link24, "DragonBridge", Net::streamConnected() ? "Wi-Fi" : linked ? "USB" : tr("Brak połączenia", "Disconnected"), linked ? success : warning);
  statusLine(1, Wifi24, "Wi-Fi", Net::wifiStatus(App::config.language).c_str(), ink);
  if (Net::wifi(false).connected) statusLine(2, Grid24, tr("Hasło pulpitu", "Desk password"), App::config.key, ink);
  else {
    char value[36];
    int working = 0;
    for (LeverStatus status : s.status) working += status == LeverStatus::Ok;
    snprintf(value, sizeof(value), tr("Działa %d z %d", "%d of %d working"), working, leversInUse());
    statusLine(2, Lever24, tr("Dźwignie", "Levers"), value, working == leversInUse() ? success : warning);
  }
  char position[20];
  snprintf(position, sizeof(position), tr("Pozycja %d", "Position %d"), s.lights);
  statusLine(3, Light24, tr("Światła", "Lights"), position, ink);
  statusLine(4, Power24, tr("Lampki", "Lamps"), s.lampShort ? tr("Zwarcie", "Short circuit") : s.lampSupply ? tr("Zasilanie OK", "Power OK") : weakChargerText(s),
             s.lampShort ? danger : s.lampSupply ? success : warning);
  if (!s.lampSupply) footer(weakChargerHelp(s), warning);
  else navigation();
}

void drawLevers(const InputState& s) {
  body();
  const int n = leversInUse();
  int row = 0;
  if (!n) ui.label(20, 160, 440, tr("Brak dźwigni", "No levers"), font26, warning, 1);
  for (int i = 0; i < LEVERS; i++) {
    const auto& cfg = App::config.levers[i];
    if (cfg.source == Source::Off) continue;
    const bool details = n <= 4;
    const int y = 78 + row++ * (details ? (n <= 2 ? 104 : 54) : 26);
    const auto status = s.status[i];
    char name[32], value[16] = "--";
    snprintf(name, sizeof(name), "%s %d", tr("Dźwignia", "Lever"), i + 1);
    if (s.axes[i] != NO_AXIS) {
      if (cfg.cruiseFromStop() && s.axes[i] <= OUT_CENTER) strcpy(value, "OFF");
      else snprintf(value, sizeof(value), "%d%%", percent(cfg, s.axes[i]));
    }
    ui.draw(cfg.cruiseFromStop() ? Dial24 : Lever24, 16, y - 12, secondary);
    ui.label(52, y, 154, name, font19, ink);
    ui.label(205, y, 160, STATUS_TEXT[language()][(int)status], font19, status == LeverStatus::Ok ? success : warning);
    ui.label(370, y, 92, value, font22, ink, 2);
    if (!details) continue;
    const auto motor = isModule(cfg.source) ? s.motors[moduleOf(cfg.source)] : MotorView{};
    const char* state = motor.fault == MotorFault::None && motor.state != MotorState::Running ? tr("Silnik zatrzymany", "Motor stopped") : tr(motorText(motor).polish, motorText(motor).english);
    ui.label(52, y + 23, 330, state, font16, motor.fault == MotorFault::None ? secondary : danger);
    if (motor.temperature) {
      snprintf(value, sizeof(value), "%d C", Heat::celsius(motor.temperature));
      ui.label(384, y + 23, 78, value, font16, secondary, 2);
    }
    if (n <= 2) {
      ui.box(52, y + 49, 410, 7, border, 3);
      if (s.axes[i] != NO_AXIS) {
        const int x = cfg.cruiseFromStop() ? cfg.cruisePercent(s.axes[i]) * 410 / 100 : s.axes[i] * 410 / OUT_MAX;
        const int zero = !cfg.cruiseFromStop() && cfg.has(CAL_NEUTRAL) ? 205 : 0;
        ui.box(52 + min(x, zero), y + 49, max(abs(x - zero), 1), 7, accent);
        ui.box(50 + x, y + 45, 4, 15, ink, 2);
      }
    }
  }
  navigation();
}

void drawButtons(const InputState& s) {
  body();
  for (int i = 0; i < 64; i++) {
    const int x = 10 + i % 8 * 58, y = 65 + i / 8 * 27;
    const bool on = s.buttons >> i & 1;
    char number[4];
    snprintf(number, sizeof(number), "%d", i);
    ui.box(x, y, 54, 24, on ? accent : surface, 5);
    ui.label(x, y + 12, 54, number, font16, on ? paper : secondary, 1);
  }
  if (s.expander) footer(tr("Naciśnij przycisk na pulpicie", "Press a button on the desk"));
  else footer(tr("Panel nie odpowiada. Diagnostyka WWW", "Panel offline. Check web diagnosis"), warning);
}

Source& moduleSetting(Line line) { return line.item == DIRECTION ? App::config.direction : App::config.levers[line.lever].source; }

/// Side and number on the module's DIP switch, counted from the control module.
String moduleName(Source s) {
  if (!isModule(s)) return tr("brak", "none");
  const int m = moduleOf(s);
  return String(m < MODULES_PER_SIDE ? tr("lewy", "left") : tr("prawy", "right")) + " " + String(m % MODULES_PER_SIDE + 1);
}

/// The next module in the list: none, those found at the start, and the one that is set.
Source stepModule(Source from, int steps, Source saved) {
  const uint8_t found = Inputs::snapshot().modules;
  const int direction = steps < 0 ? -1 : 1;
  int at = isModule(from) ? moduleOf(from) : -1;
  for (int next = at + direction; steps && next >= -1 && next < MODULES; next += direction) {
    if (next >= 0 && !(found & 1u << next) && fromModule(next) != saved) continue;
    at = next;
    steps -= direction;
  }
  return at < 0 ? Source::Off : fromModule(at);
}

/// Another module is another sensor, so its lever has to be calibrated again.
void saveModule(Line line) {
  if (choice == moduleSetting(line)) return;
  Config next = App::config;
  if (line.item == DIRECTION) next.direction = choice;
  else next.levers[line.lever].reset(choice);
  next.assigned = true;
  if (next.problem()) {
    notice = tr("Ten moduł jest zajęty", "That module is in use");
    return;
  }
  App::config = next;
  App::save();
  App::restartSoon();
}

void settingLabel(int y, uint16_t color, const char* format, ...) {
  char value[112];
  va_list args;
  va_start(args, format);
  vsnprintf(value, sizeof(value), format, args);
  va_end(args);
  ui.label(60, y, 396, value + 2, font19, color);
#ifdef DRAGON_SCREEN_TRACE
  if (value[0] == '>') {
    tft.setCursor(48, y);
    tft.print("> ");
  }
#endif
}

void drawSettings() {
  body();
  if (calLever >= 0) {
    static constexpr const char* STEPS[][3] = {{"Hamuj do oporu", "Ustaw położenie neutralne", "Ustaw pełną jazdę"},
                                               {"Brake all the way", "Move to neutral", "Apply full throttle"}};
    static constexpr const char* ENDS[][2] = {{"Zwolnij hamulec do oporu", "Ustaw hamowanie nagłe"}, {"Release the brake fully", "Apply the emergency brake"}};
    const auto& lever = App::config.levers[calLever];
    const bool brake = lever.brake;
    const int total = lever.needsNeutralPoint() ? 3 : 2;
    char title[48];
    snprintf(title, sizeof(title), tr("Dźwignia %d    Krok %d/%d", "Lever %d    Step %d/%d"), calLever + 1, calStep + 1, total);
    // Capture both hard stops first. Only then can a motor produce its detents.
    const int position = brake ? 2 - 2 * calStep : calStep == 0 ? 0 : calStep == 1 ? 2 : 1;
    ui.picture<160, 152>(10, 94, position == 0 ? lever0 : position == 1 ? lever1 : lever2);
    ui.label(185, 116, 280, title, font19, secondary);
    for (int i = 0; i < total; ++i) ui.box(185 + i * 280 / total, 143, 280 / total - 5, 6, i < calStep ? success : i == calStep ? accent : border, 3);
    const char* instruction = lever.cruiseFromStop() ? (calStep ? tr("Ustaw maksimum", "Set maximum") : tr("Ustaw OFF", "Set OFF"))
                             : brake ? ENDS[language()][calStep] : STEPS[language()][position];
    ui.label(185, 185, 280, instruction, font26, ink);
    const char* help = lever.centeredDrive() ? tr("Zero z obu ograniczników", "Auto zero from both stops")
                     : calStep == 2 ? tr("Ustaw w zatrzasku zera", "Use the neutral detent")
                                    : tr("Ustaw dźwignię i wciśnij MENU", "Move the lever and press MENU");
    ui.label(185, 226, 280, notice[0] ? notice : help, font19, notice[0] ? warning : secondary);
    actions(Press20, tr("Zapisz punkt", "Store point"), Hold20, tr("Anuluj", "Cancel"));
    return;
  }
  if (showSetup) {
    drawSetup(108);
    footer(tr("Wciśnij gałkę, by wrócić", "Press the knob to go back"));
    return;
  }
  static constexpr const Mask* symbols[] = {&Lever24, &Link24, &Lever24, &Adjust24, &Turn20, &Grid24, &Light24, &Sound24, &Light24, &Light24, &Grid24, &Wifi24, &Sound24, &Power24};
  Line lines[MAX_LINES];
  const int count = settingsLines(lines);
  static_assert(sizeof(symbols) / sizeof(*symbols) == RESTART + 1, "one icon per setting");
  item = constrain(item, 0, count - 1);
  const int first = min(item / VISIBLE * VISIBLE, max(0, count - VISIBLE));
  for (int row = 0; row < VISIBLE; ++row) {
    const int i = first + row, y = 86 + row * 43;
    const Line line = lines[i];
    const bool selected = inMenu && i == item;
    const uint16_t color = selected && editing ? accent : ink;
    if (selected) ui.box(9, y - 20, 456, 40, focus, 9);
    else if (row && (!inMenu || i - 1 != item)) ui.box(60, y - 22, 400, 1, border);
    ui.draw(*symbols[line.item], 22, y - 12, selected ? accent : secondary);
    const char mark = selected ? '>' : ' ';
    auto module = [&] { return moduleName(editing && i == item ? choice : moduleSetting(line)); };
    switch (line.item) {
      case CALIBRATE: settingLabel(y, color, tr("%c Kalibruj dźwignię %d", "%c Calibrate lever %d"), mark, line.lever + 1); break;
      case MODULE: settingLabel(y, color, tr("%c Dźwignia %d: %s", "%c Lever %d: %s"), mark, line.lever + 1, module().c_str()); break;
      case KIND: {
        const bool brake = editing && i == item ? choiceBrake : App::config.levers[line.lever].brake;
        const char* type = brake ? tr("hamulec", "brake") : App::config.levers[line.lever].cruiseFromStop() ? tr("tempomat", "cruise") : tr("jazda", "drive");
        settingLabel(y, color, tr("%c Typ %d: %s", "%c Type %d: %s"), mark, line.lever + 1, type);
        break;
      }
      case FEEL: {
        const int feel = editing && i == item ? choiceFeel : App::config.levers[line.lever].feel;
        settingLabel(y, color, tr("%c Siła %d: %s", "%c Force %d: %s"), mark, line.lever + 1, feel ? tr(FEELS[feel - 1].polish, FEELS[feel - 1].english) : tr("bez siły", "none"));
        break;
      }
      case DIRECTION: settingLabel(y, color, tr("%c Kierunek: %s", "%c Direction: %s"), mark, module().c_str()); break;
      case LANGUAGE: settingLabel(y, color, "%c Język / Language: %s", mark, tr("polski", "English")); break;  // found in both languages
      case BRIGHTNESS: settingLabel(y, color, tr("%c Jasność ekranu %d%%", "%c Screen brightness %d%%"), mark, App::config.brightness); break;
      case VOLUME:
        if (App::config.volume) settingLabel(y, color, tr("%c Głośność %d%%", "%c Volume %d%%"), mark, App::config.volume);
        else settingLabel(y, color, tr("%c Głośność: cisza", "%c Volume: silent"), mark);
        break;
      case SONG: {
        const Tune& song = Sound::SONGS[line.lever];
        settingLabel(y, color, "%c %s %s", mark, player.playing(song) ? tr("Zatrzymaj", "Stop") : tr("Zagraj", "Play"), song.name);
        break;
      }
      case LAMPS: settingLabel(y, color, tr("%c Lampki: %s", "%c Lamps: %s"), mark, App::config.dimLamps ? tr("ciemne", "dim") : tr("jasne", "bright")); break;
      case GLOW: settingLabel(y, color, tr("%c Poświata przycisków %s", "%c Glow of the buttons %s"), mark, App::config.glow ? tr("wł.", "on") : tr("wył.", "off")); break;
      case GAMEPAD: settingLabel(y, color, tr("%c Gamepad USB %s", "%c USB gamepad %s"), mark, App::config.gamepad ? tr("wł.", "on") : tr("wył.", "off")); break;
      case WIFI: settingLabel(y, color, tr("%c Ustaw Wi-Fi", "%c Set up Wi-Fi"), mark); break;
      default: settingLabel(y, color, tr("%c Uruchom ponownie", "%c Restart"), mark);
    }
  }
  scrollThumb(first, VISIBLE, count);
  if (notice[0]) footer(notice, warning);
  else if (editing) actions(Turn20, tr("Zmień", "Change"), Press20, tr("Zapisz", "Save"), item, count);
  else if (inMenu) actions(Press20, tr("Wybierz", "Select"), Hold20, tr("Wróć", "Back"), item, count);
  else actions(Press20, tr("Wejdź", "Enter"), Hold20, tr("Funkcje", "Controls"));
}

/// Every step was stored at once: put the lever back as it was.
void cancelCalibration() {
  App::config.levers[calLever] = beforeCal;
  Inputs::setLever(calLever, beforeCal);
  App::save();
  calLever = -1;
}

/// The selected line of the settings.
Line selectedLine() {
  Line lines[MAX_LINES];
  item = constrain(item, 0, settingsLines(lines) - 1);
  return lines[item];
}

/// The setup network took the place of the home network, only a restart brings that back.
/// The desk restarts after the game: its levers look for their zero.
bool setupLeft = false;

void leaveSetup() {
  showSetup = false;
  setupLeft = App::config.ssid[0];
  frame();
}

void push() {
  notice = "";
  const Line line = selectedLine();
  const bool needsStop = calLever >= 0 || line.item == CALIBRATE || line.item == MODULE || line.item == DIRECTION ||
                         line.item == KIND || line.item == FEEL || line.item == WIFI || line.item == GAMEPAD || line.item == RESTART;
  if (!showSetup && needsStop && Display::gameRuns()) {
    if (calLever >= 0) {
      cancelCalibration();
      frame();
    }
    editing = false;
    notice = tr("Najpierw zamknij SimRail", "Close SimRail first");
    return;
  }
  if (calLever >= 0) {
    static constexpr CalPoint POINTS[] = {CAL_LOW, CAL_HIGH, CAL_NEUTRAL};
    const int total = beforeCal.needsNeutralPoint() ? 3 : 2;
    const auto result = App::calibrate(calLever, POINTS[calStep]);
    if (result == App::Calibration::NeutralAtStop) {
      notice = tr("Zero zbyt blisko ogranicznika", "Neutral too close to an end stop");
    } else if (result != App::Calibration::Stored) {
      cancelCalibration();
      notice = tr("Sprawdź czujnik i oba końce", "Check sensor and both stops");
    } else if (++calStep == total) {
      notice = App::config.levers[calLever].calibrated() ? tr("Kalibracja zapisana", "Calibration saved")
                                                      : tr("Sprawdź zakres dźwigni", "Check lever travel");
      calLever = -1;
    }
    frame();
    return;
  }
  if (showSetup) {
    leaveSetup();
  } else if (line.item == CALIBRATE) {
    calLever = line.lever;
    calStep = 0;
    beforeCal = App::config.levers[calLever];
    frame();
  } else if (line.item == MODULE || line.item == DIRECTION) {
    editing = !editing;
    if (editing) choice = moduleSetting(line);
    else saveModule(line);
  } else if (line.item == KIND) {
    LeverConfig& cfg = App::config.levers[line.lever];
    editing = !editing;
    if (editing) {
      choiceBrake = cfg.brake;
    } else if (choiceBrake != cfg.brake) {
      cfg.setBrake(choiceBrake);
      Inputs::setLever(line.lever, cfg);
      App::save();
    }
  } else if (line.item == FEEL) {
    LeverConfig& cfg = App::config.levers[line.lever];
    editing = !editing;
    if (editing) {
      choiceFeel = cfg.feel;
    } else if (choiceFeel != cfg.feel) {
      App::changeFeel(cfg, choiceFeel);
      if (!cfg.brake && !cfg.calibrated()) notice = tr("Skalibruj dźwignię", "Calibrate the lever");
      Inputs::setLever(line.lever, cfg);
      App::save();
    }
  } else if (line.item == LANGUAGE) {
    App::config.language = App::config.language == Language::Polish ? Language::English : Language::Polish;
    App::save();
    frame();
  } else if (line.item == BRIGHTNESS || line.item == VOLUME) {
    editing = !editing;
    if (!editing) App::save();
  } else if (line.item == SONG) {
    const Tune& song = Sound::SONGS[line.lever];
    if (player.playing(song)) player.stop();
    else player.play(song, millis());
  } else if (line.item == LAMPS) {
    App::config.dimLamps = !App::config.dimLamps;
    App::save();
  } else if (line.item == GLOW) {
    App::config.glow = !App::config.glow;
    App::save();
  } else if (line.item == GAMEPAD) {
    App::config.gamepad = !App::config.gamepad;
    App::save();
    App::restartSoon();
  } else if (line.item == WIFI) {
    showSetup = Net::startSetup();
    if (showSetup) frame();
    else notice = tr("Ta płytka nie ma Wi-Fi", "No Wi-Fi on this board");
  } else {
    App::restartSoon();
  }
}

void back() {
  notice = "";
  if (calLever >= 0) {
    cancelCalibration();
    frame();
  } else if (showSetup) {
    leaveSetup();
  } else if (editing) {
    editing = false;
    if (selectedLine().item == BRIGHTNESS || selectedLine().item == VOLUME) App::save();
  } else {
    inMenu = false;
  }
}

/// Tell DragonBridge what the driver did: E = start choosing, T = turn, P = press, B = cancel.
void sendAction(char action, int steps = 0) {
  char line[FRAME_SIZE];
  int n = action == 'T' ? snprintf(line, sizeof(line), "$E,%d,T,%d", control, steps) : snprintf(line, sizeof(line), "$E,%d,%c", control, action);
  n = finishLine(line, sizeof(line), n);
  Net::sendLine(line, n);
}

void useControls(int steps, Inputs::Press press) {
  const auto& c = telemetry.controls[control];
  if ((choosing || confirming) && strcmp(asked, c.label)) {
    choosing = confirming = false;
    return;
  }
  if (steps && !confirming) {
    if (choosing) sendAction('T', steps);
    else control = constrain(control + steps, 0, max(telemetry.controlCount() - 1, 0));
  }
  if (press == Inputs::SHORT) {
    strcpy(asked, c.label);
    if (c.choice && !choosing) {
      choosing = true;
      sendAction('E');
    } else if (c.confirm && !confirming) {
      confirming = true;
    } else {
      sendAction('P');
      choosing = confirming = false;
    }
  }
  if (press == Inputs::LONG) {
    if (choosing) sendAction('B');
    if (!choosing && !confirming) inMenu = false;
    choosing = confirming = false;
  }
}

/// Takes the oldest thing done with the menu knob, false when there is none.
bool knobUsed() {
  const Inputs::KnobEvent knob = Inputs::takeKnob();
  return knob.steps || knob.press;
}

void handleInput() {
  const Inputs::KnobEvent knob = Inputs::takeKnob();
  const int steps = knob.steps;
  const Inputs::Press press = knob.press;
  if (steps || press) usedMs = millis();
  if (press == Inputs::TURNED) {
    changeBrightness(steps);
    brightnessSaved = false;
    brightnessMs = millis();
    snprintf(telemetry.notice, sizeof(telemetry.notice), tr("Jasność ekranu %d%%", "Screen brightness %d%%"), App::config.brightness);
    telemetry.noticeNew = true;
    return;
  }
  if (press == Inputs::LONG && !inMenu) {
    page = VEHICLE;
    frame();
    return;
  }
  if (!inMenu) {
    const Page next = (Page)constrain((int)page + steps, 0, PAGES - 1);
    if (next != page) {
      page = next;
      frame();
    }
    const bool hasItems = page == SETTINGS || (page == VEHICLE && telemetry.controlCount() > 0);
    if (hasItems && press == Inputs::SHORT) inMenu = true;
    return;
  }
  if (page == VEHICLE) {
    if (control >= telemetry.controlCount()) {
      inMenu = choosing = confirming = false;
      return;
    }
    useControls(steps, press);
    return;
  }
  // Never finish the previous procedure against a different module or force curve.
  if (calLever >= 0) {
    const auto& current = App::config.levers[calLever];
    if (current.brake != beforeCal.brake || current.source != beforeCal.source || current.feel != beforeCal.feel) {
      calLever = -1;
      notice = tr("Ustawienia zmienione. Zacznij od nowa", "Settings changed. Start again");
      frame();
      return;
    }
  }
  if (steps && calLever < 0 && !showSetup) {
    notice = "";
    if (editing) {
      const Line line = selectedLine();
      if (line.item == BRIGHTNESS) {
        changeBrightness(steps);
      } else if (line.item == VOLUME) {
        changeVolume(steps);
      } else if (line.item == KIND) {
        choiceBrake = !choiceBrake;
      } else if (line.item == FEEL) {
        const LeverConfig& cfg = App::config.levers[line.lever];
        for (int left = abs(steps), way = steps > 0 ? 1 : -1, f = choiceFeel + way; left && f >= 0 && f <= FEEL_COUNT; f += way) {
          if (cfg.fits(f)) choiceFeel = f, left--;
        }
      } else {
        choice = stepModule(choice, steps, moduleSetting(line));
      }
    } else {
      item += steps;
      selectedLine();
    }
  }
  if (press == Inputs::SHORT) push();
  if (press == Inputs::LONG) back();
}

/// Dark after ten minutes without a game and without a hand on the desk.
void rest(const InputState& s) {
  constexpr uint32_t REST_MS = 600000;
  constexpr int MOVED = OUT_MAX / 50;
  static uint64_t buttons = 0;
  static int axes[AXES] = {};
  bool used = s.buttons != buttons || telemetry.playing(millis());
  buttons = s.buttons;
  for (int i = 0; i < AXES; i++) {
    if (abs(s.axes[i] - axes[i]) <= MOVED) continue;
    axes[i] = s.axes[i];
    used = true;
  }
  if (used) usedMs = millis();
  const bool now = millis() - usedMs > REST_MS;
  if (now == resting) return;
  resting = now;
  backlight();
}

}  // namespace

void Display::begin() {
  SPI1.setRX(SD_DO);  // the screen sends nothing back, the microSD card does
  SPI1.setSCK(TFT_SCK);
  SPI1.setTX(TFT_MOSI);
  beginSound();
  panel.init(HEIGHT, WIDTH, 0, 0, ST7796S_BGR);
  panel.setRotation(1);
  if (!tft.begin()) return;
  tft.setTextWrap(false);
  frame();
  while (!flush()) {}  // no old picture when the light goes on
  backlight();
}

void Display::listen() {
  while (Serial.available()) telemetry.feed(Serial.read(), millis());
  for (int c; (c = Net::streamRead()) >= 0;) telemetry.feed(c, millis());
  telemetry.expire(millis());
}

void Display::loop() {
  listen();
  if (setupLeft && !gameRuns()) setupLeft = false, App::restartSoon();
  Inputs::setLamps(telemetry.lamps(millis()));
  Inputs::setLight(App::config.dimLamps, App::config.glow);
  if (telemetry.knobPositions) Inputs::setKnobPositions(telemetry.knobPositions);
  // Faults must still be heard during a display test or if the screen cannot draw.
  static uint32_t faultsMs = 0;
  const uint32_t now = millis();
  if (now - faultsMs >= REFRESH_MS) {
    faultsMs = now;
    if (faultWatch.update(Sound::faultKinds(Inputs::snapshot(), App::config), now)) player.play(Sound::FAULT_TUNE, now);
  }
  sound();
  // The picture must not change while it is on its way: everything that draws comes after this line.
  if (!tft.getBuffer() || !flush()) return;
  if (telemetry.language >= 0) {
    if (telemetry.language != language()) {
      App::config.language = (Language)telemetry.language;
      languageSaved = false;
      frame();
    }
    telemetry.language = -1;  // done: without DragonBridge the driver chooses on the screen
  }
  // Not at once: whoever sends one language after the other must not wear out the flash.
  if (!languageSaved && millis() - languageMs > 60000) {
    languageSaved = true;
    languageMs = millis();
    App::save();
  }
  if (!brightnessSaved && millis() - brightnessMs > 5000) {
    brightnessSaved = true;
    App::save();
  }
  if (pictureWanted) {
    pictureWanted = false;
    usedMs = millis();
    pictureMs = max((uint32_t)millis(), (uint32_t)1);
    while (knobUsed()) {}
    drawTestPicture();
    return;
  }
  if (pictureMs) {
    // The first use of a knob only ends the picture.
    if (millis() - pictureMs < 60000 && !knobUsed()) return;
    pictureMs = 0;
    frame();
  }
  // The first use of the knob only lights the screen.
  if (resting && knobUsed()) usedMs = millis();
  else handleInput();
  if (millis() - drawnMs < REFRESH_MS) return;
  drawnMs = millis();
  const InputState s = Inputs::snapshot();
  rest(s);
  drawTop(s);
  switch (page) {
    case VEHICLE: drawControls(); break;
    case STATUS: drawStatus(s); break;
    case LEVER: drawLevers(s); break;
    case INPUTS: drawButtons(s); break;
    default: drawSettings(); break;
  }
}

void Display::testPicture() { pictureWanted = true; }

bool Display::gameRuns() { return telemetry.playing(millis()); }


Display::VehicleRows Display::vehicleRows() {
  VehicleRows out;
  if (page != VEHICLE || resting || pictureMs) return out;
  const int count = telemetry.controlCount();
  if (!count) return out;
  const int first = firstControl(count);
  out.count = min(VISIBLE, count);
  if (inMenu && control >= first && control < first + out.count) {
    out.selected = control - first;
    out.choosing = choosing;
    out.confirming = confirming;
  }
  for (int i = 0; i < out.count; ++i) {
    const auto& c = telemetry.controls[first + i];
    out.rows[i] = {c.label, c.value};
  }
  return out;
}
