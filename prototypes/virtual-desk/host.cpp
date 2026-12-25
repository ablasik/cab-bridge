// The desk around the firmware: chips on the I2C buses, buttons, USB cable, Wi-Fi and flash, moved by lines on
// standard input. Core 0 is the main thread, core 1 another one. Usage: virtual-desk <flash file> [<first millis()>]
#include "host.h"
#include "dhcp.h"
#include "haptic_bus.h"
#include "haptic_image.h"
#include "lever.h"
#include "motor.h"
#include <arpa/inet.h>
#include <atomic>
#include <chrono>
#include <csignal>
#include <deque>
#include <fcntl.h>
#include <poll.h>
#include <sstream>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <termios.h>
#include <thread>
#include <unistd.h>
#include <vector>

UsbSerial Serial;
TwoWire Wire, Wire1;
Rp2040 rp2040;

namespace {

// What a command can change: the chips and pins, the cable and the network, the screen. Core 1 only needs the first
// two for a moment, so the other core cannot hold it up for long.
std::recursive_mutex chips, links, glass;
using Guard = std::lock_guard<std::recursive_mutex>;
char** arguments;

__attribute__((format(printf, 1, 2))) void say(const char* format, ...) {
  va_list args;
  va_start(args, format);
  vprintf(format, args);
  va_end(args);
  fflush(stdout);
}

// ---- Time

const auto started = std::chrono::steady_clock::now();
uint64_t firstUs = 0;

uint64_t now() { return firstUs + std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::steady_clock::now() - started).count(); }

/// Bus transfers take their time on the core that waits for them.
void spin(uint32_t us) {
  for (const uint64_t end = now() + us; now() < end;) {}
}

// ---- Chips

int pins[32];
std::atomic<uint32_t> reads[32];  // how often the firmware looked at each pin

/// MCP23017 with BANK = 0: register A and B by turns, the address counts up.
struct Expander {
  bool there = false;
  uint8_t reg[22] = {0xFF, 0xFF}, pressed = 0;  // all pins are inputs after power on
  uint8_t read(uint8_t at) const {
    if (at == 0x12) return (~pressed & reg[0]) | output(0);
    if (at == 0x13) return reg[1] | output(1);  // open inputs are pulled up
    return at < 22 ? reg[at] : 0;
  }
  uint8_t output(int port) const { return reg[0x14 + port] & ~reg[port]; }
  void powerOn() {
    memset(reg, 0, sizeof(reg));
    reg[0] = reg[1] = 0xFF;
  }
} mainBoard, modules[8];

struct Angle {
  bool there = false, magnet = true;
  int raw = 0;
  uint8_t read(uint8_t at) const {
    return at == 0x0B ? (magnet ? 0x20 : 0x10) : at == 0x0C ? raw >> 8 : at == 0x0D ? raw & 0xFF : at == 0x1A ? 64 : 0;
  }
} sensors[8];

/// STUSB4500 on a charger with 20 V and 3 A. A new one asks for 15 V in its second profile, until the firmware
/// has written its memory and restarted the port.
struct PortController {
  uint8_t reg[256] = {}, memory[5][8] = {};
  void start() {
    static constexpr uint8_t WANTED[2][8] = {{0x00, 0x19, 0x54, 0xAF, 0xFB, 0x35, 0x5F, 0x00}, {0x00, 0x64, 0x90, 0x21, 0x43, 0x00, 0x50, 0xFB}};
    const bool ours = !memcmp(memory[3], WANTED, sizeof(WANTED));
    auto field = [&](int at, int value) { reg[at + 1] = value << 2, reg[at + 2] = value >> 6; };
    reg[0x0E] = 1, reg[0x11] = 3, reg[0x29] = 0x18;
    reg[0x70] = ours ? 2 : 3;
    field(0x89, ours ? 400 : 300);
    field(0x91, 300);
  }
  void write(uint8_t at, uint8_t value) {
    const bool wasReset = reg[0x23];
    reg[at] = value;
    if (at == 0x23 && wasReset && !value) start();
    if (at != 0x96 || !(value & 0x10)) return;
    uint8_t* sector = memory[value & 7];
    const int command = reg[0x97] & 7;
    if (command == 0) memcpy(reg + 0x53, sector, 8);
    if (command == 6) memcpy(sector, reg + 0x53, 8);
    reg[at] &= ~0x10;
  }
} port;

