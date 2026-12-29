// The desk around the firmware: chips on the I2C buses, buttons, USB cable, Wi-Fi and flash, moved by lines on
// standard input. Core 0 is the main thread, core 1 another one. Usage: virtual-desk <flash file> [<first millis()>]
#include "host.h"
#include "../../src-firmware/test/motor.h"
#include "dhcp.h"
#include "polish.h"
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
TwoWire Wire;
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
  bool there = true;
  uint8_t reg[22] = {0xFF, 0xFF}, pressed[2] = {};  // all pins are inputs after power on
  uint8_t read(uint8_t at) const {
    if (at == 0x12 || at == 0x13) return (~pressed[at & 1] & reg[at & 1]) | output(at & 1);  // open inputs are pulled up
    return at < 22 ? reg[at] : 0;
  }
  uint8_t output(int port) const { return reg[0x14 + port] & ~reg[port]; }
} panel;

/// The lever modules, as in the test of the firmware, but in the time of this computer.
SimDesk levers;
/// What outlives a restart of the Pico: the hand on each lever, where it is, and its buttons.
struct Hand {
  bool there = false;
  double wanted = 4, degrees = 4;
  uint8_t contacts = 0;
} hands[8];
SimChip* chipOf(int module) { return hasPlace(module) ? &levers.chips[module / 4][module % 4] : nullptr; }

/// The time of the levers goes on with core 1. When this computer keeps that thread waiting, they wait too: on the Pico nothing does.
void moveLevers(uint64_t us) {
  static uint64_t last = 0;
  static double rest = 0;
  rest += std::min<uint64_t>(us - last, 5000);
  last = us;
  for (int m : {0, 1, 4, 5}) {
    SimChip& c = *chipOf(m);
    // Nobody touches a lever that looks for its zero.
    const bool searches = c.state == SimChip::Running && c.set[Tmc::COMMUTATION_MODE] && c.set[Tmc::MAX_TORQUE] <= Drive::milliamps(Drive::WEAK);
    c.lever.hand = searches ? NAN : hands[m].wanted;
    c.contacts = hands[m].contacts;
    hands[m].degrees = c.lever.degrees;
  }
  for (; rest >= 50; rest -= 50) levers.step();
}

