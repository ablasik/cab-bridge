#include "haptic_image.h"

#ifndef HAPTIC_BUILD
#error "build this with pnpm build:firmware, which makes the image first"
#endif

asm(R"(
    .section .rodata.haptic, "a"
    .balign 4
haptic_image:
    .incbin "haptic.ino.bin"
haptic_image_end:
    .previous
)");
extern "C" const uint8_t haptic_image[], haptic_image_end[];

HapticImage hapticImage() { return {haptic_image, (uint32_t)(haptic_image_end - haptic_image)}; }