/// TCA9534A on the power board: the outputs of the two haptic levers.
struct PowerPins {
  uint8_t output = 0xFF, inputs = 0xFF;
  uint8_t levers() const { return output & ~inputs & 3; }
  bool silent = false;  // its outputs stay as they are
} powerPins;

/// A module with a motor.
struct Haptic {
  bool there = false;
  double at = 0;  // degrees, to keep the lever over a restart of the Pico
  std::unique_ptr<Motor> motor;
  uint64_t doneUs = 0;  // when it starts again with its new firmware, which it is silent for
  bool fresh = false;

  void powerOn(bool learned, bool newer = false) {
    there = fresh = true, doneUs = 0;
    motor = std::make_unique<Motor>(at, learned, newer);
  }
  void run(double seconds, bool powered, bool asked) {
    if (const std::string file = motor->takeUpdate(); !file.empty()) {
      const HapticImage image = hapticImage();
      if (file != std::string((const char*)image.data, image.size)) say("fault the haptic board got another file\n");
      doneUs = now() + 400000;
    }
    if (doneUs && now() > doneUs) powerOn(true);
    motor->run(seconds, powered, asked || fresh);
    fresh = false;
    at = motor->degrees();
  }
} haptics[8];

bool busHangs = false;
uint64_t hangUntil = 0;
int vbusMv = 20000;
int pots[3] = {2048, 2048, 2048};  // of the button panel, 12 bits

struct Chip {
  std::function<uint8_t(uint8_t)> read;
  std::function<void(uint8_t, uint8_t)> write;
};

/// What answers at an address, none for an address nobody has.
Chip find(const TwoWire* bus, uint8_t address) {
  const int side = bus == &Wire ? 0 : 4;
  auto expander = [](Expander& e) -> Chip {
    if (!e.there) return {};
    return {[&e](uint8_t at) { return e.read(at); }, [&e](uint8_t at, uint8_t v) { if (at < 22) e.reg[at] = v; }};
  };
  if (address >= 0x20 && address < 0x24) return expander(modules[side + address - 0x20]);
  if (!side && address == 0x27) return expander(mainBoard);
  if (!side && address == 0x38 && !powerPins.silent) {
    return {[](uint8_t at) -> uint8_t {
              const bool v20 = vbusMv > 17200;
              uint8_t in = 1 << 4 | v20 << 5 | powerPins.levers();
              for (int i = 0; i < 2; i++) in |= (haptics[4 * i].there ? haptics[4 * i].motor->output() : v20 && powerPins.levers() >> i & 1) << (2 + i);
              return at == 0 ? in : at == 1 ? powerPins.output : at == 3 ? powerPins.inputs : 0;
            },
            [](uint8_t at, uint8_t v) {
              if (at == 1) powerPins.output = v;
              if (at == 3) powerPins.inputs = v;
            }};
  }
  if (!side && address == 0x28) return {[](uint8_t at) { return port.reg[at]; }, [](uint8_t at, uint8_t v) { port.write(at, v); }};
  if (address != 0x36) return {};
  Chip found;
  for (int m = side; m < side + 4; m++) {
    if (!modules[m].there || !sensors[m].there || !(modules[m].output(1) & 1)) continue;
    if (found.read) say("fault two angle sensors on one ribbon\n");
    found = {[m](uint8_t at) { return sensors[m].read(at); }, [](uint8_t, uint8_t) {}};
  }
  return found;
}

Haptic* hapticAt(const TwoWire* bus, uint8_t address) {
  if (busHangs || address < HapticBus::ADDRESS || address >= HapticBus::ADDRESS + 4) return nullptr;
  Haptic& h = haptics[(bus == &Wire ? 0 : 4) + address - HapticBus::ADDRESS];
  return h.there && (!h.doneUs || now() + 300000 < h.doneUs) && h.motor->answers() ? &h : nullptr;
}

/// The raw angles of the AS5600 as desk.rs moves them: 300 at the end away from 0, falling by 910 over the travel.
double degrees(int module, int raw) {
  const double place = rawDelta(Source::Angle, raw, 300) / 910.;
  return (module ? -1 : 1) * (place * 81 - 40.5);
}
int rawAngle(int module, double deg) { return (int)std::lround(300 - ((module ? -deg : deg) + 40.5) / 81 * 910) & 4095; }

