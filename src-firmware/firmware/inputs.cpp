#include "inputs.h"
#include <Arduino.h>
#include <Joystick.h>
#include <Wire.h>
#include <atomic>
#include <hardware/pwm.h>
#include <initializer_list>
#include <pico/mutex.h>
#include <tusb.h>
#include "wires.h"

namespace {

constexpr uint32_t TICK_US = 1000;
constexpr uint32_t REPORT_MS = 8;  // 125 Hz
constexpr int MAX_STEP_MS = 50;  // longest time a new sample of a lever stands for
constexpr uint32_t LONG_PRESS_MS = 700;
constexpr uint32_t RETRY_MS = 1000;
constexpr uint32_t GRACE_MS = 100;  // a sensor may miss some readings, for example while the settings are saved
constexpr uint32_t LAMP_TEST_MS = 120000;  // long enough to measure, then the game has its lamps back

constexpr uint8_t AS5600 = 0x36, AS_STATUS = 0x0B /* the raw angle follows */, AS_AGC = 0x1A, AS_MAGNET = 0x20;
constexpr uint8_t MCP23017 = 0x20, MCP_IODIRA = 0x00, MCP_GPPUA = 0x0C, MCP_GPIOA = 0x12;  // on the panel of either layout
constexpr uint8_t TLC59108[] = {0x44, 0x45};  // the lamps of the button panel, left and right half
constexpr uint8_t TLC_ALL = 0x80, TLC_LIT = 0xFF, TLC_GLOW = 2, TLC_OWN_PWM = 0xAA;  // from register 0 on; brightness of 255; every output has its own

/// The lamps of all buttons get their 12 V in 200 pulses a second. The clock of 150 MHz goes through 75 and counts to 10000.
constexpr int LAMP_STEPS = 10000, LAMP_DIVIDER = F_CPU / LAMP_STEPS / 200, LAMP_DIM = LAMP_STEPS / 5;
static_assert(LAMP_DIVIDER > 0 && LAMP_DIVIDER < 256, "the divider has 8 bits");

// USB-C controller, register names from ST's github.com/usb-c/STUSB4500
constexpr uint8_t SUPPLY_PINS = 0x38;  // TCA9534A beside it
constexpr uint8_t STUSB4500 = 0x28, PD_STATUS = 0x0E, PD_RESET = 0x23, PD_POLICY = 0x29, PD_BUFFER = 0x53, PD_PROFILES = 0x70, PD_SECOND = 0x89, PD_REQUEST = 0x91, PD_PASSWORD = 0x95, PD_CTRL0 = 0x96, PD_CTRL1 = 0x97;
constexpr uint8_t PD_ON = 0xC0, PD_GO = 0x10;  // PD_CTRL0: memory powered and out of reset, run the command in PD_CTRL1
constexpr uint8_t PD_FIRST_SECTOR = 3, PD_SECTORS = 2;

Config config;
// Core 0 publishes changes under the same lock as lever calibration. Core 1
// copies a table only on change. No allocation or cross-core pointers in a step.
struct Overlay {
  ForceCurve data;
  uint32_t id = 0, since = 0;
};
Overlay published[LEVERS], active[LEVERS];
uint32_t sequence = 0, heartbeat = 0;
bool attached = false, idle = false;
uint8_t customMask = 0, trialMask = 0;
constexpr uint32_t TRIAL_MS = 5000, HEARTBEAT_MS = 1200;

void refreshCurves(uint32_t now) {
  customMask = trialMask = 0;
  for (int i = 0; i < LEVERS; ++i) {
    auto& p = published[i];
    auto& a = active[i];
    if (p.id && (!attached || now - heartbeat > HEARTBEAT_MS ||
        (p.data.trial && (!idle || now - p.since >= TRIAL_MS)))) p.id = 0;
    if (p.id && a.id != p.id) a = p;
    if (!p.id) a.id = 0;
  }
}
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
std::atomic<bool> dimWanted{false}, glowWanted{false};

void meanwhile();

bool readRegs(uint8_t addr, uint8_t reg, uint8_t* out, int n) {
  meanwhile();
  Wire.beginTransmission(addr);
  Wire.write(reg);
  if (Wire.endTransmission(false) != 0) return false;
  if (Wire.requestFrom(addr, (size_t)n) != (size_t)n) return false;
  for (int i = 0; i < n; i++) out[i] = Wire.read();
  return true;
}

bool writeRegs(uint8_t addr, uint8_t reg, const uint8_t* values, int n) {
  meanwhile();
  Wire.beginTransmission(addr);
  Wire.write(reg);
  Wire.write(values, n);
  return Wire.endTransmission() == 0;
}
bool writeReg(uint8_t addr, uint8_t reg, uint8_t value) { return writeRegs(addr, reg, &value, 1); }

int readPot(int pin) {
  uint32_t sum = 0;
  for (int i = 0; i < 16; i++) sum += analogRead(pin);
  return sum >> 2;  // 16 x 12 bits to 14 bits
}

DeskWires wires;
Motors motors(wires);
bool motorPower = false;
int motorsAllowed = 0;
int supplyMa = 0, supplyMv = 0;  // of the last good reading
volatile bool pauseWanted = false, standing = false, running = false;  // of core 1

struct LeverInput {
  LeverFilter filter;
  LeverStatus status = LeverStatus::Off;
  uint8_t agc = 0;
  uint32_t checkedMs = 0, sampledMs = 0;
  Source source = Source::Off;
  LeverWatch watch;

