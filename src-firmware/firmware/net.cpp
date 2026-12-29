#include "net.h"
#include <NCMEthernetlwIP.h>
#include <SimpleMDNS.h>
#include <WiFi.h>
#include <tusb.h>
#include "app.h"
#include "display.h"
#include "dhcp.h"
#include "inputs.h"
#include "web.h"

namespace {

/// Without letters that look alike.
void randomPassword(char* out, size_t size) {
  static constexpr char LETTERS[] = "abcdefghjkmnpqrstuvwxyz23456789";
  for (size_t i = 0; i + 1 < size; i++) out[i] = LETTERS[rp2040.hwrand32() % (sizeof(LETTERS) - 1)];
  out[size - 1] = 0;
}

#ifdef PICO_CYW43_SUPPORTED
constexpr int PICO_5V = 64 + 2;  // pins from 64 on belong to the radio chip
#else
constexpr int PICO_5V = 24;
#endif

constexpr uint16_t STREAM_PORT = 7070;

NCMEthernetlwIP usb;
WiFiServer streamServer(STREAM_PORT);
WiFiClient stream;
uint32_t sentFrame = 0;
uint32_t heardMs = 0;  // the last byte of the stream
StreamDoor door;
char setupPass[13] = "";  // set while the setup network is on

// The USB network library retries an unsent packet without a pause, so without a PC on the cable
// (charger, or Windows 10 without the driver) it would take this whole core. Send only after the PC
// has spoken, and drop what cannot leave.
bool pcTalks = false;
netif_linkoutput_fn sendToUsb;

err_t usbInput(pbuf* p, netif* n) {
  pcTalks = true;
  return ethernet_input(p, n);
}

err_t usbOutput(netif* n, pbuf* p) {
  if (!tud_ready()) pcTalks = false;
  return pcTalks ? sendToUsb(n, p) : ERR_IF;
}

void usbWork(async_context_t* context, async_when_pending_worker_t* worker) {
  constexpr uint32_t STUCK_MS = 100;
  static uint32_t movedMs = 0;
  static uint waiting = 0;
  const uint level = queue_get_level(&usb._xmit_queue);
  if (level == 0 || level != waiting) movedMs = millis();
  waiting = level;
  if (!tud_ready() || millis() - movedMs > STUCK_MS) {
    pbuf* p;
    while (queue_try_remove(&usb._xmit_queue, &p)) pbuf_free(p);
  }
  NCMEthernetlwIP::_call_irq(context, worker);
}

#ifdef PICO_CYW43_SUPPORTED
// ---- The home network

// The stack takes a packet for the address of the cable from the air as well, and whoever comes over the cable needs no password.
netif_input_fn homeInput;

err_t fromTheAir(pbuf* p, netif* n) {
  const uint32_t cable = IPAddress(192, 168, 7, 1);
  if (isFor(cable, (const uint8_t*)p->payload, p->len) && ip4_addr_get_u32(netif_ip4_addr(n)) != cable) {
    pbuf_free(p);
    return ERR_OK;
  }
  return homeInput(p, n);
}

/// Every start of the Wi-Fi makes its interface anew.
void guardAir() {
  LWIPMutex lock;
  for (netif* n = netif_list; n; n = n->next) {
    if (n == usb.getNetIf() || n->input == fromTheAir) continue;
    homeInput = n->input;
    n->input = fromTheAir;
  }
}

struct {
  char ssid[sizeof(Config::ssid)] = "", pass[sizeof(Config::pass)] = "";  // the Wi-Fi library keeps the pointers
  uint32_t startedMs = 0;
  int tries = 0;
  bool active = false;  // no result yet
} attempt;
WifiProblem problem = WifiProblem::None;
char failed[sizeof(Config::ssid)] = "";
uint32_t scanMs = 0;     // start of the last search, 0 = none
uint32_t endSetupMs = 0; // when to leave the setup network, 0 = not planned

void join(const char* ssid, const char* pass) {
  if (ssid != attempt.ssid) {
    snprintf(attempt.ssid, sizeof(attempt.ssid), "%s", ssid);
    snprintf(attempt.pass, sizeof(attempt.pass), "%s", pass);
    attempt.tries = 0;
  }
  attempt.tries++;
  attempt.active = true;
  attempt.startedMs = millis();
  // The setup network stays, so the phone sees the result.
  WiFi.mode(setupPass[0] ? WIFI_AP_STA : WIFI_STA);
  WiFi.setHostname(Net::HOST);
  WiFi.setTimeout(3000);  // an open network that is away would block this core for so long
  WiFi.beginNoBlock(attempt.ssid, attempt.pass[0] ? attempt.pass : nullptr);
}

/// Why there is no connection yet, None while it is still possible.
WifiProblem joinProblem() {
  switch (cyw43_wifi_link_status(&cyw43_state, CYW43_ITF_STA)) {
    case CYW43_LINK_BADAUTH: return WifiProblem::WrongPassword;
    case CYW43_LINK_NONET: return WifiProblem::NotFound;
    case CYW43_LINK_FAIL: return WifiProblem::NoAnswer;
    default: return millis() - attempt.startedMs > 20000 ? WifiProblem::NoAnswer : WifiProblem::None;
  }
}

void joinLoop() {
  if (WiFi.status() == WL_CONNECTED) {
    attempt.active = false;
    problem = WifiProblem::None;
    // Stored only now: a wrong password never replaces a network that works.
    if (strcmp(App::config.ssid, attempt.ssid) || strcmp(App::config.pass, attempt.pass)) {
      memcpy(App::config.ssid, attempt.ssid, sizeof(attempt.ssid));
      memcpy(App::config.pass, attempt.pass, sizeof(attempt.pass));
      App::save();
    }
    if (setupPass[0]) endSetupMs = millis() + 20000;
    return;
  }
  const WifiProblem p = joinProblem();
  if (p == WifiProblem::None) return;
  if (attempt.tries < 2 && p != WifiProblem::WrongPassword) return join(attempt.ssid, attempt.pass);  // a busy network is missed at times
  attempt.active = false;
  problem = p;
  memcpy(failed, attempt.ssid, sizeof(failed));
}

void wifiLoop() {
  constexpr uint32_t RETRY_MS = 15000;
  static uint32_t triedMs = 0;
  static bool mdnsStarted = false;
  if (!App::config.key[0]) Net::newKey();
  guardAir();
  if (attempt.active) {
    joinLoop();
    triedMs = millis();
    return;
  }
  if (setupPass[0]) {
    static bool ended = false;
    // Not in a game: after the restart the levers look for their zero.
    if (endSetupMs && !ended && (int32_t)(millis() - endSetupMs) > 0 && !Display::gameRuns()) {
      ended = true;
      App::restartSoon();
    }
    return;
  }
  if (App::config.ssid[0] && WiFi.status() == WL_CONNECTED) {
    if (!mdnsStarted) {
      mdnsStarted = MDNS.begin(Net::HOST);
      MDNS.addService("http", "tcp", 80);
    }
    return;
  }
  // A search on the page and a new attempt would disturb each other.
  if ((triedMs && millis() - triedMs < RETRY_MS) || Net::wifi(false).scanning) return;
  triedMs = millis();
  if (App::config.ssid[0]) join(App::config.ssid, App::config.pass);
  else if (App::config.layout == Layout::Platform) Net::startSetup();  // only with a screen: the password has to be shown somewhere
}
#else
void wifiLoop() {}
#endif

int emptyQueue = 0;

/// One short line to whoever is there, before the stream belongs to it.
void tell(WiFiClient& client, const char* what) {
  char line[FRAME_SIZE];
  const int n = finishLine(line, sizeof(line), snprintf(line, sizeof(line), "$W,%s", what));
  client.write((const uint8_t*)line, n);
}

/// Unanswered data must stay small. A write to a full queue waits for seconds, and after a lost
/// connection that would freeze this core.
bool streamBusy() {
  constexpr int MAX_UNANSWERED = 8 * FRAME_SIZE;
  return emptyQueue - stream.availableForWrite() > MAX_UNANSWERED;
}

/// Lines for DragonBridge. Frames may be skipped, what the driver did on the screen may not. But after a second it is
/// too old to be done: the link counts as lost then. All of them go, the new ones too: "start choosing", "turn" and
/// "press" belong together, and the rest of them could choose another value than the screen showed.
struct Lines {
  static constexpr uint32_t OLD_MS = 1000;
  static constexpr int SIZE = 256 - FRAME_SIZE;  // what the USB library takes at once, with room for a frame
  std::string text;
  uint32_t sinceMs = 0;  // age of the first one

