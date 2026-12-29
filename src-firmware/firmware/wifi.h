// Wi-Fi: what the settings page shows, and who gets in. No hardware, so it is tested on the PC.
#pragma once
#include <algorithm>
#include <cstdint>
#include <cstring>
#include <string>
#include <vector>
#include "protocol.h"

struct WifiNetwork {
  std::string name;
  int rssi;  // dBm
  bool open;

  /// Signal as 1 to 4 bars.
  static int bars(int rssi) { return rssi >= -55 ? 4 : rssi >= -65 ? 3 : rssi >= -75 ? 2 : 1; }
};

enum class WifiProblem : uint8_t { None, WrongPassword, NotFound, NoAnswer };

struct WifiView {
  bool possible = false;  // this board has Wi-Fi
  bool setup = false;     // the desk's own network is on, to enter the home network from a phone
  bool scanning = false;
  bool joining = false, connected = false;
  std::string name;       // network in use or being tried
  std::string address;
  int rssi = 0;
  WifiProblem problem = WifiProblem::None;  // of the last network that was tried
  std::string failed;                       // its name
  std::vector<WifiNetwork> found;
};

/// The networks as a phone lists them: every name once, the strongest first, hidden ones left out. Only eight: the page with
/// all of them has to fit into the memory beside the picture of the display.
inline std::vector<WifiNetwork> tidy(std::vector<WifiNetwork> all) {
  std::sort(all.begin(), all.end(), [](const WifiNetwork& a, const WifiNetwork& b) { return a.rssi > b.rssi; });
  std::vector<WifiNetwork> out;
  for (const WifiNetwork& n : all) {
    const bool known = std::any_of(out.begin(), out.end(), [&](const WifiNetwork& o) { return o.name == n.name; });
    if (!n.name.empty() && !known && out.size() < 8) out.push_back(n);
  }
  return out;
}

/// Whether a request came over a network of the desk itself, the USB cable or its setup network, and not over the home network. The
/// stack also answers there to the address the desk has in the other one, so both ends count. Addresses as lwIP keeps them,
/// `own` is the desk in that network and `home` its address in the home network, 0 without one.
inline bool ownNetwork(uint32_t own, uint32_t local, uint32_t remote, uint32_t home) {
  constexpr uint32_t NET = 0x00FFFFFF;  // the first three numbers
  return local == own && (remote & NET) == (own & NET) && (home & NET) != (own & NET);
}

/// Whether an Ethernet packet is sent to this IPv4 address, as lwIP keeps it.
inline bool isFor(uint32_t address, const uint8_t* packet, size_t length) {
  return length >= 34 && packet[12] == 0x08 && packet[13] == 0x00 && !memcmp(packet + 30, &address, 4);
}

/// What the web server must not read on. It takes a request apart before anybody is asked for the password: a form in parts that ends
/// early keeps it in a loop for ever, and every "&" costs memory.
class RequestGuard {
public:
  bool refused() const { return bad; }
  void feed(char c) {
    static constexpr char PARTS[] = "multipart/";
    c = c >= 'A' && c <= 'Z' ? c + 32 : c;
    at = c == PARTS[at] ? at + 1 : c == PARTS[0];
    if (!PARTS[at]) bad = true, at = 0;
    if (c == '&' && ++fields > 200) bad = true;
  }

private:
  bool bad = false;
  int at = 0, fields = 0;
};

/// Without an early end, so that the time does not tell how much was right. An empty key fits nothing.
inline bool sameKey(const char* key, const char* given) {
  const size_t n = strlen(key);
  if (!n || strlen(given) != n) return false;
  uint8_t wrong = 0;
  for (size_t i = 0; i < n; i++) wrong |= key[i] ^ given[i];
  return !wrong;
}

/// The first line on port 7070 has to be $W,<key>. Until then the desk sends nothing and does nothing.
class StreamDoor {
 public:
  enum class Is { Waiting, Open, Refused };

  void close() { state = Is::Waiting, n = 0; }
  Is is() const { return state; }
  Is feed(char c, const char* key) {
    if (state != Is::Waiting) return state;
    if (c != '\n') {
      if (n + 1 >= (int)sizeof(line)) return state = Is::Refused;
      line[n++] = c;
      return state;
    }
    line[n] = 0;
    char right[sizeof(line)];
    const int end = finishLine(right, sizeof(right), snprintf(right, sizeof(right), "$W,%s", key));
    right[end - 1] = 0;  // without the line end
    return state = *key && sameKey(right, line) ? Is::Open : Is::Refused;
  }

 private:
  char line[40];
  int n = 0;
  Is state = Is::Waiting;
};