  void update(const LeverConfig& cfg, uint32_t now) {
    if (source != cfg.source) *this = LeverInput(), source = cfg.source;
    if (read(cfg, now)) sampledMs = now;
    else if (now - sampledMs > RETRY_MS) filter.lose(cfg);
  }

  /// Keeps the last position without a sample.
  bool read(const LeverConfig& cfg, uint32_t now) {
    if (cfg.source == Source::Off) return false;
    int sample;
    if (isModule(cfg.source)) {
      const LeverModule* m = motors.module(moduleOf(cfg.source));
      if (!m || !m->angleKnown) {
        const bool starts = m && (!motors.searched || (m->present() && (m->view.state != MotorState::Resting || m->view.fault == MotorFault::Held || m->view.fault == MotorFault::Restarted)));
        status = !motorPower ? LeverStatus::NoPower : starts ? LeverStatus::Searching : LeverStatus::NoSensor;
        return false;
      }
      sample = Drive::raw(m->position);
      status = LeverStatus::Ok;
    } else if (isPot(cfg.source)) {
      sample = readPot(26 + (int)cfg.source - (int)Source::PotGp26);
      status = LeverStatus::Ok;
    } else {
      const bool check = now - checkedMs >= RETRY_MS;
      if (status != LeverStatus::Ok && status != LeverStatus::NotCalibrated && !check) return false;
      uint8_t b[3];  // with the magnet in every reading: without it the angle means nothing
      const bool answers = readRegs(AS5600, AS_STATUS, b, 3);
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
        readRegs(AS5600, AS_AGC, &agc, 1);
      }
      sample = ((b[1] & 0x0F) << 8) | b[2];
      status = LeverStatus::Ok;
    }
    if (!cfg.calibrated()) status = LeverStatus::NotCalibrated;
    filter.update(cfg, sample, constrain((int)(now - sampledMs), 1, MAX_STEP_MS));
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
    online = readRegs(addr, MCP_GPIOA, b, 2);
    // A lost module counts as released, so no horn or door button stays pressed.
    pressed = online ? (uint16_t)~(b[0] | (b[1] << 8)) : 0;
  }
};

