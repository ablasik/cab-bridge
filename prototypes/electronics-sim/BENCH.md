# Bench test of the display cable

Do this before the main board is ordered. It decides R37 and R38, the clock and the plug. The [report](README.md#the-display-cable) only calculates them, with assumed edges and pins. Nothing here has run on a real display yet, the sketch only compiles.

## Parts

- Pico 2 with pin strips, a breadboard, short jumper wires, a USB data cable
- the display with its own cable, Waveshare 29318
- the flat cable of the desk: grey 10-wire ribbon, 28 AWG, 1.27 mm, **200 mm**, wire 10 peeled off
- a pin strip of 9 contacts, 2.54 mm
- two resistors each of 47, 100 and 150 ohm with wires, 1 %, and two wire bridges for 0 ohm

## Wiring

Unplug USB before every change. Solder the display end as in `hardware/platform/CABLES.md`: wire 4 joined to wire 2, at most 12 mm separated, every joint insulated. At the other end solder the wires to the pin strip instead of the PHR-8. Later cut the strip off and crimp the PHR-8 on.

| Pin of the strip | Signal | Wire of the ribbon | Name on the display board        | Pico 2                           |
| ---------------- | ------ | ------------------ | -------------------------------- | -------------------------------- |
| 1                | VCC    | 1, red edge        | VCC, **not** 3V3 right beside it | pin 36, 3V3(OUT)                 |
| 2                | GND    | 2 and 4            | GND                              | pin 3, GND                       |
| 3                | DIN    | 5                  | MOSI                             | **resistor**, then pin 5 (GP3)   |
| 4                | CLK    | 3                  | SCLK                             | **resistor**, then pin 4 (GP2)   |
| 5                | CS     | 6                  | LCD_CS                           | pin 7 (GP5)                      |
| 6                | DC     | 7                  | LCD_DC                           | pin 6 (GP4)                      |
| 7                | RST    | 8                  | LCD_RST                          | pin 2 (GP1)                      |
| 8                | BL     | 9                  | LCD_BL                           | pin 1 (GP0)                      |
| none             | MISO   | a loose wire       | MISO                             | pin 21 (GP16), only for the test |

- **Changing the value:** the two resistors plug straight into the rows of pins 4 and 5 of the Pico, with their other ends in two free rows. Short jumpers go from there to the strip. Swap both together; 0 ohm is a wire bridge.
- Keep the MISO wire away from the ribbon. It lets the sketch read the picture back and count wrong pixels.
- Beep the cable before power: no contact between neighbours, and VCC not joined to 3V3.

## Sketch

`bench/bench.ino` takes the pins and the division into areas from the firmware, and the display library in the same version. From the root of the repository, on a Mac with Arduino IDE 2:

```bash
"/Applications/Arduino IDE.app/Contents/Resources/app/lib/backend/resources/arduino-cli" compile --build-property "compiler.cpp.extra_flags=-I$PWD/src-firmware/firmware" --output-dir build/bench prototypes/electronics-sim/bench
```

Hold BOOTSEL while you plug the Pico in, copy `build/bench/bench.ino.uf2` to the drive that appears, and open its port in the serial monitor of the Arduino IDE. The sketch waits for that. If the monitor needs it, press Enter after a key.

| Key             | Effect                                                                                               |
| --------------- | ---------------------------------------------------------------------------------------------------- |
| `1` `2` `3` `4` | 10, 15, 20, 40 MHz. The Pico makes 9.4, 15.0, 18.8 and 37.5 MHz of it, every line shows the real one |
| `d`             | pins of 2 mA, 4 mA, or 12 mA with fast edges                                                         |
| `p`             | grid on black, grid on white, alternating bits, random; then all in turn                             |
| `a`             | all twelve settings, 4 minutes                                                                       |

Any other key shows the help. The first lines say whether the display can be read. If not, check the MISO wire. The display may also refuse, then only the eyes count and a pass is weaker.

## The margin: one step beyond in every direction

A faster clock alone is no margin. Crosstalk comes from the edge of the clock and is the same at any speed. So a setting **passes only with no bad picture in all four runs**:

| Run | Desk at 15 MHz    | Desk at 10 MHz    | Shows                                         | Time   |
| --- | ----------------- | ----------------- | --------------------------------------------- | ------ |
| A   | 15 MHz, 4 mA      | 10 MHz, 4 mA      | the setting of the desk                       | 1 hour |
| B   | **20 MHz**, 4 mA  | **15 MHz**, 4 mA  | time to spare                                 | 10 min |
| C   | 15 MHz, **2 mA**  | 10 MHz, **2 mA**  | still works with a weaker pin, slower edges   | 10 min |
| D   | 15 MHz, **12 mA** | 10 MHz, **12 mA** | still works with steeper edges and more noise | 10 min |

1. For 0, 47, 100 and 150 ohm: swap, plug in, press `a`, write the lines down. 40 MHz is far outside the data sheet and may fail.
2. Do the four long runs with the largest value that had no fault in the short ones. One hour is about 9 Gbit.
3. Move and bend the cable during run D.

The breadboard adds some capacitance between neighbouring rows, so a pass counts fully and a fail may come from the breadboard. After a fail, solder the resistors to the strip and repeat before you decide.

## What to look for

**Without an oscilloscope:** the word `FAULT` in the monitor. On the display, with `p`:

| Picture                                                                    | Fault                                 |
| -------------------------------------------------------------------------- | ------------------------------------- |
| single wrong dots, most on the black grid                                  | wrong data bit: crosstalk             |
| from one point on wrong colours or a shifted grid, up to the end of a band | lost or extra clock                   |
| a whole band in the wrong place, or missing                                | wrong address: the same, in a command |
| nothing, white, or inverted from the start                                 | wiring, not the cable                 |

**With an oscilloscope** of 100 MHz or more, 10:1 probes with the short ground spring, at the joints of the display end. The probe adds load: count faults without it.

- **DIN, "grid on black", trigger on the rising clock:** the bump of DIN while it is low. Up to 0.15 V is good. Up to 0.5 V is right for the display but outside what the shifter guarantees, then the four runs decide. More fails.
- **CLK:** it rises from 0.3 to 3.0 V and falls back within 26 ns each, without a step or dip in between, stays below 3.8 V and is above 2.9 V before it falls.

## Decision

Take the first line that fits.

| Result                                                                 | Do                                                                                                                 |
| ---------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| 150 ohm passes A to D at 15 MHz                                        | **Order as it is.**                                                                                                |
| 150 ohm fails, another value passes A to D at 15 MHz                   | **Other resistors:** the largest value that passes, in the parts list of R37 and R38. The pads stay.               |
| no value passes at 15 MHz, but one passes A to D of the desk at 10 MHz | **10 MHz:** that value, `SPI_HZ` in `display.cpp` to 10000000. A whole picture then takes 0.26 s instead of 0.16 s |
| D fails with every value, also at 10 MHz                               | **9 pin plug**, after the test below                                                                               |
| the test below fails too, or a result fits no line                     | **Do not order.** Keep the lines of the monitor for a new design                                                   |

**Test of the 9 pin plug:** solder the strip again in the order of the ribbon, VCC, GND, CLK, GND, DIN, CS, DC, RST, BL, both grounds to GND of the Pico, and repeat the four runs. Only if they pass, change J3 and the housing. TME had no PHR-9 in stock when we looked.
