#include "inputs.h"
#include <Arduino.h>
#include <Joystick.h>
#include <Wire.h>
#include <atomic>
#include <initializer_list>
#include <pico/mutex.h>
#include "haptic_image.h"

namespace {

constexpr uint32_t TICK_US = 1000;
constexpr uint32_t REPORT_MS = 8;  // 125 Hz
constexpr int MAX_STEP_MS = 50;  // longest time a new sample of a lever stands for
constexpr uint32_t LONG_PRESS_MS = 700;
constexpr uint32_t RETRY_MS = 1000, LOST_ORDER_MS = 50;
constexpr uint32_t GRACE_MS = 100;  // a sensor may miss some readings, for example while the settings are saved
constexpr uint32_t LAMP_TEST_MS = 120000;  // long enough to measure, then the game has its lamps back

constexpr uint8_t AS5600 = 0x36, AS_STATUS = 0x0B /* the raw angle follows */, AS_AGC = 0x1A, AS_MAGNET = 0x20;
constexpr uint8_t MCP23017 = 0x20, MCP_IODIRA = 0x00, MCP_IODIRB = 0x01, MCP_GPPUA = 0x0C, MCP_GPIOA = 0x12, MCP_OLATA = 0x14, MCP_OLATB = 0x15;
constexpr uint8_t MAIN_BOARD = 0x27;  // expander with the button lamps and four buttons

// USB-C controller, register names from ST's github.com/usb-c/STUSB4500
constexpr uint8_t POWER_PINS = 0x38, PINS_OUTPUT = 0x01, PINS_INPUTS = 0x03;  // TCA9534A beside it
constexpr uint8_t STUSB4500 = 0x28, PD_STATUS = 0x0E, PD_RESET = 0x23, PD_POLICY = 0x29, PD_BUFFER = 0x53, PD_PROFILES = 0x70, PD_SECOND = 0x89, PD_REQUEST = 0x91, PD_PASSWORD = 0x95, PD_CTRL0 = 0x96, PD_CTRL1 = 0x97;
constexpr uint8_t PD_ON = 0xC0, PD_GO = 0x10;  // PD_CTRL0: memory powered and out of reset, run the command in PD_CTRL1
constexpr uint8_t PD_FIRST_SECTOR = 3, PD_SECTORS = 2;

Config config;
InputState shared = {};
Health healthNow, sharedHealth;  // of core 1, and its copy under the lock
std::atomic<bool> scanWanted{false};
auto_init_mutex(lock);
Inputs::KnobEvent knobEvents[16];  // in their order, under the lock
int knobEventCount = 0;
uint64_t litButtons = 0;  // under the lock
std::atomic<int> testCount{0};  // below 0: only the lamp of button -1 - testCount
std::atomic<uint32_t> testMs{0};
std::atomic<int> knobPositions{8};
std::atomic<bool> driven{true};
std::atomic<uint8_t> hapticOrders[LEVERS];

void turnKnobs();

bool readRegs(TwoWire& bus, uint8_t addr, uint8_t reg, uint8_t* out, int n) {
  turnKnobs();
  bus.beginTransmission(addr);
  bus.write(reg);
  if (bus.endTransmission(false) != 0) return false;
  if (bus.requestFrom(addr, (size_t)n) != (size_t)n) return false;
  for (int i = 0; i < n; i++) out[i] = bus.read();
  return true;
}

bool timedOut = false;  // the last write hung, so nobody knows what the chip did

bool writeReg(TwoWire& bus, uint8_t addr, uint8_t reg, uint8_t value) {
  turnKnobs();
  bus.beginTransmission(addr);
  bus.write(reg);
  bus.write(value);
  const uint8_t result = bus.endTransmission();
  timedOut = result == 5;
  return result == 0;
}

bool writeRegs(TwoWire& bus, uint8_t addr, uint8_t reg, const uint8_t* data, int n) {
  turnKnobs();
  bus.beginTransmission(addr);
  bus.write(reg);
  bus.write(data, n);
  return bus.endTransmission() == 0;
}

int readPot(int pin) {
  uint32_t sum = 0;
  for (int i = 0; i < 16; i++) sum += analogRead(pin);
  return sum >> 2;  // 16 x 12 bits to 14 bits
}

struct LeverInput {
  LeverFilter filter;
  LeverStatus status = LeverStatus::Off;
  uint8_t agc = 0;
  uint32_t checkedMs = 0, sampledMs = 0;
  Source source = Source::Off;
  LeverWatch watch;
  HapticGuard guard;
  HapticGuard::Motor motor = HapticGuard::Motor::Off;
  bool moving = false;  // the full check drives it from stop to stop
  int seen = 0;         // the last reading of the sensor
  uint32_t restMs = 0;  // since when it stands still
  int restAt = 0;

  void update(const LeverConfig& cfg, uint32_t now, TwoWire& bus) {
    if (read(cfg, now, bus)) sampledMs = now;
    else if (now - sampledMs > RETRY_MS) filter.lose(cfg);
  }

