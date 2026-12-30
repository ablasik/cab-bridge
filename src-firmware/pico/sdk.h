// What the firmware uses of the Pico SDK. bindgen makes the Rust side of it, see build.rs.
#include "class/hid/hid_device.h"
#include "class/net/net_device.h"
#include "hardware/adc.h"
#include "hardware/clocks.h"
#include "hardware/dma.h"
#include "hardware/flash.h"
#include "hardware/i2c.h"
#include "hardware/pwm.h"
#include "hardware/spi.h"
#include "hardware/structs/powman.h"
#include "hardware/structs/sio.h"
#include "hardware/structs/timer.h"
#include "hardware/uart.h"
#include "hardware/watchdog.h"
#include "pico/bootrom.h"
#include "pico/multicore.h"
#include "pico/rand.h"
#include "pico/stdlib.h"
#include "pico/unique_id.h"
#include "tusb.h"
#ifdef CYW43_WL_GPIO_LED_PIN
#include "pico/cyw43_arch.h"
#endif

// bindgen does not read macros with a cast or a function in them.
static inline i2c_inst_t *board_i2c(void) { return i2c0; }
static inline spi_inst_t *board_spi(void) { return spi1; }
static inline sio_hw_t *board_sio(void) { return sio_hw; }
static inline timer_hw_t *board_timer(void) { return timer_hw; }
static inline uint32_t board_reset(void) { return powman_hw->chip_reset; }
static inline bool board_reset_by_timer(void) { return watchdog_hw->reason & WATCHDOG_REASON_TIMER_BITS; }
static inline uint32_t board_flash_size(void) { return PICO_FLASH_SIZE_BYTES; }
static inline const uint8_t *board_flash(void) { return (const uint8_t *)XIP_BASE; }
extern char __bss_end__, __StackLimit, __StackTop;
static inline uint32_t board_heap(void) { return (uint32_t)(&__StackLimit - &__bss_end__); }
// Two small memories beside the large one. The SDK has the stacks there, and nothing else.
static inline uint32_t *board_stack(void) { return (uint32_t *)&__StackLimit; }
static inline uint32_t board_stack_size(void) { return (uint32_t)(&__StackTop - &__StackLimit); }
enum BoardReset {
  RESET_POWER_ON = POWMAN_CHIP_RESET_HAD_POR_BITS,
  RESET_RUN_PIN = POWMAN_CHIP_RESET_HAD_RUN_LOW_BITS,
  RESET_DEBUGGER = POWMAN_CHIP_RESET_HAD_DP_RESET_REQ_BITS | POWMAN_CHIP_RESET_HAD_RESCUE_BITS | POWMAN_CHIP_RESET_HAD_HZD_SYS_RESET_REQ_BITS,
  RESET_GLITCH = POWMAN_CHIP_RESET_HAD_GLITCH_DETECT_BITS,
  RESET_BROWNOUT = POWMAN_CHIP_RESET_HAD_BOR_BITS,
};
enum BoardUart { UART_BUSY = UART_UARTFR_BUSY_BITS, UART_FULL = UART_UARTFR_TXFF_BITS };
#ifdef CYW43_WL_GPIO_LED_PIN
enum BoardRadio { RADIO_HOME = CYW43_ITF_STA, RADIO_SETUP = CYW43_ITF_AP };
static inline uint32_t board_radio_awake(void) { return cyw43_pm_value(CYW43_NO_POWERSAVE_MODE, 200, 1, 1, 10); }
static inline uint32_t board_radio_country(void) { return CYW43_COUNTRY_WORLDWIDE; }
#endif