  void add(const char* line, int length) {
    if (text.empty()) sinceMs = millis();
    if ((int)text.size() + length <= SIZE) text.append(line, length);
  }
  void expire(bool open) {
    if (!open || millis() - sinceMs > OLD_MS) text.clear();
  }
} usbLines, streamLines;

/// The app learns the password over the cable.
void tellKey() {
  static Rhythm often(2000);
  if (!App::config.key[0] || !Serial || !often.due(millis())) return;
  char line[FRAME_SIZE];
  usbLines.add(line, finishLine(line, sizeof(line), snprintf(line, sizeof(line), "$W,%s", App::config.key)));
}

void sendLines() {
  usbLines.expire((bool)Serial);
  streamLines.expire(Net::streamConnected());
  // Frames fill the buffer when nobody reads: a line in the rest of it would come out much later.
  if (!usbLines.text.empty() && Serial.availableForWrite() >= (int)usbLines.text.size() + FRAME_SIZE) {
    Serial.write(usbLines.text.data(), usbLines.text.size());
    usbLines.text.clear();
  }
  if (!streamLines.text.empty() && !streamBusy()) {
    stream.write((const uint8_t*)streamLines.text.data(), streamLines.text.size());
    streamLines.text.clear();
  }
}

void streamLoop() {
  constexpr uint32_t LOST_MS = 3000;
  static uint32_t movedMs = 0;

  if (WiFiClient next = streamServer.accept()) {
    // One DragonBridge at a time: another program in the network must not take its place. One that is gone is silent.
    if (Net::streamConnected() && millis() - heardMs < LOST_MS) {
      tell(next, "busy");
      next.stop(50);
      return;
    }
    stream.stop(1);
    door.close();
    streamLines.text.clear();
    stream = next;
    stream.setNoDelay(true);
    emptyQueue = stream.availableForWrite();
    movedMs = millis();
  }
  if (!Net::streamConnected()) return;
  if (streamBusy()) {
    if (millis() - movedMs > LOST_MS) stream.stop(1);
    return;  // skip frames: a late position is worse than a missing one
  }
  movedMs = millis();
  const InputState s = Inputs::snapshot();
  if (s.frames == sentFrame) return;
  sentFrame = s.frames;
  stream.write((const uint8_t*)s.frame, strlen(s.frame));
}

/// A device with its own supply may pull up a data line only while a computer is there. The socket DATA reports that through
/// the main board, the own socket of the Pico through the 5 V in it.
void joinComputer() {
  static Rhythm looks(100);
  static bool joined = true;
  if (!looks.due(millis())) return;
  const bool wanted = !Inputs::snapshot().dataSocketEmpty || digitalRead(PICO_5V);
  if (wanted == joined) return;
  joined = wanted;
  if (joined) tud_connect();
  else tud_disconnect();
}

}  // namespace

