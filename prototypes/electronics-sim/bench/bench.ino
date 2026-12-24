// Bench test of the display cable, see ../BENCH.md. Sends pictures like the firmware does and reads them back.
#include <Adafruit_ST7796S.h>
#include <SPI.h>
#include <config.h>   // src-firmware/firmware
#include <picture.h>  // src-firmware/firmware

using namespace PlatformPins;

constexpr int WIDTH = 480, HEIGHT = 320;
constexpr uint8_t TFT_MISO = 16;        // only for this test, the desk does not read the display
constexpr uint32_t SAFE_HZ = 10000000;  // for the start-up commands, they are not under test
constexpr uint32_t READ_HZ = 5000000;   // ST7796S 7.4.3: at least 150 ns for a bit
constexpr int SWEEP_FRAMES = 20;        // 49 Mbit

struct Drive {
  const char* name;
  gpio_drive_strength strength;
  gpio_slew_rate slew;
};
constexpr uint32_t SPEEDS[] = {10000000, 15000000, 20000000, 40000000};
constexpr Drive DRIVES[] = {{"2 mA", GPIO_DRIVE_STRENGTH_2MA, GPIO_SLEW_RATE_SLOW},
                            {"4 mA", GPIO_DRIVE_STRENGTH_4MA, GPIO_SLEW_RATE_SLOW},
                            {"12 mA, fast edges", GPIO_DRIVE_STRENGTH_12MA, GPIO_SLEW_RATE_FAST}};
constexpr const char* PATTERNS[] = {"grid on black", "grid on white", "alternating bits", "random"};
constexpr int DRIVE_COUNT = std::size(DRIVES), PATTERN_COUNT = std::size(PATTERNS);
constexpr int SETTINGS = std::size(SPEEDS) * DRIVE_COUNT;

struct Panel : Adafruit_ST7796S {
  Panel() : Adafruit_ST7796S(&SPI, TFT_CS, TFT_DC, TFT_RST) {}
  void begin(uint32_t) override { Adafruit_ST7796S::begin(SAFE_HZ); }  // init() asks for 32 MHz
} panel;

uint16_t picture[WIDTH * HEIGHT];                     // in the byte order of the panel
int speed = 1, drive = 1, pattern = -1, sweep = -1;  // pattern -1 = one after the other
int readBits = 0, readOffset = 0;                     // bits of a pixel and where the first one starts, 0 = the display cannot be read
uint32_t frames = 0, badFrames = 0, badPixels = 0, actualHz = 0, reportMs = 0;

void draw(int which) {
  static uint32_t noise = 1;
  for (int y = 0; y < HEIGHT; y++) {
    for (int x = 0; x < WIDTH; x++) {
      const bool line = x % 40 == 0 || y % 40 == 0 || x == WIDTH - 1 || y == HEIGHT - 1 || x == y;
      uint16_t& p = picture[y * WIDTH + x];
      if (which == 0) p = line ? 0xFFFF : 0;
      else if (which == 1) p = line ? 0 : 0xFFFF;
      else if (which == 2) p = (x / 8 + y / 8) % 2 ? 0xAAAA : 0x5555;
      else {
        noise ^= noise << 13;
        noise ^= noise >> 17;
        noise ^= noise << 5;
        p = noise;
      }
    }
  }
}

/// The same areas and the same transfer as flush() in display.cpp, but always the whole picture.
void send() {
  static const ChangedTiles<WIDTH, HEIGHT> nothingSent{};
  static ChangedTiles<WIDTH, HEIGHT> tiles;
  static uint16_t part[tiles.BUFFER];
  tiles = nothingSent;
  tiles.scan(picture);
  for (Area area; tiles.next(picture, area, part);) {
    panel.startWrite();
    panel.setAddrWindow(area.x, area.y, area.w, area.h);
    if (SPI.transferAsync(part, nullptr, area.w * area.h * 2)) {
      while (!SPI.finishedAsync()) {}
    } else {
      SPI.transfer(part, nullptr, area.w * area.h * 2);
    }
    actualHz = spi_get_baudrate(spi0);
    panel.endWrite();
  }
}

uint8_t raw[WIDTH * 3 + 8];

void readRow(int y) {
  panel.setSPISpeed(READ_HZ);
  panel.startWrite();
  panel.setAddrWindow(0, y, WIDTH, 1);
  panel.writeCommand(0x2E);  // RAMRD
  SPI.transfer(nullptr, raw, sizeof(raw));
  panel.endWrite();
  panel.setSPISpeed(SPEEDS[speed]);
}

/// Wrong pixels of the row in `raw`.
int wrong(int y, int bits, int offset) {
  int n = 0;
  for (int x = 0; x < WIDTH; x++) {
    const int at = offset + x * bits;
    const uint8_t* b = raw + at / 8;
    const uint32_t v = ((uint32_t)b[0] << 24 | b[1] << 16 | b[2] << 8 | b[3]) << at % 8;
    const uint16_t pixel = bits == 16 ? v >> 16 : (v >> 16 & 0xF800) | (v >> 13 & 0x07E0) | (v >> 11 & 0x001F);
    n += __builtin_bswap16(picture[y * WIDTH + x]) != pixel;
  }
  return n;
}