/// Contacts and lamps of the twelve buttons of the desk.
struct ButtonPanel {
  static constexpr uint32_t LOOK_MS = 20;  // also without a word on PANEL_INT, whose wire may be broken
  // The registers 0x00 to 0x0D of the MCP23017: all pins are inputs but GPA7 and GPB7, which may only be outputs. Every change goes
  // to INTA, for both ports. The contacts have resistors on the board, the two open inputs get those of the chip.
  static constexpr uint8_t SETUP[] = {0x7F, 0x7F, 0, 0, 0x7F, 0x7F, 0, 0, 0, 0, 0x40, 0x40, 1 << 4, 1 << 2};

  bool online = false;
  uint32_t setMs = 0, readMs = 0;
  uint16_t pressed = 0;
  uint8_t misses = 0;

  void read(uint32_t now) {
    // Repeated once a second, so a chip that lost its power for a moment recovers.
    if (!setMs || now - setMs >= RETRY_MS) {
      setMs = max(now, (uint32_t)1);
      if (writeRegs(MCP23017, MCP_IODIRA, SETUP, sizeof(SETUP))) online = true;
      else if (online) miss();
    }
    if (!online || (digitalRead(PlatformPins::PANEL_INT) && now - readMs < LOOK_MS)) return;
    uint8_t b[2];
    if (!readRegs(MCP23017, MCP_GPIOA, b, 2)) return miss();
    readMs = now;
    misses = 0;
    pressed = ~(b[0] | b[1] << 8);
  }
  /// A lost chip counts as released, a single error does not.
  void miss() {
    if (++misses <= 5) return;
    online = false;
    pressed = misses = 0;
  }
};

/// One of the two lamp chips. All its registers in one transfer, on every change and once a second.
struct LampChip {
  uint8_t lit = 0, idle = 0;
  uint32_t writtenMs = 0;

  void update(uint8_t address, uint8_t wanted, uint8_t glow, uint32_t now) {
    if (writtenMs && wanted == lit && glow == idle && now - writtenMs < RETRY_MS) return;
    uint8_t reg[14] = {};  // MODE1 = 0 wakes the chip, and it leaves the address all of its kind have
    for (int i = 0; i < 8; i++) reg[2 + i] = wanted >> i & 1 ? TLC_LIT : glow;
    reg[12] = reg[13] = TLC_OWN_PWM;
    writtenMs = max(now, (uint32_t)1);
    if (writeRegs(address, TLC_ALL, reg, sizeof(reg))) lit = wanted, idle = glow;
  }
};

/// Run a command of the STUSB4500 memory. It clears the bit when it is done.
bool pdCommand(uint8_t command, uint8_t sector = 0) {
  if (!writeReg(STUSB4500, PD_CTRL1, command) || !writeReg(STUSB4500, PD_CTRL0, PD_ON | PD_GO | sector)) return false;
  for (const uint32_t start = millis(); millis() - start < 1000;) {
    uint8_t state;
    if (readRegs(STUSB4500, PD_CTRL0, &state, 1) && !(state & PD_GO)) return true;
    delay(1);
  }
  return false;
}

bool pdOpen() { return writeReg(STUSB4500, PD_PASSWORD, 0x47) && writeReg(STUSB4500, PD_CTRL0, 0) && writeReg(STUSB4500, PD_CTRL0, PD_ON); }
bool pdClose() { return writeReg(STUSB4500, PD_CTRL0, 0x40) && writeReg(STUSB4500, PD_PASSWORD, 0); }

/// Whether the memory could be read, and in `same` whether it holds our settings.
bool pdCheck(bool& same) {
  uint8_t data[PD_SECTORS][8];
  bool ok = pdOpen();
  for (int i = 0; ok && i < PD_SECTORS; i++) ok = pdCommand(0x00, PD_FIRST_SECTOR + i) && readRegs(STUSB4500, PD_BUFFER, data[i], 8);
  same = ok && !memcmp(data, PD_MEMORY, sizeof(data));
  return pdClose() && ok;
}

