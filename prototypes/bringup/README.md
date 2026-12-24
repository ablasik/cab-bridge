# Diagnosis page for the first power-up

A page in the settings of the controller (<http://192.168.7.1>, "Diagnosis") that names the part of a freshly soldered
desk that does not work and says what to do. Nothing here has run on a real board yet.

- `src-firmware/firmware/health.h`: what the two cores note while they run
- `src-firmware/firmware/diagnosis.h`: the verdicts, the advice and all limits
- `page.h`, `texts.h`, `web.cpp`, `display.cpp`: the page, its Polish texts, its addresses and the test picture
- `harness.cpp` and `serve.mjs` in this folder: the same page on a Mac with made-up readings

```bash
node prototypes/bringup/serve.mjs          # http://localhost:8123/?tab=4&scene=fresh, good, faults or panel
node prototypes/bringup/serve.mjs --cost   # size and memory of the page
```

## How it works

The page asks once a second and only while it is open. Each answer also starts a new search of the I2C buses, so a repair shows
up by itself. The search asks one address per bus in every round of the controls and takes 112 rounds.
Faults and warnings stand on top. A dead module or a line at 0 V is reported once, not again for everything behind it.
What the desk cannot know stays "to try" and never turns green by itself. Everything starts anew with a restart.

## The checks

**Certain** = the chip itself reports it. **Likely** = the reading is certain, the named part is the most probable reason.
**Assumed limit** = the reading is certain, but the number that separates good from bad has not been proven on a desk.

| Check                      | How it is measured                                                 | Verdict                                                                                                                                                                                               | Needs a real board                                |
| -------------------------- | ------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------- |
| Line at 0 V                | SDA and SCL read between two transfers                             | certain; which board has the short circuit is found by unplugging. The power board is on the left bus as well                                                                                         | a line pulled to GND on purpose                   |
| Main board, 0x27           | answer on the left bus                                             | certain that it is silent, likely U1 or its pull-ups                                                                                                                                                  | yes                                               |
| Lever modules              | answers of the expander (0x20 to 0x23) and memory (0x50 to 0x53)   | likely: only the memory answers = U1, neither = ribbon or DIP switch. The first module of a side is always expected; without settings for it this is a warning, because a desk may have one side only | both cases                                        |
| Unknown address            | every other address from 0x08 to 0x77                              | certain that something is there, likely an address pin: of the memory U3 at 0x54 to 0x57, else of the expander U1                                                                                     | no                                                |
| Power board                | STUSB4500 at 0x28, whether it is attached, and the voltage on GP28 | certain for voltage and contract, likely for the wire that is named. No voltage and not attached = no charger, no voltage but attached = wire 10 or R3 and R4                                         | GP28 against a multimeter, and the Pico fed alone |
| 12 V for the lamps         | only whether GP12 is on                                            | **cannot be measured**, the builder looks at a lamp                                                                                                                                                   | yes                                               |
| Angle sensor               | answer at 0x36 through the switch of the module                    | certain that it is silent, likely the cable or Q1 and Q2                                                                                                                                              | yes                                               |
| Magnet                     | STATUS bits MD, ML, MH of the AS5600                               | certain                                                                                                                                                                                               | no                                                |
| Magnet gain                | AGC, 0 to 128 at 3.3 V                                             | assumed limit: a warning below 16 and above 112                                                                                                                                                       | gain of the finished levers                       |
| Noise at rest              | spread of the raw angle in the quietest second since the start     | assumed limit: 3 steps for the AS5600, 64 of 16384 for a potentiometer                                                                                                                                | noise with the lamps on and the display running   |
| Lost readings              | failed transfers of the sensor                                     | assumed limit: more than 10 and more than 1 in 1000                                                                                                                                                   | with the real cable lengths                       |
| Lever moves                | way since the start, at least a twentieth of the range             | certain that the angle changes                                                                                                                                                                        | no                                                |
| Buttons, knob pushes       | closed and opened once                                             | certain that it works. "Press it" cannot tell an unpressed button from a broken one                                                                                                                   | no                                                |
| Stuck contact              | closed for 10 to 20 seconds                                        | certain that it is closed, likely a solder bridge                                                                                                                                                     | no                                                |
| Knobs, turning             | both contacts closed and opened                                    | certain for each contact, the direction is not checked                                                                                                                                                | the direction                                     |
| Lamps, one by one          | the button "Lamp" lights one output                                | **cannot be measured**, the builder looks                                                                                                                                                             | yes                                               |
| Display                    | test picture                                                       | **cannot be measured**: the display has no data line back to the Pico                                                                                                                                 | colours, edges, errors at 40 MHz                  |
| Core of the controls       | time of every round, rounds in a second                            | assumed limit: a warning below 950 rounds, below 200 with several modules on a side                                                                                                                   | the real time                                     |
| Core of screen and network | time of every round                                                | assumed limit: a warning above 1 second                                                                                                                                                               | the real time, also with Wi-Fi                    |
| Free memory                | free heap of arduino-pico, not the largest free block              | assumed limit: a warning below 64 KB, because making the settings page takes about 45 KB                                                                                                              | the real number, above all on the Pico 2 W        |
| Last start                 | reset registers, read before the watchdog starts                   | likely: arduino-pico marks this function as untested on the RP2350                                                                                                                                    | pull the plug, restart, let the watchdog bite     |

What it cannot find:

- Two modules on one side with the same DIP switch setting: they answer as one. Compare the number of modules on the page with the desk.
- A button wired to the wrong place, unless the builder compares the name on the page with the button.
- Anything while the Pico has no power, or when neither USB nor Wi-Fi works.

When U1 of the main board is dead, a new desk starts as a button panel, without its screen. The page then says so in its first line.

## Sources

- AS5600 data sheet v1-06: register map (page 18), RMS noise 0.015 degrees at most with the slow filter (page 8), which is 0.17
  of a raw step, and the gain range of 0 to 128 at 3.3 V. The sensor board feeds the chip with 3.3 V (`pcb/src/boards.py`).
- STUSB4500 data sheet DS12499 rev 8: VSYS is a supply of its own for 3.3 V or 5 V (2.2.14), and without a valid voltage at the socket it does not
  attach, or goes back to unattached (3.4.1). VSYS is on the 3.3 V of the Pico (`pcb/src/boards.py`), so the chip has power without a charger.
  That it answers on I2C then follows from this, the data sheet pages read do not say it in words. The verdict is right in both cases.
- arduino-pico 6.5.0: `Wire.cpp` (an empty transfer only asks for the address, and a low SDA looks like an answer) and
  `RP2040Support.h` (reset reason, heap).
- Names and places of the parts: `hardware/platform/WIRING.md` and `CABLES.md`.

## Measured without hardware

Sections of the ELF files in bytes, before and after:

| Board    | Flash (`.text`, `.rodata`, `.data`) | RAM (`.data`, `.bss`)      | Left for the heap |
| -------- | ----------------------------------- | -------------------------- | ----------------- |
| Pico 2   | 438 968 → 490 680 (+51 712)         | 98 988 → 101 144 (+2 156)  | 425 296 → 423 144 |
| Pico 2 W | 725 664 → 777 236 (+51 572)         | 104 320 → 106 476 (+2 156) | 419 900 → 417 748 |

The flash has 4 MB, so this is 1.2 % of it. The screen takes 307 200 bytes of the heap at the start.

One answer, measured on a Mac with 64-bit pointers. The Pico needs a little less memory:

| Answer                | Size            | Memory while it is made | How often                      |
| --------------------- | --------------- | ----------------------- | ------------------------------ |
| whole page            | 18.5 to 18.9 KB | 45.5 KB                 | once                           |
| live part (as before) | 2.0 to 2.4 KB   | 11.2 KB                 | 5 times a second               |
| diagnosis             | 12.9 to 15.4 KB | 27.4 KB                 | once a second while it is open |

The diagnosis takes as long to make as the whole page (0.05 to 0.07 ms on the Mac). The time on the Pico is unknown.

**Calculated**, not measured: a round of the controls with one lever on each side takes about 0.6 ms at 400 kHz in the worst case, and
the search of the buses adds about 0.13 ms while it runs. Both together stay below the 1 ms of a round.

Every single fault in the table of `src-firmware/test/test.cpp` gives exactly one verdict, with the right part. The page was looked at in a
browser at 1280, 375 and 360 pixels, in Polish and English, light and dark. The test picture was drawn on the PC with the
graphics library of the firmware.

The page was also run in the real firmware on the PC, with the virtual desk: a silent module without saved settings, a module that comes back late, a lost magnet, a lost sensor and a
bus that hangs each gave the expected verdict. While a bus hangs the rounds are long, so the list can be some seconds old.

## Open points

- All assumed limits stand together in `Limits` in `diagnosis.h`. Set them from the first finished desk.
- The 12 V and the lamp current could only be checked by the firmware with a measuring input on a later power board.
