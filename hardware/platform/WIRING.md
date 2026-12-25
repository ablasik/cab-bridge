# Wiring of the control desk

Tables between the `generated` marks come from `pcb/src/boards.py`, see `README.md`. How to make the cables is in `CABLES.md`. Nothing is built or measured yet.

## Overview

```mermaid
flowchart LR
  PC -- USB-C --> C[Power board, rear wall]
  C -- "power, 10 wires" --> M[Main board with the Pico]
  C -- "USB data, micro-B plug" --> M
  M -- 8 wires --> D[Display]
  M -- 7 wires --> K[Knob board]
  M == "ribbon 10 wires" ==> N1[Node board, left module]
  M == "ribbon 10 wires" ==> N2[Node board, right module]
  N1 -- 8 wires --> B1[Direction button board]
  N1 -- 4 wires --> S1[Angle sensor board]
  N2 -- 8 wires --> B2[Start button board]
  N2 -- 4 wires --> S2[Angle sensor board]
  N1 == same ribbon ==> H1[Haptic board, left module]
  N2 == same ribbon ==> H2[Haptic board, right module]
  C -- 20 V --> H1
  C -- 20 V --> H2
  H1 -- 4 wires --> Mo1[Motor]
  H2 -- 4 wires --> Mo2[Motor]
  H1 -- 2 × 6 wires --> F1[Two fast sensors]
  H2 -- 2 × 6 wires --> F2[Two fast sensors]
```

Rules: every cable between two boards has a keyed connector at both ends. Every cable but those of the display and the motors is **1:1, pin 1 to pin 1**. A dot on the board marks pin 1, the function is printed next to the plug.
No loose wire goes to a button, knob or sensor.

## Module bus

One 10-wire ribbon, 1.27 mm pitch, red wire on pin 1. The same pinout on every board. Header Amphenol T821110A1S100CEU, socket T812110A101CEU.

<!-- generated: ribbon -->

| Pin | Signal | Left, main J1 | Right, main J2 |
| --- | ------ | ------------- | -------------- |
| 1   | 12V    | +12 V         | +12 V          |
| 2   | GND    | GND           | GND            |
| 3   | SDA    | SDA0          | SDA1           |
| 4   | GND    | GND           | GND            |
| 5   | SCL    | SCL0          | SCL1           |
| 6   | 3V3    | +3.3 V        | +3.3 V         |
| 7   | GND    | GND           | GND            |
| 8   | GND    | GND           | GND            |
| 9   | 5V     | +5 V          | +5 V           |
| 10  | 3V3    | +3.3 V        | +3.3 V         |

<!-- end: ribbon -->

- Main board to node board: the two sockets sit on **opposite** faces of the ribbon. Lengths are in `CABLES.md`.
- Node board to haptic board: the same ribbon goes on, with a third socket. Node board to node board: both sockets sit on the **same** face.
- Left ribbon (main J1): bus 0, GP20 and GP21, together with the lamp expander of the main board at 0x27. Right ribbon (main J2): bus 1, GP6 and GP7.
- Pin 9 (+5 V) feeds the haptic boards, which make their own 3.3 V from it. The Pico, the display and all modules get their 5 V from U2 on the power board.
- One module per side needs no setting. For more modules in a row on one side, see the DIP switch below.

## Power, USB-C with Power Delivery

The rear wall has two sockets: **POWER** for the charger and **DATA** for the computer. The desk needs a charger with 20 V and 3 A (60 W or more), for example IKEA SJÖSS 65 W.

U1 on the power board (STUSB4500) talks to the charger. It needs no Pico for that and carries its own CC resistors. The Pico switches lamps and levers on only after two answers agree:

1. the contract with the charger, read from U1 over I2C (0x28 on the left bus)
2. the voltage at the input, read on GP28 through R3 and R4 (68 kΩ and 10 kΩ)

| Supply                        | On GP28 | Lamps and haptic levers                                  |
| ----------------------------- | ------- | -------------------------------------------------------- |
| charger with 20 V 3 A         | 2.56 V  | on                                                       |
| weaker charger, or a computer | 0.64 V  | off, the screen names the charger. Everything else works |