/// The world of the motors, beside both cores.
void motors() {
  uint8_t before = 0;
  for (uint64_t last = now();;) {
    {
      Guard g(chips);
      const uint8_t on = vbusMv > 17200 ? powerPins.levers() : 0;
      // A busy Mac must not make the motors catch up while the cores wait for the lock.
      const uint64_t to = now();
      const double seconds = std::min<uint64_t>(to - last, 5000) / 1e6;
      last = to;
      for (int m = 0; m < 8; m++) {
        if (!haptics[m].there) continue;
        haptics[m].run(seconds, on >> m / 4 & 1, (on & ~before) >> m / 4 & 1);
        sensors[m].raw = rawAngle(m, haptics[m].at);
      }
      before = on;
    }
    std::this_thread::sleep_for(std::chrono::microseconds(500));
  }
}

// ---- USB cable

int usb = -1;
std::string usbIn, usbOut;

void plugIn() {
  usb = posix_openpt(O_RDWR | O_NOCTTY);
  grantpt(usb);
  unlockpt(usb);
  fcntl(usb, F_SETFD, FD_CLOEXEC);
  fcntl(usb, F_SETFL, O_NONBLOCK);
  termios raw;
  tcgetattr(usb, &raw);
  cfmakeraw(&raw);
  tcsetattr(usb, TCSANOW, &raw);
  usbIn.clear();
  usbOut.clear();
  say("usb %s\n", ptsname(usb));
}

/// What the PC takes leaves the 256 bytes of the USB library.
void usbSend() {
  if (usbOut.empty()) return;
  const ssize_t n = write(usb, usbOut.data(), usbOut.size());
  if (n > 0) usbOut.erase(0, n);
}

// ---- Wi-Fi

bool radio = true;
bool joined = false;

// ---- Web requests

struct Request {
  std::string path, form;
};
std::deque<Request> requests;

// ---- Screen

std::map<std::pair<int, int>, char> letters;  // by line and column

// ---- Flash

/// The other core stands still while the flash is written.
std::atomic<bool> pauseCore{false}, corePaused{false};

/// `_FS_start` is one byte for the compiler.
uint8_t* flash() {
  uint8_t* volatile start = &_FS_start;
  return start;
}

void storeFlash() {
  FILE* f = fopen(arguments[1], "wb");
  if (!f || fwrite(flash(), 1, 2 * FLASH_SECTOR_SIZE, f) != 2 * FLASH_SECTOR_SIZE) abort();
  fclose(f);
}

// ---- Watchdog

std::atomic<uint64_t> fedUs{0};
std::atomic<uint32_t> watchdogMs{0};

/// Core 0 waits in a library, as it does for up to three seconds when an open Wi-Fi network is away.
std::atomic<int> stallMs{0};

/// Leave the Mac to others during a long run: both cores sleep between their work, the ticks get up to 0.2 ms longer.
std::atomic<bool> gentle{false};

/// A restart of the Pico alone changes nothing around it: chips, levers, buttons and supply stay as they are.
void world(bool store) {
  const std::string file = std::string(arguments[1]) + ".world";
  FILE* f = fopen(file.c_str(), store ? "wb" : "rb");
  if (!f) abort();
  auto part = [&](auto& data) {
    if ((store ? fwrite(&data, sizeof(data), 1, f) : fread(&data, sizeof(data), 1, f)) != 1) abort();
  };
  part(pins), part(mainBoard), part(modules), part(sensors), part(port), part(busHangs), part(vbusMv), part(pots), part(radio), part(gentle), part(powerPins);
  for (Haptic& h : haptics) {
    part(h.there), part(h.at);
    if (!store && h.there) h.powerOn(true);
  }
  fclose(f);
  if (!store) remove(file.c_str());
}

// ---- Commands

/// Leave a pin as it is for so many ticks of core 1. A busy Mac can keep that thread waiting for longer than a click
/// takes, which nothing on the Pico does, so a time would not do.
void hold(int pin, uint32_t ticks) {
  for (const uint32_t start = reads[pin]; reads[pin] - start < ticks;) delay(1);
}

