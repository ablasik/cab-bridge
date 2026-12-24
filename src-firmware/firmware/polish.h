// Polish letters for the screen: the built-in font is ASCII only.
#pragma once
#include <cstddef>
#include <cstdint>
#include <cstring>

/// On the screen a Polish letter is one byte, POLISH plus its place in this list.
constexpr uint8_t POLISH = 0x80;
constexpr int POLISH_LETTERS = 18;
constexpr char POLISH_UTF8[] = "ąćęłńóśźżĄĆĘŁŃÓŚŹŻ";
static_assert(sizeof(POLISH_UTF8) == POLISH_LETTERS * 2 + 1, "every letter is two bytes of UTF-8");

/// Rows above the 8 rows of the built-in font, for the accents.
constexpr int ACCENT_ROWS = 2;

/// Five pixels per row, the left one in the highest bit. The first ACCENT_ROWS are above the line.
constexpr uint8_t POLISH_GLYPHS[POLISH_LETTERS][ACCENT_ROWS + 8] = {
    {0, 0, 0, 0, 0b01110, 0b00001, 0b01111, 0b10001, 0b01111, 0b00011},                                     // ą
    {0, 0b00010, 0b00100, 0, 0b01110, 0b10000, 0b10000, 0b10001, 0b01110, 0},                               // ć
    {0, 0, 0, 0, 0b01110, 0b10001, 0b11111, 0b10000, 0b01110, 0b00011},                                     // ę
    {0, 0, 0b01100, 0b00100, 0b00101, 0b00110, 0b01100, 0b00100, 0b01110, 0},                               // ł
    {0, 0b00010, 0b00100, 0, 0b10110, 0b11001, 0b10001, 0b10001, 0b10001, 0},                               // ń
    {0, 0b00010, 0b00100, 0, 0b01110, 0b10001, 0b10001, 0b10001, 0b01110, 0},                               // ó
    {0, 0b00010, 0b00100, 0, 0b01110, 0b10000, 0b01110, 0b00001, 0b11110, 0},                               // ś
    {0, 0b00010, 0b00100, 0, 0b11111, 0b00010, 0b00100, 0b01000, 0b11111, 0},                               // ź
    {0, 0, 0b00100, 0, 0b11111, 0b00010, 0b00100, 0b01000, 0b11111, 0},                                     // ż
    {0, 0, 0b00100, 0b01010, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b00011},                         // Ą
    {0b00010, 0b00100, 0, 0b01110, 0b10001, 0b10000, 0b10000, 0b10001, 0b01110, 0},                         // Ć
    {0, 0, 0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111, 0b00011},                         // Ę
    {0, 0, 0b01000, 0b01000, 0b01010, 0b01100, 0b11000, 0b01000, 0b01111, 0},                               // Ł
    {0b00010, 0b00100, 0, 0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0},                         // Ń
    {0b00010, 0b00100, 0, 0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110, 0},                         // Ó
    {0b00010, 0b00100, 0, 0b01111, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110, 0},                         // Ś
    {0b00010, 0b00100, 0, 0b11111, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111, 0},                         // Ź
    {0b00100, 0, 0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111, 0},                         // Ż
};

/// Copy UTF-8 text as one byte per character. What the screen cannot show becomes '?'.
/// Letters that are one byte already stay as they are.
inline void copyText(char* to, size_t size, const char* from) {
  size_t n = 0;
  while (*from && n + 1 < size) {
    const uint8_t c = (uint8_t)*from++;
    if (c < POLISH + POLISH_LETTERS) {
      to[n++] = (char)c;
      continue;
    }
    int letter = 0;
    while (letter < POLISH_LETTERS && strncmp(from - 1, POLISH_UTF8 + letter * 2, 2)) letter++;
    if (letter < POLISH_LETTERS) {
      to[n++] = (char)(POLISH + letter);
      from++;
    } else {
      to[n++] = '?';
      while (((uint8_t)*from & 0xC0) == 0x80) from++;
    }
  }
  to[n] = 0;
}
