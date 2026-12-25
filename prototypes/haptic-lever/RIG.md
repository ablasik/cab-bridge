# Test rig of the haptic lever

One lever on a printed bracket clamped to a table: the motor, a belt, two sensors, a driver module in a socket and a Pico 2. It runs the [firmware of the desk](../../src-firmware/haptic/README.md), `build/firmware/dragonbridge-haptic.uf2`, and the serial port takes the place of the desk. The reasons are in [README.md](README.md). Nothing here has been built yet.

## Parts

The best part decides, then as few shops as possible. Prices are net, from the shop pages in December 2026, one USD is 4.14 PLN and one EUR 4.44 PLN. Only genuine parts, no unnamed offers.

| Part                                                                                                       | Order number                                                              | Shop                                                                                                               | Pieces | Price each                                             | Stock                           |
| ---------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ | ------ | ------------------------------------------------------ | ------------------------------- |
| Stepper motor MOONS'                                                                                       | MS17HD2P4100                                                              | [MOONS'](https://www.moonsindustries.com/p/nema-17-standard-hybrid-stepper-motors/ms17hd2p4100-000004611110008899) | 1      | 37.50 USD                                              | can be ordered, no number shown |
| Driver module Watterott SilentStepStick TMC5160, 10 to 35 V, V1.5                                          | 201899                                                                    | [Watterott](https://shop.watterott.com/SilentStepStick-TMC5160), the maker                                         | 1      | 16.39 EUR (19.50 with 19 % VAT)                        | yes                             |
| Belt Gates 2GT, 6 mm, 1 m                                                                                  | Gates 2GT Belts                                                           | Filastruder, USA                                                                                                   | 1      | about 4 USD: 0.99 USD a piece, its length was not read | yes                             |
| Pulley Gates 2GT, 20 teeth, 6 mm, 5 mm bore                                                                | [Gates 2GT Pulley](https://www.filastruder.com/products/gates-2gt-pulley) | Filastruder, USA                                                                                                   | 1      | 3.99 USD                                               | yes                             |
| Sensor board MPS with MA600A                                                                               | TBMA600A-Q-LT-00A                                                         | Mouser                                                                                                             | 2      | 41.76 PLN                                              | **0, 38 weeks**                 |
| Raspberry Pi Pico 2 H, pins fitted                                                                         | SC1632                                                                    | Mouser                                                                                                             | 1      | 23.45 PLN                                              | yes                             |
| Monostable TI CD74HC123E, DIP                                                                              | CD74HC123E                                                                | Mouser                                                                                                             | 1      | 4.71 PLN                                               | 821                             |
| Socket Samtec, 8 contacts, gold                                                                            | SSW-108-01-G-S                                                            | Mouser                                                                                                             | 2      | 4.53 PLN                                               | 5596                            |
| Capacitor TDK, 10 µF 50 V X7R                                                                              | FG20X7R1H106KRT06                                                         | Mouser                                                                                                             | 1      | 5.06 PLN                                               | 15704                           |
| Zener diode Diotec, 20 V 5 W                                                                               | 1N5357B                                                                   | Mouser                                                                                                             | 1      | 2.31 PLN                                               | 2850                            |
| Current limiter ST LM317T                                                                                  | LM317T                                                                    | Mouser                                                                                                             | 1      | 3.12 PLN                                               | 69934                           |
| Schottky diode, 1 A 40 V                                                                                   | 1N5819-T                                                                  | Mouser                                                                                                             | 1      | 2.31 PLN                                               | 27094                           |
| Power plug Molex Micro-Fit 3.0, 2 contacts, locked: header, housing                                        | 43650-0200, 43645-0200                                                    | Mouser                                                                                                             | 1 each | 4.14 and 1.52 PLN                                      | 74924, 312473                   |
| its contacts                                                                                               | 43030-0007                                                                | Mouser                                                                                                             | 2      | 0.78 PLN                                               | 996465                          |
| Magnet 6×2.5 diametric, as in the desk                                                                     | Enes MW 6A X 2,5 / N35H                                                   | Enes                                                                                                               | 2      | 1.87 PLN                                               | ?                               |
| Resistors (5.6 Ω 1 W, 0.33 Ω 1 %, 82 kΩ, 10 kΩ, 100 kΩ), small capacitors, heat sink for the LM317, switch | any                                                                       |                                                                                                                    |        |                                                        |                                 |
| Lever, bearings, axle, screws                                                                              | from the desk, see BOM.md                                                 |                                                                                                                    |        |                                                        |                                 |
| Laboratory supply 20 V                                                                                     | any                                                                       |                                                                                                                    |        |                                                        |                                 |

That is 406 PLN net and 499 PLN with 23 % VAT, **about 515 PLN with the small parts**. Shipping comes on top, from five shops, and customs for belt and pulley.

**Ask Watterott whether the pins are already soldered.** The shop page does not say it. The module must come ready with its pins.

**The sensor board is the one part that is hard to get.** Mouser has none. The page of the maker sends to DigiKey, which should ship today, but DigiKey did not let this study see price and stock. Ask there first. **The way out is JLCPCB:** its catalogue has 1795 of the bare chip (MA600AGQE-0000-Z, C49240579, 5.34 USD). A small board of our own with chip, two capacitors and a plug, soldered by them, does the same and is needed for the desk anyway. The other fallback is an AS5047D board: 0.068° of noise still passes the simulation, but it needs another `readSensors`.

### Why these, and what came second

| Part          | Why it is the best                                                                                                                                                                                    | Second                                                                                                                                                                 |
| ------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| motor         | most torque per watt of the motors that fit in length, detent torque and inertia no larger than before, both on the maker's page. The 1 A winding, because the volts that the driver loses weigh less | MS17HD2P4150 (1.5 A, same price): more voltage in reserve, same hiss. MS17HD6P: a quarter less heat, but 8.5 mm longer and 25 instead of 15 mNm of detent torque       |
| sensor        | the only one with a guaranteed noise (≤ 0.015°) **and** a small board from the maker. 32 µs of delay at most, 12 kHz                                                                                  | MagnTek MT6835: 0.0015° typical at its slowest filter, but ±0.5° of error before calibration and no board from the maker. AS5047D: 0.068°. AEAT-8800: noise not stated |
| driver module | the only one whose data sheet describes StealthChop as a voltage source for each coil, on a genuine board: Trinamic lists this module in its own data sheet, the maker publishes the schematic        | BIGTREETECH TMC5160T Pro, from 18.99 USD at BIQU. The TMC2240 module of the version before: its sheet does not describe this mode                                      |
| belt, pulley  | the pair Gates made the 2GT profile for, glass fibre cord                                                                                                                                             | MISUMI pulley GPA20GT2060-A: machined aluminium, but MISUMI Europe sells to companies only                                                                             |
| power plug    | locked, one way only, contacts 3 mm apart. The desk uses JST PH (2 mm) and ribbon plugs (2.54 mm), so it fits none of its sockets                                                                     | JST VH: larger, no advantage                                                                                                                                           |

These boards are for the rig. In a desk the sensor chips sit on our own board, and the driver module stays a module in a socket.

## Wiring

All grounds meet at the supply. The Pico takes its power from USB, the motor from the 20 V supply through a **switch within reach**, the limiter and a Schottky diode. **USB first, then the 20 V.**

| Pico 2 | Goes to                                                                   |
| ------ | ------------------------------------------------------------------------- |
| GP2    | driver module, SCK                                                        |
| GP3    | driver module, SDI                                                        |
| GP4    | driver module, SDO                                                        |
| GP5    | driver module, CS                                                         |
| GP7    | heartbeat: 74HC123 pin 2 (1B)                                             |
| GP26   | middle of the divider: 82 kΩ to VM, 10 kΩ to ground                       |
| GP27   | ground of the driver module, through 1 kΩ, and 100 nF from GP27 to ground |
| GP16   | motor sensor, MISO                                                        |
| GP17   | motor sensor, CS                                                          |
| GP18   | motor sensor, SCK                                                         |
| GP19   | motor sensor, MOSI                                                        |
| GP12   | lever sensor, MISO                                                        |
| GP13   | lever sensor, CS                                                          |
| GP14   | lever sensor, SCK                                                         |
| GP15   | lever sensor, MOSI                                                        |
| 3V3    | both sensors, driver module VIO, 74HC123 pin 16                           |

| Sensor board, plug CN1     | Goes to     |
| -------------------------- | ----------- |
| pin 1 (3.3 V), pin 2 (GND) | 3V3, ground |
| pin 4 (/CS), pin 5 (SCLK)  | CS, SCK     |
| pin 6 (CIPO), pin 7 (COPI) | MISO, MOSI  |
| pins 3 and 8, plug CN2     | nothing     |

| Limiter LM317T    | Goes to                          |
| ----------------- | -------------------------------- |
| IN                | 20 V after the switch            |
| OUT               | 5.6 Ω, 1 W, and behind it ADJ    |
| ADJ and the 5.6 Ω | Schottky diode, and behind it VM |

| Driver module                             | Goes to                                                                                                     |
| ----------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| VM                                        | the diode of the limiter, the 10 µF, the Zener diode                                                        |
| both GND                                  | **not straight to ground**: through 0.33 Ω, 1 %. The 10 µF and the Zener diode go to the side of the module |
| M1A, M1B and M2A, M2B                     | one coil each. Find the pairs with an ohmmeter: 3.9 Ω                                                       |
| VIO                                       | 3.3 V                                                                                                       |
| EN                                        | 74HC123 pin 4 (1Q̄): low while the heart beats. **And 10 kΩ to 3.3 V**, the module has no resistor there     |
| CS                                        | GP5, and 10 kΩ to 3.3 V                                                                                     |
| SCK, SDI, SDO                             | the Pico, see above                                                                                         |
| STEP, DIR                                 | ground                                                                                                      |
| DCO and the two extra pins (DIAG0, DIAG1) | nothing, they are outputs                                                                                   |

| 74HC123                 | Goes to                                             |
| ----------------------- | --------------------------------------------------- |
| pin 1 (1A), pin 8 (GND) | ground                                              |
| pin 3 (1RD), pin 16     | 3.3 V                                               |
| pin 14, pin 15          | 47 nF between them, and 100 kΩ from pin 15 to 3.3 V |
| pins 9, 10, 11          | ground: the second half is not used                 |

**The 0.33 Ω tells the current.** The driver measures none in this mode. What it takes from its supply does: 0.3 A in one coil are about 20 mA there. The sketch first looks at what the driver takes for itself, then learns the resistance of coils and driver from the difference, also while they get warm. A missing coil shows there too. One count of the converter is 2.4 mA, so only averages over 50 ms count, and only from 12 mA on. The resistor lifts the ground of the module by at most 0.08 V. With 1 Ω its logic supply could fall below the 3.0 V it needs.

**The capacitor is small on purpose**: 10 µF, and another 10 µF on the module. What they hold, a wrong program can turn into force at once. Do not put a larger one there. A pull gives up to 3.5 W back, the Zener diode takes it, 0.2 W on average.

Each magnet sits **2.5 to 4 mm** in front of the sensor chip and within 0.5 mm of its centre. The chip wants 20 to 80 mT, and this magnet gives about 65 mT at 2.5 mm, 50 at 3 mm and 32 at 4 mm (calculated for 1.2 T). At 1 mm, as in the desk, it would be too strong. Use locked connectors for motor and sensors: a motor plug that changes while it runs is not detected (see below).

### The socket of the driver module

The module is changed by hand, so it will be put in wrong one day. **Always switch the 20 V off first.**

| Put in                | What happens with 20 V on                                                                                            |
| --------------------- | -------------------------------------------------------------------------------------------------------------------- |
| turned round          | 20 V reach the logic pin DIR (allowed: 3.8 V). The chip dies, and through its VIO pin probably a pin of the Pico too |
| one pin towards VM    | 20 V reach a ground pin. The module shorts the supply and lifts the 3.3 V: Pico and sensors are in danger            |
| one pin the other way | the 3.3 V are shorted, the Pico switches off                                                                         |
| not at all            | nothing moves, the start-up check says "driver"                                                                      |

What stands against it:

- **A printed collar around the two sockets.** The module has two extra pins between its rows, at the end with VM and EN (board file of the maker, V1.5). The collar is closed there but for two holes, and closed at both ends. A module that is turned round or shifted then does not go in. This key is the real protection.
- **The limiter**, 0.23 A. It saves cables and tracks, but not a chip.
- **The check in the sketch**: before every start-up check it asks for the version of the chip, writes the settings and reads them back.
- For the desk board: the switch for the 20 V only closes when the second ground pin of the module reads ground, so an empty or shifted socket carries no 20 V.

The module needs no heat sink, the maker says so for 3 A. Here it takes about 0.5 W, nearly all of it for the chip itself.

## What makes it safe without software

A program can hang or be wrong. These parts do not care:

| Part                                     | What it guarantees                                                                   | Figure                                  |
| ---------------------------------------- | ------------------------------------------------------------------------------------ | --------------------------------------- |
| 74HC123 between heartbeat and EN         | Only a pin that keeps toggling keeps the driver on. A pin stuck high or low does not | current gone 2.4 ms after the last beat |
| 10 kΩ from EN to 3.3 V                   | EN is high while the Pico starts or the monostable is missing                        | no force                                |
| **LM317 with 5.6 Ω**                     | no more than 0.23 A reach the driver, whatever the program does                      | 10.0 N at the grip, lasting             |
| **only 20 µF behind it** (14 µF at 18 V) | there is no store for a push                                                         | 11.2 N, for a moment                    |
| Zener diode                              | returned power cannot lift the supply                                                | below 23 V, the module stands 35 V      |
| hard stops, friction screw               | stand the 12 N a hand may use, and hold the lever without power                      | as in the desk                          |
| switch in the 20 V line                  | the last word                                                                        |                                         |

**The driver itself limits nothing here.** As a voltage source it would let 6 A flow if a program asks for the whole supply. So the two rows in bold are the limit, and both are parts without a register. The figures are for the worst parts together: wire 10 % thin, limiter 5 % and capacitor 20 % high, capacitor charged up to the clamp, any voltage a program can choose. That leaves 0.8 N to the 12 N of the desk. The version before had 1000 µF and could push with 14.7 N for 40 ms.

This is the force of a lever that is held. A wrong program can also throw a free lever against its hard stop, with at most about 0.3 J (estimated from the 4 W of the supply).

The price: **a very fast hand can empty the supply.** In ordinary use the voltage stays above 14.7 V. Wilder shaking lets it fall below 12 V, the motor then lets go for 50 ms and goes on by itself. Only when that happens eight times in ten seconds, or the supply stays away, it stops with "supply".

The watchdog of the chip (100 ms) is a second layer and not a replacement: it is set up by the same program.

The time of the monostable is `K·R·C` with K about 0.47 at 3.3 V (Nexperia data sheet, figure 6), so 2.2 ms, plus 6 µs until the driver is off. The simulation uses 2.5 ms. The heartbeat rises every 0.4 ms, and the chip needs 0.3 ms between two edges.

## Commands

Open the serial port and type one letter.

| Key      | What it does                                        |
| -------- | --------------------------------------------------- |
| `b`      | bench: this computer takes the place of the desk    |
| `s`      | full check, 20 s, hands off. Also finds the middle  |
| `g`, `x` | go, or clear a fault; off                           |
| `1`-`0`  | feel of S1 to S10                                   |
| `+`, `-` | move to 20°, to -20°                                |
| `l`      | log on or off, 1000 lines a second                  |
| `c`      | 0.8 s of raw angles of both sensors and their noise |
| `h`      | the program hangs on purpose                        |
| `u`      | restart as a USB drive, for a new firmware          |
| `?`      | state, reason of the last fault, longest step       |

First connect GP10 to ground, which says that a driver module is seated. The first time: `b`, `s`, a feel, then `g`. Later `b`, a feel and `g`: the learned values stay in the flash, and the short check runs by itself.

## Test plan

In this order, because the first steps are the cheapest way to find out that it will not work. **Kill** means: stop, do not tune further. Between both columns: change something and measure again.

| #   | Test                                                                                                                                                                                                                | Pass                                                                              | Kill                                                         |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------- | ------------------------------------------------------------ |
| 1   | **Sensor noise.** 20 V off, lever held by the friction screw, `c`                                                                                                                                                   | both ≤ 0.03° RMS                                                                  | > 0.10° with a good magnet                                   |
| 2   | **Time.** `?` after a minute of test 7                                                                                                                                                                              | longest step ≤ 150 µs, no late steps                                              | > 190 µs after moving the floating point routines to RAM too |
| 3   | **Heartbeat.** Oscilloscope on GP7 and EN. `s`, then `h` while it moves: only 0.3 A flow. In the first second coil A must get 1.2 V on average, 35 kHz: this proves the voltage mode                                | EN high ≤ 3 ms after the last edge, `?` then says "the program hung"              | none: no `g` before it passes                                |
| 4   | **Start-up check** with everything right, five times                                                                                                                                                                | passes each time, 14 to 20 s                                                      | none: it is wiring                                           |
| 5   | **Wrong wiring** on purpose, see below                                                                                                                                                                              | right reason each time, lever moves < 10°                                         | none: do not run it before it passes                         |
| 6   | **Linearity.** After `s`, `?` names the learned error of each sensor. Then `x`, `l`, and move the lever slowly from end to end by hand: `lever_deg` against `motor_deg`, and against a printed protractor every 10° | learned ≤ 3°, both differences ≤ 0.3°, and five checks learn the same within 0.2° | > 0.8° left after the correction, magnets centred            |
| 7   | **Force.** `0`, `g`, `l`, spring scale at 105 mm, slowly over -26° in both directions. Half the sum is the motor, half the difference is friction                                                                   | 4.5 N ± 10 %, and `ohm` 4 ± 0.6                                                   | < 3.5 N with the right `ohm`                                 |
| 8   | **Belt.** `x`, `c`, and tap the grip. The two angles ring against each other. Expected 190 Hz                                                                                                                       | 190 to 560 Hz                                                                     | none: tighten the belt, or put it into `sim.cpp` and rerun   |
| 9   | **Quiet.** S1 and S10, every position, grip free, held loosely, held firmly                                                                                                                                         | never hums; after 5 s at rest the lever moves < 0.05°                             | hums at half of `SLOPE_MAX`                                  |
| 10  | **Hang.** `h` with the lever pushed out of a click                                                                                                                                                                  | force gone at once, `?` then says "the program hung"                              | none: see 3                                                  |
| 11  | **Faults.** Pull each sensor plug, slip the belt by a tooth                                                                                                                                                         | off each time, right reason                                                       | none: fix it                                                 |
| 12  | **Heat.** Lean on the soft stop for 5 minutes                                                                                                                                                                       | motor < 60 °C at its case                                                         | > 80 °C                                                      |
| 13  | **Ear.** Quiet room, 0.5 m, lever at rest in a click, then held by a hand, then moved slowly.                                                                                                                       | not heard at rest; moving, not louder than the printed S1                         | heard at rest                                                |
| 14  | **Hand.** Three people, eyes shut, haptic S1 against printed S1, ten tries each                                                                                                                                     | nobody calls it worse                                                             | two of three call it a motor and dislike it                  |

Where the numbers come from:

- Tests 1, 4, 5, 7 and 9: the simulation. With 0.10° of noise everything passes, because a resting lever gets a constant voltage. At 0.15° only 35 of 48 levers become silent. The sheet of the MA600A promises 0.015°, so 0.03° already means that something is wrong.
- Test 2: 109 µs are calculated for the sum, about 35 µs for sensors, converters and driver. The simulation allows 140 µs until the voltage changes, and the step has 200.
- Test 6: the simulation. The force error of S10 passes its limit of 0.45 N when the angle of the lever is wrong by about 0.7°. The correction leaves 0.3°. The protractor is needed because the check takes the motor and the belt as its ruler: a wheel that runs out by 0.2 mm bends the ruler by 0.6°, and both sensors then agree on a wrong angle.
- Test 8: calculated from the assumed belt of 70 Nm/rad. The range is what the simulation passes, 70 to 600 Nm/rad: a slacker belt gives way so far that the check for a turned magnet takes it for one.
- Test 6 also decides about `SLIP` in `rig.h`: the motor goes off when both angles differ by 0.5° more than the belt explains. The simulation has no play between belt and pulley. If the difference comes near 0.4° while the lever is moved to and fro, this needs another limit.
- Tests 12 to 14: our choice.

### On the finished boards

The firmware assumes these, and no simulation can prove them:

| Measure                                                                                                                                              | Good                                                                                                                                         |
| ---------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| longest step and late steps in `?`, with the desk asking over the ribbon, the log on and an update coming in, and again after a full check was saved | ≤ 150 µs and no late steps while the motor works. During a save or an update core 1 waits for the flash, with the motor off                  |
| MISO of the driver (GP4) behind its 1 kΩ, oscilloscope at the pin                                                                                    | valid 185 ns after the falling edge of the clock, with room to spare: 120 ns are calculated                                                  |
| false alarms of the check for a turned magnet: the slackest belt that is allowed, S10 to and fro and held for ten minutes                            | none. 0.2° between both sensors that the full check has not learned trips it often with a soft belt                                          |
| SDA and SCL while the switches close again after a save or a part of an update, with the desk asking all the time                                    | the next transfer is answered, no line stays low                                                                                             |
| time of a save and of one sector of an update                                                                                                        | the desk switches the 20 V off when a board is silent for 250 ms and more than four questions: a save after the full check should be shorter |

**Build it into a desk module** only when all fourteen pass. Tests 13 and 14 decide the idea, the others only the rig. The sound of the driver in this mode is the first thing to listen to: motor, driver module, supply and Pico are enough for it.

### Wrong wiring, one at a time

Switch the 20 V off before changing a plug.

| Change                        | `?` must say                   | The lever moves, simulated |
| ----------------------------- | ------------------------------ | -------------------------- |
| both coils turned             | passes, this is harmless       | whole travel               |
| coil A or coil B turned       | wrong way: turn one coil round | 4.5° and 5.7°              |
| coil A on the pins of coil B  | wrong way                      | 5.1°                       |
| one coil unplugged            | coil                           | below 1°                   |
| no driver module, or no 20 V  | driver                         | 0°                         |
| motor sensor mounted mirrored | wrong way or belt              | 4.0°                       |
| a sensor unplugged            | sensor                         | 0°                         |
| no belt                       | belt or lever sensor turned    | 0°                         |

The check uses 0.3 A, that is 2.9 N at the grip, and a hand can hold it. Once it has passed, a turned or swapped coil is **not** noticed any more: the hand then feels up to 6.8 N with both coils turned and 5.0 N with one. A lever that is let go reaches 1.4 rad/s. That stays below the 8 N the lever may have anyway, but only locked connectors rule it out.