void turnKnob(int pinA, int pinB, int clicks) {
  auto set = [&](int a, int b) {
    {
      Guard g(chips);
      pins[pinA] = a, pins[pinB] = b;
    }
    hold(pinB, 4);
  };
  for (; clicks > 0; clicks--) set(0, 1), set(0, 0), set(1, 0), set(1, 1);
  for (; clicks < 0; clicks++) set(1, 0), set(0, 0), set(0, 1), set(1, 1);
}

void command(const std::string& line) {
  std::istringstream in(line);
  std::string what, text;
  int a = 0, b = 0, c = 0;
  in >> what;
  if (what == "restart") rp2040.reboot();
  if (what == "menu" && in >> a) turnKnob(22, 19, a);
  if (what == "lights" && in >> a) turnKnob(27, 26, a);
  if (what == "push" && in >> a) {
    for (int level : {0, 1}) {
      {
        Guard g(chips);
        pins[a] = level;
      }
      hold(a, 60);  // the debounce takes 20
    }
  }
  if (what == "menu" || what == "lights" || what == "push") return say("hand\n");
  std::scoped_lock all(chips, links, glass);
  if (what == "angle" && in >> a >> b) {
    if (Haptic& h = haptics[a]; h.there) {  // a hand takes the lever there
      h.motor->hold(degrees(a, b & 4095));
    } else sensors[a].raw = b & 4095;
  } else if (what == "letgo" && in >> a) haptics[a].motor->letGo();
  else if (what == "haptic" && in >> a >> text) {
    Haptic& h = haptics[a];
    if (text == "hang") {
      // The 74HC123 takes it off the ribbon after 2.5 ms.
      h.motor->hang();
      hangUntil = now() + 2500;
    } else if (text == "off") h.there = false;
    else if (text == "trip") h.motor->trip();
    else {
      h.at = degrees(a, sensors[a].raw);
      h.powerOn(text != "new", text == "newer");
    }
  } else if (what == "charger" && in >> a) {  // 1: 20 V and 3 A, 0: an old one with 5 V
    vbusMv = a ? 20000 : 5000;
    port.reg[0x29] = a ? 0x18 : 0;
  }
  else if (what == "power" && in >> a) powerPins.silent = !a;
  else if (what == "sensor" && in >> a >> b) sensors[a].there = b;
  else if (what == "magnet" && in >> a >> b) sensors[a].magnet = b;
  else if (what == "module" && in >> a >> b) {
    if (b && !modules[a].there) modules[a].powerOn();
    modules[a].there = b;
  } else if (what == "contact" && in >> a >> b >> c) modules[a].pressed = (modules[a].pressed & ~(1 << b)) | c << b;
  else if (what == "panel" && in >> a >> b) mainBoard.pressed = (mainBoard.pressed & ~(1 << a)) | b << a;
  else if (what == "gpio" && in >> a >> b) pins[a] = b;
  else if (what == "pot" && in >> a >> b) pots[a] = b;
  else if (what == "vbus" && in >> a) vbusMv = a;
  else if (what == "bus" && in >> a) busHangs = !a;
  else if (what == "wifi" && in >> a) radio = a;
  else if (what == "stall" && in >> a) stallMs = a;
  else if (what == "gentle") gentle = true;
  else if (what == "usb" && in >> a) {
    if (usb >= 0) close(usb);
    usb = -1;
    if (a) plugIn();
  } else if (what == "ask" && in >> text) {
    std::string form;
    in >> form;
    requests.push_back({text, form});
  } else if (what == "lamps") {
    std::string rest;
    char part[8];
    for (const Expander& m : modules) snprintf(part, sizeof(part), " %02x", m.there ? m.output(1) >> 1 & 0x3F : 0), rest += part;
    say("lamps %d %03x%s\n", pins[12], (mainBoard.output(0) | mainBoard.output(1) << 8) >> 4, rest.c_str());
  } else if (what == "screen") {
    std::string text;
    int y = -1;
    for (auto& [at, letter] : letters) {
      if (at.first != y) text += '|';
      y = at.first;
      if (letter != ' ' || text.back() != ' ') text += letter;
    }
    say("screen %s\n", text.c_str());
  } else say("fault unknown command: %s\n", line.c_str());
}