- **The main switch Q2** connects the board only while U1 sees a charger, and opens slowly. In front of it are the resettable fuse F1 (3 A) and the surge clamp D3.
- **5 V** for the Pico and the display comes from the step-down converter U2. From a 5 V port it stays fully on and passes a little less.
- **12 V** for the lamps comes from U3, the same circuit. R7 and R8 let it start only between 16.5 and 18 V, so there is no 12 V from a weaker supply. Its output V20_OK reports it.
- **A short of the 12 V** ends at U4 (TPS1H200A): it limits the current to 0.68 to 0.94 A, then switches off and tries again about every second. Lamps that stay dark or blink about once a second mean a short or too much load on the 12 V. The display and the modules keep running. R14 and R16 set the limit.
- **20 V for two haptic levers** (J5 and J6, Molex Micro-Fit, pin 1 is +20 V): U6 and U7 with R23 and R24 let at most 0.23 A through, D5 and D6 let nothing back. The outputs open only when the Pico asks for it through U8 and V20_OK agrees. An output pulled below about 8 V, by a short circuit for example, switches itself off after about 0.1 s (Q8, Q9) and stays off until the Pico asks again.
- **U8** (TCA9534A, 0x38 on the left bus) carries the signals that have no wire to the main board: the switches of the two levers, their voltage, V20_OK and "a computer is at DATA".
- **DATA** (J4) carries only the two data lines, through the protection chip U5, over J3 to the Pico. Its 5 V feed nothing.
- `pcb/src/power_calc.py` calculates all limits, nothing is measured yet.
- D1 on the main board keeps 5 V from a cable in the socket of the Pico away from the power board.
- The micro-B plug carries data only. 5 V reaches the Pico through its VSYS pin.

### Plug of the power board

JST PH, 10 contacts, power board J2 to main board J4. A later power board must keep this table; then nothing else changes.

<!-- generated: powerplug -->

| Pin | Signal     | Wire   |
| --- | ---------- | ------ |
| 1   | +5 V       | red    |
| 2   | +5 V       | red    |
| 3   | GND        | black  |
| 4   | +12 V      | orange |
| 5   | GND        | black  |
| 6   | +3.3 V     | white  |
| 7   | SDA0       | blue   |
| 8   | SCL0       | green  |
| 9   | LAMP_EN    | violet |
| 10  | VBUS_SENSE | yellow |

<!-- end: powerplug -->

## Pins of the Pico

<!-- generated: pins -->

| Pin  | Net        | Pin  | Net        |
| ---- | ---------- | ---- | ---------- |
| GP0  | TFT_BL     | GP13 | BTN_ETCS   |
| GP1  | TFT_RST    | GP14 | LIGHT_SW   |
| GP2  | PICO_CLK   | GP15 | MENU_SW    |
| GP3  | PICO_DIN   | GP16 | BTN_ACK    |
| GP4  | TFT_DC     | GP17 | BTN_HORN1  |
| GP5  | TFT_CS     | GP18 | BTN_DOOR_L |
| GP6  | SDA1       | GP19 | MENU_B     |
| GP7  | SCL1       | GP20 | SDA0       |
| GP8  | BTN_DOOR_R | GP21 | SCL0       |
| GP9  | BTN_DOOR_C | GP22 | MENU_A     |
| GP10 | BTN_SAND   | GP26 | LIGHT_B    |
| GP11 | BTN_HORN2  | GP27 | LIGHT_A    |
| GP12 | LAMP_EN    | GP28 | VBUS_SENSE |

<!-- end: pins -->

Buttons and encoder contacts close to ground. The buttons and both encoder pushes have 3.3 kΩ to 3.3 V on the board, about 1 mA through the contact. The A and B lines
of the encoders have 10 kΩ on the board.

## Lamp expander of the main board

MCP23017 at 0x27. The firmware recognises this board by it, so it must always be fitted. It drives the twelve lamps through two TBD62083 (U2 and U3) and reads the four contacts of the back row:
GPA0 spring brake, GPA1 brake releaser, GPA2 cruise control, GPA3 shunting.

**Lamps:**

<!-- generated: mainlamps -->

| MCP23017 | Lamp    |
| -------- | ------- |
| GPB0     | DOOR_L  |
| GPB1     | HORN1   |
| GPB2     | ACK     |
| GPB3     | HORN2   |
| GPB4     | DOOR_C  |
| GPB5     | ETCS    |
| GPB6     | SAND    |
| GPB7     | DOOR_R  |
| GPA4     | SPRING  |
| GPA5     | RELEASE |
| GPA6     | CRUISE  |
| GPA7     | SHUNT   |

<!-- end: mainlamps -->

## Node board

The same board in every lever module: an MCP23017, a TBD62083 for the lamps and the plug of the angle sensor.

<!-- generated: node -->

| Plug | Pin | Function              | MCP23017 |
| ---- | --- | --------------------- | -------- |
| J3   | 1   | contact               | GPA0     |
| J3   | 2   | contact               | GPA1     |
| J3   | 3   | contact               | GPA2     |
| J3   | 4   | lamp                  | GPB1     |
| J3   | 5   | lamp                  | GPB2     |
| J3   | 6   | lamp                  | GPB3     |
| J4   | 1   | contact               | GPA3     |
| J4   | 2   | contact               | GPA4     |
| J4   | 3   | contact               | GPA5     |
| J4   | 4   | lamp                  | GPB4     |
| J4   | 5   | lamp                  | GPB5     |
| J4   | 6   | lamp                  | GPB6     |
| J5   |     | angle sensor on, high | GPB0     |

<!-- end: node -->

DIP switch SW1 (Omron A6T-2104), the number of the module on its side:

