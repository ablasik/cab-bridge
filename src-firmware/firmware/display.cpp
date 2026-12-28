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
#include "telemetry.h"

namespace {

using namespace PlatformPins;

/// In the byte order of the panel, so the picture goes out as it is.
constexpr uint16_t color565(uint16_t c) { return c << 8 | c >> 8; }
// The colours of the app (src/app/global.css). The background stays black, which is best in a dark cab.
constexpr uint16_t BLACK = 0x0000, WHITE = 0xFFFF, GREY = color565(0x7412), DARK = color565(0x2146), NAVY = color565(0x220D), GREEN = color565(0x368C), AMBER = color565(0xED85),
                   RED = color565(0xF1C6), BLUE = color565(0x34BD);
constexpr uint32_t REFRESH_MS = 33;
constexpr uint32_t SPI_HZ = 15000000;  // the ST7796S allows one bit every 66 ns
constexpr int WIDTH = 480, HEIGHT = 320, TOP = 34, ROW = 24;
constexpr int LINE = 38;  // characters across the screen

enum Page { DRIVE, VEHICLE, STATUS, LEVER, INPUTS, SETTINGS, PAGES };
constexpr const char* TITLES[][PAGES] = {{"Jazda", "Funkcje", "Stan", "Dźwignie", "Przyciski", "Ustawienia"},
                                         {"Drive", "Controls", "Status", "Levers", "Buttons", "Settings"}};
constexpr const char* STATUS_TEXT[][(int)LeverStatus::Count] = {{"wył.", "ok", "czujnik?", "magnes?", "kalibruj", "szuka zera", "brak 20 V"},
                                                                {"off", "ok", "no sensor", "no magnet", "calibrate", "finds zero", "no 20 V"}};

/// The picture in memory, with Polish letters added to its font. A page is drawn completely before any of it goes to
/// the panel, so nothing flickers.
class Screen : public GFXcanvas16 {
public:
  Screen() : GFXcanvas16(::WIDTH, ::HEIGHT, false) {}  // the library has members with the same names
  using Print::write;

  /// Only the desk has a screen, the button panel keeps the memory.
  bool begin() { return buffer = (uint16_t*)malloc(::WIDTH * ::HEIGHT * 2); }

  size_t write(uint8_t c) override {
    const int size = textsize_x, x = cursor_x, y = cursor_y - ACCENT_ROWS * size;
    const bool background = textbgcolor != textcolor;
    if (c < POLISH || c >= POLISH + POLISH_LETTERS) {
      // Also clears an accent that was here before.
      if (background && c >= ' ') fillRect(x, y, 6 * size, ACCENT_ROWS * size, textbgcolor);
      return GFXcanvas16::write(c);
    }
    for (int row = 0; row < ACCENT_ROWS + 8; row++) {
      for (int column = 0; column < 6; column++) {
        const bool lit = (POLISH_GLYPHS[c - POLISH][row] << 1 >> (5 - column)) & 1;
        if (lit || background) fillRect(x + column * size, y + row * size, size, size, lit ? textcolor : textbgcolor);
      }
    }
    cursor_x += 6 * size;
    return 1;
  }
};

struct Panel : Adafruit_ST7796S {
  Panel() : Adafruit_ST7796S(&SPI1, TFT_CS, TFT_DC, -1) {}  // its reset pin has a capacitor on the main board
  void begin(uint32_t) override { Adafruit_ST7796S::begin(SPI_HZ); }  // init() would send its commands at 32 MHz
} panel;
Screen tft;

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
uint32_t drawnItems = 0;  // telemetry the current picture is laid out for
Page page = DRIVE;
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

/// Text over its own background, padded so older text disappears without flicker.
void text(int x, int y, int columns, uint16_t color, const char* format, ...) {
  char utf8[96], buf[LINE + 1];
  va_list args;
  va_start(args, format);
  vsnprintf(utf8, sizeof(utf8), format, args);
  va_end(args);
  copyText(buf, sizeof(buf), utf8);
  columns = min(columns, (int)sizeof(buf) - 1);
  for (int n = strlen(buf); n < columns; n++) buf[n] = ' ';
  buf[columns] = 0;
  tft.setCursor(x, y);
  tft.setTextColor(color, BLACK);
  tft.print(buf);
}

uint16_t statusColor(LeverStatus s) {
  return s == LeverStatus::Ok ? GREEN : s == LeverStatus::Off ? GREY : s == LeverStatus::NotCalibrated || s == LeverStatus::Searching ? AMBER : RED;
}

/// The emergency brake at the end of a lever is the only one on a small desk: say so when it is off, or when no lever
/// has one. The last position of a train brake counts as well.
bool emergencyLost(const InputState& s) {
  bool any = false;
  for (int i = 0; i < LEVERS; i++) {
    const LeverConfig& cfg = App::config.levers[i];
    if (cfg.source == Source::Off || (!cfg.brake && !cfg.emergency)) continue;
    const bool works = s.status[i] == LeverStatus::Ok && (cfg.brake || cfg.has(CAL_NEUTRAL));
    if (!cfg.brake && !works) return true;
    any |= works;
  }
  return !any;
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
    snprintf(out, size, broken ? tr("Dźwignia %d nie działa!", "Lever %d does not work!") : tr("Dźwignię %d ustaw na 0", "Move lever %d to 0"), i + 1);
    return true;
  }
  return false;
}

