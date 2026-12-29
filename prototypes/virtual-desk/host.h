// What the firmware needs from Arduino, the Pico SDK and its libraries, for a build on a Mac or Linux PC.
// crates/tools/src/firmware.rs puts this file in place of all those headers. Declarations only, the behaviour is in host.cpp.
#pragma once
#include <algorithm>
#include <cmath>
#include <cstdarg>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <functional>
#include <map>
#include <memory>
#include <mutex>
#include <string>
#include <type_traits>

// ---- Arduino

constexpr int LOW = 0, HIGH = 1, OUTPUT = 1, INPUT_PULLUP = 2, LED_BUILTIN = 64, NOPIN = 255;
using uint = unsigned;
constexpr long F_CPU = 150000000;
#define __no_inline_not_in_flash_func(name) name

// 32 bits as on the Pico, so they wrap after 49.7 days and 71 minutes.
uint32_t millis();
uint32_t micros();
void delay(uint32_t ms);
void pinMode(int pin, int mode);
void digitalWrite(int pin, int value);
int digitalRead(int pin);
int analogRead(int pin);
inline void analogWrite(int, int) {}
inline void analogReadResolution(int) {}
inline void noInterrupts() {}
inline void interrupts() {}

template <class A, class B> constexpr std::common_type_t<A, B> min(A a, B b) { return b < a ? b : a; }
template <class A, class B> constexpr std::common_type_t<A, B> max(A a, B b) { return a < b ? b : a; }
template <class T, class A, class B> constexpr std::common_type_t<T, A, B> constrain(T v, A low, B high) { return v < low ? low : v > high ? high : v; }

struct String : std::string {
  String(const char* text = "") : std::string(text) {}
  String(const std::string& text) : std::string(text) {}
  String(char c) : std::string(1, c) {}
  template <class T, std::enable_if_t<std::is_integral_v<T> && !std::is_same_v<T, char>, int> = 0> String(T v) : std::string(std::to_string(v)) {}
  String(float v, int digits) {
    char text[32];
    snprintf(text, sizeof(text), "%.*f", digits, v);
    assign(text);
  }
  int indexOf(char c) const { return find(c) == npos ? -1 : (int)find(c); }
  String substring(int from, int to) const { return substr(from, to - from); }
  bool equalsIgnoreCase(const String& other) const { return !strcasecmp(c_str(), other.c_str()); }
  long toInt() const { return atol(c_str()); }
  float toFloat() const { return (float)atof(c_str()); }
};

/// The USB serial port: a pseudo terminal.
struct UsbSerial {
  void begin(int);
  explicit operator bool();
  int available();
  int read();
  int availableForWrite();
  size_t write(const void* data, size_t length);
};
extern UsbSerial Serial;

struct TwoWire {
  void setSDA(int) {}
  void setSCL(int) {}
  void setClock(int) {}
  void setTimeout(int, bool) {}
  void begin() {}
  void beginTransmission(uint8_t address);
  void write(uint8_t value);
  void write(const uint8_t* data, size_t length);
  uint8_t endTransmission(bool stop = true);
  size_t requestFrom(uint8_t address, size_t length);
  int read();

  uint8_t address = 0;
  std::string out, in;
};
extern TwoWire Wire;

struct Rp2040 {
  void idleOtherCore();
  void resumeOtherCore();
  void wdt_begin(uint32_t ms);
  [[noreturn]] void reboot();
  [[noreturn]] void rebootToBootloader() { reboot(); }
  uint32_t hwrand32();
  int getFreeHeap() { return 200 * 1024; }
  int getTotalHeap() { return 400 * 1024; }
  enum resetReason_t { UNKNOWN_RESET, PWRON_RESET, RUN_PIN_RESET, SOFT_RESET, WDT_RESET, DEBUG_RESET, GLITCH_RESET, BROWNOUT_RESET };
  resetReason_t getResetReason() { return PWRON_RESET; }
};
using RP2040 = Rp2040;
extern Rp2040 rp2040;