/// ST's sequence: choose the sectors, soft program, erase, then load and program each one.
bool pdWrite() {
  bool ok = writeReg(STUSB4500, PD_PASSWORD, 0x47) && writeReg(STUSB4500, PD_BUFFER, 0) && pdOpen() && pdCommand(((1 << PD_SECTORS) - 1) << PD_FIRST_SECTOR << 3 | 0x02) && pdCommand(0x07) && pdCommand(0x05);
  for (int i = 0; ok && i < PD_SECTORS; i++) {
    ok = writeRegs(STUSB4500, PD_BUFFER, PD_MEMORY[i], 8) && pdCommand(0x01) && pdCommand(0x06, PD_FIRST_SECTOR + i);
  }
  return pdClose() && ok;
}

/// Once in the life of a main board: make it ask for 20 V and 1.5 A, then start its USB-C side again with the new values.
/// The charger switches off for a moment, so a desk without another supply restarts here.
void setUpPort() {
  bool same = false, answers = false;
  for (int i = 0; i < 5 && !(answers = pdCheck(same)); i++) delay(100);
  if (!answers || same) return;
  for (int i = 0; i < 2 && !same; i++) {
    if (!pdWrite() || !pdCheck(same)) same = false;
  }
  if (!same) return;  // PortRegisters::isSetUp keeps lamps and motors off
  writeReg(STUSB4500, PD_RESET, 1);
  delay(30);
  writeReg(STUSB4500, PD_RESET, 0);
}

/// The STUSB4500 takes only less than 0.35 V as low. At the usual 4 mA a pin promises 0.36 V against the pull-ups of the desk.
void strongPins(uint8_t sda, uint8_t scl) {
  for (uint8_t pin : {sda, scl}) gpio_set_drive_strength(pin, GPIO_DRIVE_STRENGTH_12MA);
}

LeverInput levers[LEVERS];
ButtonModule buttonModule;
ButtonPanel buttonPanel;
LampChip lampChips[2];
bool onMainBoard = false;
bool lightsKnown = false;  // nobody turned the headlight knob yet: a restart must not switch the lights off
PortRegisters portRegisters;
Settled lampSupply;
LampShort lampShort;
WeakFive weakFive;
int vbusMv = 0;  // of the last pass
uint64_t lampMask = 0;
int lampsLit = 0;
uint8_t modulesLost = 0;
bool dataSocketEmpty = false, lampVolts = false;  // only a main board that answers can say so
Encoder menuKnob, lightKnob;
Debounce buttons, pushes;
uint32_t lastTickUs = 0;
uint8_t menuTurn = 0, lightTurn = 0, knobPush = 0;
int lightPosition = 0, menuClicks = 0, lightClicks = 0;
bool knobsReady = false;  // their pins are set up
uint32_t pushedMs = 0;
bool longSent = false;

uint64_t readButtons(Source direction, uint32_t now) {
  if (config.layout == Layout::Panel) {
    uint32_t mask = 0;
    for (unsigned i = 0; i < sizeof(PanelPins::BUTTONS); i++) {
      if (!digitalRead(PanelPins::BUTTONS[i])) mask |= 1u << i;
    }
    buttonModule.update(MCP23017, now);
    return mask | (moduleInputs(buttonModule.pressed) << 16);
  }
  uint64_t mask = 0;
  mask |= panelButtons(buttonPanel.pressed);
  for (int m = 0; m < MODULES; m++) {
    if (hasPlace(m)) mask |= moduleButtons(motors.module(m)->pressed, m, direction == fromModule(m));
  }
  return mask;
}

/// What cannot wait for the end of a pass: the clicks of both knobs, and the motors, whose answers and targets have to go on.
/// Called before every transfer and as often as possible between the passes.
void meanwhile() {
  if (!knobsReady) return;
  menuClicks += menuKnob.update(digitalRead(PlatformPins::MENU_A), digitalRead(PlatformPins::MENU_B));
  lightClicks += lightKnob.update(digitalRead(PlatformPins::LIGHT_A), digitalRead(PlatformPins::LIGHT_B));
  motors.loop(micros());
}