| Module, counted from the control module | Pole 1 | Pole 2 | Address |
| --------------------------------------- | ------ | ------ | ------- |
| first                                   | off    | off    | 0x20    |
| second                                  | on     | off    | 0x21    |
| third                                   | off    | on     | 0x22    |
| fourth                                  | on     | on     | 0x23    |

- U3, a 24AA025E48 at 0x50 plus the number of the module, holds a serial number from the factory and 128 free bytes. **Planned:** type, revision, role and calibration of the module, so that it keeps its settings
  when it changes its place. The firmware does not use it yet.
- The angle sensor is off after power-up. Only one sensor per side may be connected at a time.
- Contacts close to ground, 3.3 kΩ to 3.3 V on the board. A high pin of the expander lights its lamp.

## Haptic board

One in every lever module. Its plugs, pins and what the hardware guarantees are in [HAPTIC.md](HAPTIC.md), its firmware in [src-firmware/haptic](../../src-firmware/haptic/README.md).

- Its switch MODULE NO has the same setting as the switch of the node board beside it.
- The driver module goes into the two sockets DRIVER VM and DRIVER, with the printed collar around them. Only a module with all its pins is safe there. Its solder jumpers SPI_MODE and SD_MODE must be closed, as they are delivered: look before you plug it in. A wrong jumper only keeps the lever off. Never run the board from a bench supply without the power board or a current limit.
- SERVICE is for the bench: it feeds the 3.3 V of the board, never the motor and never the ribbon.

## Cable routes

The ribbons run along the side walls, pass through the slots between the modules and hang in one loop before they come up to the main board. The cables of the power board, the button plates and the sensors are tied to bridges in the side walls; the display cable and the knob cable hang free. Every cable has
the spare length that a panel or a lever needs to come out, see `CABLES.md`. The node board is screwed to four posts. The display has eight contacts and the knobs seven, so these two cannot be swapped. **The lid cables have eight contacts too: never plug one into the display plug J3 of the main board, and never plug the display into a node board.** Their pin 8 carries 12 V when the lamps are on. Mark the display cable. The plugs J3 and J4 of a node board are equal: the button plate belongs into J3.

## Boards

Black, 1.6 mm, two layers, `haptic` four. `main` is 136 × 86 mm, the others are under 100 mm. All are plain rectangles, except the `lid` board with its two cut upper corners. Order the ZIP files in `pcb/gerber/`: two `lid`, two `node`, two `sensor` and two `haptic` boards are used, four `haptic-sensor`, one `main`, one `knobs` and one `power`.

<!-- generated: boards -->

| Board           | Size mm      | Module  | Title                                              |
| --------------- | ------------ | ------- | -------------------------------------------------- |
| `main`          | 136.0 × 86.0 | control | Control module, main board with all twelve buttons |
| `knobs`         | 25.3 × 57.2  | control | Control module, knob board                         |
| `node`          | 64.0 × 37.0  | lever   | Lever or button module, node board                 |
| `lid`           | 77.0 × 20.9  | lever   | Lever module, three buttons on the slope           |
| `sensor`        | 23.0 × 34.5  | lever   | Lever angle sensor                                 |
| `power`         | 70.0 × 70.0  | control | Control module, power board with USB-C             |
| `haptic`        | 64.0 × 44.0  | lever   | Lever module, haptic board                         |
| `haptic-sensor` | 26.0 × 26.0  | lever   | Lever module, fast angle sensor                    |

<!-- end: boards -->

`pcb/desk-*.pc` opens in PCBCraft, `pcb/kicad/` holds the same boards for KiCad, `pcb/src/` the scripts that make them. Every board passed the electrical and design rule check with no
error. The Gerber files were read back and compared with the net list: no open net, no short, no missing pad.

## Address plan

| Address      | Left bus (GP20, GP21)                 | Right bus (GP6, GP7)   |
| ------------ | ------------------------------------- | ---------------------- |
| 0x20 to 0x23 | lever modules 0 to 3                  | lever modules 0 to 3   |
| 0x24 to 0x26 | free for later modules                | free for later modules |
| 0x27         | main board                            | free                   |
| 0x28         | power board (STUSB4500)               | free                   |
| 0x30 to 0x33 | haptic boards of the modules 0 to 3   | the same               |
| 0x36         | angle sensor, one connected at a time | the same               |
| 0x50 to 0x53 | memory of the modules 0 to 3          | the same               |

## Where every part goes

The front of a board is the side with the printed name (`DragonBridge main r2` and so on), the back is the other side. The reference (R1, C3, U2) is printed next to each part, a dot marks pin 1 of parts
with more than two pins. Where the direction matters, the table says it.

The `lid` board is used twice. Its values name the direction buttons (TYL, 0, PRZOD, left to right). On the start plate the same three places are PANTO ▲, WS and PANTO ▼.

The letter before `/12V/A` in the order number of a button is the colour of its ring: Y yellow, W white, B blue, R red.

The bar on the body of a diode is its cathode.

<!-- generated: placement -->

**main**

