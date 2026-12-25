/**
 * Firmware of the haptic board of DragonBridge: a motor that feels like the detents of a real lever.
 *
 * Core 1: the control loop, 5000 times a second, and nothing else.
 * Core 0: the I2C bus of the desk, the flash and the service socket.
 *
 * This file only knows the hardware (hardware/platform/HAPTIC.md). What decides about forces and faults is in rig.h and
 * board.h, which the tests and the simulation run too. Build with `pnpm build:firmware`. MIT license.
 */
#include <Arduino.h>
#include <LittleFS.h>
#include <Updater.h>
#include <atomic>
#include <hardware/adc.h>
#include <hardware/clocks.h>
#include <hardware/flash.h>
#include <hardware/i2c.h>
#include <hardware/spi.h>
#include <hardware/watchdog.h>
#include <initializer_list>
#include <pico/util/queue.h>
#include "board.h"
#include "driver.h"

using namespace haptic;

namespace {

struct Sensor {  // MPS MA600A
  spi_inst_t* spi;
  uint8_t data, select, clock, out;
  bool turned;  // counts the other way
};
// An MA600A counts up when the field turns clockwise in front of it. Away from the driver is clockwise from the right, where the
// lever sensor looks; the motor sensor looks to the left. Both lever modules are alike.
const Sensor MOTOR = {spi0, 16, 17, 18, 19, true}, LEVER = {spi1, 12, 13, 14, 15, false};

// Driver module with a TMC5160. Both SPI units of the chip belong to the sensors, so this bus is made by hand.
constexpr uint8_t DRV_SCK = 2, DRV_MOSI = 3, DRV_MISO = 4, DRV_CS = 5;
constexpr uint8_t BUS_BEAT = 6, MOTOR_BEAT = 7;  // each holds one half of the 74HC123 awake
constexpr uint8_t NUMBER_1 = 8, NUMBER_2 = 9, SEATED = 10, BUS_SDA = 20, BUS_SCL = 21, LAMP = 25;

constexpr uint32_t STEP_US = 1000000 / (uint32_t)HERTZ;
constexpr uint32_t SENSOR_HZ = 8000000;
constexpr uint8_t SUPPLY_ADC = 0, SHUNT_ADC = 1;                 // GP26, GP27
constexpr float VOLTS_PER_COUNT = 3.3f / 4096 * (82 + 10) / 10;  // 82k and 10k at VM
constexpr float AMPS_PER_COUNT = 3.3f / 4096 / SHUNT;
constexpr uint32_t FLASH_MS = 5000;                              // core 0 may work on the flash for so long, assumed: far more than a save takes
constexpr int WATCHDOG_MS = 1000;                                // the 74HC123 is there after 2.5 ms, this one only starts again

Board board;  // of core 1, but for the flags the other one may read

/// From the bus or the console to core 1.
struct Message {
  uint8_t reg;
  union {
    HapticBus::Control control;
    HapticBus::FeelPart feel;
  };
  Message() : reg(0), control() {}
};
queue_t inbox;

// What core 1 lets the bus know. The interrupt of the bus is on core 0, so it never sees half of a copy core 0 makes.
critical_section_t statusLock;
HapticBus::Status fresh, status;
HapticBus::UpdateState updateState;
HapticBus::Target target;
const HapticBus::Identity identity = HapticBus::sealed(HapticBus::IDENTITY, HapticBus::Identity{});

HapticBus::UpdatePart updatePart;
std::atomic<bool> updateCame{false};
std::atomic<bool> busHeard{false}, busRests{false};
std::atomic<uint32_t> loopMs{0}, controlSteps{0};

struct Record {
  uint32_t ms;
  float lever, motor, force, speed, amps, ohm, volts;
  uint16_t busyUs;
  uint8_t mode;
};
constexpr uint32_t RECORDS = 512;
Record records[RECORDS];
std::atomic<uint32_t> written{0}, printed{0}, lostRecords{0}, lateSteps{0}, longestUs{0};

constexpr int SAMPLES = 4096;
uint16_t samples[SAMPLES][2];
std::atomic<int> sampled{SAMPLES};
std::atomic<bool> dumpSamples{false}, saveWanted{false}, hangWanted{false}, updating{false};
std::atomic<int> aloneWanted{-1};  // see ALONE
std::atomic<uint32_t> driverStatus{0};  // DRV_STATUS of the driver
std::atomic<bool> sensorsReady{false};

uint16_t exchange(const Sensor& s, uint16_t out) {
  gpio_put(s.select, 0);
  uint16_t in;
  spi_write16_read16_blocking(s.spi, &out, &in, 1);
  gpio_put(s.select, 1);
  delayMicroseconds(1);
  return in;
}

bool setSensor(const Sensor& s, uint8_t address, uint8_t value) {
  exchange(s, 0xEA54);
  exchange(s, address << 8 | value);
  return (exchange(s, 0) & 0xFF) == value;  // lost at power-off, nothing here writes its lasting memory
}

bool startSensor(const Sensor& s) {
  gpio_init(s.select);
  gpio_put(s.select, 1);
  gpio_set_dir(s.select, GPIO_OUT);
  spi_init(s.spi, SENSOR_HZ);
  spi_set_format(s.spi, 16, SPI_CPOL_1, SPI_CPHA_1, SPI_MSB_FIRST);
  for (const uint8_t pin : {s.data, s.clock, s.out}) gpio_set_function(pin, GPIO_FUNC_SPI);
  const bool filter = setSensor(s, 0x0D, 5);  // 12 kHz, makes up for its own delay
  return setSensor(s, 0x1C, 0x18) && filter;  // the last bit of an angle becomes an odd parity
}

/// Both sensors at the same moment.
void __not_in_flash_func(readSensors)(Raw& in) {
  gpio_clr_mask(1u << MOTOR.select | 1u << LEVER.select);
  busy_wait_at_least_cycles(6);  // 40 ns
  spi_get_hw(MOTOR.spi)->dr = 0;
  spi_get_hw(LEVER.spi)->dr = 0;
  while (!spi_is_readable(MOTOR.spi) || !spi_is_readable(LEVER.spi)) tight_loop_contents();
  const uint16_t motor = spi_get_hw(MOTOR.spi)->dr, lever = spi_get_hw(LEVER.spi)->dr;
  busy_wait_at_least_cycles(12);  // the last clock edge comes after the last bit
  gpio_set_mask(1u << MOTOR.select | 1u << LEVER.select);
  // Odd parity: a line that is stuck at either level fails.
  in.motorOk = __builtin_parity(motor);
  in.leverOk = __builtin_parity(lever);
  in.motor = MOTOR.turned ? -(motor & 0xFFFE) : motor & 0xFFFE;
  in.lever = LEVER.turned ? -(lever & 0xFFFE) : lever & 0xFFFE;
}

/// 40 bits at 2.8 MHz at most, clock idle high. The chip allows 4 MHz with the clock inside it, and wants 93 ns for each half. Resistors
/// of 1 kohm in the lines take up to 25 ns off a half and make the answer valid 120 ns after the falling edge: it is read after 185,
/// and the clock stays high for 130. The answer belongs to the datagram before: what it read, or what it wrote.
Answer __not_in_flash_func(transfer)(uint8_t address, uint32_t data) {
  uint64_t out = (uint64_t)address << 32 | data, in = 0;
  gpio_clr_mask(1u << DRV_CS);
  busy_wait_at_least_cycles(8);
  for (int i = 39; i >= 0; i--) {
    gpio_clr_mask(1u << DRV_SCK);
    if (out >> i & 1) gpio_set_mask(1u << DRV_MOSI);
    else gpio_clr_mask(1u << DRV_MOSI);
    busy_wait_at_least_cycles(16);
    in = in << 1 | (gpio_get_all() >> DRV_MISO & 1);
    gpio_set_mask(1u << DRV_SCK);
    busy_wait_at_least_cycles(12);
  }
  gpio_set_mask(1u << DRV_CS);
  busy_wait_at_least_cycles(50);  // 4 clocks of the chip
  return {(uint8_t)(in >> 32), (uint32_t)in};
}

/// Gives the driver both voltages and asks for its state.
void __not_in_flash_func(drive)(const Coils& coils, Raw& next) {
  const uint32_t values = coils.on ? (uint32_t)(coils.b & 0x1FF) << 16 | (coils.a & 0x1FF) : 0;
  const Answer asked = transfer(DRV_DIRECT, values), echo = transfer(DRV_STATUS, 0);
  next.driverOk = driverRepeats(echo, values);
  driverStatus = asked.data;
}

float readAdc(uint8_t channel) {
  adc_select_input(channel);
  return adc_read();
}

// ---- The bus, on core 0

/// Everything that came is worked off before the next byte: at 400 kHz one takes 22 us. In RAM, as a miss in the cache of the
/// flash would hold the ribbon up.
void __not_in_flash_func(onBus)() {
  i2c_hw_t* hw = i2c_get_hw(i2c0);
  const uint32_t what = hw->intr_stat;
  while (hw->rxflr) target.take((uint8_t)hw->data_cmd);
  if (what & (I2C_IC_INTR_STAT_R_STOP_DET_BITS | I2C_IC_INTR_STAT_R_RESTART_DET_BITS | I2C_IC_INTR_STAT_R_RD_REQ_BITS)) {
    target.end(identity, status, updateState, [](uint8_t reg, const uint8_t* data, int length) {
      Message m;
      m.reg = reg;
      const bool good = (reg == HapticBus::CONTROL && HapticBus::read(reg, data, length, m.control)) || (reg == HapticBus::FEEL && HapticBus::read(reg, data, length, m.feel));
      if (good) busHeard = true, queue_try_add(&inbox, &m);
      if (reg == HapticBus::UPDATE && !updateCame && HapticBus::read(reg, data, length, updatePart)) updateCame = true;
    });
  }
  if (what & I2C_IC_INTR_STAT_R_RD_REQ_BITS) {
    (void)hw->clr_rd_req;
    hw->data_cmd = target.give();
  }
  if (what & I2C_IC_INTR_STAT_R_TX_ABRT_BITS) (void)hw->clr_tx_abrt;
  if (what & I2C_IC_INTR_STAT_R_STOP_DET_BITS) (void)hw->clr_stop_det;
  if (what & I2C_IC_INTR_STAT_R_RESTART_DET_BITS) (void)hw->clr_restart_det;
}

/// Beats only while core 0 serves its interrupts and its loop. Without it the board leaves the ribbon after 2.5 ms.
bool beatBus(repeating_timer_t*) {
  if (!busRests && millis() - loopMs < 200) gpio_xor_mask(1u << BUS_BEAT);
  return true;
}

void startBus() {
  for (const uint8_t pin : {NUMBER_1, NUMBER_2}) pinMode(pin, INPUT_PULLUP);
  delay(1);
  const uint8_t address = HapticBus::ADDRESS + !digitalRead(NUMBER_1) + 2 * !digitalRead(NUMBER_2);
  status = HapticBus::sealed(HapticBus::STATUS, HapticBus::Status{});
  updateState = HapticBus::sealed(HapticBus::UPDATE, HapticBus::UpdateState{});
  i2c_init(i2c0, 400000);
  i2c_set_slave_mode(i2c0, true, address);
  i2c_hw_t* hw = i2c_get_hw(i2c0);
  hw->enable = 0;
  hw_set_bits(&hw->con, I2C_IC_CON_STOP_DET_IFADDRESSED_BITS);  // what the others say does not matter
  hw->intr_mask = I2C_IC_INTR_MASK_M_RX_FULL_BITS | I2C_IC_INTR_MASK_M_RD_REQ_BITS | I2C_IC_INTR_MASK_M_TX_ABRT_BITS | I2C_IC_INTR_MASK_M_STOP_DET_BITS | I2C_IC_INTR_MASK_M_RESTART_DET_BITS;
  hw->enable = 1;
  irq_set_exclusive_handler(I2C0_IRQ, onBus);
  irq_set_enabled(I2C0_IRQ, true);
  for (const uint8_t pin : {BUS_SDA, BUS_SCL}) {
    gpio_set_function(pin, GPIO_FUNC_I2C);
    gpio_pull_up(pin);
  }
  gpio_init(BUS_BEAT);
  gpio_set_dir(BUS_BEAT, GPIO_OUT);
  static repeating_timer_t timer;
  add_repeating_timer_us(-400, beatBus, nullptr, &timer);
}

/// Off the ribbon before the flash is written: meanwhile nobody would answer, and a transfer would hold the clock low.
struct OffTheBus {
  OffTheBus() {
    busRests = true;
    delay(5);
  }
  ~OffTheBus() { busRests = false; }
};

// ---- The flash, on core 0, with the motor off

constexpr const char *FILE_NAME = "/learned", *NEW_NAME = "/learned.new";

/// The new file takes the place of the old one in one step, so one of them is always complete. When it cannot be written the old
/// one goes as well: the next start then asks for the full check, instead of trusting what is no longer true.
void saveLearned() {
  static Stored stored;
  stored.learned = board.rig.learned();
  stored.seal();
  const OffTheBus off;
  bool good = false;
  for (int tries = 0; tries < 2 && !good; tries++) {
    File f = LittleFS.open(NEW_NAME, "w");
    good = f && f.write((const uint8_t*)&stored, sizeof(stored)) == sizeof(stored);
    if (f) f.close();
    good = good && LittleFS.rename(NEW_NAME, FILE_NAME);
  }
  if (!good) LittleFS.remove(FILE_NAME);
  board.unsaved = !good;
}

bool loadLearned() {
  static Stored stored;
  File f = LittleFS.open(FILE_NAME, "r");
  const bool good = f && f.read((uint8_t*)&stored, sizeof(stored)) == (int)sizeof(stored) && stored.intact();
  if (f) f.close();
  if (good) board.rig.remember(stored.learned);
  return good;
}

/// Closing the unfinished file writes to the flash.
void dropUpdate() {
  const OffTheBus off;
  Update.end(false);
}

/// A new firmware comes in parts and is kept as a file. Only when it is complete the loader of the core copies it over the old
/// one at the next start, and starts that again when the power fails in between.
void takeUpdate() {
  static uint32_t length = 0, sum = 0, wanted = 0, lastMs = 0;
  if (updating && millis() - lastMs > 5000) {  // the desk went away
    dropUpdate();
    updating = false;
  }
  if (!updateCame) return;
  lastMs = millis();
  HapticBus::UpdateState next = updateState;
  const HapticBus::UpdatePart& part = updatePart;
  if (part.offset == HapticBus::UPDATE_BEGIN) {
    HapticBus::UpdateBegin begin;
    memcpy(&begin, part.data, sizeof(begin));
    updating = true;
    // The desk may ask at once, and the last update may have failed.
    const uint32_t ints = save_and_disable_interrupts();
    updateState = HapticBus::sealed(HapticBus::UPDATE, HapticBus::UpdateState{});
    restore_interrupts(ints);
    delay(10);  // the motor lets go
    if (Update.isRunning()) dropUpdate();
    const OffTheBus off;
    length = begin.length, wanted = begin.sum, sum = HapticBus::imageSum(nullptr, 0);
    next = {};
    next.failed = !Update.begin(length);
  } else if (updating && !next.failed && part.offset == next.next && next.next < length) {
    // A whole sector at once: only then the board leaves the ribbon for the flash.
    static uint8_t sector[FLASH_SECTOR_SIZE];
    const int n = min<uint32_t>(HapticBus::UpdatePart::BYTES, length - next.next), at = next.next % sizeof(sector);
    memcpy(sector + at, part.data, n);
    sum = HapticBus::imageSum(part.data, n, sum);
    next.next += n;
    if (at + n == (int)sizeof(sector) || next.next == length) {
      const OffTheBus off;
      // A wrong sum is found before the last write: the updater installs whatever is complete.
      next.failed = (next.next == length && sum != wanted) || Update.write(sector, at + n) != (size_t)(at + n);
      if (next.next == length && !next.failed) next.failed = !Update.end(false);
    }
  }
  if (next.failed && Update.isRunning()) dropUpdate();
  const uint32_t ints = save_and_disable_interrupts();
  updateState = HapticBus::sealed(HapticBus::UPDATE, next);
  updateCame = false;
  restore_interrupts(ints);
  if (length && next.next == length && !next.failed) {
    loopMs = millis();  // the flash took its time, and the ribbon has to stay
    delay(100);         // the desk reads that it worked
    rp2040.reboot();
  }
  if (next.failed) updating = false;
}

// ---- The service socket, on core 0. A computer may take the place of the desk, but never while there is one.

bool bench = false;
constexpr float ALONE[] = {0, 1, 5};  // electrical turns in a second, the motor turns by 7.2 degrees in each
HapticBus::Control order;

void send() {
  Message m;
  m.reg = HapticBus::CONTROL;
  m.control = order;
  queue_try_add(&inbox, &m);
}
void sendFeel(const Feel& f) {
  for (int first = 0; first < f.count; first += HapticBus::FeelPart::POINTS) {
    Message m;
    m.reg = HapticBus::FEEL;
    m.feel = HapticBus::FeelPart{};
    m.feel.first = first, m.feel.count = f.count;
    for (int i = 0; i < HapticBus::FeelPart::POINTS && first + i < f.count; i++) m.feel.points[i] = f.points[first + i];
    queue_add_blocking(&inbox, &m);
  }
}
void command(HapticBus::Command c) {
  order.command = c;
  order.sequence++;
}

void help() {
  const char* const states[] = {"no 20 V or no driver module", "waits", "needs the full check", "waits for the short check", "short check", "full check", "running", "FAULT", "update"};
  const char* const reasons[] = {"none", "sensor", "supply", "driver: no module or an error", "wrong way: turn one coil round", "coil", "belt or lever sensor turned", "slipped", "travel between the stops is not 81 degrees", "sensors disagree", "the program hung"};
  const HapticBus::Status s = status;
  Serial.printf("# haptic board, firmware %u, module %d. %s, reason: %s. %.1f V. Sensors %s. Longest step %lu us, late steps %lu, lost lines %lu.\n", HapticBus::FIRMWARE, (int)(i2c_get_hw(i2c0)->sar & 3),
                states[(int)s.state], reasons[(int)s.reason], s.millivolts / 1000.f, sensorsReady ? "answer" : "DO NOT ANSWER", (unsigned long)longestUs, (unsigned long)lateSteps, (unsigned long)lostRecords);
  Serial.printf("# Learned errors of the sensors: motor %.2f deg, lever %.2f deg. Coils %.2f ohm with the driver. Driver status %08lx\n", board.rig.motorBend.worst * (360 / COUNTS), board.rig.leverBend.worst * (360 / COUNTS), board.rig.ohm,
                (unsigned long)driverStatus);
  if (board.unsaved) Serial.println("# THE FLASH DID NOT TAKE what the full check learned: the next start asks for it again.");
  Serial.println(busHeard ? "# The desk is there, so this console only shows." : "# b bench: this computer in place of the desk | s full check, hands off | g go or clear a fault | x off | 1 to 9, 0 feel S1 to S10 | + to 20 deg | - to -20 deg | h hang | m motor alone, without sensors and lever");
  Serial.println("# l log on/off | c 0.8 s of raw angles | u restart as a USB drive | ? this");
}

void printSamples() {
  const char* const names[] = {"motor", "lever"};
  for (int s = 0; s < 2; s++) {
    double sum = 0, squares = 0;
    for (const auto& pair : samples) {
      const double d = (int16_t)(pair[s] - samples[0][s]) * (360.0 / COUNTS);
      sum += d;
      squares += d * d;
    }
    const double mean = sum / SAMPLES;
    Serial.printf("# noise of the %s sensor: %.4f deg RMS (only true when nothing moves)\n", names[s], sqrt(fmax(0, squares / SAMPLES - mean * mean)));
  }
  Serial.println("sample,motor,lever");
  for (int i = 0; i < SAMPLES; i++) {
    Serial.printf("%d,%u,%u\n", i, samples[i][0], samples[i][1]);
    loopMs = millis();
  }
}

void console() {
  static bool logging = false;
  if (busHeard) bench = false;
  if (!bench) aloneWanted = -1;
  if (Serial.available()) {
    const char c = Serial.read();
    if (c == '?') help();
    if (c == 'c') sampled = 0;
    if (c == 'u' && !bench) rp2040.rebootToBootloader();
    if (c == 'l') {
      logging = !logging;
      if (logging) Serial.println("ms,mode,lever_deg,motor_deg,force_set_N,amps_supply,speed_rad_s,volts,ohm,step_us");
    }
    if (c == 'b' && !busHeard) {
      bench = true;
      Serial.println("# bench: keep the switch of the 20 V within reach");
    }
    if (bench) {
      using HapticBus::Command;
      using HapticBus::Permission;
      if (c == 'x') order.permission = Permission::None;
      if (c == 'm') {
        const int next = aloneWanted + 1 < (int)std::size(ALONE) ? aloneWanted + 1 : -1;
        order.permission = next < 0 ? Permission::None : Permission::Move;
        aloneWanted = next;
        Serial.println(next < 0 ? "# motor off" : next ? "# motor alone, it turns. m again: faster, then off" : "# motor alone, it has to hold still: feel at the shaft that it does. m again: it turns");
      } else if (strchr("xgs", c)) {
        aloneWanted = -1;
      }
      if (c == 'g' || c == 's') order.permission = Permission::Move, command(c == 's' ? Command::Setup : Command::Clear);
      if (c >= '0' && c <= '9') sendFeel(FEELS[c == '0' ? 9 : c - '1']);
      if (c == '+' || c == '-') order.position = c == '+' ? 2000 : -2000;
      if (c == 'h') hangWanted = true;
      send();
    }
  }
  static uint32_t sentMs = 0;
  if (bench && millis() - sentMs >= 100) {
    sentMs = millis();
    send();
  }
  if (dumpSamples.exchange(false)) printSamples();
  while (printed != written) {
    const Record r = records[printed % RECORDS];
    printed++;
    if (logging) Serial.printf("%lu,%u,%.3f,%.3f,%.3f,%.3f,%.3f,%.2f,%.2f,%u\n", (unsigned long)r.ms, r.mode, degrees(r.lever), degrees(r.motor), r.force, r.amps, r.speed, r.volts, r.ohm, r.busyUs);
  }
}

/// On while the motor works, fast for a fault, slow while something is missing.
void lamp() {
  const HapticBus::State s = status.state;
  const uint32_t period = s == HapticBus::State::Fault ? 120 : s == HapticBus::State::Running || s == HapticBus::State::Waiting ? 0 : 500;
  digitalWrite(LAMP, period ? millis() / period % 2 : s == HapticBus::State::Running);
}

std::atomic<bool> started{false};

}  // namespace