/// Read without a buffer: a restart keeps the lines that are not read yet.
void control() {
  std::string line;
  for (;;) {
    pollfd p = {0, POLLIN, 0};
    if (poll(&p, 1, 100) > 0) {
      char c;
      if (read(0, &c, 1) != 1) _exit(0);  // the test is gone
      if (c != '\n') {
        line += c;
        continue;
      }
      command(line);
      line.clear();
    }
    const uint64_t fed = fedUs;  // first: core 0 may feed it right now, and the clock must not be the older one
    if (watchdogMs && now() - fed > watchdogMs * 1000ull) {
      say("fault watchdog\n");
      rp2040.reboot();
    }
  }
}

}  // namespace

__asm__(
#ifdef __APPLE__
    ".zerofill __DATA,__bss,__FS_start,65536,12\n.globl __FS_start\n"
#else
    ".comm _FS_start,65536,4096\n"
#endif
);

/// Not the real one, but as long as some sectors of the flash.
HapticImage hapticImage() {
  static const std::string file = [] {
    std::string f(9001, 0);
    for (size_t i = 0; i < f.size(); i++) f[i] = (char)(i * 7 + (i >> 8));
    return f;
  }();
  return {(const uint8_t*)file.data(), (uint32_t)file.size()};
}

// ---- Arduino

uint32_t micros() { return (uint32_t)now(); }
uint32_t millis() { return (uint32_t)(now() / 1000); }
void delay(uint32_t ms) { std::this_thread::sleep_for(std::chrono::milliseconds(ms)); }
void pinMode(int pin, int mode) {
  Guard g(chips);
  if (mode == INPUT_PULLUP) pins[pin % 32] = 1;
}
void digitalWrite(int pin, int value) {
  Guard g(chips);
  if (pin < 32) pins[pin] = value;
}
int digitalRead(int pin) {
  Guard g(chips);
  reads[pin]++;
  return pins[pin];
}
int analogRead(int pin) {
  Guard g(chips);
  spin(2);  // 96 cycles at 48 MHz
  if (!mainBoard.there) return pots[pin - 26];
  return pin == 28 ? std::min(vbusMv * 10 / 78 * 4095 / 3300, 4095) : 0;
}

void UsbSerial::begin(int) {
  Guard g(links);
  plugIn();
}
UsbSerial::operator bool() {
  Guard g(links);
  if (usb < 0) return false;
  pollfd p = {usb, POLLIN | POLLOUT, 0};
  return poll(&p, 1, 0) >= 0 && !(p.revents & (POLLHUP | POLLNVAL));  // somebody has the port open
}
int UsbSerial::available() {
  Guard g(links);
  char got[256];
  const ssize_t n = usbIn.empty() && usb >= 0 ? ::read(usb, got, sizeof(got)) : 0;
  if (n > 0) usbIn.assign(got, n);
  return usbIn.size();
}
int UsbSerial::read() {
  Guard g(links);
  if (!available()) return -1;
  const uint8_t c = usbIn[0];
  usbIn.erase(0, 1);
  return c;
}
int UsbSerial::availableForWrite() {
  Guard g(links);
  if (usb < 0) return 0;
  usbSend();
  return 256 - usbOut.size();
}
size_t UsbSerial::write(const void* data, size_t length) {
  Guard g(links);
  if (usb < 0) return 0;
  if (usbOut.size() + length > 256) say("fault the USB library would wait here\n");
  usbOut.append((const char*)data, length);
  usbSend();
  return length;
}

// ---- I2C: nine clocks for each byte, the times are for 400 kHz

/// A board that hangs in the middle of a transfer holds the clock low.
bool hangs() { return busHangs || now() < hangUntil; }