| Ref                                                                | Value         | Order number              | Side  | Which way round                                                          |
| ------------------------------------------------------------------ | ------------- | ------------------------- | ----- | ------------------------------------------------------------------------ |
| SW1                                                                | CZUWAK/SHP    | ONPOW GQ16F-10E/J/Y/12V/A | front | lamp pin + of the button at the printed +                                |
| SW2                                                                | SYRENA 1      | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                                |
| SW3                                                                | SYRENA 2      | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                                |
| SW4                                                                | PIASEK        | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                                |
| SW5                                                                | ETCS          | ONPOW GQ16F-10E/J/B/12V/A | front | lamp pin + of the button at the printed +                                |
| SW6                                                                | DRZWI L       | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                                |
| SW7                                                                | ZAMKNIJ       | ONPOW GQ16F-10E/J/R/12V/A | front | lamp pin + of the button at the printed +                                |
| SW8                                                                | DRZWI P       | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                                |
| SW9                                                                | HAM. SPR.     | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                                |
| SW10                                                               | ODBL. HAM.    | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                                |
| SW11                                                               | TEMPOMAT      | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                                |
| SW12                                                               | MANEWRY       | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                                |
| A1                                                                 | Pico 2        | Harwin M20-7822046        | back  | two strips of 20; the USB socket of the Pico at the printed USB          |
| J1                                                                 | BUS LEFT      | Amphenol T821110A1S100CEU | back  | slot of the box at the gap in the printed outline                        |
| J2                                                                 | BUS RIGHT     | Amphenol T821110A1S100CEU | back  | slot of the box at the gap in the printed outline                        |
| J3                                                                 | DISPLAY       | JST S8B-PH-K-S            | back  | pin 1 at the printed dot, the opening at the double line                 |
| J4                                                                 | POWER         | JST B10B-PH-K-S           | back  | pin 1 at the printed dot, the deeper side of the plug at the double line |
| J5                                                                 | KNOBS         | JST S7B-PH-K-S            | back  | pin 1 at the printed dot, the opening at the double line                 |
| U1                                                                 | MCP23017-E/SO | Microchip MCP23017-E/SO   | back  | pin 1 mark of the chip (dot or notch) at the printed dot                 |
| U2, U3                                                             | TBD62083AFWG  | Toshiba TBD62083AFWG      | back  | pin 1 mark of the chip (dot or notch) at the printed dot                 |
| R1, R2, R3, R4, R5, R6, R7, R8, R9, R10, R11, R12, R17, R18        | 3k3           | Yageo RC0805FR-073K3L     | back  | either way                                                               |
| R21, R22, R23, R24, R25, R26, R27, R28, R29, R30, R31, R32         | 330           | Yageo RC0805FR-07330RL    | back  | either way                                                               |
| C11, C12, C13, C14, C15, C16, C17, C18, C19, C20, C21, C22, C1, C3 | 100n          | Yageo CC0805KRX7R9BB104   | back  | either way                                                               |
| R13, R14, R15, R16                                                 | 1k5           | Yageo RC0805FR-071K5L     | back  | either way                                                               |
| R33, R34, R35, R36                                                 | 10k           | Yageo RC0805FR-0710KL     | back  | either way                                                               |
| R37, R38                                                           | 150           | Yageo RC0805FR-07150RL    | back  | either way                                                               |
| C4                                                                 | 10u           | Samsung CL21A106KAYNNNE   | back  | either way                                                               |
| C6, C7, C8                                                         | 10u 25V       | Samsung CL21A106KAYNNNE   | back  | either way                                                               |
| D1                                                                 | SS24          | Vishay SS24-E3/52T        | back  | bar of the diode at the printed bar                                      |

**knobs**

| Ref | Value      | Order number              | Side  | Which way round                                                          |
| --- | ---------- | ------------------------- | ----- | ------------------------------------------------------------------------ |
| SW1 | HEADLIGHTS | Bourns PEC11R-4220K-S0024 | front | fits one way only                                                        |
| SW2 | MENU       | Bourns PEC11R-4220K-S0024 | front | fits one way only                                                        |
| J1  | TO MAIN    | JST B7B-PH-K-S            | back  | pin 1 at the printed dot, the deeper side of the plug at the double line |

**node**

