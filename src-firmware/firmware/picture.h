// Finds the parts of a picture that changed, so that only they go to the display. No hardware, so it can be tested on a PC.
#pragma once
#include <cstdint>
#include <cstring>

struct Area {
  int x, y, w, h;
};

/// The picture is cut into tiles of 16 x 8 pixels, about a letter. Of each tile it keeps a sum of what the display shows.
template <int WIDTH, int HEIGHT>
class ChangedTiles {
public:
  static constexpr int TILE_W = 16, TILE_H = 8, COLUMNS = WIDTH / TILE_W, ROWS = HEIGHT / TILE_H;
  static constexpr int BUFFER = WIDTH * 2 * TILE_H;  // pixels of the largest area
  static_assert(WIDTH % TILE_W == 0 && HEIGHT % TILE_H == 0, "The picture has only whole tiles");

  /// Look at a new picture. It should stay as it is until next() has given out every area, or the display shows parts of two.
  void scan(const uint16_t* pixels) {
    row = 0;
    for (int r = 0; r < ROWS; r++) {
      for (int c = 0; c < COLUMNS; c++) {
        changed[r][c] = sum(pixels, r, c) != sent[r][c];
      }
    }
  }

  /// The next changed area, from the top, with its pixels one after the other in `out` (BUFFER pixels). False when all are done.
  bool next(const uint16_t* pixels, Area& area, uint16_t* out) {
    for (; row < ROWS; row++) {
      int first = 0;
      while (first < COLUMNS && !changed[row][first]) first++;
      if (first == COLUMNS) continue;
      int end = first;
      while (end < COLUMNS && changed[row][end]) end++;
      const int w = (end - first) * TILE_W;
      int last = row;
      do {
        for (int c = first; c < end; c++) {
          changed[last][c] = false;
          sent[last][c] = sum(pixels, last, c);  // of what goes out now, not of what scan() saw
        }
        last++;
      } while (last < ROWS && (last + 1 - row) * TILE_H * w <= BUFFER && all(last, first, end));
      area = {first * TILE_W, row * TILE_H, w, (last - row) * TILE_H};
      for (int y = 0; y < area.h; y++) memcpy(out + y * w, pixels + (area.y + y) * WIDTH + area.x, w * sizeof(*out));
      return true;
    }
    return false;
  }

private:
  static uint32_t sum(const uint16_t* pixels, int r, int c) {
    uint32_t sum = 2166136261u;
    for (int y = 0; y < TILE_H; y++) {
      const uint16_t* p = pixels + (r * TILE_H + y) * WIDTH + c * TILE_W;
      for (int x = 0; x < TILE_W; x += 2) sum = (sum ^ (p[x] | (uint32_t)p[x + 1] << 16)) * 16777619u;
    }
    return sum ? sum : 1;  // 0 = never sent
  }

  bool all(int r, int first, int end) const {
    while (first < end && changed[r][first]) first++;
    return first == end;
  }

  uint32_t sent[ROWS][COLUMNS] = {};
  bool changed[ROWS][COLUMNS] = {};
  int row = 0;
};