  /// The module of this lever does not answer.
  void missing(const LeverConfig& cfg, uint32_t now) {
    source = cfg.source;
    status = LeverStatus::NoSensor;
    if (now - sampledMs > RETRY_MS) filter.lose(cfg);
  }

  /// Keeps the last position without a sample.
  bool read(const LeverConfig& cfg, uint32_t now, TwoWire& bus) {
    if (cfg.source == Source::Off) return false;
    source = cfg.source;
    int sample;
    if (isPot(cfg.source)) {
      sample = readPot(26 + (int)cfg.source - (int)Source::PotGp26);
      status = LeverStatus::Ok;
    } else {
      const bool check = now - checkedMs >= RETRY_MS;
      if (status != LeverStatus::Ok && status != LeverStatus::NotCalibrated && !check) return false;
      uint8_t b[3];  // with the magnet in every reading: without it the angle means nothing
      const bool answers = readRegs(bus, AS5600, AS_STATUS, b, 3);
      if (answers) watch.magnet = b[0];
      else watch.lost++;
      if (!answers || !(b[0] & AS_MAGNET)) {
        if (now - sampledMs < GRACE_MS) return false;
        status = answers ? LeverStatus::NoMagnet : LeverStatus::NoSensor;
        checkedMs = now;
        return false;
      }
      if (check) {
        checkedMs = now;
        readRegs(bus, AS5600, AS_AGC, &agc, 1);
      }
      sample = ((b[1] & 0x0F) << 8) | b[2];
      status = LeverStatus::Ok;
    }
    if (!cfg.calibrated()) status = LeverStatus::NotCalibrated;
    seen = sample;
    if (abs(rawDelta(cfg.source, restAt, sample)) > rawRange(cfg.source) / 360) restAt = sample, restMs = now;
    // What the check does is no order of the driver: no power until the lever was at neutral again, a brake stays as it was.
    if (moving) filter.lose(cfg);
    else filter.update(cfg, guard.apply(cfg, sample, motor), constrain((int)(now - sampledMs), 1, MAX_STEP_MS));
    watch.add(cfg.source, sample, now);
    return true;
  }
};

struct ButtonModule {
  bool online = false;
  uint32_t triedMs = 0;
  uint16_t pressed = 0;

  void update(uint8_t addr, uint32_t now) {
    // Repeated once a second, so an expander that lost its power for a moment recovers.
    if (now - triedMs >= RETRY_MS) {
      triedMs = now;
      Wire.beginTransmission(addr);  // all pins are inputs after reset, add the pull-ups
      Wire.write(MCP_GPPUA);
      Wire.write(0xFF);
      Wire.write(0xFF);
      online = Wire.endTransmission() == 0;
    }
    if (!online) return;
    uint8_t b[2];
    online = readRegs(Wire, addr, MCP_GPIOA, b, 2);
    // A lost module counts as released, so no horn or door button stays pressed.
    pressed = online ? (uint16_t)~(b[0] | (b[1] << 8)) : 0;
  }
};

/// Expander on the main board of the desk: GPA0 to GPA3 are buttons, all other pins are lamps.
struct MainBoard {
  bool online = false;
  uint32_t writtenMs = 0;
  uint16_t lamps = 0;
  uint8_t pressed = 0, misses = 0, turn = 0;

