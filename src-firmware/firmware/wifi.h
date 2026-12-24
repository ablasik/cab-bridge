// What the settings page shows about Wi-Fi. No hardware, so it is tested on the PC.
#pragma once
#include <algorithm>
#include <string>
#include <vector>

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

/// The networks as a phone lists them: every name once, the strongest first, hidden ones left out.
inline std::vector<WifiNetwork> tidy(std::vector<WifiNetwork> all) {
  std::sort(all.begin(), all.end(), [](const WifiNetwork& a, const WifiNetwork& b) { return a.rssi > b.rssi; });
  std::vector<WifiNetwork> out;
  for (const WifiNetwork& n : all) {
    const bool known = std::any_of(out.begin(), out.end(), [&](const WifiNetwork& o) { return o.name == n.name; });
    if (!n.name.empty() && !known && out.size() < 20) out.push_back(n);
  }
  return out;
}