/// What every lever module should do now.
void orderModules(const LeverConfig* cfg, Source direction, uint64_t lit, bool glow) {
  uint8_t used = isModule(direction) ? 1u << moduleOf(direction) : 0;
  int allowed = motorsAllowed, count = 0;
  for (int i = 0; i < LEVERS; i++) count += isModule(cfg[i].source);
  const float watt = lampSupply.on ? motorWatts(supplyMa, supplyMv, min(count, allowed)) : 0;
  for (int m = 0; m < MODULES; m++) {
    LeverModule* module = motors.module(m);
    if (!module) continue;
    MotorOrders o;
    for (int i = 0; i < LEVERS; i++) {
      if (cfg[i].source != fromModule(m)) continue;
      used |= 1u << m;
      o.wanted = true;
      o.power = !lampSupply.on || allowed-- > 0;
      o.watt = watt;
      o.strength = cfg[i].strength;
      o.damping = cfg[i].damping;
      o.feel = cfg[i].feel;
      const auto& overlay = active[i];
      if (overlay.id) {
        const auto& v = module->view;
        if (!o.power || !lampSupply.on || !motorPower || lampShort.on || weakFive.on ||
            v.fault != MotorFault::None || v.state != MotorState::Running || !v.temperature || v.temperature >= Heat::FADE ||
            levers[i].status != LeverStatus::Ok || overlay.data.base != o.feel || !cfg[i].calibrated()) {
          mutex_enter_blocking(&lock);
          if (published[i].id == overlay.id) published[i].id = 0;
          mutex_exit(&lock);
        } else {
          o.curve = &overlay.data;
          o.curveId = overlay.id;
          customMask |= 1u << i;
          if (o.curve->trial) trialMask |= 1u << i;
        }
      }
      if (cfg[i].hasRange()) o.low = cfg[i].low, o.high = cfg[i].high;
    }
    o.outputs = moduleLamps(lit, m, direction == fromModule(m)) | glow << 3;
    module->orders = o;
  }
  modulesLost = 0;
  for (int m = 0; m < MODULES; m++) modulesLost |= (motorPower && motors.searched && used >> m & 1 && hasPlace(m) && !motors.module(m)->present()) << m;
}

enum Push : uint8_t { LIGHT = 1, MENU = 2 };

uint8_t readPushes() { return (digitalRead(PlatformPins::LIGHT_SW) ? 0 : LIGHT) | (digitalRead(PlatformPins::MENU_SW) ? 0 : MENU); }

void deskPins() {
  const uint slice = pwm_gpio_to_slice_num(PlatformPins::LAMP_EN);
  pwm_set_clkdiv_int_frac(slice, LAMP_DIVIDER, 0);
  pwm_set_wrap(slice, LAMP_STEPS - 1);
  pwm_set_gpio_level(PlatformPins::LAMP_EN, 0);
  pwm_set_enabled(slice, true);
  gpio_set_function(PlatformPins::LAMP_EN, GPIO_FUNC_PWM);
  for (uint8_t pin : {PlatformPins::PANEL_INT, PlatformPins::SD_DO}) pinMode(pin, INPUT_PULLUP);
  for (uint8_t pin : {PlatformPins::MENU_A, PlatformPins::MENU_B, PlatformPins::MENU_SW, PlatformPins::LIGHT_A, PlatformPins::LIGHT_B, PlatformPins::LIGHT_SW}) {
    pinMode(pin, INPUT_PULLUP);
  }
  wires.begin();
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
  if (event.steps && last && last->press == event.press) last->steps += event.steps;
  else if (knobEventCount < 16) knobEvents[knobEventCount++] = event;
  mutex_exit(&lock);
}