  void update(uint16_t wanted, uint32_t now) {
    // Repeated like above.
    const bool due = !writtenMs || now - writtenMs >= RETRY_MS;
    if (!online && !due) return;
    bool ok = true;
    if (due || wanted != lamps) {
      writtenMs = now;
      ok = writeReg(Wire, MAIN_BOARD, MCP_OLATA, wanted) && writeReg(Wire, MAIN_BOARD, MCP_OLATB, wanted >> 8) && writeReg(Wire, MAIN_BOARD, MCP_IODIRA, 0x0F) &&
           writeReg(Wire, MAIN_BOARD, MCP_IODIRB, 0) && writeReg(Wire, MAIN_BOARD, MCP_GPPUA, 0x0F);
      if (ok) {
        lamps = wanted;
        online = true;
      }
    }
    // Every fourth pass is enough for the debounce and leaves the ribbon to the levers.
    uint8_t a;
    if (ok && ++turn % 4 == 0) {
      ok = readRegs(Wire, MAIN_BOARD, MCP_GPIOA, &a, 1);
      if (ok) {
        pressed = ~a;
        misses = 0;
      }
    }
    if (!ok && ++misses > 5) {  // a lost expander counts as released, a single error does not
      online = false;
      pressed = misses = 0;
    }
  }
};

/// Run a command of the STUSB4500 memory. It clears the bit when it is done.
bool pdCommand(uint8_t command, uint8_t sector = 0) {
  if (!writeReg(Wire, STUSB4500, PD_CTRL1, command) || !writeReg(Wire, STUSB4500, PD_CTRL0, PD_ON | PD_GO | sector)) return false;
  for (const uint32_t start = millis(); millis() - start < 1000;) {
    uint8_t state;
    if (readRegs(Wire, STUSB4500, PD_CTRL0, &state, 1) && !(state & PD_GO)) return true;
    delay(1);
  }
  return false;
}

bool pdOpen() { return writeReg(Wire, STUSB4500, PD_PASSWORD, 0x47) && writeReg(Wire, STUSB4500, PD_CTRL0, 0) && writeReg(Wire, STUSB4500, PD_CTRL0, PD_ON); }
bool pdClose() { return writeReg(Wire, STUSB4500, PD_CTRL0, 0x40) && writeReg(Wire, STUSB4500, PD_PASSWORD, 0); }

/// Whether the memory could be read, and in `same` whether it holds our settings.
bool pdCheck(bool& same) {
  uint8_t data[PD_SECTORS][8];
  bool ok = pdOpen();
  for (int i = 0; ok && i < PD_SECTORS; i++) ok = pdCommand(0x00, PD_FIRST_SECTOR + i) && readRegs(Wire, STUSB4500, PD_BUFFER, data[i], 8);
  same = ok && !memcmp(data, PD_MEMORY, sizeof(data));
  return pdClose() && ok;
}

/// ST's sequence: choose the sectors, soft program, erase, then load and program each one.
bool pdWrite() {
  bool ok = writeReg(Wire, STUSB4500, PD_PASSWORD, 0x47) && writeReg(Wire, STUSB4500, PD_BUFFER, 0) && pdOpen() && pdCommand(((1 << PD_SECTORS) - 1) << PD_FIRST_SECTOR << 3 | 0x02) && pdCommand(0x07) && pdCommand(0x05);
  for (int i = 0; ok && i < PD_SECTORS; i++) {
    Wire.beginTransmission(STUSB4500);
    Wire.write(PD_BUFFER);
    Wire.write(PD_MEMORY[i], 8);
    ok = Wire.endTransmission() == 0 && pdCommand(0x01) && pdCommand(0x06, PD_FIRST_SECTOR + i);
  }
  return pdClose() && ok;
}

/// Once in the life of a power board: make it ask for 20 V and 3 A, then start its USB-C side again with the new values.
/// The charger switches off for a moment, so a desk without another supply restarts here.
void setUpPort() {
  bool same = false, answers = false;
  for (int i = 0; i < 5 && !(answers = pdCheck(same)); i++) delay(100);
  if (!answers || same) return;
  for (int i = 0; i < 2 && !same; i++) {
    if (!pdWrite() || !pdCheck(same)) same = false;
  }
  if (!same) return;  // PortRegisters::isSetUp keeps the lamps dark
  writeReg(Wire, STUSB4500, PD_RESET, 1);
  delay(30);
  writeReg(Wire, STUSB4500, PD_RESET, 0);
}

/// The STUSB4500 takes only less than 0.35 V as low. At the usual 4 mA a pin promises 0.36 V against the pull-ups of the desk.
void strongPins(uint8_t sda, uint8_t scl) {
  for (uint8_t pin : {sda, scl}) gpio_set_drive_strength(pin, GPIO_DRIVE_STRENGTH_12MA);
}

TwoWire& ribbon(int module) { return module < MODULES_PER_SIDE ? Wire : Wire1; }

/// GPA0 to GPA5 have the contacts. GPA7 may only be an output, and GPA6 is free: neither may float.
bool setPorts(TwoWire& bus, uint8_t addr) {
  return writeReg(bus, addr, MCP_IODIRB, 0) && writeReg(bus, addr, MCP_IODIRA, 0x7F) && writeReg(bus, addr, MCP_GPPUA, 0x40);
}

/// Expander in a lever module: contacts on port A, lamps and the switch of the angle sensor on port B.
struct LeverModule {
  static uint32_t repeatedMs;  // when the last of all modules did

  bool online = false;
  bool gone = true;   // it did not answer, so its sensor cannot be on the bus
  bool hung = false;  // the bus did not work: its sensor may still be on it
  uint32_t triedMs = 0, writtenMs = 0;
  uint8_t pressed = 0, outputs = 0;

  void write(int module, uint8_t wanted, uint32_t now) {
    TwoWire& bus = ribbon(module);
    const uint8_t addr = MCP23017 + module % MODULES_PER_SIDE;
    if (!online) {
      if ((gone || hung) && triedMs && now - triedMs < RETRY_MS) return;
      triedMs = now;
      online = writeReg(bus, addr, MCP_OLATB, 0) && setPorts(bus, addr);
      hung = !online && timedOut;
      gone = !online && !hung;
      outputs = 0;
      writtenMs = now;
      if (!online) pressed = 0;  // a lost module counts as released
    }
    // A module that lost its power for a moment still answers, but its outputs are off: repeat them.
    const bool repeat = now - writtenMs >= RETRY_MS && now - repeatedMs >= REPEAT_GAP_MS;
    if (repeat) repeatedMs = now;
    if (online && (repeat || wanted != outputs)) {
      online = writeReg(bus, addr, MCP_OLATB, wanted) && (!repeat || setPorts(bus, addr));
      outputs = wanted;
      if (repeat) writtenMs = now;
    }
  }

