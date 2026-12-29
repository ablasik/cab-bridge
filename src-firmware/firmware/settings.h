// The settings in flash, as records that survive a firmware update.
//
// Each record is an id, a length and data. Never change what an id means and never reorder the fields of
// a lever: only add ids, or fields at the end. An older record then leaves the new fields at their
// defaults, and an unknown one is skipped.
// The 12th byte of a lever is not read: an old firmware for motors had its feels there. A lever module without a 13th byte was
// stored for the boards before the motors, whose raw values came from another sensor: it keeps its settings, but not its range.
#pragma once
#include <cstring>
#include "config.h"

namespace Settings {

constexpr int SIZE = 512;
constexpr char MARK[] = {'D', 'B', 'S', '1'};
constexpr int HEADER = 14;  // mark, length of the records, checksum, count
enum Id : uint8_t { LAYOUT = 1, GAMEPAD, BRIGHTNESS, LANGUAGE, DIRECTION, SSID, PASSWORD, KEY, DIM_LAMPS, GLOW, ASSIGNED, VOLUME, LEVER = 32 };  // LEVER + number

inline uint32_t checksum(const uint8_t* data, int length) {
  uint32_t h = 2166136261u;  // FNV-1a
  for (int i = 0; i < length; i++) h = (h ^ data[i]) * 16777619u;
  return h;
}

/// Write the settings to `out` of SIZE bytes. Returns the length in use. `count` grows with every save: the newer
/// of two copies has the higher one.
inline int write(const Config& c, uint8_t* out, uint32_t count = 0) {
  int n = HEADER;
  auto record = [&](uint8_t id, const void* data, int length) {
    out[n++] = id;
    out[n++] = (uint8_t)length;
    memcpy(out + n, data, length);
    n += length;
  };
  auto value = [&](uint8_t id, uint8_t v) { record(id, &v, 1); };
  value(LAYOUT, (uint8_t)c.layout);
  value(GAMEPAD, c.gamepad);
  value(BRIGHTNESS, c.brightness);
  value(DIM_LAMPS, c.dimLamps);
  value(GLOW, c.glow);
  value(VOLUME, c.volume);
  value(ASSIGNED, c.assigned);
  value(LANGUAGE, (uint8_t)c.language);
  value(DIRECTION, (uint8_t)c.direction);
  record(SSID, c.ssid, strlen(c.ssid));
  record(PASSWORD, c.pass, strlen(c.pass));
  record(KEY, c.key, strlen(c.key));
  for (int i = 0; i < LEVERS; i++) {
    const LeverConfig& l = c.levers[i];
    const uint8_t fields[] = {(uint8_t)l.source, l.points,        (uint8_t)l.low,  (uint8_t)(l.low >> 8), (uint8_t)l.neutral, (uint8_t)(l.neutral >> 8),
                              (uint8_t)l.high,   (uint8_t)(l.high >> 8), l.zone, l.emergency, l.brake, 0, l.feel, l.strength, l.damping};
    record(LEVER + i, fields, sizeof(fields));
  }
  const int length = n - HEADER;
  for (int i = 0; i < 4; i++) out[10 + i] = (uint8_t)(count >> 8 * i);
  const uint32_t sum = checksum(out + HEADER - 4, length + 4);
  memcpy(out, MARK, 4);
  out[4] = (uint8_t)length;
  out[5] = (uint8_t)(length >> 8);
  for (int i = 0; i < 4; i++) out[6 + i] = (uint8_t)(sum >> 8 * i);
  return n;
}

/// The `count` of a copy.
inline uint32_t age(const uint8_t* in) {
  uint32_t count = 0;
  for (int i = 0; i < 4; i++) count |= (uint32_t)in[10 + i] << 8 * i;
  return count;
}

/// Read settings of this or another firmware version into `c`. False when there are none.
inline bool read(Config& c, const uint8_t* in) {
  const int length = in[4] | in[5] << 8;
  if (memcmp(in, MARK, 4) || length > SIZE - HEADER) return false;
  uint32_t sum = 0;
  for (int i = 0; i < 4; i++) sum |= (uint32_t)in[6 + i] << 8 * i;
  if (sum != checksum(in + HEADER - 4, length + 4)) return false;

  c = Config();
  c.assigned = true;  // older versions did that before the first save
  const uint8_t *p = in + HEADER, *end = p + length;
  while (end - p >= 2 && end - p - 2 >= p[1]) {
    const uint8_t id = p[0], n = p[1];
    const uint8_t* d = p + 2;
    p = d + n;
    auto text = [&](char* to, size_t size) {
      memset(to, 0, size);
      memcpy(to, d, n < size ? n : size - 1);
    };
    if (id == SSID) text(c.ssid, sizeof(c.ssid));
    else if (id == PASSWORD) text(c.pass, sizeof(c.pass));
    else if (id == KEY) text(c.key, sizeof(c.key));
    else if (id >= LEVER && id < LEVER + LEVERS) {
      LeverConfig& l = c.levers[id - LEVER];
      if (n > 0) l.source = (Source)d[0];
      if (n > 1) l.points = d[1];
      if (n > 3) l.low = d[2] | d[3] << 8;
      if (n > 5) l.neutral = d[4] | d[5] << 8;
      if (n > 7) l.high = d[6] | d[7] << 8;
      if (n > 8) l.zone = d[8];
      if (n > 9) l.emergency = d[9];
      if (n > 10) l.brake = d[10];
      if (n >= 15) l.strength = d[13], l.damping = d[14];
      if (n > 12) l.feel = d[12];
      else if (isModule(l.source)) l.points = 0, l.low = l.neutral = l.high = 0, l.feel = l.usualFeel();
      l.normalizeCruise();  // Ignore a former neutral recorded at the S4 end stop.
      if (isModule(l.source) && !hasPlace(moduleOf(l.source))) l.source = Source::Off, l.points = 0;
    } else if (n > 0) {
      if (id == LAYOUT) c.layout = (Layout)d[0];
      if (id == GAMEPAD) c.gamepad = d[0];
      if (id == BRIGHTNESS) c.brightness = d[0];
      if (id == DIM_LAMPS) c.dimLamps = d[0];
      if (id == GLOW) c.glow = d[0];
      if (id == VOLUME) c.volume = d[0];
      if (id == ASSIGNED) c.assigned = d[0];
      if (id == LANGUAGE) c.language = d[0] ? Language::English : Language::Polish;
      if (id == DIRECTION && (d[0] == 0 || hasPlace(moduleOf((Source)d[0])))) c.direction = (Source)d[0];
    }
  }
  return true;
}

}  // namespace Settings
