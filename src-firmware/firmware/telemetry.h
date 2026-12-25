// What the game reports, sent by DragonBridge for the screen. Format: docs/SERIAL-PROTOCOL.md.
#pragma once
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include "polish.h"
#include "protocol.h"

struct Telemetry {
  static constexpr int GAUGES = 3, LAMPS = 8, CONTROLS = 32;
  static constexpr uint32_t KEEP_MS = 3000;

  struct Gauge {
    char name[17] = "", text[13] = "";
    int permille = 0;
    uint8_t severity = 0;  // 0 normal, 1 warning, 2 critical
    uint32_t seenMs = 0;
    bool known = false;
  } gauges[GAUGES];

  struct Lamp {
    char name[13] = "";
    bool on = false;
    char color = 'w';
    uint32_t seenMs = 0;
    bool known = false;
  } warnings[LAMPS];

  /// A vehicle function the driver can operate from the screen.
  struct Control {
    char label[17] = "", value[9] = "";
    bool choice = false;   // pick a value with the knob, otherwise a press acts at once
    bool confirm = false;  // ask first
    uint32_t seenMs = 0;
    bool known = false;
  } controls[CONTROLS];

  /// Language DragonBridge asked for, as in config.h, or -1.
  int language = -1;

  /// Buttons with a lit lamp, 0 when nothing was heard for a while.
  uint64_t lamps(uint32_t now) const { return now - litMs < KEEP_MS ? lit : 0; }

  /// Whether a game may run. DragonBridge says so every second. When it is silent, the last word counts for a minute, and
  /// after the start of the desk it gets some time to come, as Wi-Fi needs it.
  bool driven(uint32_t now) const {
    if ((gameMs && now - gameMs < KEEP_MS) || known() || controlCount()) return true;
    if (heardMs && now - heardMs < KEEP_MS) return false;
    return gameMs ? now - gameMs < 60000 : now < 15000;
  }

  /// Whether a game was heard of. Right after the start of the desk nobody knows yet, but its user may calibrate a lever.
  bool playing(uint32_t now) const { return driven(now) && (gameMs || known() || controlCount()); }

  /// Settings of the headlight knob in the active profile, or 0.
  int knobPositions = 0;

  /// Short message, such as the name of the chosen light signal.
  char notice[39] = "";
  bool noticeNew = false;

  /// One received byte. A line that is damaged or unknown is ignored.
  void feed(char c, uint32_t now) {
    if (c != '\n') {
      if (length < (int)sizeof(line) - 1) line[length++] = c;
      else overflow = true;
      return;
    }
    line[length] = 0;
    if (!overflow) parse(now);
    length = 0;
    overflow = false;
  }

  /// Forget what was not repeated, so old values never look current.
  void expire(uint32_t now) {
    for (Gauge& g : gauges) g.known = g.known && now - g.seenMs < KEEP_MS;
    for (Lamp& l : warnings) l.known = l.known && now - l.seenMs < KEEP_MS;
    for (Control& c : controls) c.known = c.known && now - c.seenMs < KEEP_MS;
  }

  /// Controls come without gaps, so the first missing one ends the list.
  int controlCount() const {
    int n = 0;
    while (n < CONTROLS && controls[n].known) n++;
    return n;
  }

  /// Bit per known gauge and lamp: the layout of the drive page depends on it.
  uint32_t known() const {
    uint32_t mask = 0;
    for (int i = 0; i < GAUGES; i++) mask |= (uint32_t)gauges[i].known << i;
    for (int i = 0; i < LAMPS; i++) mask |= (uint32_t)warnings[i].known << (GAUGES + i);
    return mask;
  }

private:
  char line[128];
  int length = 0;
  uint64_t lit = 0;
  uint32_t litMs = 0, gameMs = 0, heardMs = 0;
  bool overflow = false;

  void parse(uint32_t now) {
    char* end = strstr(line, "|C,");
    if (line[0] != '$' || !end) return;
    char sum[5];
    snprintf(sum, sizeof(sum), "%04X", crc16(line, end - line));
    if (strcmp(end + 3, sum)) return;
    *end = 0;
    heardMs = now ? now : 1;

    if (!strncmp(line, "$N,", 3)) {
      copyText(notice, sizeof(notice), line + 3);
      noticeNew = true;
      return;
    }

    if (!strcmp(line, "$T,pl") || !strcmp(line, "$T,en")) {
      language = line[3] == 'p' ? 0 : 1;
      return;
    }

    if (!strcmp(line, "$S,1")) {
      gameMs = now ? now : 1;
      return;
    }

    if (!strncmp(line, "$B,", 3)) {
      lit = strtoull(line + 3, nullptr, 16);
      litMs = now;
      return;
    }

    if (!strncmp(line, "$K,", 3)) {
      const int positions = atoi(line + 3);
      if (positions >= 2 && positions <= 64) knobPositions = positions;
      return;
    }

    char* field[6];
    int n = 0;
    for (char* p = line; p && n < 6; n++) {
      field[n] = p;
      p = strchr(p, ',');
      if (p) *p++ = 0;
    }
    const int slot = n > 1 ? atoi(field[1]) : -1;
    if (!strcmp(field[0], "$G") && n == 6 && slot >= 0 && slot < GAUGES) {
      Gauge& g = gauges[slot];
      const int part = atoi(field[2]);
      g.permille = part < 0 ? 0 : part > 1000 ? 1000 : part;
      g.severity = (uint8_t)atoi(field[3]);
      copyText(g.text, sizeof(g.text), field[4]);
      copyText(g.name, sizeof(g.name), field[5]);
      g.seenMs = now;
      g.known = true;
    } else if (!strcmp(field[0], "$L") && n == 5 && slot >= 0 && slot < LAMPS) {
      Lamp& l = warnings[slot];
      l.on = field[2][0] == '1';
      l.color = field[3][0];
      copyText(l.name, sizeof(l.name), field[4]);
      l.seenMs = now;
      l.known = true;
    } else if (!strcmp(field[0], "$M") && n == 6 && slot >= 0 && slot < CONTROLS) {
      Control& c = controls[slot];
      c.choice = field[2][0] == 'e';
      c.confirm = field[3][0] == '1';
      copyText(c.value, sizeof(c.value), field[4]);
      copyText(c.label, sizeof(c.label), field[5]);
      c.seenMs = now;
      c.known = true;
    }
  }
};