  void read(int module) {
    uint8_t a;
    online = online && readRegs(ribbon(module), MCP23017 + module % MODULES_PER_SIDE, MCP_GPIOA, &a, 1);
    if (online) pressed = ~a;
  }
};

uint32_t LeverModule::repeatedMs = 0;

LeverInput levers[LEVERS];
ButtonModule buttonModule;
MainBoard mainBoard;
LeverModule modules[MODULES];
uint8_t foundModules = 0;
bool onMainBoard = false;
bool lightsKnown = false;  // nobody turned the headlight knob yet: a restart must not switch the lights off
PortRegisters portRegisters;
Settled lampSupply;
bool dataSocketEmpty = false;  // only a power board that answers can say so
uint8_t boardPins = 0;         // of the power board, 0 when it does not answer
HapticDesk haptics;
uint8_t motorsInUse = 0;       // bit per module with a haptic board, or whose lever needs one
Encoder menuKnob, lightKnob;
Debounce buttons, pushes;
uint32_t lastTickUs = 0;
int lightPosition = 0, menuClicks = 0, lightClicks = 0;
bool knobsReady = false;  // their pins are set up
int modulesInUse = 0;
uint32_t pushedMs = 0;
bool longSent = false;

uint64_t readButtons(uint32_t now) {
  if (config.layout == Layout::Panel) {
    uint32_t mask = 0;
    for (unsigned i = 0; i < sizeof(PanelPins::BUTTONS); i++) {
      if (!digitalRead(PanelPins::BUTTONS[i])) mask |= 1u << i;
    }
    buttonModule.update(MCP23017, now);
    return mask | (moduleInputs(buttonModule.pressed) << 16);
  }
  uint64_t mask = 0;
  for (unsigned i = 0; i < sizeof(PlatformPins::BUTTONS); i++) {
    if (!digitalRead(PlatformPins::BUTTONS[i])) mask |= 1ull << DESK_BUTTONS[i];
  }
  mask |= panelButtons(mainBoard.pressed);
  for (int m = 0; m < MODULES; m++) mask |= moduleButtons(modules[m].pressed, m, config.direction == fromModule(m));
  return mask;
}

/// Counts the clicks of both knobs. Called before every transfer on a ribbon, because a whole pass on a slow one takes longer
/// than a step of a quick turn.
void turnKnobs() {
  if (!knobsReady) return;
  menuClicks += menuKnob.update(digitalRead(PlatformPins::MENU_A), digitalRead(PlatformPins::MENU_B));
  lightClicks += lightKnob.update(digitalRead(PlatformPins::LIGHT_A), digitalRead(PlatformPins::LIGHT_B));
}

/// Clock of the ribbon of a module.
void setRibbon(int module, uint32_t hz) {
  static uint32_t clocks[2] = {};
  uint32_t& now = clocks[module / MODULES_PER_SIDE];
  if (hz != now) ribbon(module).setClock(now = hz);
}

/// Lever modules and their sensors. Every sensor has the same address, so the levers on one ribbon take
/// turns, and a sensor is only connected after the others are off.
void updateModules(const LeverConfig* cfg, uint64_t lit, uint32_t now) {
  static int turn = 0;
  turn++;
  uint8_t used = foundModules;
  for (int i = 0; i < LEVERS; i++) {
    if (isModule(cfg[i].source)) used |= 1u << moduleOf(cfg[i].source);
  }
  modulesInUse = __builtin_popcount(used);
  for (int side = 0; side < MODULES; side += MODULES_PER_SIDE) {
    const uint8_t counted = used >> side & ((1 << MODULES_PER_SIDE) - 1);
    setRibbon(side, busHz(__builtin_popcount(counted), motorsInUse >> side & ((1 << MODULES_PER_SIDE) - 1)));
    // A lever without its module does not take the turns of the others.
    int here[MODULES_PER_SIDE], n = 0;
    for (int i = 0; i < LEVERS; i++) {
      if (!isModule(cfg[i].source)) continue;
      const int m = moduleOf(cfg[i].source);
      if (m / MODULES_PER_SIDE == side / MODULES_PER_SIDE && !modules[m].gone) here[n++] = i;
    }
    const int chosen = n ? here[turn % n] : -1, on = n ? moduleOf(cfg[chosen].source) : -1;
    auto outputs = [&](int m) { return moduleOutputs(lit, m, config.direction == fromModule(m), m == on); };
    bool busFree = true;
    for (int m = side; m < side + MODULES_PER_SIDE; m++) {
      if (!(used & 1u << m) || m == on) continue;
      modules[m].write(m, outputs(m), now);
      busFree = busFree && (modules[m].online || modules[m].gone);
    }
    if (on >= 0 && busFree) {
      modules[on].write(on, outputs(on), now);
      if (modules[on].online) levers[chosen].update(cfg[chosen], now, ribbon(on));
    }
  }
  for (int i = 0; i < LEVERS; i++) {
    // On a ribbon that hangs nobody asks the sensor any more.
    const bool worked = levers[i].status == LeverStatus::Ok || levers[i].status == LeverStatus::NotCalibrated;
    const bool unasked = worked && now - levers[i].sampledMs > RETRY_MS;
    if (isModule(cfg[i].source) && (modules[moduleOf(cfg[i].source)].gone || unasked)) levers[i].missing(cfg[i], now);
  }
  // One module per pass is enough for the contacts and keeps the ribbons free for the levers.
  static int next = 0;
  for (int n = 0; used && n < MODULES; n++) {
    next = (next + 1) % MODULES;
    if (!(used & 1u << next)) continue;
    modules[next].read(next);
    break;
  }
}

enum Push : uint8_t { LIGHT = 1, MENU = 2 };

uint8_t readPushes() { return (digitalRead(PlatformPins::LIGHT_SW) ? 0 : LIGHT) | (digitalRead(PlatformPins::MENU_SW) ? 0 : MENU); }

void deskPins() {
  pinMode(PlatformPins::LAMP_SUPPLY, OUTPUT);
  digitalWrite(PlatformPins::LAMP_SUPPLY, LOW);
  for (uint8_t pin : PlatformPins::BUTTONS) pinMode(pin, INPUT_PULLUP);
  for (uint8_t pin : {PlatformPins::MENU_A, PlatformPins::MENU_B, PlatformPins::MENU_SW, PlatformPins::LIGHT_A, PlatformPins::LIGHT_B, PlatformPins::LIGHT_SW}) {
    pinMode(pin, INPUT_PULLUP);
  }
  knobsReady = true;
}

/// One click of the headlight knob is one setting, a push switches the lights off.
void readLightKnob(bool pushed) {
  const int positions = knobPositions;
  const int click = lightClicks;
  lightClicks = 0;
  if (click || pushed) lightsKnown = true;
  lightPosition = pushed ? 0 : constrain(lightPosition + click, 0, positions - 1);
}

void addKnobEvent(Inputs::KnobEvent event) {
  event.ms = millis();
  mutex_enter_blocking(&lock);
  Inputs::KnobEvent* last = knobEventCount ? &knobEvents[knobEventCount - 1] : nullptr;
  if (event.steps && last && !last->press) last->steps += event.steps;
  else if (knobEventCount < 16) knobEvents[knobEventCount++] = event;
  mutex_exit(&lock);
}

void readMenuKnob(bool pushed, uint32_t ms) {
  if (menuClicks) addKnobEvent({menuClicks, Inputs::NONE});
  menuClicks = 0;
  if (pushed) {
    if (!pushedMs) pushedMs = ms;
    if (!longSent && ms - pushedMs >= LONG_PRESS_MS) {
      addKnobEvent({0, Inputs::LONG});
      longSent = true;
    }
  } else {
    if (pushedMs && !longSent) addKnobEvent({0, Inputs::SHORT});
    pushedMs = 0;
    longSent = false;
  }
}

/// Registers of the USB-C controller. A silent chip means no current.
void readController() {
  static int turn = 0;
  turn = (turn + 1) % PORT_TURNS;
  bool ok = true;
  switch (PORT_ROUND[turn]) {
    case PortRead::Status: ok = readRegs(Wire, STUSB4500, PD_STATUS, portRegisters.status, 4); break;
    case PortRead::Policy: ok = readRegs(Wire, STUSB4500, PD_POLICY, &portRegisters.policy, 1); break;
    case PortRead::Request: ok = readRegs(Wire, STUSB4500, PD_REQUEST, portRegisters.request, 4); break;
    case PortRead::Profiles: ok = readRegs(Wire, STUSB4500, PD_PROFILES, &portRegisters.profiles, 1); break;
    case PortRead::Second: ok = readRegs(Wire, STUSB4500, PD_SECOND, portRegisters.second, 4); break;
    case PortRead::Board: {
      static int misses = 0;
      uint8_t pins;
      const bool answers = readRegs(Wire, POWER_PINS, 0x00, &pins, 1);
      misses = answers ? 0 : misses + 1;
      // One disturbed transfer must not take the notches away for a second.
      if (answers) boardPins = pins;
      else if (misses > 2) boardPins = 0;
      dataSocketEmpty = answers && !(boardPins & BOARD_COMPUTER);
      break;
    }
    case PortRead::None: break;
  }
  if (!ok) portRegisters = {};
}

/// Switches the lamps. They are on only while the controller and the measured voltage agree. Below 20 V the power board
/// makes no 12 V, whatever this pin says.
int readPort(uint32_t now) {
  readController();
  const int vbus = vbusFromPin(readPot(PlatformPins::VBUS_SENSE) * 3300 / 16383);
  if (vbus > MAX_VBUS_MV) lampSupply.drop(now);
  digitalWrite(PlatformPins::LAMP_SUPPLY, lampSupply.update(fullPower(portRegisters, vbus), now));
  return vbus;
}

/// Registers of a haptic board, all within one call.
struct HapticPort {
  int module;
  uint8_t address() const { return HapticBus::ADDRESS + module % MODULES_PER_SIDE; }
  bool write(uint8_t reg, const void* data, int n) { return writeRegs(ribbon(module), address(), reg, (const uint8_t*)data, n); }
  bool read(uint8_t reg, void* data, int n) { return readRegs(ribbon(module), address(), reg, (uint8_t*)data, n); }
};

/// The two outputs for haptic levers. Written again every second, as the chip forgets them with its supply.
void switchLevers(uint8_t wanted, uint32_t now) {
  static uint8_t written = 0xFF;
  static uint32_t writtenMs = 0;
  static bool ok = false;
  // A new order goes out at once, a lost one soon, but a silent board must not take the time of the levers.
  if (wanted == written && now - writtenMs < (ok ? RETRY_MS : LOST_ORDER_MS)) return;
  written = wanted, writtenMs = now;
  ok = writeReg(Wire, POWER_PINS, PINS_OUTPUT, wanted) && writeReg(Wire, POWER_PINS, PINS_INPUTS, (uint8_t)~BOARD_LEVERS);
}

/// The motors of the levers: their 20 V, and one transfer in a round, so that the angles do not wait for them.
void updateHaptics(const LeverConfig* cfg, uint32_t now) {
  HapticWorld w;
  w.now = now;
  w.charger = lampSupply.on;
  w.allowed20V = boardPins & BOARD_20V;
  w.outputs = boardPins >> BOARD_OUTPUTS & 3;
  int leverOf[MODULES];
  uint8_t withFeel = 0;
  for (int& l : leverOf) l = -1;
  for (int i = 0; i < LEVERS; i++) {
    if (!isModule(cfg[i].source)) continue;
    leverOf[moduleOf(cfg[i].source)] = i;
    if (cfg[i].haptic()) withFeel |= 1u << moduleOf(cfg[i].source);
  }
  for (int i = 0; i < LEVERS; i++) {
    const auto order = (Inputs::HapticOrder)hapticOrders[i].exchange(0);
    if (order == Inputs::HapticOrder::None || !cfg[i].haptic()) continue;
    const int m = moduleOf(cfg[i].source);
    if (order == Inputs::HapticOrder::Again) haptics.again(m);
    if (order == Inputs::HapticOrder::Setup) haptics.modules[m].setup(now);
    if (order == Inputs::HapticOrder::Update) haptics.modules[m].update(hapticImage().data, hapticImage().size);
  }
  switchLevers(haptics.power(w, withFeel), now);

  static int next = 0;
  bool used = false;
  for (int n = 0; n < MODULES; n++) {
    const int m = (next + n) % MODULES, l = leverOf[m];
    HapticModule& module = haptics.modules[m];
    if (!(foundModules >> m & 1) && l < 0) continue;
    const bool works = l >= 0 && (levers[l].status == LeverStatus::Ok || levers[l].status == LeverStatus::NotCalibrated);
    // A lever that somebody moves is in use, whatever the game says.
    w.game = driven;
    w.driven = driven || (!module.moves(now) && l >= 0 && now - levers[l].restMs < 3000);
    HapticPort port{m};
    if (module.known || (l >= 0 && cfg[l].haptic())) motorsInUse |= 1u << m;
    else motorsInUse &= ~(1u << m);
    // Also the first question, when nobody knows yet that there is one. updateModules sets the clock back.
    if (!used && modules[m].online && module.asks(now)) setRibbon(m, busHz(1, true));
    if (!modules[m].online) module.lost(now);
    else if (!used && module.turn(port, w, works ? cfg[l].haptic() : nullptr, haptics.powered(m))) used = true, next = (m + 1) % MODULES;
    if (works && cfg[l].haptic() && cfg[l].calibrated()) module.compare(HapticGuard::angle(cfg[l], levers[l].seen), now);
    module.look(w, haptics.powered(m), haptics.isCrossed(), l >= 0 && cfg[l].haptic());
    if (l < 0) continue;
    levers[l].motor = haptics.motor(m, now);
    levers[l].moving = module.settingUp(now);
  }
}

/// One address of each bus in every round, so the levers do not wait for it.
void scanStep() {
  static BusScan found[2];
  static int address = 0;
  if (!address) {
    if (!scanWanted.exchange(false)) return;
    found[0] = found[1] = {};
    address = BusScan::FIRST;
  }
  static constexpr uint8_t LINES[][2] = {{SDA0, SCL0}, {PlatformPins::SDA1, PlatformPins::SCL1}};
  for (int side = 0; side < (config.layout == Layout::Platform ? 2 : 1); side++) {
    TwoWire& bus = side ? Wire1 : Wire;
    // Between two transfers both lines are high. A line that a chip or a solder bridge holds low looks like an answer.
    const bool sda = digitalRead(LINES[side][0]), scl = digitalRead(LINES[side][1]);
    found[side].sdaLow |= !sda;
    found[side].sclLow |= !scl;
    if (!sda || !scl) continue;
    turnKnobs();
    bus.beginTransmission(address);
    if (bus.endTransmission() == 0) found[side].set(address);
  }
  if (++address <= BusScan::LAST) return;
  address = 0;
  healthNow.bus[0] = found[0];
  healthNow.bus[1] = found[1];
  healthNow.scanned = true;
}

/// The contacts of the knobs that are closed now, as KnobPin bits.
uint8_t knobContacts() {
  static constexpr uint8_t PINS[] = {PlatformPins::MENU_A, PlatformPins::MENU_B, PlatformPins::MENU_SW, PlatformPins::LIGHT_A, PlatformPins::LIGHT_B, PlatformPins::LIGHT_SW};
  uint8_t closed = 0;
  for (int i = 0; i < 6; i++) closed |= !digitalRead(PINS[i]) << i;
  return closed;
}

void report(const InputState& s) {
  const size_t n = strlen(s.frame);
  // A PC that stopped reading must not stall the controls.
  if (Serial && Serial.availableForWrite() >= (int)n) Serial.write(s.frame, n);

  if (!config.gamepad) return;
  static int axes[AXES];
  static uint64_t mask;
  if (!memcmp(axes, s.axes, sizeof(axes)) && mask == s.buttons) return;
  memcpy(axes, s.axes, sizeof(axes));
  mask = s.buttons;
  // A gamepad has six axes: five levers and the headlight knob, and 32 buttons.
  auto full = [](int v) { return v == NO_AXIS ? 0 : v * 4 - 32767 < 32767 ? v * 4 - 32767 : 32767; };
  Joystick.X(full(axes[0]));
  Joystick.Y(full(axes[1]));
  Joystick.Z(full(axes[2]));
  Joystick.Zrotate(full(axes[3]));
  Joystick.sliderLeft(full(axes[4]));
  Joystick.sliderRight(full(axes[KNOB_AXIS]));
  for (int i = 0; i < 32; i++) Joystick.setButton(i, mask >> i & 1);
  Joystick.send_now();
}

}  // namespace