void readMenuKnob(bool pushed, uint32_t ms) {
  if (menuClicks) addKnobEvent({menuClicks, pushed ? Inputs::TURNED : Inputs::NONE});
  if (menuClicks && pushed) {  // this push is used up
    if (!pushedMs) pushedMs = ms;
    longSent = true;
  }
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
void readController(uint32_t now) {
  static int turn = 0;
  turn = (turn + 1) % PORT_TURNS;
  bool ok = true;
  switch (PORT_ROUND[turn]) {
    case PortRead::Status: ok = readRegs(STUSB4500, PD_STATUS, portRegisters.status, 4); break;
    case PortRead::Policy: ok = readRegs(STUSB4500, PD_POLICY, &portRegisters.policy, 1); break;
    case PortRead::Request: ok = readRegs(STUSB4500, PD_REQUEST, portRegisters.request, 4); break;
    case PortRead::Profiles: ok = readRegs(STUSB4500, PD_PROFILES, &portRegisters.profiles, 1); break;
    case PortRead::Second: ok = readRegs(STUSB4500, PD_SECOND, portRegisters.second, 4); break;
    case PortRead::Board: {
      uint8_t pins;
      const bool answers = readRegs(SUPPLY_PINS, 0x00, &pins, 1);
      dataSocketEmpty = answers && !(pins & BOARD_COMPUTER);
      lampVolts = answers && pins & BOARD_12V;
      if (answers) lampShort.update(pins, lampSupply.on && !dimWanted ? lampsLit : 0, now), weakFive.update(pins, vbusMv, now);
      break;
    }
    case PortRead::None: break;
  }
  if (!ok) portRegisters = {};
}

/// Switches lamps and motors. They are on only while the controller and the measured voltage agree. Below 20 V the main board
/// makes no 12 V, and the lever boards are dead, whatever this says.
int readPort(uint32_t now) {
  readController(now);
  const int vbus = vbusMv = vbusFromPin(readPot(PlatformPins::VBUS_SENSE) * 3300 / 16383);
  if (vbus > MAX_VBUS_MV) lampSupply.drop(now);
  const bool enough = fullPower(portRegisters, vbus);
  if (enough) {  // one failed reading is no weaker charger
    supplyMa = portRegisters.milliamps(), supplyMv = vbus;
    motorsAllowed = motorsFor(supplyMa);
  }
  const bool on = lampSupply.update(enough, now);
  pwm_set_gpio_level(PlatformPins::LAMP_EN, !on ? 0 : dimWanted ? LAMP_DIM : LAMP_STEPS);
  motorPower = on;
  motors.power(on, micros());
  return vbus;
}

/// One address in every round, so the controls do not wait for it.
void scanStep() {
  static BusScan found;
  static int address = 0;
  if (!address) {
    if (!scanWanted.exchange(false)) return;
    found = {};
    address = BusScan::FIRST;
  }
  // Between two transfers both lines are high. A line that a chip or a solder bridge holds low looks like an answer.
  const bool sda = digitalRead(SDA0), scl = digitalRead(SCL0);
  found.sdaLow |= !sda;
  found.sclLow |= !scl;
  if (sda && scl) {
    meanwhile();
    Wire.beginTransmission(address);
    if (Wire.endTransmission() == 0) found.set(address);
  }
  if (++address <= BusScan::LAST) return;
  address = 0;
  healthNow.bus = found;
  healthNow.scanned = true;
}

/// The flash is written: nothing may be read from it, so this core waits in RAM.
void standStill() {
  for (int side = 0; side < SIDES; side++) wires.count[side] = motors.standStill(side, wires.frames[side]);
  noInterrupts();
  wires.standStill(pauseWanted, standing);
  interrupts();
  motors.goOn(micros());
}

/// The contacts of the knobs that are closed now, as KnobPin bits.
uint8_t knobContacts() {
  static constexpr uint8_t PINS[] = {PlatformPins::MENU_A, PlatformPins::MENU_B, PlatformPins::MENU_SW, PlatformPins::LIGHT_A, PlatformPins::LIGHT_B, PlatformPins::LIGHT_SW};
  uint8_t closed = 0;
  for (int i = 0; i < 6; i++) closed |= !digitalRead(PINS[i]) << i;
  return closed;
}

/// Whether the PC has fetched the last report. send_now() would wait for it up to half a second, and the motors with it.
bool gamepadReady() {
#if CFG_TUD_HID
  return tud_hid_ready();
#else
  return false;  // a build on the PC
#endif
}

void report(const InputState& s) {
  const size_t n = strlen(s.frame);
  // A PC that stopped reading must not stall the controls.
  if (Serial && Serial.availableForWrite() >= (int)n) Serial.write(s.frame, n);

  if (!config.gamepad) return;
  static GamepadReport sent;
#if CFG_TUD_HID
  if (!tud_ready()) sent.forget();
#endif
  if (!sent.due(s.axes, s.buttons, gamepadReady())) return;
  // A gamepad has six axes: five levers and the headlight knob, and 32 buttons.
  auto full = [](int v) { return v == NO_AXIS ? 0 : v * 4 - 32767 < 32767 ? v * 4 - 32767 : 32767; };
  Joystick.X(full(s.axes[0]));
  Joystick.Y(full(s.axes[1]));
  Joystick.Z(full(s.axes[2]));
  Joystick.Zrotate(full(s.axes[3]));
  Joystick.sliderLeft(full(s.axes[4]));
  Joystick.sliderRight(full(s.axes[KNOB_AXIS]));
  for (int i = 0; i < 32; i++) Joystick.setButton(i, s.buttons >> i & 1);
  Joystick.send_now();
}

}  // namespace