void Net::begin() {
  const IPAddress ip(192, 168, 7, 1);
  usb.config(ip, ip, IPAddress(255, 255, 255, 0));
  if (usb.begin()) {
    LWIPMutex lock;
    netif* n = usb.getNetIf();
    sendToUsb = n->linkoutput;
    n->linkoutput = usbOutput;
    n->input = usbInput;
    usb._recv_irq_worker.do_work = usbWork;
    dhcpBeginUsb(n);
  }

  Web::begin();
  streamServer.begin();
}

void Net::loop() {
  joinComputer();
  wifiLoop();
  Web::loop();
  tellKey();
  sendLines();
  streamLoop();
}

bool Net::startSetup() {
#ifdef PICO_CYW43_SUPPORTED
  if (setupPass[0]) return true;
  char pass[sizeof(setupPass)];
  randomPassword(pass, sizeof(pass));  // another one at every start

  auto yield = [](bool on) {
    LWIPMutex lock;
    dhcpUsbYield(on);
  };
  attempt.active = false;
  WiFi.end();
  WiFi.mode(WIFI_AP);
  yield(true);
  const bool ok = WiFi.beginAP(SETUP_NAME, pass) == WL_CONNECTED;
  yield(false);
  if (ok) memcpy(setupPass, pass, sizeof(pass));
  return ok;
#else
  return false;
#endif
}

const char* Net::setupPassword() { return setupPass[0] ? setupPass : nullptr; }

bool Net::streamConnected() { return door.is() == StreamDoor::Is::Open && stream.connected(); }

void Net::sendLine(const char* line, int length) {
  usbLines.add(line, length);
  streamLines.add(line, length);
}