bool Inputs::findDesk() {
  Wire.setSDA(SDA0);
  Wire.setSCL(SCL0);
  Wire.setClock(busHz(MODULES_PER_SIDE, false));  // until the modules are counted
  Wire.setTimeout(5, true);  // true frees a bus that a chip holds low, for example after a restart
  Wire.begin();
  strongPins(SDA0, SCL0);
  for (int i = 0; i < 10; i++) {
    uint8_t a;
    if (readRegs(Wire, MAIN_BOARD, MCP_GPIOA, &a, 1)) return onMainBoard = true;
    delay(5);
  }
  return false;
}

uint8_t Inputs::scanModules() {
  delay(20);  // the angle sensors get their power together with the Pico
  Wire1.setSDA(PlatformPins::SDA1);
  Wire1.setSCL(PlatformPins::SCL1);
  Wire1.setClock(busHz(MODULES_PER_SIDE, false));
  Wire1.setTimeout(5, true);
  Wire1.begin();
  strongPins(PlatformPins::SDA1, PlatformPins::SCL1);
  uint8_t sensors = 0;
  // Also switches every sensor off: after a restart of the Pico alone one may still be connected.
  for (int m = 0; m < MODULES; m++) {
    modules[m].write(m, 0, millis());
    modules[m].triedMs = 0;
  }
  for (int m = 0; m < MODULES; m++) {
    if (!modules[m].online) continue;
    foundModules |= 1u << m;
    uint8_t status;
    modules[m].write(m, moduleOutputs(0, m, false, true), millis());
    if (readRegs(ribbon(m), AS5600, AS_STATUS, &status, 1)) sensors |= 1u << m;
    modules[m].write(m, 0, millis());
  }
  healthNow.sensors = sensors;
  return sensors;
}

