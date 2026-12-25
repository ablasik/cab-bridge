# Test rig of the haptic lever

**One real lever unit of the desk on a board, built in two stages.** Stage 1 is only the motor with its driver on a perfboard: it says whether the motor is heard at rest, before anything else is bought. Stage 2 adds the lever and answers how it feels. A Pico 2 and a few parts on a perfboard take the place of the haptic board. Both run the [firmware of the desk](../../src-firmware/haptic/README.md), `build/firmware/dragonbridge-haptic.uf2`, and the serial port takes the place of the desk. The reasons are in [README.md](README.md). Nothing here has been built yet.

## Parts

Prices are net, from the shop pages in December 2026, one USD is 4.154 PLN. Only genuine parts, no unnamed offers.

### Stage 1: does one hear the motor?

| Part                                                              | Order number              | Shop      | Pieces | PLN net each | Goes into the desk later |
| ----------------------------------------------------------------- | ------------------------- | --------- | ------ | ------------ | ------------------------ |
| Stepper motor MOONS'                                              | MS17HD2P4100, 37.50 USD   | MOONS'    | 1      | 155.78       | yes                      |
| its lead, 300 mm, other end bare                                  | 4634 1402 00723, 4.00 USD | MOONS'    | 1      | 16.62        | yes                      |
| Driver module Watterott SilentStepStick TMC5160, 10 to 35 V, V1.5 | 201899, 16.39 EUR         | Watterott | 1      | 72.77        | yes                      |
| Raspberry Pi Pico 2 H, pins fitted                                | SC1632                    | Mouser    | 1      | 23.45        | no                       |
| Monostable TI, DIP                                                | CD74HC123E                | Mouser    | 1      | 4.71         | no                       |
| Socket Samtec, 8 contacts, gold                                   | SSW-108-01-G-S            | Mouser    | 2      | 4.53         | no                       |
| Capacitor TDK, 10 µF 50 V X7R                                     | FG20X7R1H106KRT06         | Mouser    | 1      | 5.06         | no                       |
| Zener diode Diotec, 20 V 5 W                                      | 1N5357B                   | Mouser    | 1      | 2.31         | no                       |
| Current limiter ST                                                | LM317T                    | Mouser    | 1      | 3.12         | no                       |
| Schottky diode, 1 A 40 V                                          | 1N5819-T                  | Mouser    | 2      | 2.31         | no                       |

- Resistors: 5.6 Ω 1 W, 0.33 Ω 1 %, 1 kΩ, 10 kΩ (3), 82 kΩ, 100 kΩ. Capacitors 47 nF and 100 nF (3). A small heat sink for the LM317, a switch for the 20 V.
- A perfboard, hook-up wire, a strip of pins 2.54 mm, two pin sockets of 20 for the Pico, a DIP-16 socket, screw terminals for the 20 V and the four bare wires of the motor (AWG 26). The Zener diode has leads of 1.2 mm: drill its holes to 1.3 mm.
- **The collar for the driver module**, `driver-collar-x2.step`, 6 minutes of printing. It belongs around the two sockets in this stage already: **without it nothing stops a module that is turned round, and that kills it.** It fits a perfboard of 2.54 mm: the two sockets stand five holes apart. It covers 17.9 × 23.4 mm, so keep 8 × 10 holes around them free of other parts, and lead the wires away below the board.
- Soldering iron and solder, a micro-B USB cable that carries data, a multimeter, and a laboratory supply of 20 V or another 20 V supply behind the limiter.

**298 PLN net, 366 PLN with 23 % VAT, plus about 80 PLN for the small parts (estimated).** Shipping comes from three shops. Motor, lead and driver module, 245 PLN of it, go into the desk later.

### Stage 2: does it feel right?

Only when stage 1 has passed.