// ---- Pico SDK

void watchdog_update();
inline void watchdog_disable() {}
constexpr int GPIO_DRIVE_STRENGTH_12MA = 3;
inline void gpio_set_drive_strength(uint, int) {}
constexpr int GPIO_FUNC_UART = 2, GPIO_FUNC_PWM = 4;
inline void gpio_set_function(uint, int) {}
inline void gpio_pull_up(uint) {}
inline void gpio_put(uint pin, bool on) { digitalWrite(pin, on); }
inline uint32_t time_us_32() { return micros(); }

inline uint pwm_gpio_to_slice_num(uint pin) { return pin / 2 % 8; }
inline void pwm_set_clkdiv_int_frac(uint, uint8_t, uint8_t) {}
void pwm_set_wrap(uint slice, uint16_t wrap);
inline void pwm_set_enabled(uint, bool) {}
void pwm_set_gpio_level(uint pin, uint16_t level);

/// RS-485: a frame goes out when the driver lets go of the bus.
struct uart_inst_t;
extern uart_inst_t *const uart0, *const uart1;
constexpr uint32_t UART_UARTFR_BUSY_BITS = 8;
struct UartData {
  uart_inst_t* uart;
  void operator=(uint32_t value);
};
struct uart_hw_t {
  UartData dr;
  uint32_t fr = 0;
};
uint uart_init(uart_inst_t*, uint baud);
uint uart_set_baudrate(uart_inst_t*, uint baud);
bool uart_is_readable(uart_inst_t*);
inline bool uart_is_writable(uart_inst_t*) { return true; }
char uart_getc(uart_inst_t*);
void uart_write_blocking(uart_inst_t*, const uint8_t* data, size_t length);
void uart_tx_wait_blocking(uart_inst_t*);
uart_hw_t* uart_get_hw(uart_inst_t*);

constexpr int FLASH_SECTOR_SIZE = 4096, FLASH_PAGE_SIZE = 256;
extern "C" uint8_t _FS_start;
#define XIP_BASE ((uintptr_t)&_FS_start)
void flash_range_erase(uint32_t offset, size_t length);
void flash_range_program(uint32_t offset, const uint8_t* data, size_t length);

using mutex_t = std::mutex;
#define auto_init_mutex(name) mutex_t name
inline void mutex_enter_blocking(mutex_t* m) { m->lock(); }
inline void mutex_exit(mutex_t* m) { m->unlock(); }

// ---- Gamepad, not simulated

struct {
  void begin() {}
  void use16bit() {}
  void useManualSend(bool) {}
  void X(int) {}
  void Y(int) {}
  void Z(int) {}
  void Zrotate(int) {}
  void sliderLeft(int) {}
  void sliderRight(int) {}
  void setButton(int, bool) {}
  void send_now() {}
} inline Joystick;

// ---- USB network, not simulated: begin() fails and the firmware goes on without it

using err_t = int;
constexpr err_t ERR_IF = -12;
constexpr err_t ERR_OK = 0;
struct pbuf {
  void* payload;
  uint16_t len;
};
struct netif;
using netif_linkoutput_fn = err_t (*)(netif*, pbuf*);
struct netif {
  netif_linkoutput_fn linkoutput;
  err_t (*input)(pbuf*, netif*);
  netif* next;
};
using netif_input_fn = err_t (*)(pbuf*, netif*);
inline netif* netif_list = nullptr;
inline uint32_t netif_ip4_addr(netif*) { return 0; }
inline uint32_t ip4_addr_get_u32(uint32_t address) { return address; }
struct async_context_t {};
struct async_when_pending_worker_t {
  void (*do_work)(async_context_t*, async_when_pending_worker_t*);
};
struct queue_t {};
inline err_t ethernet_input(pbuf*, netif*) { return 0; }
inline void pbuf_free(pbuf*) {}
inline uint queue_get_level(queue_t*) { return 0; }
inline bool queue_try_remove(queue_t*, pbuf**) { return false; }
inline bool tud_ready() { return false; }
inline void tud_connect() {}
inline void tud_disconnect() {}
struct LWIPMutex {
  LWIPMutex() {}
};

