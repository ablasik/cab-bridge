#include "wires.h"
#include <Arduino.h>
#include <hardware/uart.h>
#include "config.h"

using namespace PlatformPins;

namespace {
static_assert(DE[0] == 18 && DE[1] == 3, "standStill() has them as numbers");
constexpr uint32_t SLOW_HZ = 115200, FAST_HZ = 1000000;  // the bootloader finds out the first one by itself, up to 250000 (tmc9660.pdf p. 73)
constexpr uint32_t REPEAT_US = 8000;                     // while core 1 stands still, a third of the heartbeat
inline uart_inst_t* port(int side) { return side ? uart1 : uart0; }
}  // namespace

void DeskWires::begin() {
  for (int line = 0; line < 2; line++) {
    pinMode(RUN[line], OUTPUT);
    digitalWrite(RUN[line], LOW);
  }
  for (int side = 0; side < SIDES; side++) {
    pinMode(DE[side], OUTPUT);
    digitalWrite(DE[side], LOW);
    uart_init(port(side), SLOW_HZ);
    gpio_set_function(TX[side], GPIO_FUNC_UART);
    gpio_set_function(RX[side], GPIO_FUNC_UART);
    gpio_pull_up(RX[side]);  // nobody drives this line while the desk sends
  }
}

/// Waits until the frame is out, 90 us with 1 Mbit/s: the chip answers soon after it, and the bus has to be free by then.
void DeskWires::send(int side, const uint8_t* data, int n, bool fast) {
  uart_inst_t* const uart = port(side);
  if (fast != isFast[side]) uart_set_baudrate(uart, (isFast[side] = fast) ? FAST_HZ : SLOW_HZ);
  while (uart_is_readable(uart)) uart_getc(uart);
  gpio_put(DE[side], true);
  uart_write_blocking(uart, data, n);
  uart_tx_wait_blocking(uart);
  gpio_put(DE[side], false);
}

int DeskWires::receive(int side, uint8_t* data, int most) {
  int n = 0;
  while (n < most && uart_is_readable(port(side))) data[n++] = uart_getc(port(side));
  return n;
}

void DeskWires::run(int line, bool on) { digitalWrite(RUN[line], on); }

void __no_inline_not_in_flash_func(DeskWires::standStill)(const volatile bool& wanted, volatile bool& standing) {
  uint32_t sentUs = time_us_32() - REPEAT_US;
  standing = true;
  while (wanted) {
    if (time_us_32() - sentUs < REPEAT_US) continue;
    sentUs = time_us_32();
    for (int i = 0; i < MOTORS_PER_SIDE; i++) {
      for (int side = 0; side < SIDES; side++) {
        if (i >= count[side]) continue;
        uart_inst_t* const uart = side ? uart1 : uart0;
        const uint32_t pin = side ? 3 : 18;  // DE[side], but that table is in the flash
        gpio_put(pin, true);
        for (int k = 0; k < Tmc::BYTES; k++) {
          while (!uart_is_writable(uart)) {}
          uart_get_hw(uart)->dr = frames[side][i][k];
        }
        while (uart_get_hw(uart)->fr & UART_UARTFR_BUSY_BITS) {}
        gpio_put(pin, false);
      }
      const uint32_t us = time_us_32();
      while (time_us_32() - us < 400) {}  // the answer of the first module
    }
  }
  standing = false;
}
