// Fixed-size antialiased artwork in flash. Colours and the frame buffer use the panel's byte order.
#pragma once
#include "ips_assets.h"
#include "polish.h"

namespace Ips {
using namespace IpsAssets;

constexpr uint16_t swapBytes(uint16_t c) { return c << 8 | c >> 8; }
constexpr uint16_t rgb(uint32_t c) { return swapBytes(((c >> 8) & 0xF800) | ((c >> 5) & 0x7E0) | ((c >> 3) & 31)); }

constexpr uint16_t paper = rgb(0x0B1421), surface = rgb(0x142436), border = rgb(0x26394C), focus = rgb(0x12435B),
                   accent = rgb(0x5DE4E5), ink = rgb(0xF1F6FC), secondary = rgb(0xB1C6D9), quiet = rgb(0x90A9C0),
                   warning = rgb(0xFFC56B), danger = rgb(0xFF786F), success = rgb(0x72E5AA);

// Each mask uses two pixels per byte. Blend in RGB565 without a second framebuffer.
inline uint16_t blend(uint16_t dest, uint16_t src, int a) {
  if (a == 15) return src;
  uint32_t d = swapBytes(dest), s = swapBytes(src);
  constexpr uint32_t channels = 0x07E0F81F;
  d = (d | d << 16) & channels;
  s = (s | s << 16) & channels;
  uint32_t v = ((d * (16 - a) + s * a) >> 4) & channels;
  return swapBytes(v | (v >> 16));
}

struct Canvas {
  GFXcanvas16& screen;

  void draw(const Mask& shape, int x, int y, uint16_t color) {
    auto* pixels = screen.getBuffer();
    const auto* data = alpha + shape.offset;
    for (int j = 0; j < shape.h; ++j) {
      if ((unsigned)(y + j) >= 320) continue;
      for (int i = 0; i < shape.w; ++i) {
        if ((unsigned)(x + i) >= 480) continue;
        const int n = j * shape.w + i;
        const int a = (n & 1) ? data[n / 2] & 15 : data[n / 2] >> 4;
        if (!a) continue;
        auto& dst = pixels[(y + j) * 480 + x + i];
        dst = blend(dst, color, a);
      }
    }
  }

  static int width(const Mask* font, const char* text) {
    int w = 0;
    for (auto p = (const uint8_t*)text; *p; ++p) w += glyph(font, *p).advance;
    return w;
  }

  static const Mask& glyph(const Mask* font, uint8_t c) {
    return font[(c >= 32 && c < POLISH + POLISH_LETTERS ? c : '?') - 32];
  }

  // Fit translated labels before painting. x is the left edge, y the centre of the text line.
  void label(int x, int y, int space, const char* source, const Mask* font, uint16_t color, int align = 0) {
    char value[96];
    copyText(value, sizeof(value), source);
    int w = width(font, value);
    while (w > space && font != font16) {
      font = font == font48 ? font32 : font == font32 ? font26 : font == font26 ? font22 : font == font22 ? font19 : font16;
      w = width(font, value);
    }
    if (w > space) {
      int n = strlen(value);
      while (n && w + 3 * glyph(font, '.').advance > space) w -= glyph(font, value[--n]).advance;
      value[n] = 0;
      strncat(value, "...", sizeof(value) - n - 1);
      w = width(font, value);
    }
    if (align) x += (space - w) / (align == 1 ? 2 : 1);
    const int baseline = y + glyph(font, 'H').h / 2;
#ifdef DRAGON_SCREEN_TRACE
    screen.setCursor(x, y);
    screen.print(value);
#endif
    for (auto p = (const uint8_t*)value; *p; ++p) {
      const auto& g = glyph(font, *p);
      draw(g, x + g.x, baseline + g.y, color);
      x += g.advance;
    }
  }

  void box(int x, int y, int w, int h, uint16_t color, int r = 0) {
    if (r) screen.fillRoundRect(x, y, w, h, r, color);
    else screen.fillRect(x, y, w, h, color);
  }

  template <int W, int H>
  void picture(int x, int y, const uint16_t (&data)[W * H]) {
    if (x < 0 || y < 0 || x + W > 480 || y + H > 320) return;
    auto* pixels = screen.getBuffer() + y * 480 + x;
    for (int j = 0; j < H; ++j)
      for (int i = 0; i < W; ++i) pixels[j * 480 + i] = swapBytes(data[j * W + i]);
  }
};
}  // namespace Ips