| Part                                                                          | Order number               | Shop                      | Pieces  | PLN net each  | Goes into the desk later |
| ----------------------------------------------------------------------------- | -------------------------- | ------------------------- | ------- | ------------- | ------------------------ |
| Belt Gates PowerGrip GT3, closed, 252 mm                                      | 9400-42179 (Rubix 1160129) | Rubix                     | 1       | 31.05         | yes                      |
| Pulley Gates 2GT, 20 teeth, 6 mm belt, 5 mm bore. Measure it, see ASSEMBLY.md | Gates 2GT pulley, 3.99 USD | KB-3D or Filastruder, USA | 1       | 16.57         | yes                      |
| Bearing 608-2RS                                                               | SKF608-2RSH                | TME                       | 2       | 17.90         | yes                      |
| Shoulder screw ISO 7379, 8×50, M6                                             | 06050737912                | Brymorex                  | 1       | 3.54          | yes                      |
| Spring plunger M5×18                                                          | KIPP K0317.05              | acc24.pl or kipp.pl       | 1       | 9.26          | yes                      |
| Magnet 6×2.5, diametric                                                       | Enes MW 6A X 2,5 / N35H    | Enes                      | 2       | 1.87          | yes                      |
| M8×100 DIN 912, sold in twos                                                  | 8.8 zinc                   | screw shop                | 2       | 1.79          | yes                      |
| Disc spring 16×8.2×0.9, sold in fives                                         | any brand                  | screw shop                | 5       | 0.37          | yes                      |
| M3×10 DIN 914 set screw, cone point, sold in tens                             | B3X10/BN618                | TME                       | 10      | 0.21          | yes                      |
| Leads JST GH, 305 mm and 203 mm, sold in tens                                 | AGHGH28K305, AGHGH28K203   | Farnell                   | 10 + 10 | 2.12 and 1.86 | no                       |
| Housing JST GHR-06V-S                                                         | GHR-06V-S                  | TME                       | 2       | 0.56          | yes                      |