int Net::streamRead() {
  while (stream.available()) {
    const int c = stream.read();
    if (c < 0) break;
    heardMs = millis();
    if (door.is() == StreamDoor::Is::Open) return c;
    const StreamDoor::Is now = door.feed((char)c, App::config.key);
    if (now == StreamDoor::Is::Waiting) continue;
    tell(stream, now == StreamDoor::Is::Open ? "ok" : "no");
    if (now == StreamDoor::Is::Refused) {
      stream.stop(50);
      break;
    }
  }
  return -1;
}

WifiView Net::wifi(bool list) {
  WifiView v;
#ifdef PICO_CYW43_SUPPORTED
  v.possible = true;
  v.setup = setupPass[0];
  v.joining = attempt.active;
  v.name = attempt.active ? attempt.ssid : App::config.ssid;
  // In the setup network alone the library calls itself connected.
  v.connected = !attempt.active && App::config.ssid[0] && (!v.setup || endSetupMs) && WiFi.status() == WL_CONNECTED;
  if (v.connected) {
    v.address = WiFi.localIP().toString().c_str();
    // The radio is asked for it, so not several times a second.
    static uint32_t rssiMs = 0;
    static int rssi = 0;
    if (!rssi || millis() - rssiMs > 3000) {
      rssiMs = millis();
      rssi = WiFi.RSSI();
    }
    v.rssi = rssi;
  }
  v.problem = problem;
  v.failed = failed;
  const int count = scanMs ? WiFi.scanComplete() : 0;
  v.scanning = count < 0 && millis() - scanMs < 10000;
  for (int i = 0; list && i < count; i++) {
    char name[33] = "";
    memcpy(name, WiFi.SSID(i), 32);  // 32 letters have no end mark there
    v.found.push_back({name, (int)WiFi.RSSI(i), WiFi.encryptionType(i) == ENC_TYPE_NONE});
  }
  v.found = tidy(v.found);
#endif
  (void)list;
  return v;
}

void Net::scanWifi() {
#ifdef PICO_CYW43_SUPPORTED
  if (attempt.active || wifi(false).scanning) return;
  scanMs = max(millis(), 1ul);
  WiFi.scanNetworks(true);
#endif
}

void Net::joinWifi(const char* ssid, const char* pass) {
#ifdef PICO_CYW43_SUPPORTED
  problem = WifiProblem::None;
  endSetupMs = 0;
  join(ssid, pass);
#endif
  (void)ssid, (void)pass;
}

void Net::forgetWifi() {
#ifdef PICO_CYW43_SUPPORTED
  attempt.active = false;
  problem = WifiProblem::None;
  memset(App::config.ssid, 0, sizeof(App::config.ssid));
  memset(App::config.pass, 0, sizeof(App::config.pass));
  App::save();
  if (!setupPass[0]) WiFi.disconnect();
#endif
}

void Net::newKey() {
  randomPassword(App::config.key, sizeof(App::config.key));
  App::save();
  stream.stop(1);
  door.close();
}

bool Net::trusted(const IPAddress& local, const IPAddress& remote) {
  IPAddress home(0, 0, 0, 0), setup(0, 0, 0, 0);
#ifdef PICO_CYW43_SUPPORTED
  if (wifi(false).connected) home = WiFi.localIP();
  if (setupPass[0]) setup = IPAddress(192, 168, 4, 1);  // SETUP_ADDRESS
#endif
  return ownNetwork(IPAddress(192, 168, 7, 1), local, remote, home) || ((uint32_t)setup && ownNetwork(setup, local, remote, home));
}

String Net::wifiStatus(Language language) {
  const bool polish = language == Language::Polish;
  const WifiView v = wifi(false);
  if (!v.possible) return polish ? "brak w tej płytce" : "not on this board";
  if (v.connected) return v.address.c_str();
  if (v.joining) return polish ? "łączy się" : "connecting";
  if (v.problem == WifiProblem::WrongPassword) return polish ? "złe hasło" : "wrong password";
  if (v.problem == WifiProblem::NotFound) return polish ? "sieć poza zasięgiem" : "network not in range";
  if (v.problem == WifiProblem::NoAnswer) return polish ? "sieć nie odpowiada" : "network does not answer";
  if (v.setup) return polish ? "czeka na ustawienie" : "waiting for setup";
  return App::config.ssid[0] ? polish ? "łączy się" : "connecting" : polish ? "nie ustawione" : "not set up";
}