struct IPAddress {
  IPAddress(int a, int b, int c, int d) : number((uint32_t)a | b << 8 | c << 16 | (uint32_t)d << 24) {}
  operator uint32_t() const { return number; }
  String toString() const {
    char text[16];
    snprintf(text, sizeof(text), "%d.%d.%d.%d", number & 255, number >> 8 & 255, number >> 16 & 255, number >> 24);
    return text;
  }
  uint32_t number;
};
struct NCMEthernetlwIP {
  void config(IPAddress, IPAddress, IPAddress) {}
  bool begin() { return false; }
  netif* getNetIf() { return nullptr; }
  static void _call_irq(async_context_t*, async_when_pending_worker_t*) {}
  async_when_pending_worker_t _recv_irq_worker;
  queue_t _xmit_queue;
};

// ---- Wi-Fi of the Pico 2 W: a TCP server on this computer

#define PICO_CYW43_SUPPORTED 1
enum { WIFI_STA = 1, WIFI_AP, WIFI_AP_STA, WL_CONNECTED, WL_DISCONNECTED, ENC_TYPE_NONE };
enum { CYW43_LINK_JOIN = 1, CYW43_LINK_FAIL = -1, CYW43_LINK_NONET = -2, CYW43_LINK_BADAUTH = -3, CYW43_ITF_STA = 0 };
inline int cyw43_state;
int cyw43_wifi_link_status(int*, int);

struct Radio {
  void mode(int) {}
  void setHostname(const char*) {}
  void setTimeout(int) {}
  void beginNoBlock(const char* ssid, const char* pass);
  int beginAP(const char*, const char*) { return WL_CONNECTED; }
  int status();
  void end() { disconnect(); }
  void disconnect();
  IPAddress localIP() { return {127, 0, 0, 1}; }
  int RSSI() { return -60; }
  int RSSI(int) { return -60; }
  const char* SSID(int) { return "desk-home-network-of-32-letters!"; }
  int encryptionType(int) { return 0; }
  int scanComplete() { return 1; }
  void scanNetworks(bool) {}
};
inline Radio WiFi;

struct {
  bool begin(const char*) { return true; }
  void addService(const char*, const char*, int) {}
} inline MDNS;

struct WiFiClient {
  struct Socket;
  std::shared_ptr<Socket> socket;
  virtual ~WiFiClient() {}
  explicit operator bool() const { return socket != nullptr; }
  void setNoDelay(bool) {}
  void setTimeout(unsigned) {}
  bool stop(unsigned maxWaitMs);
  virtual uint8_t connected();
  virtual int available();
  virtual int read();
  int availableForWrite();
  virtual size_t write(const uint8_t* data, size_t length);
};
struct WiFiServer {
  explicit WiFiServer(int) {}
  void begin();
  WiFiClient accept();
  int listener = -1;
};

// ---- Web server: requests come from the control channel, the handlers of web.cpp answer them