// ---- Core 1

void setup1() {
  for (const uint8_t pin : {DRV_SCK, DRV_MOSI, DRV_CS, MOTOR_BEAT}) {
    gpio_init(pin);
    gpio_put(pin, pin == DRV_SCK || pin == DRV_CS);
    gpio_set_dir(pin, GPIO_OUT);
  }
  gpio_init(DRV_MISO);
  gpio_pull_up(DRV_MISO);  // see driver.h
  gpio_init(SEATED);
  gpio_pull_up(SEATED);
  adc_init();
  adc_gpio_init(26 + SUPPLY_ADC);
  adc_gpio_init(26 + SHUNT_ADC);
  while (!started) delay(1);
  const bool motorReady = startSensor(MOTOR), leverReady = startSensor(LEVER);
  sensorsReady = motorReady && leverReady;
  watchdog_enable(WATCHDOG_MS, true);
}

/// In RAM with the whole calculation (flatten), so that core 0 cannot push it out of the cache of the flash. Only small
/// functions stay there: multiplying and adding of the compiler, millis(), the queue and the watchdog. That is safe, as whoever writes the
/// flash parks this core first.
__attribute__((flatten)) void __not_in_flash_func(loop1)() {
  static uint32_t next = time_us_32(), steps = 0;
  static Raw in = {};  // what the driver says comes from the step before
  while ((int32_t)(time_us_32() - next) < 0) tight_loop_contents();
  const uint32_t start = time_us_32();
  if (start - next > STEP_US) {
    lateSteps++;
    next = start;
  }
  next += STEP_US;

  readSensors(in);
  in.volts = readAdc(SUPPLY_ADC) * VOLTS_PER_COUNT;
  in.amps = readAdc(SHUNT_ADC) * AMPS_PER_COUNT;
  in.volts -= in.amps * SHUNT;  // the module stands on the shunt
  const bool seated = !gpio_get(SEATED);
  const Coils coils = board.step(in, seated, millis());
  drive(coils, in);
  if (coils.on) gpio_xor_mask(1u << MOTOR_BEAT);  // only a finished step beats
  steps++;

  // Everything else has the rest of the step.
  if (board.needDriver) board.driverIs(startDriver(transfer));
  Message m;
  if (queue_try_remove(&inbox, &m)) {
    if (m.reg == HapticBus::CONTROL) board.take(m.control, millis());
    if (m.reg == HapticBus::FEEL) board.take(m.feel);
  }
  board.updating = updating;
  const int speed = aloneWanted;
  board.alone = speed >= 0;
  if (speed >= 0) board.aloneSpeed = ALONE[speed];
  static bool saving = false;
  if (board.save && !saving) saving = saveWanted = true;
  else if (saving && !saveWanted) saving = board.save = false;  // only this core clears it, so the motor waits until the flash is done
  while (hangWanted) tight_loop_contents();  // a test: the 74HC123 must switch the driver off, then the watchdog starts again
  if (millis() - loopMs < (busRests ? FLASH_MS : 500)) watchdog_update();  // both cores have to work
  controlSteps = steps;
  if (steps % 25 == 0) {
    const HapticBus::Status s = board.status(seated);
    critical_section_enter_blocking(&statusLock);
    fresh = s;
    critical_section_exit(&statusLock);
  }
  const uint32_t busy = time_us_32() - start;
  if (busy > longestUs) longestUs = busy;

  const int n = sampled;
  if (n < SAMPLES) {
    samples[n][0] = in.motor;
    samples[n][1] = in.lever;
    if (n + 1 == SAMPLES) dumpSamples = true;
    sampled = n + 1;
  }
  if (steps % 5 == 0) {
    const uint32_t w = written;
    const Rig& rig = board.rig;
    if (w - printed < RECORDS) {
      const float force = rig.mode == Mode::Run ? rig.lever.amps * (KT * RATIO / GRIP) : 0;
      records[w % RECORDS] = {steps / 5, rig.leverAngle, rig.motorAngle, force, rig.lever.speed, in.amps, rig.ohm, in.volts, (uint16_t)busy, (uint8_t)rig.mode};
      written = w + 1;
    } else {
      lostRecords++;
    }
  }
}

// ---- Core 0

void setup() {
  pinMode(LAMP, OUTPUT);
  queue_init(&inbox, sizeof(Message), 16);
  critical_section_init(&statusLock);
  Serial.begin(115200);
  LittleFS.begin();
  if (watchdog_enable_caused_reboot()) board.restarted();
  loadLearned();
  started = true;
  loopMs = millis();
  startBus();
}

void loop() {
  loopMs = millis();
  HapticBus::Status s;
  critical_section_enter_blocking(&statusLock);
  s = fresh;
  critical_section_exit(&statusLock);
  if (HapticBus::intact(HapticBus::STATUS, s)) {
    const uint32_t ints = save_and_disable_interrupts();
    status = s;
    restore_interrupts(ints);
  }
  if (saveWanted) {
    saveLearned();
    saveWanted = false;  // core 1 waits for this
  }
  takeUpdate();
  console();
  lamp();
}