void TwoWire::beginTransmission(uint8_t a) {
  address = a;
  out.clear();
}
void TwoWire::write(uint8_t value) { out += (char)value; }
void TwoWire::write(const uint8_t* data, size_t length) { out.append((const char*)data, length); }
uint8_t TwoWire::endTransmission(bool) {
  uint8_t result = 5;
  {
    Guard g(chips);
    if (Haptic* h = hangs() ? nullptr : hapticAt(this, address)) {
      h->motor->write(out);
      result = 0;
    } else if (!hangs()) {
      Chip chip = find(this, address);
      if (chip.write) {
        for (size_t i = 1; i < out.size(); i++) chip.write((uint8_t)(out[0] + i - 1), (uint8_t)out[i]);
      }
      result = chip.write ? 0 : 2;
    }
  }
  // Without the lock: the other core and the motors go on during a transfer.
  spin(result == 5 ? 5000 : (result ? 25 : 25 + 23 * out.size()) * slower);
  return result;
}
size_t TwoWire::requestFrom(uint8_t a, size_t length) {
  {
    Guard g(chips);
    in.clear();
    Haptic* h = hapticAt(this, a);
    if (h) in = h->motor->read(length);
    Chip chip = h || hangs() ? Chip{} : find(this, a);
    for (size_t i = 0; chip.read && i < length; i++) in += (char)chip.read((uint8_t)(out[0] + i));
  }
  spin((25 + 23 * in.size()) * slower);
  return in.size();
}
int TwoWire::read() {
  const uint8_t c = in.empty() ? 0 : in[0];
  in.erase(0, 1);
  return c;
}

// ---- Pico

void Rp2040::idleOtherCore() {
  pauseCore = true;
  while (!corePaused) std::this_thread::yield();
}
void Rp2040::resumeOtherCore() { pauseCore = false; }
void Rp2040::wdt_begin(uint32_t ms) {
  watchdog_update();
  watchdogMs = ms;
}
void watchdog_update() { fedUs = now(); }
void Rp2040::reboot() {
  std::scoped_lock all(chips, links, glass);
  say("restart\n");
  arguments[2] = nullptr;
  world(true);
  setenv("VIRTUAL_RESTART", "1", 1);
  execv(arguments[0], arguments);
  abort();
}
uint32_t Rp2040::hwrand32() { return arc4random(); }

void flash_range_erase(uint32_t offset, size_t length) {
  delay(45);  // typical for a sector of the W25Q flash, 400 ms at most
  memset(flash() + offset, 0xFF, length);
}
void flash_range_program(uint32_t offset, const uint8_t* data, size_t length) {
  memcpy(flash() + offset, data, length);
  storeFlash();
}

// ---- Wi-Fi

struct WiFiClient::Socket {
  int fd;
  std::string out;
  bool closed = false;
  ~Socket() { close(fd); }
  /// Without radio nothing leaves and nothing is confirmed, but nobody closes the connection either.
  void send() {
    if (!radio || out.empty() || closed) return;
    const ssize_t n = ::send(fd, out.data(), out.size(), MSG_DONTWAIT);
    if (n > 0) out.erase(0, n);
    else if (n < 0 && errno != EAGAIN) closed = true;
  }
};

bool WiFiClient::stop(unsigned) {
  Guard g(links);
  if (socket) {
    socket->send();
    socket->closed = true;
    if (radio) shutdown(socket->fd, SHUT_RDWR);
  }
  return true;
}
bool WiFiClient::connected() {
  Guard g(links);
  if (!socket || socket->closed) return false;
  socket->send();
  char c;
  if (radio && recv(socket->fd, &c, 1, MSG_PEEK | MSG_DONTWAIT) == 0) socket->closed = true;
  return !socket->closed;
}
int WiFiClient::available() {
  Guard g(links);
  int n = 0;
  return radio && connected() && !ioctl(socket->fd, FIONREAD, &n) ? n : 0;
}
int WiFiClient::read() {
  Guard g(links);
  uint8_t c;
  return socket && recv(socket->fd, &c, 1, MSG_DONTWAIT) == 1 ? c : -1;
}
int WiFiClient::availableForWrite() {
  Guard g(links);
  if (!socket) return 0;
  socket->send();
  return std::max(0, 8 * 1460 - (int)socket->out.size());  // TCP_SND_BUF of the core
}
size_t WiFiClient::write(const uint8_t* data, size_t length) {
  Guard g(links);
  if (!connected()) return 0;
  if (socket->out.size() + length > 8 * 1460) say("fault the Wi-Fi library would wait here\n");
  socket->out.append((const char*)data, length);
  socket->send();
  return length;
}