/// STUSB4500 on a charger with 20 V. The desk asks for 1.5 A. A new one asks for 15 V in its second profile, until the firmware
/// has written its memory and restarted the port.
struct PortController {
  uint8_t reg[256] = {}, memory[5][8] = {};
  void start() {
    static constexpr uint8_t WANTED[2][8] = {{0x00, 0x19, 0x54, 0xAF, 0xF5, 0x35, 0x5F, 0x00}, {0x00, 0x64, 0x90, 0x21, 0x43, 0x00, 0x50, 0xFB}};
    const bool ours = !memcmp(memory[3], WANTED, sizeof(WANTED));
    auto field = [&](int at, int value) { reg[at + 1] = value << 2, reg[at + 2] = value >> 6; };
    reg[0x0E] = 1, reg[0x11] = 3, reg[0x29] = 0x18;
    reg[0x70] = ours ? 2 : 3;
    field(0x89, ours ? 400 : 300);
    field(0x91, ours ? 150 : 300);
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

/// TLC59108F: a lamp is lit when its output has a brightness of its own and that is full.
struct LampDriver {
  uint8_t reg[32] = {0x11};
  uint8_t lit() const {
    uint8_t out = 0;
    for (int i = 0; i < 8; i++) out |= (!(reg[0] & 0x10) && (reg[12 + i / 4] >> 2 * (i % 4) & 3) == 2 && reg[2 + i] == 0xFF) << i;
    return out;
  }
} lampDrivers[2];

/// TCA9534A on the main board: P1 12 V are there, P3 low is a short of the lamps, P4 a computer is at DATA. The rest hangs on ground.
struct BoardPins {
  bool shorted = false, weakFive = false;
  uint8_t level() const { return 0x12 | !shorted << 3 | !weakFive << 5; }
} boardPins;

bool isDesk = true;
uint16_t lampLevel = 0;  // of LAMP_EN
uint32_t buzzerPeriod = 1, buzzerLevel = 0;

bool busHangs = false;
int vbusMv = 20000;
int pots[3] = {2048, 2048, 2048};  // of the button panel, 12 bits

struct Chip {
  std::function<uint8_t(uint8_t)> read;
  std::function<void(uint8_t, uint8_t)> write;
};

/// What answers at an address, none for an address nobody has.
Chip find(const TwoWire* bus, uint8_t address) {
  (void)bus;
  if (address == 0x20 && !panel.there) return {};
  if (address == 0x20) return {[](uint8_t at) {
                                 if (at == 0x12 || at == 0x13) pins[22] = 1;  // the word to the Pico is taken back
                                 return panel.read(at);
                               },
                               [](uint8_t at, uint8_t v) { if (at < 22) panel.reg[at] = v; }};
  if (!isDesk) return {};
  if (address == 0x28) return {[](uint8_t at) { return port.reg[at]; }, [](uint8_t at, uint8_t v) { port.write(at, v); }};
  if (address == 0x38) return {[](uint8_t at) { return at ? 0xFF : boardPins.level(); }, [](uint8_t, uint8_t) {}};
  if (address == 0x44 || address == 0x45) {
    LampDriver& d = lampDrivers[address - 0x44];
    return {[&d](uint8_t at) { return d.reg[at & 31]; }, [&d](uint8_t at, uint8_t v) { d.reg[at & 31] = v; }};
  }
  return {};
}

// ---- RS-485

std::string onWire[2];
bool fast[2];
int ofUart(const uart_inst_t* uart) { return uart == uart1; }

/// The Pico lets go of the bus: the chips have heard the whole frame.
void sendFrame(int side) {
  if (onWire[side].empty()) return;
  moveLevers(now());
  levers.send(side, (const uint8_t*)onWire[side].data(), (int)onWire[side].size(), fast[side]);
  onWire[side].clear();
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
  part(pins), part(panel), part(lampDrivers), part(hands), part(port), part(boardPins), part(busHangs), part(vbusMv), part(pots), part(radio), part(gentle);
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
  if (what == "menu" && in >> a) turnKnob(2, 1, a);
  if (what == "lights" && in >> a) turnKnob(9, 8, a);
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
  if (what == "angle" && in >> a >> b) hands[a].wanted = b / 100.;
  // Its ribbon is cut, it hears nothing more, its motor is shorted.
  else if (what == "module" && in >> a >> b) hands[a].there = chipOf(a)->there = b, levers.lineUp();
  else if (what == "ribbon" && in >> a >> b) levers.cut[a] = !b, levers.lineUp();
  else if (what == "buttons" && in >> a) panel.there = a;
  else if (what == "motor" && in >> a >> b) chipOf(a)->dead = !b;
  else if (what == "heat" && in >> a >> b) chipOf(a)->temperature = b ? Heat::STOP + 50 : 13216;
  else if (what == "contact" && in >> a >> b >> c) hands[a].contacts = (hands[a].contacts & ~(1 << b)) | c << b;
  else if (what == "panel" && in >> a >> b) panel.pressed[a / 8] = (panel.pressed[a / 8] & ~(1 << a % 8)) | b << a % 8, pins[22] = isDesk ? 0 : pins[22];
  else if (what == "gpio" && in >> a >> b) pins[a] = b;
  else if (what == "pot" && in >> a >> b) pots[a] = b;
  else if (what == "vbus" && in >> a) vbusMv = a;
  else if (what == "short" && in >> a) boardPins.shorted = a;
  else if (what == "weak-five" && in >> a) boardPins.weakFive = a;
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
    for (int m = 0; m < 8; m++) snprintf(part, sizeof(part), " %x", chipOf(m) ? chipOf(m)->lamps : 0), rest += part;
    // The game can light a lamp at any time, so 2 is dim and not dark.
    say("lamps %d %04x%s\n", !lampLevel ? 0 : lampLevel < 10000 ? 2 : 1, lampDrivers[0].lit() | lampDrivers[1].lit() << 8, rest.c_str());
  } else if (what == "force") {
    // Of the four places for a module with a motor: whether it drives, and the current it asks for in mA.
    std::string all;
    for (int m : {0, 4}) {
      SimChip& c = *chipOf(m);
      const bool on = c.state == SimChip::Running && c.set[Tmc::COMMUTATION_MODE];
      char part[24];
      snprintf(part, sizeof(part), " %d", on ? (int)(fabs(c.asked) * 1000) : -1);
      all += part;
    }
    say("force%s\n", all.c_str());
  } else if (what == "buzzer") {
    say("buzzer %u %u\n", buzzerLevel ? (unsigned)(F_CPU / 8 / buzzerPeriod) : 0u, (unsigned)(buzzerLevel * 1000 / buzzerPeriod));  // pitch, thousandths of the time it is on
  } else if (what == "screen") {
    std::string text;
    int y = -1;
    for (auto& [at, letter] : letters) {
      if (at.first != y) text += '|';
      y = at.first;
      // A screen glyph occupies one cell. The process reader expects UTF-8.
      const unsigned code = (uint8_t)letter;
      if (code >= POLISH && code < POLISH + POLISH_LETTERS) text.append(POLISH_UTF8 + 2 * (code - POLISH), 2);
      else if (letter != ' ' || text.back() != ' ') text += letter;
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
  if (pin >= 32) return;
  pins[pin] = value;
  if (!isDesk) return;
  if (pin == 14 || pin == 15) levers.run(pin - 14, value);
  if ((pin == 18 || pin == 3) && !value) sendFrame(pin == 3);
}
int digitalRead(int pin) {
  Guard g(chips);
  reads[pin]++;
  return pins[pin];
}
int analogRead(int pin) {
  Guard g(chips);
  spin(2);  // 96 cycles at 48 MHz
  if (!isDesk) return pots[pin - 26];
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

void TwoWire::beginTransmission(uint8_t a) {
  address = a;
  out.clear();
}
void TwoWire::write(uint8_t value) { out += (char)value; }
void TwoWire::write(const uint8_t* data, size_t length) { out.append((const char*)data, length); }
uint8_t TwoWire::endTransmission(bool) {
  {
    Guard g(chips);
    if (!busHangs) {
      Chip chip = find(this, address);
      if (chip.write) {
        for (size_t i = 1; i < out.size(); i++) chip.write((uint8_t)(out[0] + i - 1), (uint8_t)out[i]);
      }
      const uint8_t result = chip.write ? 0 : 2;
      spin(result ? 25 : 25 + 23 * out.size());
      return result;
    }
  }
  spin(5000);
  return 5;
}
size_t TwoWire::requestFrom(uint8_t a, size_t length) {
  {
    Guard g(chips);
    in.clear();
    Chip chip = busHangs ? Chip{} : find(this, a);
    for (size_t i = 0; chip.read && i < length; i++) in += (char)chip.read((uint8_t)(out[0] + i));
  }
  spin(25 + 23 * in.size());
  return in.size();
}
int TwoWire::read() {
  const uint8_t c = in.empty() ? 0 : in[0];
  in.erase(0, 1);
  return c;
}

// ---- Pico

namespace {
char uarts[2];
uart_hw_t uartRegisters[2] = {{{uart0}}, {{uart1}}};
}  // namespace
uart_inst_t *const uart0 = (uart_inst_t*)&uarts[0], *const uart1 = (uart_inst_t*)&uarts[1];
uart_hw_t* uart_get_hw(uart_inst_t* uart) { return &uartRegisters[ofUart(uart)]; }
void UartData::operator=(uint32_t value) {
  const uint8_t byte = value;
  uart_write_blocking(uart, &byte, 1);
}
uint uart_init(uart_inst_t* uart, uint baud) {
  uartRegisters[ofUart(uart)].dr.uart = uart;
  return uart_set_baudrate(uart, baud);
}
uint uart_set_baudrate(uart_inst_t* uart, uint baud) {
  fast[ofUart(uart)] = baud == 1000000;
  return baud;
}
void uart_write_blocking(uart_inst_t* uart, const uint8_t* data, size_t length) {
  Guard g(chips);
  onWire[ofUart(uart)].append((const char*)data, length);
}
void uart_tx_wait_blocking(uart_inst_t* uart) { spin(onWire[ofUart(uart)].size() * (fast[ofUart(uart)] ? 10 : 87)); }
bool uart_is_readable(uart_inst_t* uart) {
  Guard g(chips);
  moveLevers(now());
  const auto& wire = levers.wire[ofUart(uart)];
  return !wire.empty() && wire.front().first <= levers.us;
}
char uart_getc(uart_inst_t* uart) {
  Guard g(chips);
  auto& wire = levers.wire[ofUart(uart)];
  const uint8_t byte = wire.empty() ? 0 : wire.front().second;
  if (!wire.empty()) wire.pop_front();
  return byte;
}
void pwm_set_gpio_level(uint pin, uint16_t level) {
  Guard g(chips);
  if (pin == 7) lampLevel = level;
  if (pin == 0) buzzerLevel = level;
}
void pwm_set_wrap(uint slice, uint16_t wrap) {
  Guard g(chips);
  if (slice == 0) buzzerPeriod = wrap + 1;
}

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
uint8_t WiFiClient::connected() {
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
  isDesk = !getenv("VIRTUAL_PANEL");
  // The first module on the left has the drive lever and the direction buttons, the first on the right the brake lever and the start buttons.
  for (int m : {0, 4}) hands[m].there = isDesk;
  hands[4].wanted = hands[4].degrees = -44.3;  // released
  port.start();
  for (int& pin : pins) pin = 1;

  if (getenv("VIRTUAL_RESTART")) {
    unsetenv("VIRTUAL_RESTART");
    world(false);
  }
  for (int m : {0, 1, 4, 5}) {
    SimChip& c = *chipOf(m);
    c.there = hands[m].there, c.lever.degrees = hands[m].degrees, c.lever.exact = true;
    c.alignTime = 50000;            // instead of a second, for the sake of a quick test
    c.lever.index = m < 4 ? 10 : -35;  // near the place where the lever usually starts
  }

  std::thread(control).detach();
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