/// Pixels that are wrong in the display. A row with a fault is read twice, so a fault of the reading does not count.
int wrongPixels() {
  int n = 0;
  for (int y = 0; y < HEIGHT; y++) {
    readRow(y);
    int bad = wrong(y, readBits, readOffset);
    if (bad) {
      readRow(y);
      bad = min(bad, wrong(y, readBits, readOffset));
    }
    n += bad;
  }
  return n;
}

void start(int newSpeed, int newDrive) {
  speed = newSpeed;
  drive = newDrive;
  for (uint8_t pin : {TFT_SCK, TFT_MOSI}) {
    gpio_set_drive_strength(pin, DRIVES[drive].strength);
    gpio_set_slew_rate(pin, DRIVES[drive].slew);
  }
  panel.init(HEIGHT, WIDTH, 0, 0, ST7796S_BGR);
  panel.setRotation(1);
  // The library switches the data output of the display off (bit 7 of B0h). F0h unlocks and locks that command.
  constexpr uint8_t OUTPUT_ON[][2] = {{0xF0, 0xC3}, {0xF0, 0x96}, {0xB0, 0x00}, {0xF0, 0x3C}, {0xF0, 0x69}};
  for (const auto& c : OUTPUT_ON) panel.sendCommand(c[0], &c[1], 1);
  panel.setSPISpeed(SPEEDS[speed]);
  frames = badFrames = badPixels = 0;
  reportMs = millis();
}

/// The data sheet leaves open how a pixel comes back over SPI, so try until a random row fits.
void findReading() {
  start(0, 0);
  draw(3);
  send();
  readRow(0);
  for (int bits : {24, 16}) {
    for (int offset = 0; offset <= 16 && !readBits; offset++) {
      if (wrong(0, bits, offset)) continue;
      readBits = bits;
      readOffset = offset;
    }
  }
  if (readBits) {
    picture[5] ^= 1;  // the test has to notice a single wrong bit
    if (wrong(0, readBits, readOffset) != 1) readBits = 0;
  }
  start(1, 1);
}

void report() {
  Serial.printf("%5.1f MHz  %-18s %-17s %6lu pictures %8.0f Mbit  ", actualHz / 1e6, DRIVES[drive].name,
                pattern < 0 ? "all patterns" : PATTERNS[pattern], (unsigned long)frames, frames * (WIDTH * HEIGHT * 16 / 1e6));
  if (!readBits) Serial.println("not read back, look at the picture");
  else Serial.printf("bad pictures %lu, bad pixels %lu%s\n", (unsigned long)badFrames, (unsigned long)badPixels, badFrames ? "  <-- FAULT" : "");
}

void help() {
  Serial.println("\n1 2 3 4 = 10, 15, 20, 40 MHz   d = next strength of the pins   p = next pattern   a = all settings, 4 minutes");
  Serial.println(readBits ? "The display can be read, faults are counted." : "THE DISPLAY CANNOT BE READ: check the MISO wire, or use your eyes.");
}

void key(int c) {
  if (c <= ' ') return;
  sweep = -1;
  if (c >= '1' && c <= '4') {
    start(c - '1', drive);
  } else if (c == 'd') {
    start(speed, (drive + 1) % DRIVE_COUNT);
  } else if (c == 'p') {
    if (++pattern == PATTERN_COUNT) pattern = -1;
    start(speed, drive);
  } else if (c == 'a') {
    pattern = -1;
    sweep = 0;
    start(0, 0);
  } else {
    help();
  }
}

void setup() {
  Serial.begin(115200);
  while (!Serial) delay(10);  // the first lines matter
  pinMode(TFT_BL, OUTPUT);
  digitalWrite(TFT_BL, HIGH);
  SPI.setRX(TFT_MISO);
  SPI.setSCK(TFT_SCK);
  SPI.setTX(TFT_MOSI);
  findReading();
  help();
}

void loop() {
  while (Serial.available()) key(Serial.read());
  draw(pattern < 0 ? frames % PATTERN_COUNT : pattern);
  send();
  const int bad = readBits ? wrongPixels() : 0;
  frames++;
  badPixels += bad;
  badFrames += bad > 0;
  if (sweep < 0) {
    if (millis() - reportMs < 10000) return;
    reportMs = millis();
    report();
    return;
  }
  if (frames < SWEEP_FRAMES) return;
  report();
  if (++sweep < SETTINGS) {
    start(sweep / DRIVE_COUNT, sweep % DRIVE_COUNT);
  } else {
    sweep = -1;
    start(1, 1);
    Serial.println("Done. Now at 15 MHz and 4 mA.");
  }
}
