// Network over USB on every board, Wi-Fi on the Pico 2 W, and the protocol stream for DragonBridge.
#pragma once
#include <Arduino.h>
#include "config.h"
#include "wifi.h"

namespace Net {
void begin();
void loop();
bool streamConnected();
/// Next byte DragonBridge sent over Wi-Fi, or -1.
int streamRead();
/// Send one line to DragonBridge, wherever it is connected. It waits up to a second while the link is busy.
void sendLine(const char* line, int length);
/// Open the controller's own Wi-Fi network, to enter the home network from a phone. False without Wi-Fi.
bool startSetup();
/// Password of that network, or nullptr while it is off. The screen shows it.
const char* setupPassword();
constexpr char USER[] = "dragonbridge";  // the name a browser asks for
constexpr char HOST[] = "dragonbridge";  // .local
constexpr char SETUP_NAME[] = "DragonBridge", SETUP_ADDRESS[] = "192.168.4.1";
/// `list` also reads the networks of the last search.
WifiView wifi(bool list);
/// Look for networks in range. The result is in wifi() some seconds later.
void scanWifi();
/// Try a network, and store it once it works. Until then the old one stays in the settings.
void joinWifi(const char* ssid, const char* pass);
void forgetWifi();
/// Another password for the desk on Wi-Fi. Every computer then needs the cable once more.
void newKey();
/// Whether the page may be used from there without the password of the desk.
bool trusted(const IPAddress& local, const IPAddress& remote);
String wifiStatus(Language language = Language::English);  // address, or why there is none
}