| Ref                             | Value         | Order number              | Side  | Which way round                                                          |
| ------------------------------- | ------------- | ------------------------- | ----- | ------------------------------------------------------------------------ |
| J1                              | BUS IN        | Amphenol T821110A1S100CEU | front | slot of the box at the gap in the printed outline                        |
| J2                              | BUS OUT       | Amphenol T821110A1S100CEU | front | slot of the box at the gap in the printed outline                        |
| J3                              | BUTTONS 1     | JST B8B-PH-K-S            | front | pin 1 at the printed dot, the deeper side of the plug at the double line |
| J4                              | BUTTONS 2     | JST B8B-PH-K-S            | front | pin 1 at the printed dot, the deeper side of the plug at the double line |
| J5                              | ANGLE SENSOR  | JST B4B-PH-K-S            | front | pin 1 at the printed dot, the deeper side of the plug at the double line |
| U1                              | MCP23017-E/SO | Microchip MCP23017-E/SO   | front | pin 1 mark of the chip (dot or notch) at the printed dot                 |
| U2                              | TBD62083AFWG  | Toshiba TBD62083AFWG      | front | pin 1 mark of the chip (dot or notch) at the printed dot                 |
| R1, R2, R3, R4, R5, R6          | 3k3           | Yageo RC0805FR-073K3L     | front | either way                                                               |
| R13, R14, R15, R16, R17, R18    | 330           | Yageo RC0805FR-07330RL    | front | either way                                                               |
| C5, C6, C7, C8, C9, C10, C1, C4 | 100n          | Yageo CC0805KRX7R9BB104   | front | either way                                                               |
| SW1                             | MODULE NO     | Omron A6T-2104            | front | the word ON on the switch on the side away from the dot                  |
| R7, R8                          | 10k           | Yageo RC0805FR-0710KL     | front | either way                                                               |
| U3                              | 24AA025E48    | Microchip 24AA025E48-I/SN | front | pin 1 mark of the chip (dot or notch) at the printed dot                 |
| Q1, Q2                          | NX3020NAK     | Nexperia NX3020NAK        | front | fits one way only                                                        |
| R10, R11                        | 4k7           | Yageo RC0805FR-074K7L     | front | either way                                                               |
| R12                             | 100k          | Yageo RC0805FR-07100KL    | front | either way                                                               |
| C2                              | 10u           | Samsung CL21A106KAYNNNE   | front | either way                                                               |
| C3                              | 10u 25V       | Samsung CL21A106KAYNNNE   | front | either way                                                               |

**lid**

| Ref | Value   | Order number              | Side  | Which way round                                          |
| --- | ------- | ------------------------- | ----- | -------------------------------------------------------- |
| SW1 | TYL     | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                |
| SW2 | 0       | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                |
| SW3 | PRZOD   | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                |
| J1  | TO NODE | JST S8B-PH-K-S            | back  | pin 1 at the printed dot, the opening at the double line |

**sensor**

| Ref | Value       | Order number               | Side  | Which way round                                          |
| --- | ----------- | -------------------------- | ----- | -------------------------------------------------------- |
| U1  | AS5600-ASOT | Infineon AS5600-ASOT-SOIC8 | front | pin 1 mark of the chip (dot or notch) at the printed dot |
| C1  | 100n        | Yageo CC0805KRX7R9BB104    | front | either way                                               |
| C2  | 10u         | Samsung CL21A106KAYNNNE    | front | either way                                               |
| J1  | TO NODE     | JST S4B-PH-K-S             | front | pin 1 at the printed dot, the opening at the double line |

**power**

