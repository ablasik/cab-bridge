// What the buzzer of the desk says: the safety systems, a new fault, and a song. Without hardware, so it is tested on the PC.
#pragma once
#include <cstdint>

struct Note {
  uint16_t hz, ms;  // 0 Hz is a pause
};

struct Tune {
  const char* name;
  const Note* notes;
  int count;
};

namespace Sound {

constexpr uint16_t LOUDEST = 2700;  // the buzzer MLT-8530 resonates here
constexpr uint16_t GAP_MS = 25;     // at the end of a note, so that two equal ones are heard apart

constexpr uint16_t C6 = 1047, D6 = 1175, E6 = 1319, F6 = 1397, FIS6 = 1480, G6 = 1568, A6 = 1760, B6 = 1976, C7 = 2093;
constexpr uint16_t EIGHTH = 160, QUARTER = 320, DOTTED = 480, HALF = 640, WHOLE = 1280;

// Both songs are from before 1900 and free to use.
constexpr Note MERRY_CHRISTMAS[] = {
    {D6, QUARTER}, {G6, QUARTER}, {G6, EIGHTH},    {A6, EIGHTH},  {G6, EIGHTH},  {FIS6, EIGHTH}, {E6, QUARTER}, {E6, QUARTER},
    {E6, QUARTER}, {A6, QUARTER}, {A6, EIGHTH},    {B6, EIGHTH},  {A6, EIGHTH},  {G6, EIGHTH},   {FIS6, QUARTER}, {D6, QUARTER},
    {D6, QUARTER}, {B6, QUARTER}, {B6, EIGHTH},    {C7, EIGHTH},  {B6, EIGHTH},  {A6, EIGHTH},   {G6, QUARTER}, {E6, QUARTER},
    {D6, EIGHTH},  {D6, EIGHTH},  {E6, QUARTER},   {A6, QUARTER}, {FIS6, QUARTER}, {G6, HALF},
};
constexpr Note JINGLE_BELLS[] = {
    {E6, QUARTER}, {E6, QUARTER}, {E6, HALF},    {E6, QUARTER}, {E6, QUARTER}, {E6, HALF},    {E6, QUARTER}, {G6, QUARTER}, {C6, DOTTED}, {D6, EIGHTH}, {E6, WHOLE},
    {F6, QUARTER}, {F6, QUARTER}, {F6, DOTTED},  {F6, EIGHTH},  {F6, QUARTER}, {E6, QUARTER}, {E6, QUARTER}, {E6, EIGHTH},  {E6, EIGHTH},
    {G6, QUARTER}, {G6, QUARTER}, {F6, QUARTER}, {D6, QUARTER}, {C6, WHOLE},
};
constexpr Note FAULT[] = {{2000, 150}, {1500, 150}, {2000, 150}, {1500, 300}};
constexpr Note SAMPLE[] = {{LOUDEST, 120}};

template <int N> constexpr Tune tune(const char* name, const Note (&notes)[N]) { return {name, notes, N}; }
constexpr Tune SONGS[] = {tune("Merry Christmas", MERRY_CHRISTMAS), tune("Jingle Bells", JINGLE_BELLS)};
constexpr int SONG_COUNT = sizeof(SONGS) / sizeof(SONGS[0]);
constexpr Tune FAULT_TUNE = tune("", FAULT), SAMPLE_TUNE = tune("", SAMPLE);

class Player {
public:
  void play(const Tune& next, uint32_t now) {
    if (&next == &FAULT_TUNE) {
      if (playing(FAULT_TUNE)) {
        pendingFault = true;
        return;
      }
    } else if (pendingFault || playing(FAULT_TUNE)) {
      return;
    }
    tune = &next;
    startMs = now;
  }
  void stop() { tune = nullptr; }
  bool playing(const Tune& which) const { return tune == &which; }

  /// The pitch now, or 0 for silence. SHP is a steady tone, the alerter (CA) a broken one. Both end what else plays.
  /// By the time since the start: a slow moment of the desk shortens a note, but the song keeps its beat.
  uint16_t pitch(uint32_t now, bool shp, bool ca) {
    if (shp || ca) {
      if (playing(FAULT_TUNE)) pendingFault = true;
      stop();
    }
    if (shp) return LOUDEST;
    if (ca) return now / 200 % 2 ? 0 : 2000;
    if (!tune && pendingFault) {
      pendingFault = false;
      play(FAULT_TUNE, now);
    }
    if (!tune) return 0;
    uint32_t at = now - startMs;
    for (int i = 0; i < tune->count; i++) {
      const Note& n = tune->notes[i];
      if (at < n.ms) return at < (uint32_t)n.ms - GAP_MS ? n.hz : 0;
      at -= n.ms;
    }
    stop();
    return 0;
  }

private:
  bool pendingFault = false;
  const Tune* tune = nullptr;
  uint32_t startMs = 0;
};

/// Notices a fault once, after it lasted: levers that find their zero and modules that start are none.
class FaultWatch {
public:
  static constexpr uint32_t LASTS_MS = 3000;

  // Debounce both edges separately for each input, even across millis() wrap.
  bool update(uint64_t faults, uint32_t now) {
    const uint64_t changed = faults ^ seen;
    seen = faults;
    bool alert = false;
    for (uint64_t bits = changed | (seen ^ reported); bits; bits &= bits - 1) {
      const int i = __builtin_ctzll(bits);
      const uint64_t bit = uint64_t{1} << i;
      if (changed & bit) sinceMs[i] = now;
      if (now - sinceMs[i] < LASTS_MS) continue;
      reported ^= bit;
      if (seen & bit) alert = true;
    }
    return alert;
  }

private:
  uint64_t seen = 0, reported = 0;
  uint32_t sinceMs[64] = {};
};

// 50% is the acoustic maximum. With R80 rated 500 mW, continuous SHP
// stays below 262 mW even at 5.25 V and 13 ohms minimum coil resistance.
constexpr uint32_t level(uint32_t period, uint8_t volume) {
  const uint32_t high = period * volume * volume / 20000;
  return !high && period && volume ? 1 : high;
}

}  // namespace Sound
