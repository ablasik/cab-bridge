// Compact single-byte encoding shared by the wire parser and the IPS atlas.
#pragma once
#include <cstddef>
#include <cstdint>
#include <cstring>

/// On the screen a Polish letter is one byte, POLISH plus its place in this list.
constexpr uint8_t POLISH = 0x80;
constexpr int POLISH_LETTERS = 18;
constexpr char POLISH_UTF8[] = "ąćęłńóśźżĄĆĘŁŃÓŚŹŻ";
static_assert(sizeof(POLISH_UTF8) == POLISH_LETTERS * 2 + 1, "every letter is two bytes of UTF-8");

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