void Inputs::begin(const Config& cfg) {
  config = cfg;
  for (int& axis : shared.axes) axis = NO_AXIS;

  analogReadResolution(12);
  if (cfg.layout == Layout::Panel) {
    Wire.setClock(busHz(1, false));
    for (uint8_t pin : PanelPins::BUTTONS) pinMode(pin, INPUT_PULLUP);
    pinMode(PanelPins::CALIBRATE, INPUT_PULLUP);
  } else {
    deskPins();
    setUpPort();
  }

  if (cfg.gamepad) {
    Joystick.begin();
    Joystick.use16bit();
    Joystick.useManualSend(true);
  }
}

void Inputs::loop() {
  if (micros() - lastTickUs < TICK_US) return;
  lastTickUs = micros();
  const uint32_t now = millis();
  static uint32_t lastMs = 0;
  const int passed = constrain((int)(now - lastMs), 1, MAX_STEP_MS);
  lastMs = now;
  struct Stopwatch {
    ~Stopwatch() { healthNow.loop.add(micros() - lastTickUs, millis()); }
  } stopwatch;

  LeverConfig cfg[LEVERS];
  mutex_enter_blocking(&lock);
  for (int i = 0; i < LEVERS; i++) cfg[i] = config.levers[i];
  uint64_t wanted = litButtons;
  mutex_exit(&lock);

  int port = 0;
  if (config.layout == Layout::Platform) {
    if (testCount && now - testMs > LAMP_TEST_MS) testCount = 0;
    const int test = testCount;
    if (test > 0) wanted = testLamps(min(test, MAX_LAMPS), foundModules, isModule(config.direction) ? moduleOf(config.direction) : -1);
    if (test < 0) wanted = 1ull << (-1 - test);
    healthNow.lamp = test < 0 ? -1 - test : -1;
    const uint64_t lit = lampSupply.on ? limitLamps(wanted) : 0;
    mainBoard.update(lampOutputs(lit), now);
    updateModules(cfg, lit, now);
    port = readPort(now);
    updateHaptics(cfg, now);
    turnKnobs();
    const uint8_t pushed = pushes.update(readPushes(), passed);
    readMenuKnob(pushed & MENU, now);
    readLightKnob(pushed & LIGHT);
    healthNow.knobs.update(knobContacts(), now);
  }
  for (int i = 0; i < LEVERS; i++) {
    if (!isModule(cfg[i].source)) levers[i].update(cfg[i], now, Wire);
  }
  uint64_t mask = buttons.update(readButtons(now), passed, modulesInUse);
  healthNow.buttons.update(mask, now);
  scanStep();
  if (config.layout == Layout::Platform) {
    for (int i = 0; i < LEVERS; i++) {
      if (levers[i].filter.emergency && cfg[i].source != Source::Off) mask |= 1ull << EMERGENCY;
    }
  }

  // A button goes out at once, everything else at 125 Hz.
  static uint64_t reported = 0;
  static Rhythm reports(REPORT_MS);
  if (!reports.due(now) && mask == reported) return;
  reported = mask;

  InputState s = {};
  for (int i = 0; i < LEVERS; i++) {
    s.axes[i] = cfg[i].source != Source::Off && cfg[i].calibrated() && levers[i].filter.known ? levers[i].filter.out : NO_AXIS;
    // What the sensor sees, also while a motor that does not work lets another place count: calibration stores it.
    s.raw[i] = cfg[i].haptic() ? levers[i].seen : levers[i].filter.raw(levers[i].source);
    s.status[i] = levers[i].status;
    s.agc[i] = levers[i].agc;
    if (isModule(cfg[i].source)) s.haptic[i] = haptics.modules[moduleOf(cfg[i].source)].view;
  }
  const bool desk = config.layout == Layout::Platform;
  s.axes[KNOB_AXIS] = desk && lightsKnown ? knobValue(lightPosition, knobPositions) : NO_AXIS;
  s.lights = lightPosition;
  s.buttons = mask;
  s.expander = desk ? mainBoard.online : buttonModule.online;
  s.modules = foundModules;
  for (int m = 0; m < MODULES; m++) s.hapticBoards |= haptics.modules[m].known << m;
  s.desk = onMainBoard;
  s.portMv = port;
  s.lampSupply = lampSupply.on;
  s.dataSocketEmpty = dataSocketEmpty;
  s.powerBoard = portRegisters.isSetUp();
  for (int i = 0; i < LEVERS; i++) healthNow.levers[i] = levers[i].watch;
  healthNow.port = portRegisters;
  formatFrame(s.frame, sizeof(s.frame), s.axes, desk ? AXES : PANEL_LEVERS, s.buttons);

  mutex_enter_blocking(&lock);
  s.frames = shared.frames + 1;
  shared = s;
  sharedHealth = healthNow;
  mutex_exit(&lock);

  report(s);
}