enum HTTPMethod { HTTP_ANY, HTTP_GET, HTTP_POST };
enum HTTPAuthMethod { BASIC_AUTH };
/// Requests come over the cable, unless the form has "@home": then over the home network, with "@key" and "@login" as the two ways to
/// give the password.
struct WebServer {
  struct Client {
    bool home;
    IPAddress localIP() { return home ? WiFi.localIP() : IPAddress(192, 168, 7, 1); }
    IPAddress remoteIP() { return home ? IPAddress(127, 0, 0, 2) : IPAddress(192, 168, 7, 2); }
  };
  Client client() { return {hasArg("@home")}; }
  bool authenticate(const char* user, const char* password) { return arg("@login") == (std::string(user) + ":" + password).c_str(); }
  void requestAuthentication(HTTPAuthMethod, const char*, const String& text) { send(401, "", text); }
  explicit WebServer(int) {}
  void on(const char* path, std::function<void()> f) { handlers[path] = f; }
  void on(const char* path, HTTPMethod, std::function<void()> f) { handlers[path] = f; }
  void collectHeaders(const char*, const char*) {}
  void begin() {}
  void handleClient();
  /// "@host" is the name a browser asked for, "@foreign" a form of another site, which cannot add our header.
  String hostHeader() { return hasArg("@host") ? arg("@host") : String("192.168.7.1"); }
  String header(const char* name) { return !strcmp(name, "X-DragonBridge-Key") ? arg("@key") : String(hasArg("@foreign") ? "" : "1"); }
  bool hasArg(const String& name) { return args.count(name); }
  String arg(const String& name) { return hasArg(name) ? args[name] : String(); }
  void sendHeader(const char*, const char*) {}
  void send(int code, const char* type, const String& body);
  void send_P(int code, const char* type, const char* body) { send(code, type, body); }
  std::map<std::string, std::function<void()>> handlers;
  std::map<std::string, std::string> args;
};
template <typename Server> using WebServerTemplate = WebServer;

// ---- Screen: keeps the letters, not the pixels
#define DRAGON_SCREEN_TRACE 1

struct Print {
  virtual ~Print() {}
  virtual size_t write(uint8_t c) = 0;
  void print(const char* text) {
    while (*text) write((uint8_t)*text++);
  }
  void printf(const char* format, ...) {
    char text[128];
    va_list args;
    va_start(args, format);
    vsnprintf(text, sizeof(text), format, args);
    va_end(args);
    print(text);
  }
};
struct GFXcanvas16 : Print {
  GFXcanvas16(int, int, bool) {}
  size_t write(uint8_t c) override;
  void fillRect(int x, int y, int w, int h, uint16_t color);
  void fillRoundRect(int x, int y, int w, int h, int, uint16_t color) { fillRect(x, y, w, h, color); }
  void drawPixel(int, int, uint16_t) {}
  void drawFastVLine(int, int, int, uint16_t) {}
  void drawRect(int, int, int, int, uint16_t) {}
  void fillScreen(uint16_t color) { fillRect(0, 0, 480, 320, color); }
  void setCursor(int x, int y) { cursor_x = x, cursor_y = y; }
  void setTextColor(uint16_t c) { textcolor = textbgcolor = c; }
  void setTextColor(uint16_t c, uint16_t back) { textcolor = c, textbgcolor = back; }
  void setTextSize(int s) { textsize_x = s; }
  void setTextWrap(bool) {}
  uint16_t* getBuffer() { return buffer; }
  uint16_t* buffer = nullptr;
  int cursor_x = 0, cursor_y = 0, textsize_x = 1;
  uint16_t textcolor = 0, textbgcolor = 0;
};
struct {
  void setRX(int) {}
  void setSCK(int) {}
  void setTX(int) {}
  bool transferAsync(const void*, void*, size_t) { return true; }
  bool finishedAsync() { return true; }
  void transfer(const void*, void*, size_t) {}
} inline SPI1;
constexpr int ST7796S_BGR = 0;
struct Adafruit_ST7796S {
  template <class S> Adafruit_ST7796S(S*, int, int, int) {}
  virtual ~Adafruit_ST7796S() {}
  virtual void begin(uint32_t) {}
  void init(int, int, int, int, int) {}
  void setSPISpeed(uint32_t) {}
  void setRotation(int) {}
  void startWrite() {}
  void endWrite() {}
  void setAddrWindow(int, int, int, int) {}
};

void setup();
void loop();
void setup1();
void loop1();