void WiFiServer::begin() {
  listener = socket(AF_INET, SOCK_STREAM, 0);
  fcntl(listener, F_SETFD, FD_CLOEXEC);
  fcntl(listener, F_SETFL, O_NONBLOCK);
  sockaddr_in to = {};
  to.sin_family = AF_INET;
  to.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  socklen_t size = sizeof(to);
  if (bind(listener, (sockaddr*)&to, size) || listen(listener, 4) || getsockname(listener, (sockaddr*)&to, &size)) abort();
  say("stream %d\n", ntohs(to.sin_port));
}
WiFiClient WiFiServer::accept() {
  Guard g(links);
  WiFiClient c;
  const int fd = radio && joined ? ::accept(listener, nullptr, nullptr) : -1;
  if (fd < 0) return c;
  fcntl(fd, F_SETFD, FD_CLOEXEC);
  c.socket = std::make_shared<WiFiClient::Socket>();
  c.socket->fd = fd;
  return c;
}

void Radio::beginNoBlock(const char*, const char*) {
  Guard g(links);
  joined = radio;
}
int Radio::status() {
  Guard g(links);
  if (!radio) joined = false;
  return joined ? WL_CONNECTED : WL_DISCONNECTED;
}
void Radio::disconnect() {
  Guard g(links);
  joined = false;
}
bool dhcpBeginUsb(netif*) { return true; }
void dhcpUsbYield(bool) {}
int cyw43_wifi_link_status(int*, int) {
  Guard g(links);
  return radio ? CYW43_LINK_JOIN : CYW43_LINK_NONET;
}

// ---- Web server

void WebServer::handleClient() {
  Request r;
  {
    Guard g(links);
    if (requests.empty()) return;
    r = requests.front();
    requests.pop_front();
  }
  args.clear();
  std::istringstream form(r.form);
  for (std::string pair; std::getline(form, pair, '&');) args[pair.substr(0, pair.find('='))] = pair.substr(pair.find('=') + 1);
  if (handlers.count(r.path)) handlers[r.path]();
  else send(404, "", "");
}
void WebServer::send(int code, const char*, const String& body) {
  std::string line = body;
  std::replace(line.begin(), line.end(), '\n', ' ');
  say("answer %d %s\n", code, line.c_str());
}

// ---- Screen

size_t GFXcanvas16::write(uint8_t c) {
  Guard g(glass);
  letters[{cursor_y, cursor_x}] = (char)c;
  cursor_x += 6 * textsize_x;
  return 1;
}
void GFXcanvas16::fillRect(int x, int y, int w, int h, uint16_t) {
  Guard g(glass);
  for (auto it = letters.begin(); it != letters.end();) {
    const auto [row, column] = it->first;
    it = row >= y && row < y + h && column >= x && column < x + w ? letters.erase(it) : std::next(it);
  }
}

int main(int argc, char** argv) {
  if (argc < 2) return 1;
  arguments = argv;
  signal(SIGPIPE, SIG_IGN);  // a closed connection is an error to handle, as on the Pico
  if (argc > 2) firstUs = strtoull(argv[2], nullptr, 10) * 1000;
  memset(flash(), 0xFF, 2 * FLASH_SECTOR_SIZE);
  if (FILE* f = fopen(argv[1], "rb")) {
    if (fread(flash(), 1, 2 * FLASH_SECTOR_SIZE, f) != 2 * FLASH_SECTOR_SIZE) return 1;
    fclose(f);
  }
  if (getenv("VIRTUAL_PANEL")) {
    modules[0].there = true;  // the button module has the same address as the first lever module of the desk
  } else {
    // Left 1 has the drive lever and the direction buttons, left 2 the brake lever, right 1 six buttons.
    mainBoard.there = true;
    for (int m : {0, 1, 4}) modules[m].there = true;
    for (int m : {0, 1}) sensors[m].there = true;
  }
  sensors[0].raw = 3895, sensors[1].raw = 300;  // neutral, released
  port.start();
  for (int& pin : pins) pin = 1;

  if (getenv("VIRTUAL_RESTART")) {
    unsetenv("VIRTUAL_RESTART");
    world(false);
  }

  std::thread(control).detach();
  std::thread(motors).detach();
  std::thread([] {
    setup1();
    for (;;) {
      while ((corePaused = pauseCore.load())) std::this_thread::yield();
      loop1();
      if (gentle) std::this_thread::sleep_for(std::chrono::microseconds(100));
    }
  }).detach();
  setup();
  for (;;) {
    loop();
    if (const int ms = stallMs.exchange(0)) delay(ms);
    std::this_thread::sleep_for(std::chrono::microseconds(gentle ? 1000 : 50));  // the Mac has other work too
  }
}