/// Kinds of faults the driver has to know of, one bit each. A lever on its way to its zero is none.
uint8_t faultKinds(const InputState& s) {
  for (LeverStatus status : s.status) {
    if (status == LeverStatus::Searching) return 0;
  }
  char text[LINE + 2];
  return controlFault(s, text, sizeof(text)) | s.lampShort << 1 | emergencyLost(s) << 2;
}

/// The line on top: the page, or what is more important now. The rest of the screen stays live.
void drawTop(const InputState& s, bool again = false) {
  constexpr uint32_t SHOW_MS = 2000;
  static char drawn[LINE + 2] = "";
  static uint16_t drawnBack = 0;
  char line[LINE + 2] = "";
  uint16_t back = NAVY, color = WHITE;
  // Each warning takes its turn with the title of the page.
  const char* turns[6] = {nullptr};
  int count = 1;
  char fault[LINE + 2];
  if (controlFault(s, fault, sizeof(fault))) turns[count++] = fault;
  if (s.lampShort) turns[count++] = tr("Zwarcie zasilania lampek", "Short in the lamp supply");
  if (emergencyLost(s)) turns[count++] = tr("Brak hamulca nagłego!", "No emergency brake!");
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

  // SHP and CA are the first two lamps of every profile. The drive page has them in full size.
  const auto &shp = telemetry.warnings[0], &ca = telemetry.warnings[1];
  const bool first = shp.known && shp.on, second = ca.known && ca.on;
  if (page != DRIVE && (first || second)) {
    snprintf(line, sizeof(line), "%s %s", first ? shp.name : "", second ? ca.name : "");
    back = RED;
  } else if (noticeMs) {
    copyText(line, sizeof(line), telemetry.notice);
    back = WHITE;
    color = BLACK;
  } else if (warning) {
    copyText(line, sizeof(line), warning);
    back = RED;
  } else {
    char title[16];
    copyText(title, sizeof(title), TITLES[language()][page]);
    snprintf(line, sizeof(line), "%-35s%d/%d", title, page + 1, PAGES);
  }
  if (!again && back == drawnBack && !strcmp(line, drawn)) return;
  strcpy(drawn, line);
  drawnBack = back;
  tft.fillRect(0, 0, WIDTH, TOP - 8, back);
  tft.setTextSize(2);
  tft.setTextColor(color);
  tft.setCursor(6, 7);
  tft.print(line);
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
    tft.setTextColor(i == 2 ? WHITE : BLACK);
    tft.setCursor(i * W + (W - (int)strlen(name) * 12) / 2, BARS / 2);
    tft.print(name);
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

/// Bar from the middle for a lever with a neutral point, from the left without one.
void bar(int y, int value, bool centered, uint16_t color, int H = 12) {
  constexpr int X = 10, W = WIDTH - 2 * X;
  const int at = value * W / OUT_MAX;
  const int from = centered ? min(at, W / 2) : 0, to = centered ? max(at, W / 2) : at;
  tft.fillRect(X, y, from, H, DARK);
  tft.fillRect(X + from, y, max(to - from, 2), H, color);
  if (to + 2 < W) tft.fillRect(X + max(to, from + 2), y, W - max(to, from + 2), H, DARK);
}

/// A lever without calibration rests at neutral.
int shown(const InputState& s, int lever) { return s.axes[lever] == NO_AXIS ? OUT_CENTER : s.axes[lever]; }

int percent(const LeverConfig& cfg, int value) {
  return cfg.has(CAL_NEUTRAL) ? (value - OUT_CENTER) * 100 / (OUT_CENTER - 1) : value * 100 / OUT_MAX;
}

uint16_t lampColor(char c) {
  return c == 'r' ? RED : c == 'g' ? GREEN : c == 'o' || c == 'y' ? AMBER : c == 'b' ? BLUE : WHITE;
}

void drawSetup(int y) {
  if (!Net::setupPassword()) return;
  text(10, y, LINE, WHITE, "%s", tr("Ustaw Wi-Fi telefonem:", "Set up Wi-Fi by phone:"));
  text(10, y + ROW, LINE, AMBER, "%s %s", tr("Sieć:", "Network:"), Net::SETUP_NAME);
  text(10, y + 2 * ROW, LINE, AMBER, "%s %s", tr("Hasło:", "Password:"), Net::setupPassword());
  text(10, y + 3 * ROW, LINE, AMBER, "%s %s", tr("Adres:", "Address:"), Net::SETUP_ADDRESS);
}

const char* waiting() { return Serial || Net::streamConnected() ? tr("Czekam na SimRail", "Waiting for SimRail") : tr("Czekam na DragonBridge", "Waiting for DragonBridge"); }

/// Pressures and warning lamps from the game.
void drawDrive() {
  telemetry.expire(millis());
  if (telemetry.known() != drawnItems) {
    drawnItems = telemetry.known();
    frame();
  }
  if (!drawnItems) {
    text(10, TOP, LINE, AMBER, "%s", waiting());
    drawSetup(TOP + 2 * ROW);
    return;
  }
  int y = TOP;
  for (const auto& g : telemetry.gauges) {
    if (!g.known) continue;
    // As large as the value leaves room for.
    const bool large = strlen(g.name) <= 13;
    tft.fillRect(10, y, 16 * 12, 42, BLACK);
    tft.setTextSize(large ? 3 : 2);
    text(10, y + (large ? 14 : 18), large ? 13 : 16, WHITE, "%s", g.name);
    // Numbers arrive with a point, Polish writes a comma.
    char value[sizeof(g.text)];
    strcpy(value, g.text);
    if (char* point = strchr(value, '.'); point && App::config.language == Language::Polish) *point = ',';
    const uint16_t color = g.severity == 2 ? RED : g.severity == 1 ? AMBER : WHITE;
    const int size = strlen(value) <= 8 ? 4 : 3, columns = size == 4 ? 8 : 12, x = WIDTH - 10 - columns * 6 * size;
    // What the other size leaves behind.
    if (size == 4) tft.fillRect(WIDTH - 10 - 12 * 18, y, 24, 40, BLACK);
    else tft.fillRect(x, y, 12 * 18, 10, BLACK);
    tft.setTextSize(size);
    text(x, y + (size == 4 ? 8 : 16), columns, color, "%*s", columns, value);
    tft.setTextSize(2);
    bar(y + 42, g.permille * OUT_MAX / 1000, false, g.severity == 2 ? RED : g.severity == 1 ? AMBER : GREEN, 5);
    y += 50;
  }
  // Lit lamps are filled, so they differ in more than color. The first row, SHP and CA, is the largest.
  int n = 0;
  for (const auto& l : telemetry.warnings) {
    if (!l.known) continue;
    const int row = n / 2, x = n % 2 * WIDTH / 2 + 2, top = 188 + (row ? 14 + row * 28 : 0), length = strlen(l.name);
    const int width = WIDTH / 2 - 4, height = row ? 26 : 38, size = row ? 2 : 3;
    n++;
    tft.fillRoundRect(x, top, width, height, 4, l.on ? lampColor(l.color) : DARK);
    tft.setTextSize(size);
    tft.setTextColor(l.on ? BLACK : GREY);
    tft.setCursor(x + (width - length * 6 * size) / 2, top + (height - 8 * size) / 2);
    tft.print(l.name);
  }
  tft.setTextSize(2);
}

/// Vehicle functions from the profile. DragonBridge holds their values and talks to the game.
void drawControls() {
  constexpr int ROWS = 10;
  static int drawnCount = 0;
  telemetry.expire(millis());
  const int count = telemetry.controlCount();
  if (count != drawnCount) {
    drawnCount = count;
    frame();
  }
  if (count == 0) {
    inMenu = choosing = confirming = false;
    text(10, TOP, LINE, AMBER, "%s", waiting());
    return;
  }
  control = min(control, count - 1);
  if ((choosing || confirming) && strcmp(asked, telemetry.controls[control].label)) choosing = confirming = false;  // another vehicle
  const int first = constrain(control - ROWS / 2, 0, max(count - ROWS, 0));
  for (int row = 0; row < min(ROWS, count); row++) {
    const auto& c = telemetry.controls[first + row];
    const bool selected = inMenu && first + row == control;
    const int y = TOP + row * ROW;
    text(4, y, 17, selected ? AMBER : inMenu ? WHITE : GREY, "%c%s", selected ? '>' : ' ', c.label);
    text(WIDTH - 10 - 8 * 12, y, 8, selected && choosing ? GREEN : selected ? AMBER : inMenu ? WHITE : GREY, "%8s", selected && confirming ? tr("Pewne?", "Sure?") : c.value);
  }
  const int y = TOP + ROWS * ROW + 8;
  if (confirming) text(10, y, LINE, RED, tr("Wciśnij=tak, trzymaj=nie", "Press = yes, hold = no"));
  else text(10, y, LINE, GREY, choosing ? tr("Obróć, wciśnij = wyślij", "Turn, press = send")
                               : inMenu ? tr("Wciśnij=OK, trzymaj=wróć", "Press = use, hold = back")
                                        : tr("Wciśnij gałkę, by użyć", "Press the knob to use"));
}

void leverLine(const InputState& s, int i, int y) {
  text(10, y, LINE, statusColor(s.status[i]), "%s %d %4d%% %s", tr("Dźwignia", "Lever"), i + 1, percent(App::config.levers[i], shown(s, i)), STATUS_TEXT[language()][(int)s.status[i]]);
}

int leversInUse() {
  int n = 0;
  for (const LeverConfig& l : App::config.levers) n += l.source != Source::Off;
  return n;
}

void drawStatus(const InputState& s) {
  int y = TOP;
  // More than three levers do not fit here with their bars, they have a page of their own.
  for (int i = 0; i < LEVERS && leversInUse() <= 3; i++) {
    const LeverConfig& cfg = App::config.levers[i];
    if (cfg.source == Source::Off) continue;
    leverLine(s, i, y);
    bar(y + 20, shown(s, i), cfg.has(CAL_NEUTRAL), statusColor(s.status[i]));
    y += 42;
  }
  if (leversInUse() > 3) {
    int working = 0;
    for (LeverStatus status : s.status) working += status == LeverStatus::Ok;
    text(10, y, LINE, working == leversInUse() ? GREEN : AMBER, tr("Dźwignie: %d z %d działa", "Levers: %d of %d work"), working, leversInUse());
    y += ROW;
  }
  text(10, y, LINE, GREEN, "%s %d", tr("Światła: pozycja", "Lights: position"), s.lights);
  y += ROW;
  const bool linked = Serial || Net::streamConnected();
  text(10, y, LINE, linked ? GREEN : AMBER, "%s: %s", tr("Aplikacja", "App"), Net::streamConnected() ? "Wi-Fi" : linked ? "USB" : tr("brak", "not connected"));
  text(10, y + ROW, LINE, WHITE, "Wi-Fi: %s", Net::wifiStatus(App::config.language).c_str());
  if (Net::wifi(false).connected) {  // a browser on the home network asks for it
    y += ROW;
    text(10, y + ROW, LINE, WHITE, "%s: %s", tr("Hasło Wi-Fi pulpitu", "Wi-Fi password of the desk"), App::config.key);
  }
  text(10, y + 2 * ROW, LINE, s.lampShort ? RED : s.lampSupply ? GREEN : AMBER, "%s", s.lampShort ? tr("Lampki: zwarcie", "Lamps: short") : s.lampSupply ? tr("Lampki: włączone", "Lamps: on") : weakChargerText(s));
  text(10, y + 3 * ROW, LINE, AMBER, "%s", s.lampSupply ? "" : weakChargerHelp(s));
}

void drawLevers(const InputState& s) {
  const bool details = leversInUse() <= 4;
  int y = TOP;
  for (int i = 0; i < LEVERS; i++) {
    if (App::config.levers[i].source == Source::Off) continue;
    leverLine(s, i, y);
    y += ROW;
    if (!details) continue;
    const Source source = App::config.levers[i].source;
    const MotorView motor = isModule(source) ? s.motors[moduleOf(source)] : MotorView{};
    const char* state = motor.fault == MotorFault::None && motor.state != MotorState::Running ? tr("silnik stoi", "motor is off") : tr(motorText(motor).polish, motorText(motor).english);
    if (motor.temperature) text(10, y - 4, LINE, WHITE, "%s, %d C", state, Heat::celsius(motor.temperature));
    else text(10, y - 4, LINE, WHITE, "%s", state);
    y += 36;
  }
  if (y == TOP) text(10, y, LINE, AMBER, tr("Brak dźwigni", "No levers"));
}

void drawButtons(const InputState& s) {
  constexpr int COLUMNS = 10, INPUTS_SHOWN = 64;
  for (int i = 0; i < INPUTS_SHOWN; i++) {
    const int x = 12 + (i % COLUMNS) * 47, y = TOP + (i / COLUMNS) * 34;
    const bool on = s.buttons >> i & 1;
    tft.setTextColor(on ? BLACK : WHITE, on ? GREEN : DARK);
    tft.setCursor(x, y + 6);
    tft.printf("%2d", i);
  }
  text(10, TOP + 7 * 34 + 8, LINE, WHITE, "%s", s.expander ? "" : tr("Panel przycisków milczy, patrz WWW", "Button panel silent, see the web page"));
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

void drawSettings() {
  if (calLever >= 0) {
    static constexpr const char* STEPS[][3] = {{"hamowanie, do samego oporu", "położenie neutralne", "jazdę, do samego oporu"},
                                               {"braking, right to the stop", "the neutral notch", "throttle, right to the stop"}};
    // The game counts the positions of a train brake from the released end to the emergency brake.
    static constexpr const char* ENDS[][2] = {{"koniec: hamulec luzuje", "koniec: hamowanie nagłe"}, {"end: brake released", "end: emergency brake"}};
    const bool brake = App::config.levers[calLever].brake;
    text(10, TOP, LINE, WHITE, tr("Ustaw dźwignię %d na", "Move lever %d to"), calLever + 1);
    text(10, TOP + ROW, LINE, AMBER, "%s", brake ? ENDS[language()][calStep] : STEPS[language()][calStep]);
    text(10, TOP + 2 * ROW, LINE, WHITE, tr("i wciśnij gałkę.", "and press the knob."));
    text(10, TOP + 4 * ROW, LINE, GREY, tr("Przytrzymaj, by anulować", "Hold it to cancel"));
    return;
  }
  if (showSetup) {
    drawSetup(TOP);
    text(10, TOP + 5 * ROW, LINE, GREY, tr("Wciśnij gałkę, by wrócić", "Press the knob to go back"));
    return;
  }
  constexpr int ROWS = 10;
  Line lines[MAX_LINES];
  const int count = settingsLines(lines), first = constrain(item - ROWS / 2, 0, count - ROWS < 0 ? 0 : count - ROWS);
  for (int row = 0; row < ROWS; row++) {
    const int i = first + row, y = TOP + row * ROW;
    if (i >= count) {
      text(10, y, LINE, BLACK, "");
      continue;
    }
    const Line line = lines[i];
    const bool selected = inMenu && i == item;
    const uint16_t color = selected ? (editing ? GREEN : AMBER) : inMenu ? WHITE : GREY;
    const char mark = selected ? '>' : ' ';
    auto module = [&] { return moduleName(editing && i == item ? choice : moduleSetting(line)); };
    switch (line.item) {
      case CALIBRATE: text(10, y, LINE, color, tr("%c Kalibruj dźwignię %d", "%c Calibrate lever %d"), mark, line.lever + 1); break;
      case MODULE: text(10, y, LINE, color, tr("%c Dźwignia %d: %s", "%c Lever %d: %s"), mark, line.lever + 1, module().c_str()); break;
      case KIND: {
        const bool brake = editing && i == item ? choiceBrake : App::config.levers[line.lever].brake;
        text(10, y, LINE, color, tr("%c Typ %d: %s", "%c Type %d: %s"), mark, line.lever + 1, brake ? tr("hamulec", "brake") : tr("jazda", "drive"));
        break;
      }
      case FEEL: {
        const int feel = editing && i == item ? choiceFeel : App::config.levers[line.lever].feel;
        text(10, y, LINE, color, tr("%c Siła %d: %s", "%c Force %d: %s"), mark, line.lever + 1, feel ? tr(FEELS[feel - 1].polish, FEELS[feel - 1].english) : tr("bez siły", "none"));
        break;
      }
      case DIRECTION: text(10, y, LINE, color, tr("%c Kierunek: %s", "%c Direction: %s"), mark, module().c_str()); break;
      case LANGUAGE: text(10, y, LINE, color, "%c Język / Language: %s", mark, tr("polski", "English")); break;  // found in both languages
      case BRIGHTNESS: text(10, y, LINE, color, tr("%c Jasność ekranu %d%%", "%c Screen brightness %d%%"), mark, App::config.brightness); break;
      case VOLUME:
        if (App::config.volume) text(10, y, LINE, color, tr("%c Głośność %d%%", "%c Volume %d%%"), mark, App::config.volume);
        else text(10, y, LINE, color, tr("%c Głośność: cisza", "%c Volume: silent"), mark);
        break;
      case SONG: {
        const Tune& song = Sound::SONGS[line.lever];
        text(10, y, LINE, color, "%c %s %s", mark, player.playing(song) ? tr("Zatrzymaj", "Stop") : tr("Zagraj", "Play"), song.name);
        break;
      }
      case LAMPS: text(10, y, LINE, color, tr("%c Lampki: %s", "%c Lamps: %s"), mark, App::config.dimLamps ? tr("ciemne", "dim") : tr("jasne", "bright")); break;
      case GLOW: text(10, y, LINE, color, tr("%c Poświata przycisków %s", "%c Glow of the buttons %s"), mark, App::config.glow ? tr("wł.", "on") : tr("wył.", "off")); break;
      case GAMEPAD: text(10, y, LINE, color, tr("%c Gamepad USB %s", "%c USB gamepad %s"), mark, App::config.gamepad ? tr("wł.", "on") : tr("wył.", "off")); break;
      case WIFI: text(10, y, LINE, color, tr("%c Ustaw Wi-Fi", "%c Set up Wi-Fi"), mark); break;
      default: text(10, y, LINE, color, tr("%c Uruchom ponownie", "%c Restart"), mark);
    }
  }
  const int y = TOP + ROWS * ROW + 8;
  if (notice[0]) text(10, y, LINE, RED, "%s", notice);
  else text(10, y, LINE, GREY, editing ? tr("Obróć, wciśnij = zapisz", "Turn, press = save") : inMenu ? tr("Trzymaj gałkę, by wrócić", "Hold the knob to go back") : tr("Wciśnij gałkę, by wejść", "Press the knob to change"));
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
void leaveSetup() {
  showSetup = false;
  if (App::config.ssid[0]) App::restartSoon();
  frame();
}

void push() {
  notice = "";
  if (calLever >= 0) {
    static constexpr CalPoint POINTS[] = {CAL_LOW, CAL_NEUTRAL, CAL_HIGH}, ENDS[] = {CAL_LOW, CAL_HIGH};
    const bool brake = App::config.levers[calLever].brake;
    if (!App::calibrate(calLever, brake ? ENDS[calStep] : POINTS[calStep])) {
      cancelCalibration();
      notice = tr("Czujnik nie odpowiada", "Sensor does not answer");
    } else if (++calStep == (brake ? 2 : 3)) {
      calLever = -1;
    }
    frame();
    return;
  }
  const Line line = selectedLine();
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
      cfg.setFeel(choiceFeel);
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
  if ((choosing || confirming) && strcmp(asked, c.label)) choosing = confirming = false;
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
  if (!inMenu) {
    // The way to the first function of the vehicle while driving: the profiles have the cruise control there.
    if (page == DRIVE && press == Inputs::SHORT && telemetry.controlCount() > 0) {
      page = VEHICLE;
      control = 0;
      inMenu = true;
      frame();
      return;
    }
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
    useControls(steps, press);
    return;
  }
  // The type was changed in DragonBridge or on the web page meanwhile.
  if (calLever >= 0 && App::config.levers[calLever].brake != beforeCal.brake) {
    calLever = -1;
    frame();
  }
  if (steps && calLever < 0 && !showSetup) {
    if (editing) {
      const Line line = selectedLine();
      if (line.item == BRIGHTNESS) {
        changeBrightness(steps);
      } else if (line.item == VOLUME) {
        changeVolume(steps);
      } else if (line.item == KIND) {
        choiceBrake = !choiceBrake;
      } else if (line.item == FEEL) {
        choiceFeel = constrain(choiceFeel + steps, 0, FEEL_COUNT);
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

void Display::loop() {
  while (Serial.available()) telemetry.feed(Serial.read(), millis());
  for (int c; (c = Net::streamRead()) >= 0;) telemetry.feed(c, millis());
  telemetry.expire(millis());
  Inputs::setLamps(telemetry.lamps(millis()));
  Inputs::setLight(App::config.dimLamps, App::config.glow);
  if (telemetry.knobPositions) Inputs::setKnobPositions(telemetry.knobPositions);
  sound();
  // The picture must not change while it is on its way: everything that draws comes after this line.
  if (!tft.getBuffer() || !flush()) return;
  if (telemetry.language >= 0 && telemetry.language != language()) {
    App::config.language = (Language)telemetry.language;
    languageSaved = false;
    frame();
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
  if (faultWatch.update(faultKinds(s), millis())) player.play(Sound::FAULT_TUNE, millis());
  drawTop(s);
  switch (page) {
    case DRIVE: drawDrive(); break;
    case VEHICLE: drawControls(); break;
    case STATUS: drawStatus(s); break;
    case LEVER: drawLevers(s); break;
    case INPUTS: drawButtons(s); break;
    default: drawSettings(); break;
  }
}

void Display::testPicture() { pictureWanted = true; }

bool Display::gameRuns() { return telemetry.playing(millis()); }