- **Screws, nuts and washers are sold in packs that serve the whole desk**, together 143 PLN: 6 M3×12, 3 M3×14, 1 M3×30, 4 M2×6, 1 M3×5 set screw, 1 M6 lock nut, 1 M8 lock nut, 1 M3 nut, 10 M3 washer, 4 M2 washer, 2 M8 washer, 12 heat-set insert Ruthex RX-M3x5.7. One M6 washer. The lists with order numbers are in [BOM.md](../../hardware/platform/BOM.md).
- **Two `haptic-sensor` boards from JLCPCB.** Order the four of the desk at once: about 170 to 210 PLN with parts, and 105 to 135 PLN for shipping when they travel alone. Settings in [BOM.md](../../hardware/platform/BOM.md#boards).
- **Prints**, PETG, about 390 g and 11 hours, and the four test pieces first: one piece each of `frame-x2`, `rotor-x2` (infill 100 %), `lever-sensor-bracket-x2`, `motor-sensor-holder-x2`, `motor-magnet-cap-x2`, `friction-pad-x2`, `magnet-cap-nut-x2`, `guide-x2`, `stem-h60-x2`, a panel (`panel-n1` or `panel-n7`), a grip with its cap, and three of `spacer-x6`.
- Cyanoacrylate gel, a tap M5, a spring scale, a board of 12 to 18 mm, two clamps, five M3 screws 6 mm longer than the board is thick.

**About 292 PLN net without the boards, about 570 to 640 PLN with them**, without filament, tools and the rest of the shipping. All but the cut leads go into the desk later.

**The driver module comes with pin headers in the bag** (shop page). When they are loose, solder them as described at [the pins of the module](#wiring).

### Why these, and what came second

| Part          | Why it is the best                                                                                                                                                                                    | Second                                                                                                                                                                   |
| ------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| motor         | most torque per watt of the motors that fit in length, detent torque and inertia no larger than before, both on the maker's page. The 1 A winding, because the volts that the driver loses weigh less | MS17HD2P4150 (1.5 A, same price): more voltage in reserve, same hiss. MS17HD6P: a quarter less heat, but 8.5 mm longer and 25 instead of 15 mNm of detent torque         |
| sensor        | the only one with a guaranteed noise (≤ 0.015°). 32 µs of delay at most, 12 kHz. On our own board, as in the desk                                                                                     | AS5047D: 0.068° of noise still passes the simulation, but it needs another `readSensors`. MagnTek MT6835: ±0.5° of error before calibration. AEAT-8800: noise not stated |
| driver module | the only one whose data sheet describes StealthChop as a voltage source for each coil, on a genuine board: Trinamic lists this module in its own data sheet, the maker publishes the schematic        | BIGTREETECH TMC5160T Pro, from 18.99 USD at BIQU. The TMC2240 module of the version before: its sheet does not describe this mode                                        |
| belt, pulley  | the pair Gates made the 2GT profile for, glass fibre cord. Closed, 126 teeth, as the wheel of the rotor and the frame need it                                                                         | MISUMI pulley GPA20GT2060-A: machined aluminium, but MISUMI Europe sells to companies only                                                                               |

These boards are for the rig. In a desk the sensor chips sit on our own board, and the driver module stays a module in a socket.

## Wiring

All grounds meet at the supply. The Pico takes its power from USB, the motor from the 20 V supply through a **switch within reach**, the limiter and a Schottky diode. **USB first, then the 20 V; off in the reverse order.** The [maker of the module](https://learn.watterott.com/silentstepstick/faq/) wants the 20 V first, or a Schottky diode from VIO to VM. The diode is in the table below. **Its band points to VM:** the other way round it puts 20 V on the 3.3 V and kills the Pico. Check it with the meter before the first power.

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
| GP10   | ground: it says that a driver module is seated                            |
| 3V3    | both sensors, driver module VIO, 74HC123 pin 16                           |

| `haptic-sensor`, plug J1   | Goes to     |
| -------------------------- | ----------- |
| pin 1 (3V3), pin 2 (GND)   | 3V3, ground |
| pin 3 (CS), pin 4 (SCK)    | CS, SCK     |
| pin 5 (MISO), pin 6 (MOSI) | MISO, MOSI  |

The motor sensor hangs on the 305 mm leads, the lever sensor on the 203 mm ones, as in the desk: the clock of 8 MHz over this length is part of the test. Push one end into the housing GHR-06V-S and cut the contact off the other. All wires are black: count the contacts.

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
| VIO                                       | 3.3 V, and the second Schottky diode: **band to VM**, other end to VIO                                      |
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

**The pins of the module**, seen from the side with the transistors, beginning at the end with VM and EN ([maker, V1.5](https://learn.watterott.com/silentstepstick/pinconfig/tmc5160/)). The two rows are 12.7 mm apart:

| Row | 1   | 2   | 3   | 4   | 5   | 6   | 7    | 8   |
| --- | --- | --- | --- | --- | --- | --- | ---- | --- |
| one | EN  | SDI | SCK | CS  | SDO | DCO | STEP | DIR |
| two | VM  | GND | M2B | M2A | M1A | M1B | VIO  | GND |

**When the pins come loose**, solder them with the module in its place, so they stand straight and on the right side:

1. Push the two rows of 8 with their long ends into the two sockets, and two single pins into the holes of the collar, beside EN. These two are DIAG0 and DIAG1. They carry no signal here, but **without them the collar does not stop a module that is turned round.** Any strip with 2.54 mm gives them.
2. Lay the module on top, **the side with the transistors up**, EN over EN and VM over VM. Pins on the other side would mirror both rows.
3. Solder all 18 from above. Nothing has power yet.

The solder jumpers SPI_MODE and SD_MODE must be closed, as they are delivered. One 100 nF belongs at pins 16 and 8 of the 74HC123, one at the input of the LM317.

**The 0.33 Ω tells the current.** The driver measures none in this mode. What it takes from its supply does: 0.3 A in one coil are about 20 mA there. The sketch first looks at what the driver takes for itself, then learns the resistance of coils and driver from the difference, also while they get warm. A missing coil shows there too. One count of the converter is 2.4 mA, so only averages over 50 ms count, and only from 12 mA on. The resistor lifts the ground of the module by at most 0.08 V. With 1 Ω its logic supply could fall below the 3.0 V it needs.

**The capacitor is small on purpose**: 10 µF, and another 10 µF on the module. What they hold, a wrong program can turn into force at once. Do not put a larger one there. A pull gives up to 3.5 W back, the Zener diode takes it, 0.2 W on average.

Each magnet sits **2.5 to 4 mm** in front of the sensor chip and within 0.5 mm of its centre. The chip wants 20 to 80 mT, and this magnet gives about 65 mT at 2.5 mm, 50 at 3 mm and 32 at 4 mm (calculated for 1.2 T). The prints of the desk keep this distance. Use locked connectors for motor and sensors: a motor plug that changes while it runs is not detected (see below).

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
| hard stops, friction pad with its spring | stand the 12 N a hand may use, and hold the lever without power                      | as in the desk                          |
| switch in the 20 V line                  | the last word                                                                        |                                         |

**The driver itself limits nothing here.** As a voltage source it would let 6 A flow if a program asks for the whole supply. So the two rows in bold are the limit, and both are parts without a register. The figures are for the worst parts together: wire 10 % thin, limiter 5 % and capacitor 20 % high, capacitor charged up to the clamp, any voltage a program can choose. That leaves 0.8 N to the 12 N of the desk. The version before had 1000 µF and could push with 14.7 N for 40 ms.

This is the force of a lever that is held. A wrong program can also throw a free lever against its hard stop, with at most about 0.3 J (estimated from the 4 W of the supply).

The price: **a very fast hand can empty the supply.** In ordinary use the voltage stays above 14.7 V. Wilder shaking lets it fall below 12 V, the motor then lets go for 50 ms and goes on by itself. Only when that happens eight times in ten seconds, or the supply stays away, it stops with "supply".

The watchdog of the chip (100 ms) is a second layer and not a replacement: it is set up by the same program.

The time of the monostable is `K·R·C` with K about 0.47 at 3.3 V (Nexperia data sheet, figure 6), so 2.2 ms, plus 6 µs until the driver is off. The simulation uses 2.5 ms. The heartbeat rises every 0.4 ms, and the chip needs 0.3 ms between two edges.

## Commands

Open the serial port and type one letter.

| Key      | What it does                                                                                                            |
| -------- | ----------------------------------------------------------------------------------------------------------------------- |
| `b`      | bench: this computer takes the place of the desk                                                                        |
| `s`      | full check, 20 s, hands off. Also finds the middle                                                                      |
| `g`, `x` | go, or clear a fault; off                                                                                               |
| `1`-`0`  | feel of S1 to S10                                                                                                       |
| `+`, `-` | move to 20°, to -20°                                                                                                    |
| `l`      | log on or off, 1000 lines a second                                                                                      |
| `c`      | 0.8 s of raw angles of both sensors and their noise                                                                     |
| `h`      | the program hangs on purpose                                                                                            |
| `m`      | the motor alone, without sensors and lever: it holds with 0.3 A, `m` again turns it by 7° and by 36° a second, then off |
| `u`      | restart as a USB drive, for a new firmware                                                                              |
| `?`      | state, reason of the last fault, longest step                                                                           |

The first time: `b`, `s`, a feel, then `g`. Later `b`, a feel and `g`: the learned values stay in the flash, and the short check runs by itself.

## Build

**Stage 1.** Wire the parts of the table on a perfboard with the motor lying on the table, nothing on its shaft. Before the driver module goes in: short its place for VM to ground through an ammeter, the limiter must hold 0.23 A or less. Only for some seconds: it gets hot. Then test A. Without sensors `?` says that they do not answer and that the full check is missing, that is right here. After `h` the board restarts: open the port again, then `b` and `m`.

**Stage 2.** Print the test pieces, then the parts. Build the unit by [ASSEMBLY.md](../../hardware/platform/ASSEMBLY.md#lever-mechanism-twice), steps 1 to 12, without the angle sensor board, its bracket and the cap on the head of the axle. The perfboard lies beside it.

**The board.** The frame has five M3 inserts in its floor and stands flat, nothing is lower. Drill 3.4 mm at these places, measured from the left and the front edge of the frame (66.8 × 142.4 mm), seen from above with the belt to the right. The screws may enter the frame by 6.5 mm at most, 0.2 Nm. Clamp the board to the table.

| Hole | From the left | From the front |
| ---- | ------------- | -------------- |
| 1    | 6.4           | 25.9           |
| 2    | 60.4          | 25.9           |
| 3    | 6.4           | 51.9           |
| 4    | 60.4          | 51.9           |
| 5    | 55.4          | 116.9          |

**Keep the panel and the guide on whenever the 20 V are on:** without them the rotor and its stops are open from above and can catch a finger.

## Test plan

In this order: A, then B without power, then 1, 6, 4, 5, 3, 10, 7, 8, 9, 11, 2, 12, 13, 14. The first steps are the cheapest way to find out that it will not work. **Kill** means: stop, do not tune further. Between both columns: change something and measure again.

| #   | Test                                                                                                                                                                                                                                                                                                                                                                                                                                                    | Pass                                                                                       | Kill                                                         |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ | ------------------------------------------------------------ |
| A   | **The motor alone** (stage 1). `b`, `m`. **First prove that it is on: 1.2 V DC across coil A and a shaft that resists your fingers.** Without that silence means nothing. Then a quiet room, 0.5 m, supply as far away as its lead allows, motor on a folded towel, then on the bare table. Compare with `x`, the 20 V still on: only a sound that goes away with `x` comes from the motor. Then `m` again, both speeds. Then `h`: the shaft goes loose | at rest no sound that goes away with `x`                                                   | such a sound at 0.5 m: stop here, buy nothing more           |
| B   | **Friction without power.** Spring scale at the grip, plunger at first touch and after 1 and 2 turns, belt on and off                                                                                                                                                                                                                                                                                                                                   | the lever stays between 30° forward and 30° back, with 0.5 to 0.7 N at one of the settings | more than 1 N at first touch                                 |
| 1   | **Sensor noise.** 20 V off, lever held by the friction pad, `c`                                                                                                                                                                                                                                                                                                                                                                                         | both ≤ 0.03° RMS                                                                           | > 0.10° with a good magnet                                   |
| 2   | **Time.** `?` after a minute of test 7                                                                                                                                                                                                                                                                                                                                                                                                                  | longest step ≤ 150 µs, no late steps                                                       | > 190 µs after moving the floating point routines to RAM too |
| 3   | **Heartbeat.** Oscilloscope on GP7 and EN. `s`, then `h` while it moves: only 0.3 A flow. In the first second coil A must get 1.2 V on average, 35 kHz: this proves the voltage mode                                                                                                                                                                                                                                                                    | EN high ≤ 3 ms after the last edge, `?` then says "the program hung"                       | none: no `g` before it passes                                |
| 4   | **Start-up check** with everything right, five times                                                                                                                                                                                                                                                                                                                                                                                                    | passes each time, 14 to 20 s                                                               | none: it is wiring                                           |
| 5   | **Wrong wiring** on purpose, see below                                                                                                                                                                                                                                                                                                                                                                                                                  | right reason each time, lever moves < 10°                                                  | none: do not run it before it passes                         |
| 6   | **Linearity.** After `s`, `?` names the learned error of each sensor. Then `x`, `l`, and move the lever slowly from end to end by hand: `lever_deg` against `motor_deg`, and against a printed protractor every 10°                                                                                                                                                                                                                                     | learned ≤ 3°, both differences ≤ 0.3°, and five checks learn the same within 0.2°          | > 0.8° left after the correction, magnets centred            |
| 7   | **Force.** `0`, `g`, `l`, spring scale at 105 mm, slowly over -26° in both directions. Half the sum is the motor, half the difference is friction                                                                                                                                                                                                                                                                                                       | 4.5 N ± 10 %, and `ohm` 4 ± 0.6                                                            | < 3.5 N with the right `ohm`                                 |
| 8   | **Belt.** `x`, `c`, and tap the grip. The two angles ring against each other. Expected 190 Hz with 41 N in each strand. Again with the slackest belt you would accept                                                                                                                                                                                                                                                                                   | 190 to 560 Hz                                                                              | none: tighten the belt, or put it into `sim.cpp` and rerun   |
| 9   | **Quiet.** S1 and S10, every position, grip free, held loosely, held firmly                                                                                                                                                                                                                                                                                                                                                                             | never hums; after 5 s at rest the lever moves < 0.05°                                      | hums at half of `SLOPE_MAX`                                  |
| 10  | **Hang.** `h` with the lever pushed out of a click                                                                                                                                                                                                                                                                                                                                                                                                      | force gone at once, `?` then says "the program hung"                                       | none: see 3                                                  |
| 11  | **Faults.** Pull each sensor plug. With the 20 V off: loosen the motor and put the belt on one tooth further; turn the motor magnet cap by 3° before it is glued                                                                                                                                                                                                                                                                                        | off each time or no start, right reason                                                    | none: fix it                                                 |
| 11a | **Magnets nearby.** `l`, lever still, 20 V off: bring a phone, headphones and a speaker to the lever sensor from the side, 15 mm away and further                                                                                                                                                                                                                                                                                                       | both angles differ by less than 0.2° at 20 cm from a speaker and with a phone at 5 cm      | none: write the distance into the assembly guide             |
| 12  | **Heat.** Lean on the soft stop until the motor warms by less than 1 K in ten minutes. Also measure the plate of the frame at the motor, and the belt afterwards                                                                                                                                                                                                                                                                                        | motor < 60 °C at its case, plate < 50 °C, belt tension as before                           | > 80 °C                                                      |
| 13  | **Ear.** Quiet room, 0.5 m, lever at rest in a click, then held by a hand, then moved slowly                                                                                                                                                                                                                                                                                                                                                            | not heard at rest and held; a soft hiss at most while it moves                             | heard at rest                                                |
| 14  | **Hand.** Three people, eyes shut, S1 and S10, ten tries each: name every position, then say how it feels                                                                                                                                                                                                                                                                                                                                               | every position found, nobody calls it unpleasant                                           | two of three dislike it                                      |

Where the numbers come from:

- Tests 1, 4, 5, 7 and 9: the simulation. With 0.10° of noise everything passes, because a resting lever gets a constant voltage. At 0.15° only 35 of 48 levers become silent. The sheet of the MA600A promises 0.015°, so 0.03° already means that something is wrong.
- Test 2: 109 µs are calculated for the sum, about 35 µs for sensors, converters and driver. The simulation allows 140 µs until the voltage changes, and the step has 200.
- Test 6: the simulation. The force error of S10 passes its limit of 0.45 N when the angle of the lever is wrong by about 0.7°. The correction leaves 0.3°. The protractor is needed because the check takes the motor and the belt as its ruler: a wheel that runs out by 0.2 mm bends the ruler by 0.6°, and both sensors then agree on a wrong angle.
- Test 8: calculated from the assumed belt of 70 Nm/rad. The range is what the simulation passes, 70 to 600 Nm/rad: a slacker belt gives way so far that the check for a turned magnet takes it for one.
- Test 6 also decides about `SLIP` in `rig.h`: the motor goes off when both angles differ by 0.5° more than the belt explains. The simulation has no play between belt and pulley. If the difference comes near 0.4° while the lever is moved to and fro, this needs another limit.
- Tests A, B and 12 to 14: our choice. The weight of the lever needs up to 0.64 N at 40°, 0.6 N hold it up to 37°. In the simulation 0.5 to 0.7 N only fail with sensors twice as wrong as their sheet allows and in the wildest shaking, 0.8 N already leave a lever beside its position, and above 1.2 N of friction the weakest spring-back no longer brings the lever home.

### On the finished boards

The firmware assumes these, and no simulation can prove them:

| Measure                                                                                                                                              | Good                                                                                                                                         |
| ---------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| longest step and late steps in `?`, with the desk asking over the ribbon, the log on and an update coming in, and again after a full check was saved | ≤ 150 µs and no late steps while the motor works. During a save or an update core 1 waits for the flash, with the motor off                  |
| MISO of the driver (GP4) behind its 1 kΩ, oscilloscope at the pin                                                                                    | valid 185 ns after the falling edge of the clock, with room to spare: 120 ns are calculated                                                  |
| false alarms of the check for a turned magnet: the slackest belt that is allowed, S10 to and fro and held for ten minutes                            | none. 0.2° between both sensors that the full check has not learned trips it often with a soft belt                                          |
| SDA and SCL while the switches close again after a save or a part of an update, with the desk asking all the time                                    | the next transfer is answered, no line stays low                                                                                             |
| time of a save and of one sector of an update                                                                                                        | the desk switches the 20 V off when a board is silent for 250 ms and more than four questions: a save after the full check should be shorter |

**Order the boards of the desk** only when all of them pass. A, 13 and 14 decide the idea, the others only the rig. Screw the unit into one printed `housing-x2` with its side cover at the end and repeat 12 and 13: the housing is a sounding board and keeps the heat.

### What the rig cannot show

- The haptic board: timing behind its 1 kΩ resistors, the switch for a seated module, clamp, watchdog of the ribbon, update over the ribbon.
- The power board with its limiters, swapped 20 V cables, the check against the angle sensor of the desk.
- Whether the desk tips or slides.
- What takes months: creep of the belt tension and of the motor plate, wear of the friction pad, the glue of the magnet cap.
- The spread between parts: it is one motor, one belt, one print.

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