| Ref                                           | Value     | Order number                       | Side  | Which way round                                                          |
| --------------------------------------------- | --------- | ---------------------------------- | ----- | ------------------------------------------------------------------------ |
| J1                                            | POWER     | GCT USB4105-GF-A                   | front | fits one way only                                                        |
| F1                                            | 3A 24V    | Bel Fuse 0ZCF0300BF2C              | front | either way                                                               |
| D3                                            | SMBJ20A   | Littelfuse SMBJ20A                 | front | bar of the diode at the printed bar                                      |
| D4                                            | ESDA25L   | STMicroelectronics ESDA25L         | front | fits one way only                                                        |
| U1                                            | STUSB4500 | STMicroelectronics STUSB4500QTR    | front | pin 1 mark of the chip at the printed dot                                |
| Q2                                            | SI4435DDY | Vishay SI4435DDY-T1-GE3            | front | pin 1 mark of the chip (dot or notch) at the printed dot                 |
| U3, U2                                        | LMR33630A | Texas Instruments LMR33630ADDAR    | front | pin 1 mark of the chip at the printed dot                                |
| C4, C3                                        | 10u 50V   | Murata GRM32ER71H106KA12L          | front | either way                                                               |
| L2                                            | 15u 9A    | Bourns SRP1265A-150M               | front | either way                                                               |
| C7, C8, C25, C26, C10, C11, C22, C23          | 22u 25V   | Murata GRM32ER71E226KE15L          | front | either way                                                               |
| L1                                            | 10u 10A   | Bourns SRP1265A-100M               | front | either way                                                               |
| U4                                            | TPS1H200A | Texas Instruments TPS1H200AQDGNRQ1 | front | pin 1 mark of the chip at the printed dot                                |
| U6, U7                                        | LM317     | onsemi LM317D2TR4G                 | front | fits one way only                                                        |
| R23, R24                                      | 5R6 1% 1W | UNI-ROYAL 25121WF560KT4E           | front | either way                                                               |
| Q3, Q4                                        | SI2309CDS | Vishay SI2309CDS-T1-GE3            | front | fits one way only                                                        |
| Q5, Q8, Q6, Q9, Q7                            | BSS138P   | Nexperia BSS138P                   | front | fits one way only                                                        |
| R37, R38, R5, R15, R35                        | 100k      | Yageo RC0805FR-07100KL             | front | either way                                                               |
| C34, C35, C1, C2, C15, C20, C6, C21, C27, C29 | 1u 50V    | Samsung CL21B105KBFNNNE            | front | either way                                                               |
| D5, D6                                        | SS14      | Vishay SS14-E3/61T                 | front | bar of the diode at the printed bar                                      |
| D7, D8                                        | SMBJ24A   | Littelfuse SMBJ24A                 | front | bar of the diode at the printed bar                                      |
| J5                                            | LEVER 1   | Molex 43650-0200                   | front | fits one way only, the opening at the edge of the board                  |
| J6                                            | LEVER 2   | Molex 43650-0200                   | front | fits one way only, the opening at the edge of the board                  |
| U8                                            | TCA9534A  | Texas Instruments TCA9534APWR      | front | pin 1 mark of the chip at the printed dot                                |
| J4                                            | DATA      | GCT USB4105-GF-A                   | front | fits one way only                                                        |
| U5                                            | USBLC6-2  | STMicroelectronics USBLC6-2SC6Y    | front | pin 1 mark of the chip at the printed dot                                |
| R1                                            | 470       | Yageo RC0805FR-07470RL             | front | either way                                                               |
| R2                                            | 1k        | Yageo RC0805FR-071KL               | front | either way                                                               |
| R3                                            | 68k 1%    | UNI-ROYAL 0805W8F6802T5E           | front | either way                                                               |
| R4, R8, R16, R26, R30, R33                    | 10k 1%    | Yageo RC0805FR-0710KL              | front | either way                                                               |
| R6, R20, R28, R34                             | 22k       | UNI-ROYAL 0805W8F2202T5E           | front | either way                                                               |
| R7                                            | 130k 1%   | Yageo RC0805FR-07130KL             | front | either way                                                               |
| R9, R12                                       | 100k 1%   | Yageo RC0805FR-07100KL             | front | either way                                                               |
| R10                                           | 9k09 1%   | UNI-ROYAL 0805W8F9091T5E           | front | either way                                                               |
| R13                                           | 24k9 1%   | UNI-ROYAL 0805W8F2492T5E           | front | either way                                                               |
| R14                                           | 3k3       | Yageo RC0805FR-073K3L              | front | either way                                                               |
| R17, R19, R27                                 | 47k 1%    | UNI-ROYAL 0805W8F4702T5E           | front | either way                                                               |
| R36, R18                                      | 4k7       | Yageo RC0805FR-074K7L              | front | either way                                                               |
| R21, R22                                      | 10k       | Yageo RC0805FR-0710KL              | front | either way                                                               |
| R25, R29                                      | 43k 1%    | UNI-ROYAL 0805W8F4302T5E           | front | either way                                                               |
| R31, R32                                      | 5k1 1%    | UNI-ROYAL 0805W8F5101T5E           | front | either way                                                               |
| C14, C18, C16, C9, C12, C17, C31, C30         | 100n      | Yageo CC0805KRX7R9BB104            | front | either way                                                               |
| C19, C32, C33, C36                            | 10n       | Yageo CC0805KRX7R9BB103            | front | either way                                                               |
| C5, C24                                       | 220n      | Samsung CL21B224KBFNNNE            | front | either way                                                               |
| C28                                           | 2u2 25V   | Samsung CL21B225KAFNNNE            | front | either way                                                               |
| J2                                            | TO MAIN   | JST B10B-PH-K-S                    | front | pin 1 at the printed dot, the deeper side of the plug at the double line |
| J3                                            | TO PICO   | JST B4B-PH-K-S                     | front | pin 1 at the printed dot, the deeper side of the plug at the double line |

**haptic**

