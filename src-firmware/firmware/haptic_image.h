// The firmware of the haptic boards, inside this one: src-firmware/build.mjs builds it first. So the desk can bring its levers
// to the version it needs, without being opened.
#pragma once
#include <cstdint>

struct HapticImage {
  const uint8_t* data;
  uint32_t size;
};
HapticImage hapticImage();