bool Inputs::findDesk() {
  Wire.setSDA(SDA0);
  Wire.setSCL(SCL0);
  Wire.setClock(400000);
  Wire.setTimeout(5, true);  // true frees a bus that a chip holds low, for example after a restart
  Wire.begin();
  strongPins(SDA0, SCL0);
  for (int i = 0; i < 10; i++) {
    uint8_t a;
    // Two chips, so that one broken joint does not turn the desk into a button panel. Not the MCP23017: that one has its own there.
    if (readRegs(SUPPLY_PINS, 0x00, &a, 1) || readRegs(STUSB4500, PD_STATUS, &a, 1)) return onMainBoard = true;
    delay(5);
  }
  return false;
}

void Inputs::begin(const Config& cfg) {
  config = cfg;
  for (int& axis : shared.axes) axis = NO_AXIS;

  analogReadResolution(12);
  if (cfg.layout == Layout::Panel) {
    for (uint8_t pin : PanelPins::BUTTONS) pinMode(pin, INPUT_PULLUP);
    pinMode(PanelPins::CALIBRATE, INPUT_PULLUP);
  } else {
    // All inputs. P0 selects the microSD card, and RN1 holds it high from the supply of the card: driven from here it would feed a
    // card that has no supply, while only the USB cable of the Pico is plugged in. The others are driven from outside.
    writeReg(SUPPLY_PINS, 0x03, 0xFF);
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
  running = true;
  if (pauseWanted) standStill();
  meanwhile();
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
  refreshCurves(millis());
  const Source direction = config.direction;
  uint64_t wanted = litButtons;
  mutex_exit(&lock);

  int port = 0;
  if (config.layout == Layout::Platform) {
    if (testCount && now - testMs > LAMP_TEST_MS) testCount = 0;
    const int test = testCount;
    if (test > 0) wanted = testLamps(min(test, MAX_LAMPS), motors.found, isModule(direction) ? moduleOf(direction) : -1);
    if (test < 0) wanted = 1ull << (-1 - test);
    healthNow.lamp = test < 0 ? -1 - test : -1;
    const uint64_t lit = lampSupply.on ? limitLamps(wanted) : 0;
    lampMask = lit;
    lampsLit = __builtin_popcountll(lit);
    const bool glow = lampSupply.on && glowWanted;
    for (int i = 0; i < 2; i++) lampChips[i].update(TLC59108[i], panelLamps(lit) >> 8 * i, glow ? TLC_GLOW : 0, now);
    buttonPanel.read(now);
    port = readPort(now);
    orderModules(cfg, direction, lit, glow);
    meanwhile();
    const uint8_t pushed = pushes.update(readPushes(), passed);
    // The encoder can still turn at the last setting. Keep its phase separately.
    menuTurn = (menuTurn + menuClicks % 24 + 24) % 24;
    lightTurn = (lightTurn + lightClicks % 24 + 24) % 24;
    knobPush = pushed;
    readMenuKnob(pushed & MENU, now);
    readLightKnob(pushed & LIGHT);
    healthNow.knobs.update(knobContacts(), now);
  }
  for (int i = 0; i < LEVERS; i++) levers[i].update(cfg[i], now);
  uint64_t mask = buttons.update(readButtons(direction, now), passed);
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
    s.raw[i] = levers[i].filter.raw(levers[i].source);
    s.status[i] = levers[i].status;
    s.agc[i] = levers[i].agc;
    s.held[i] = levers[i].status == LeverStatus::Ok && levers[i].filter.held && (cfg[i].has(CAL_NEUTRAL) || cfg[i].cruiseFromStop());
  }
  const bool desk = config.layout == Layout::Platform;
  s.axes[KNOB_AXIS] = desk && lightsKnown ? knobValue(lightPosition, knobPositions) : NO_AXIS;
  s.lights = lightPosition;
  s.buttons = mask;
  s.menuTurn = menuTurn;
  s.lightTurn = lightTurn;
  s.knobPush = knobPush;
  s.customMask = customMask;
  s.trialMask = trialMask;
  s.lampBits = lampMask;
  s.expander = desk ? buttonPanel.online : buttonModule.online;
  s.modules = motors.found;
  s.searched = motors.searched;
  for (int m = 0; m < MODULES; m++) {
    if (hasPlace(m)) s.motors[m] = motors.module(m)->view;
  }
  s.desk = onMainBoard;
  s.portMv = port;
  s.lost = modulesLost;
  s.lampSupply = lampSupply.on;
  s.lampVolts = lampVolts;
  s.lampShort = lampShort.on;
  s.weakFive = weakFive.on;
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

bool Inputs::pause() {
  if (!running) return false;
  pauseWanted = true;
  while (!standing) {}
  return true;
}
void Inputs::resume() {
  pauseWanted = false;
  while (standing) {}
}

void Inputs::scanBuses() { scanWanted = true; }

void Inputs::curveHeartbeat(bool connected, bool canTest) {
  mutex_enter_blocking(&lock);
  attached = connected;
  idle = canTest;
  heartbeat = millis();
  mutex_exit(&lock);
}

void Inputs::setCurve(int i, const ForceCurve* curve) {
  mutex_enter_blocking(&lock);
  auto& p = published[i];
  if (curve && curve->fits(config.levers[i])) {
    p.data = *curve;
    p.since = millis();
    if (!++sequence) ++sequence;
    p.id = sequence;
  } else p.id = 0;
  mutex_exit(&lock);
}

void Inputs::setLever(int i, const LeverConfig& cfg) {
  mutex_enter_blocking(&lock);
  published[i].id = 0;
  config.levers[i] = cfg;
  mutex_exit(&lock);
}

void Inputs::setDirection(Source module) {
  mutex_enter_blocking(&lock);
  config.direction = module;
  mutex_exit(&lock);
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
void Inputs::setLight(bool dim, bool glow) {
  dimWanted = dim;
  glowWanted = glow;
}
void Inputs::startLampTest(int count) {
  testMs = millis();
  testCount = count;
}
void Inputs::lightLamp(int bit) { startLampTest(-1 - bit); }
void Inputs::setKnobPositions(int positions) { knobPositions = positions; }