| Ref                                                           | Value        | Order number                    | Side  | Which way round                                          |
| ------------------------------------------------------------- | ------------ | ------------------------------- | ----- | -------------------------------------------------------- |
| U1                                                            | RP2350A      | Raspberry Pi RP2350A            | front | pin 1 mark of the chip at the printed dot                |
| L1                                                            | 3u3          | Abracon AOTA-B201610S3R3-101-T  | front | dot of the coil at the printed dot                       |
| C7, C6, C9, C10                                               | 4u7          | Samsung CL05A475MQ5NRNC         | front | either way                                               |
| R3                                                            | 33           | UNI-ROYAL 0402WGF330JTCE        | front | either way                                               |
| C12, C13, C8, C15, C18, C16, C14, C11, C17, C2, C20, C25, C26 | 100n         | Samsung CL05B104KB54PNC         | front | either way                                               |
| U4                                                            | W25Q128JV    | Winbond W25Q128JVSIQ            | front | pin 1 mark of the chip (dot or notch) at the printed dot |
| R1, R4, R11, R12, R14, R15, R27                               | 10k          | UNI-ROYAL 0402WGF1002TCE        | front | either way                                               |
| R6, R2, R5, R30, R31, R32, R33, R34, R35, R25                 | 1k           | UNI-ROYAL 0402WGF1001TCE        | front | either way                                               |
| Y1                                                            | 12 MHz       | Abracon ABM8-272-T3             | front | either way, turned by 180 degrees                        |
| C3, C4                                                        | 15p          | Samsung CL05C150JB5NNNC         | front | either way                                               |
| J5                                                            | SERVICE      | GCT USB4105-GF-A                | front | fits one way only                                        |
| U5                                                            | USBLC6-2     | STMicroelectronics USBLC6-2SC6Y | front | pin 1 mark of the chip at the printed dot                |
| R7, R8                                                        | 27           | UNI-ROYAL 0402WGF270JTCE        | front | either way                                               |
| R9, R10                                                       | 5k1          | UNI-ROYAL 0402WGF5101TCE        | front | either way                                               |
| J1                                                            | BUS          | Amphenol T821110A1S100CEU       | front | slot of the box at the gap in the printed outline        |
| F1                                                            | 350mA        | Bel Fuse 0ZCJ0035AF2E           | front | either way                                               |
| D1, D2                                                        | PMEG3010EH   | Nexperia PMEG3010EH             | front | bar of the diode at the printed bar                      |
| C1, C5                                                        | 10u 25V      | Samsung CL21A106KAYNNNE         | front | either way                                               |
| U2                                                            | TLV75533     | Texas Instruments TLV75533PDBVR | front | fits one way only                                        |
| U3                                                            | TLV803S      | Texas Instruments TLV803SDBZR   | front | fits one way only                                        |
| S1                                                            | BOOT         | Omron B3U-1000P                 | front | either way                                               |
| S2                                                            | RESET        | Omron B3U-1000P                 | front | either way                                               |
| D4                                                            | STATE        | Lite-On LTST-C191KGKT           | front | cathode mark at the printed bar                          |
| Q1, Q2                                                        | NX3020NAK    | Nexperia NX3020NAK              | front | fits one way only                                        |
| R13, R18, R19                                                 | 100k         | UNI-ROYAL 0402WGF1003TCE        | front | either way                                               |
| J6                                                            | DRIVER       | Samtec SSW-108-01-G-S           | front | either way                                               |
| J7                                                            | DRIVER VM    | Samtec SSW-108-01-G-S           | front | either way                                               |
| R16                                                           | 150          | Yageo RC0805FR-07150RL          | front | either way                                               |
| D5                                                            | PMEG4010EH   | Nexperia PMEG4010EH             | front | bar of the diode at the printed bar                      |
| R17, R36                                                      | 2k2          | UNI-ROYAL 0402WGF2201TCE        | front | either way                                               |
| D6                                                            | 1SMA5918B    | onsemi 1SMA5918BT3G             | front | bar of the diode at the printed bar                      |
| U6                                                            | 74HC123      | Nexperia 74HC123D               | front | pin 1 mark of the chip (dot or notch) at the printed dot |
| C21, C22                                                      | 47n          | Samsung CL05B473KO5NNNC         | front | either way                                               |
| SW1                                                           | MODULE NO    | Omron A6T-2104                  | front | the word ON on the switch on the side away from the dot  |
| J2                                                            | 20 V         | Molex 43650-0215                | front | fits one way only, upright, pin 1 at the printed dot     |
| J8                                                            | MOTOR        | Molex 43650-0415                | front | fits one way only, upright, pin 1 at the printed dot     |
| Q4                                                            | SI2309CDS    | Vishay SI2309CDS-T1-GE3         | front | fits one way only                                        |
| Q3                                                            | BSS138P      | Nexperia BSS138P                | front | fits one way only                                        |
| R22, R23                                                      | 47k          | UNI-ROYAL 0402WGF4702TCE        | front | either way                                               |
| C23                                                           | 10n          | Murata GRM155R71H103KA88D       | front | either way                                               |
| D3                                                            | SMBJ20A      | Littelfuse SMBJ20A              | front | bar of the diode at the printed bar                      |
| C24                                                           | 10u 50V      | Murata GRM32ER71H106KA12L       | front | either way                                               |
| R24                                                           | 0R33 1%      | Yageo RL1206FR-070R33L          | front | either way                                               |
| R26                                                           | 82k          | UNI-ROYAL 0402WGF8202TCE        | front | either way                                               |
| C27                                                           | 1n           | Murata GRM155R71H102KA01D       | front | either way                                               |
| J3                                                            | LEVER SENSOR | JST BM06B-GHS-TBT               | front | fits one way only, pin 1 at the printed dot              |
| J4                                                            | MOTOR SENSOR | JST BM06B-GHS-TBT               | front | fits one way only, pin 1 at the printed dot              |
| R28, R29                                                      | 200          | UNI-ROYAL 0402WGF2000TCE        | front | either way                                               |
| C28, C29                                                      | 10p          | Samsung CL05C100JB5NNNC         | front | either way                                               |