InputState Inputs::snapshot() {
  mutex_enter_blocking(&lock);
  InputState s = shared;
  mutex_exit(&lock);
  return s;
}

const Health& Inputs::health() {
  static Health copy;  // not on the stack, which has 4 KB
  mutex_enter_blocking(&lock);
  copy = sharedHealth;
  mutex_exit(&lock);
  return copy;
}

void Inputs::scanBuses() { scanWanted = true; }

void Inputs::setLever(int i, const LeverConfig& cfg) {
  mutex_enter_blocking(&lock);
  config.levers[i] = cfg;
  mutex_exit(&lock);
}

void Inputs::setDriven(bool now) { driven = now; }

bool Inputs::orderHaptic(int lever, HapticOrder order) {
  if (driven && order != HapticOrder::Again) return false;
  hapticOrders[lever] = (uint8_t)order;
  return true;
}

Inputs::KnobEvent Inputs::takeKnob() {
  KnobEvent first;
  mutex_enter_blocking(&lock);
  // All of them, the new ones too: a push after a turn that is not done would use another function than the driver chose.
  if (knobEventCount && millis() - knobEvents[0].ms > 1000) knobEventCount = 0;
  if (knobEventCount) {
    first = knobEvents[0];
    knobEventCount--;
    for (int i = 0; i < knobEventCount; i++) knobEvents[i] = knobEvents[i + 1];
  }
  mutex_exit(&lock);
  return first;
}
void Inputs::setLamps(uint64_t buttons) {
  mutex_enter_blocking(&lock);
  litButtons = buttons;
  mutex_exit(&lock);
}
void Inputs::startLampTest(int count) {
  testMs = millis();
  testCount = count;
}
void Inputs::lightLamp(int bit) { startLampTest(-1 - bit); }
void Inputs::setKnobPositions(int positions) { knobPositions = positions; }