**haptic-sensor**

| Ref    | Value     | Order number             | Side  | Which way round                                         |
| ------ | --------- | ------------------------ | ----- | ------------------------------------------------------- |
| U1     | MA600A    | MPS MA600AGQE-0000-Z     | front | pin 1 mark of the chip at the printed dot               |
| J1     | TO HAPTIC | JST SM06B-GHS-TB         | front | fits one way only, the opening at the edge of the board |
| C1     | 1u        | Samsung CL05A105KA5NQNC  | front | either way                                              |
| C2     | 100n      | Samsung CL05B104KB54PNC  | front | either way                                              |
| R1, R2 | 200       | UNI-ROYAL 0402WGF2000TCE | front | either way                                              |
| C3, C4 | 10p       | Samsung CL05C100JB5NNNC  | front | either way                                              |

<!-- end: placement -->

## Warnings

- Unplug the USB-C cable before you flash the Pico through its own socket.
- **Leave wire 9 (LAMP_EN) out of the power cable until step 7 of the first power-up is passed.** It needs firmware 2.2.0 or newer, the version is on the page of the web configurator.
- **J5 and J6 carry 20 V.** Nothing but a haptic lever goes there. J5 (LEVER 1) belongs to the left ribbon, J6 (LEVER 2) to the right one.
- **Take the 20 V away before you pull or push the driver module, or unplug the motor.** An unplugged coil can destroy the driver.

## First power-up

JLCPCB fits everything but the switches. Solder those, make the cables (`CABLES.md`), then check the boards one by one. The panel and the lamps come after printing (`ASSEMBLY.md`): the buttons are soldered to their boards only in the panel.

Test points: **J2** is the 10-pin plug of the power board (table above): pin 1 is +5 V, 3 and 5 are GND, 4 is +12 V behind U4, 9 is LAMP_EN, 10 is VBUS_SENSE.

1. **Power board alone.** Measure with no supply: no short between +5 V, +12 V and GND on J2, none between the two pins of J5 and of J6. Then the diode test of the multimeter, red probe on the right pad of C15 (the input behind the fuse), black probe on GND: a beep means a solder bridge, about 0.6 V means that D3 is the wrong way round. Do not plug in then.
2. **First with an old USB-A charger and an A-to-C cable** at POWER, which can only give 5 V. Pin 1 of J2 shows 4.5 to 5.2 V, pin 10 about 0.64 V, pin 4 no 12 V, J5 and J6 nothing.
3. **Now the USB-C charger with 20 V.** Pin 1 of J2 must stay between 4.85 and 5.2 V, pin 10 shows about 2.56 V. The right pad of R15 shows 11.6 to 12.4 V, pin 4 of J2 still nothing. J5 and J6 show nothing. Do not go on with other values. A new U1 may choose 15 V with some chargers: then pin 10 shows 1.92 V and there is no 12 V, until step 6 has written its memory.
4. Still with this charger, join pin 9 of J2 to pin 1 through 1 kΩ: pin 4 shows 11.6 to 12.4 V. If it shows nothing, look at the joints of U4. Unplug and remove the resistor.
5. Unplug. **Main board without the Pico:** power and USB cables plugged in. Plug in: 4.85 to 5.2 V between pins 1 and 3 of J4, no 12 V. J4 sits on the back with the cable in it: touch its solder joints on the front. Unplug.
6. Pico in, firmware already loaded, plug in: 3.3 V on pins 6 and 10 of a ribbon header. At this first start the Pico writes the memory of U1 and resets it. The charger takes the voltage away for a moment then, so the desk restarts once. After that pin 10 of J2 shows about 2.56 V.
7. **The cable to the computer** into DATA: DragonBridge finds the desk. Pull it: the desk goes on.
8. Display, knob board, then one node board after the other, unplugged while you connect. The page "Diagnosis" of the web configurator names every board that does not answer and what to check. The angle sensor of a module answers only after the firmware
   has switched it on.
   **Then the haptic boards, one side at a time.** First without the 20 V cable and without the driver module: the lamp STATE lights and the desk finds the board. Unplug, push the driver module in, plug in motor, both fast sensors and the 20 V cable. The lever moves by about 1.3° in its short check. Then start the full check, hands off.
9. **After the panels are built:** plug in the control panel and the button plates and press every button. The page "Diagnosis" ticks off each one that works.
10. **Lamps last.** Web configurator, section "Buttons": "One lamp" lights HAM. SPR., then "All lamps". "End the test", or it ends by itself after two minutes. A USB-C power meter shows about 0.45 A at 20 V with all 24 lamps on.
11. **Short of the 12 V, on purpose:** unplug and clip a wire between the solder joints of pins 4 (+12 V) and 5 (GND) of J4 on the main board. Plug in and start "All lamps". The lamps stay dark, the display stays on and nothing gets hot. Unplug and remove the wire.
