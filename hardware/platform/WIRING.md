# Wiring of the control desk

Tables between the `generated` marks come from the KiCad projects in `pcb/kicad/`, see `README.md`. How to make the cables is in `CABLES.md`. Nothing is built or measured yet.

> [!IMPORTANT]
> The firmware in `src-firmware/` is written for these boards and was run in simulations only, never on a real board.

## Overview

```mermaid
flowchart LR
  PC -- USB-C --> M[Main board with the Pico, rear wall]
  L[Charger, 20 V] -- USB-C --> M
  M -- 9 wires --> P[Button panel, twelve buttons]
  M == "ribbon 16 wires" ==> K[Knob board]
  K -- 8 wires --> D[Display]
  M == "ribbon 10 wires" ==> N1[Lever board, left]
  M == "ribbon 10 wires" ==> N2[Lever board, right]
  N1 -- 8 wires --> B1[Direction buttons]
  N1 -- leads of the motor --> S1[Motor with encoder]
  N2 -- 8 wires --> B2[Start buttons]
  N2 -- leads of the motor --> S2[Motor with encoder]
```

Rules: every cable between two boards has a keyed connector at both ends. Every cable is **1:1, pin 1 to pin 1**. A dot on the board marks pin 1, the function is printed next to the plug.
No loose wire goes to a button or knob.

## Module bus

One 10-wire ribbon, 1.27 mm pitch, red wire on pin 1. The same pinout on every board. Header Amphenol T821110A1S100CEU, socket T812110A101CEU.

<!-- generated: ribbon -->

| Pin | Signal | Left, main J2 | Right, main J7 |
| --- | ------ | ------------- | -------------- |
| 1   | 20V    | +20V_L        | +20V_R         |
| 2   | GND    | GND           | GND            |
| 3   | 12V    | +12 V         | +12 V          |
| 4   | GND    | GND           | GND            |
| 5   | RUN1   | RUN1_L        | RUN1_R         |
| 6   | GND    | GND           | GND            |
| 7   | RUN2   | RUN2_L        | RUN2_R         |
| 8   | GND    | GND           | GND            |
| 9   | A      | RS_A0         | RS_A1          |
| 10  | B      | RS_B0         | RS_B1          |

<!-- end: ribbon -->

- **20 V** feed the motor and everything on the lever board. Each side has its own resettable fuse on `main` (F2 left, F3 right, 1.1 A at 23 °C, about 0.8 A in a warm housing). It protects the ribbon against a lasting overload. A hard short is faster than the fuse: the charger switches off then, and the whole desk with it.
- **12 V** are only for the lamps. `main` switches and dims them.
- **A and B** carry RS-485, the only signals between the modules. Each side has its own transceiver on `main` (U6 left, U7 right), so a fault on one side leaves the other one alone. The Pico asks, a module answers only then.
- **RUN1 and RUN2** are the reset lines of the first and the second module on a side. A module without a high line stands still, and only the Pico makes a line high: resistors on `main` hold both at ground.
- A ribbon goes from the main board to the first lever board. From there the second plug of the lever board leads on to the next one.

DIP switch MODULE NO (SW1, Omron A6T-2104) on every lever board. **Exactly one pole is on**, and two boards on one ribbon never the same one:

| Module, counted from the control module | Pole 1 | Pole 2 | Line |
| --------------------------------------- | ------ | ------ | ---- |
| first                                   | on     | off    | RUN1 |
| second                                  | off    | on     | RUN2 |

## Ribbon to the display and the knobs

One 16-wire ribbon, header Amphenol T821116A1S100CEU, socket T812116A101CEU. Clock and data lie between ground wires. On `knobs` a buffer (U1) makes them clean again right before the display.

<!-- generated: wide -->

| Pin | Signal  | Pin | Signal   |
| --- | ------- | --- | -------- |
| 1   | +3V3    | 9   | TFT_BL   |
| 2   | GND     | 10  | LIGHT_A  |
| 3   | TFT_CLK | 11  | LIGHT_B  |
| 4   | GND     | 12  | LIGHT_SW |
| 5   | TFT_DIN | 13  | MENU_A   |
| 6   | TFT_DC  | 14  | MENU_B   |
| 7   | TFT_CS  | 15  | MENU_SW  |
| 8   | TFT_RST | 16  | GND      |

<!-- end: wide -->

## Power, USB-C with Power Delivery

The rear wall has two sockets: **POWER** for the charger and **DATA** for the computer. The desk needs a charger with 20 V and at least 1.5 A for one or two motor levers, 2.25 A (45 W) for three, for example IKEA SJÖSS 65 W. Look at the list of outputs printed on the charger: 20 V must stand there. Lamps, display and Pico take at most 0.71 A, a motor 0.25 A while it holds its full force.

U1 on `main` (STUSB4500) talks to the charger. It needs no Pico for that and carries its own CC resistors. The Pico switches the lamps and the motors on only after two answers agree:

1. the contract with the charger, read from U1 over I2C
2. the voltage at the input, read on GP28 through R3 and R4 (68 kΩ and 10 kΩ)

| Supply                        | On GP28 | Lamps and motors                                                                                  |
| ----------------------------- | ------- | ------------------------------------------------------------------------------------------------- |
| charger with 20 V, 1.5 A      | 2.56 V  | on, up to two motors                                                                              |
| charger with 20 V, 2.25 A     | 2.56 V  | on, three motors                                                                                  |
| weaker charger, or a computer | 0.64 V  | off, the screen names the charger. Screen, knobs and button panel work, the lever boards are dead |

- **The main switch Q2** connects the board only while U1 sees a charger, and opens slowly. In front of it are the resettable fuse F1 (3 A) and the surge clamp D3.
- **5 V** for the Pico comes from U2, a step-down module with its coil inside, the display and the knobs take their 3.3 V from the Pico. Its output V5_OK (R84 pulls it up to 3.3 V) goes low when the 5 V sag, and the display names it as long as the Pico still runs. Without any 5 V the Pico is dark: then the lamp 5V on the board tells.
- **12 V** for the lamps comes from U3, the same circuit. R7 and R8 let it start only above 15.9 to 18.5 V, so there is no 12 V from a weaker supply. Once running it stops at 10.4 to 14.6 V, the program switches the lamps off before. Its output V20_OK reports it. When the charger is pulled out, D6 lets its output capacitors empty into the 20 V.
- **A short of the 12 V** ends at U4 (TPS1H200A): it limits the current to 0.68 to 0.94 A, then switches off and tries again about every second. The display names it once at least four lamps are lit and not dimmed: with fewer or dim lamps the switch reports the same as without a load, so the last answer stays. Everything else keeps running.
- **Dim lamps:** the Pico switches U4 on and off 200 times a second with LAMP_EN (GP7). All 24 lamps get darker together.
- **U8** (TCA9534A) carries the signals that need no pin of the Pico: P0 selects the microSD card (the only output, direction register 0xFE), P1 V20_OK, P3 LAMP_FAULT (low: U4 limits the current or misses its load), P4 "a computer is at DATA", P5 V5_OK.
- **The microSD card** (J8, between POWER and DATA) has its own 3.3 V from U9 and shares SPI1 with the display: clock and data behind R47 and R48, data back on GP12. RN1 holds its lines, U10 protects them. The firmware does not use it yet. When it does: the card only with 20 V, and never while a picture is on its way to the screen.
- **Each lever board** takes its 20 V through U6 (TPS26625), an electronic fuse: 0.51 A at most, on only above 17 V. The motor chip makes 5.8 V for itself, U5 makes 3.3 V out of them.
- **What a pushed lever sends back** is burned on the lever board: from about 22.5 V on the motor chip switches R45, R42 and R43 on through U7 and Q10 (brake chopper), D1 is the second line behind it.
- `pcb/src/power_calc.py` calculates the limits of `main`, nothing is measured yet.
- D1 keeps the voltage of a cable in the socket of the Pico away from the desk.

### USB of the Pico

**DATA** (J4) carries only the two data lines, through the protection chip U5, to two spring contacts under the Pico. **X1 presses on its test point TP3 (D+), X2 on TP2 (D-).** Raspberry Pi names these points for this use, and they lie at the same place on the Pico 2 and the Pico 2 W. No cable and no plug is needed.

- The contacts work at 11 mm, the height at which the sockets hold the Pico (10.7 to 11.4 mm). **So push the Pico down until it sits on its sockets all along.** A Pico that stands higher has no USB.
- The pins of the Pico need headers with a plastic strip of 2.54 mm, the usual ones.
- **Never use DATA and the socket on the Pico at the same time:** both lead to the same two lines.
- The 5 V of the computer feed nothing.

## Pins of the Pico

<!-- generated: pins -->

| Pin  | Net      | Pin  | Net        |
| ---- | -------- | ---- | ---------- |
| GP0  | BUZZER   | GP13 | TFT_DC     |
| GP1  | MENU_B   | GP14 | RUN1       |
| GP2  | MENU_A   | GP15 | RUN2       |
| GP3  | DE1      | GP16 | TX0        |
| GP4  | TX1      | GP17 | RX0        |
| GP5  | RX1      | GP18 | DE0        |
| GP6  | LIGHT_SW | GP19 | TFT_CS     |
| GP7  | LAMP_EN  | GP20 | SDA0       |
| GP8  | LIGHT_B  | GP21 | SCL0       |
| GP9  | LIGHT_A  | GP22 | PANEL_INT  |
| GP10 | TFT_BL   | GP26 | PICO_CLK   |
| GP11 | MENU_SW  | GP27 | PICO_DIN   |
| GP12 | SD_DO    | GP28 | VBUS_SENSE |

<!-- end: pins -->

**For the program:** pull-ups on GP5, GP17 and GP22, never a pull-down on any pin (erratum E9 of the RP2350), and the digital input of GP28 off. The watchdog of the RP2350 runs always. In every motor chip the first settings are the RS-485 driver (`BOOTSTRAP_RS485`, `BL_UART_TXEN`), then the heartbeat of 20 to 30 ms, the crystal of 16 MHz, the temperature input AIN3 and the brake chopper at GPIO18.

GP1, GP2, GP6, GP8, GP9 and GP11 read the knobs. GP0 gives the tone of the buzzer BZ1 as PWM. The display gets its reset pulse from R83 and C63 at power-up, not from the Pico. GP4, GP5 and GP3 are the RS-485 of the right side, GP16 to GP18 of the left side. RUN1 and RUN2 go to both sides.

## Button panel

`panel` is joined to `main` by one cable with nine wires. U1 (MCP23017) reads the twelve contacts and reports a change at once on PANEL_INT (GP22), U2 and U3 (TLC59108F) switch the lamps to ground.

<!-- generated: panel -->

| Button  | Contact, MCP23017 | Lamp, TLC59108F |
| ------- | ----------------- | --------------- |
| CRUISE  | GPB0              | U3 OUT7         |
| SHUNT   | GPB1              | U3 OUT0         |
| DOOR_R  | GPB3              | U3 OUT2         |
| DOOR_C  | GPB4              | U3 OUT5         |
| SAND    | GPB5              | U3 OUT3         |
| HORN2   | GPB6              | U3 OUT4         |
| HORN1   | GPA0              | U2 OUT3         |
| ACK     | GPA1              | U2 OUT4         |
| DOOR_L  | GPA2              | U2 OUT2         |
| ETCS    | GPA3              | U2 OUT5         |
| SPRING  | GPA5              | U2 OUT7         |
| RELEASE | GPA6              | U2 OUT0         |

<!-- end: panel -->

## Lever board

The same board in every lever module, on its rear wall. U1 (TMC9660) drives the motor, counts the encoder, reads the three buttons and lights their lamps. The Pico talks to it over RS-485.

<!-- generated: lever -->

| Plug         | Pin  | Function  | TMC9660 |
| ------------ | ---- | --------- | ------- |
| BUTTONS (J3) | 1    | contact   | GPIO10  |
| BUTTONS (J3) | 2    | contact   | GPIO15  |
| BUTTONS (J3) | 3    | contact   | GPIO16  |
| BUTTONS (J3) | 4    | lamp      | GPIO2   |
| BUTTONS (J3) | 5    | lamp      | GPIO3   |
| BUTTONS (J3) | 6    | lamp      | GPIO4   |
| ENCODER (J5) | 3, 4 | channel A | GPIO17  |
| ENCODER (J5) | 5, 6 | channel B | GPIO13  |
| ENCODER (J5) | 7, 8 | zero mark | GPIO14  |

<!-- end: lever -->

- **Encoder:** three pairs of wires into the line receiver U3. Its 5 V come from the motor chip (VEXT1), the program switches them on.
- **Motor temperature (J6, MOTOR TEMP):** a sensor on the motor, 10 kΩ, two wires, it does not matter which is which. The motor chip reads it at AIN3, lowers the force in time and stops a motor that gets too hot. A broken wire looks like a cold motor, a shorted one like a hot motor: the program must report both.
- **Memory (U8):** room for zero, settings and programs of the module. The firmware does not use it yet and keeps them in the Pico.
- **Night glow:** the program can let the idle lamps glow faintly (Q9), a setting on the display. The diodes D3 to D5 keep a lit lamp from lighting its neighbours.
- **Control lamps:** green 20V and 3V3, red ERR (a fault of the motor chip, also while it stands in reset), yellow TX (with every answer the module sends).

## Cable routes

The ribbons to the levers pass straight through the slots between the modules and run along the side walls of the control module for a few centimetres, too short to need a tie. The wide ribbon leaves the main board to the front and goes back high above the Pico, so the Pico stays free. The cable of the button panel hangs in a loop behind it. In a lever module the cable of the button plate is tied to the right wall, the leads of the motor lie in a loop above the motor.

Which plugs can be mixed up: only the two of the ribbons on `main`, left and right, and the two on a lever board. Every other plug has another number of contacts, another pitch or another shape. **But a small plug can be pushed into a larger header of its kind:** MOTOR (4 contacts) goes only into the header with 4 pins, not into ENCODER, and MOTOR TEMP (2 contacts) only into the one with 2 pins, not into BUTTONS. The lid cable has eight contacts like the display cable, but its plugs are in another module.

## Boards

Black, 1.6 mm. All are plain rectangles, except the `lid` board with its two cut corners. `lever` has four layers, the others two. A desk of three modules needs one `main`, one `panel`, one `knobs`, two `lever` and two `lid` boards. The ZIP files in `pcb/gerber/` go to the maker.

<!-- generated: boards -->

| Board   | Size mm      | Module  | Title                                           |
| ------- | ------------ | ------- | ----------------------------------------------- |
| `panel` | 130.0 × 86.0 | control | Control module, panel with all twelve buttons   |
| `knobs` | 25.3 × 57.2  | control | Control module, knob board                      |
| `lid`   | 77.0 × 20.9  | lever   | Lever module, three buttons on the slope        |
| `main`  | 90.0 × 85.5  | control | Control module, main board with supply and Pico |
| `lever` | 80.0 × 56.0  | lever   | Lever module, motor drive, encoder and buttons  |

<!-- end: boards -->

Open the `desk-*.kicad_pro` projects in `pcb/kicad/` with KiCad 11. They are the source of the boards, the scripts in `pcb/src/` check them and write the production files. Every board passed the electrical and design rule check with no
error. The Gerber files were read back and compared with the net list: no open net, no short, no missing pad.

## Address plan

I2C stays inside the control module (bus 0, GP20 and GP21):

| Address | Part                                         |
| ------- | -------------------------------------------- |
| 0x20    | `panel`, contacts of the buttons (MCP23017)  |
| 0x28    | `main`, power chip (STUSB4500)               |
| 0x38    | `main`, reports of the supply (TCA9534A)     |
| 0x44    | `panel`, lamps of the left half (TLC59108F)  |
| 0x45    | `panel`, lamps of the right half (TLC59108F) |

A lever board has no fixed address: at the start the Pico releases one module after the other with RUN1 and RUN2 and gives each its address on the RS-485.

## Where every part goes

The front of a board is the side with the printed name (`DragonBridge main r10` and so on), the back is the other side. The reference (R1, C3, U2) is printed next to each part, a dot marks pin 1 of parts
with more than two pins. Where the direction matters, the table says it.

The `lid` board is used twice. Its values name the direction buttons (TYL, 0, PRZOD, left to right). On the start plate the same three places are PANTO ▲, WS and PANTO ▼.

The letter before `/12V/A` in the order number of a button is the colour of its ring: Y yellow, W white, B blue, R red.

The bar on the body of a diode is its cathode.

<!-- generated: placement -->

**panel**

| Ref                                                                    | Value         | Order number                    | Side  | Which way round                                                          |
| ---------------------------------------------------------------------- | ------------- | ------------------------------- | ----- | ------------------------------------------------------------------------ |
| C1, C2, C3, C11, C12, C13, C14, C15, C16, C17, C18, C19, C20, C21, C22 | 100n          | CC0805KRX7R9BB104               | back  | either way                                                               |
| C4                                                                     | 10u           | CL21A106KAYNNNE                 | back  | either way                                                               |
| D11                                                                    | LED green     | Kento KT-0805G                  | back  | bar of the diode at the printed bar                                      |
| J1                                                                     | TO MAIN       | JST B9B-PH-K-S                  | back  | pin 1 at the printed dot, the deeper side of the plug at the double line |
| R1, R2, R3, R4, R5, R6, R7, R8, R9, R10, R11, R12                      | 3k3           | 0805W8F3301T5E                  | back  | either way                                                               |
| R21, R22, R23, R24, R25, R26, R27, R28, R29, R30, R31, R32             | 330           | 0805W8F3300T5E                  | back  | either way                                                               |
| R71                                                                    | 1k5           | 0805W8F1501T5E                  | back  | either way                                                               |
| SW1                                                                    | CZUWAK/SHP    | ONPOW GQ16F-10E/J/Y/12V/A       | front | lamp pin + of the button at the printed +                                |
| SW2                                                                    | SYRENA 1      | ONPOW GQ16F-10E/J/W/12V/A       | front | lamp pin + of the button at the printed +                                |
| SW3                                                                    | SYRENA 2      | ONPOW GQ16F-10E/J/W/12V/A       | front | lamp pin + of the button at the printed +                                |
| SW4                                                                    | PIASEK        | ONPOW GQ16F-10E/J/W/12V/A       | front | lamp pin + of the button at the printed +                                |
| SW5                                                                    | ETCS          | ONPOW GQ16F-10E/J/B/12V/A       | front | lamp pin + of the button at the printed +                                |
| SW6                                                                    | DRZWI L       | ONPOW GQ16F-10E/J/W/12V/A       | front | lamp pin + of the button at the printed +                                |
| SW7                                                                    | ZAMKNIJ       | ONPOW GQ16F-10E/J/R/12V/A       | front | lamp pin + of the button at the printed +                                |
| SW8                                                                    | DRZWI P       | ONPOW GQ16F-10E/J/W/12V/A       | front | lamp pin + of the button at the printed +                                |
| SW9                                                                    | HAM. SPR.     | ONPOW GQ16F-10E/J/W/12V/A       | front | lamp pin + of the button at the printed +                                |
| SW10                                                                   | ODBL. HAM.    | ONPOW GQ16F-10E/J/W/12V/A       | front | lamp pin + of the button at the printed +                                |
| SW11                                                                   | TEMPOMAT      | ONPOW GQ16F-10E/J/W/12V/A       | front | lamp pin + of the button at the printed +                                |
| SW12                                                                   | MANEWRY       | ONPOW GQ16F-10E/J/W/12V/A       | front | lamp pin + of the button at the printed +                                |
| U1                                                                     | MCP23017-E/SO | Microchip MCP23017-E/SO         | back  | pin 1 mark of the chip (dot or notch) at the printed dot                 |
| U2, U3                                                                 | TLC59108F     | Texas Instruments TLC59108FIPWR | back  | pin 1 mark of the chip at the printed dot                                |

**knobs**

| Ref                          | Value      | Order number                      | Side  | Which way round                                          |
| ---------------------------- | ---------- | --------------------------------- | ----- | -------------------------------------------------------- |
| C1, C13, C23                 | 100n       | CC0603KRX7R9BB104                 | back  | either way                                               |
| C2                           | 10u        | CL21A106KAYNNNE                   | back  | either way                                               |
| C11, C12, C21, C22           | 10n        | 0603B103K500NT                    | back  | either way                                               |
| D11                          | LED green  | Kento KT-0805G                    | back  | bar of the diode at the printed bar                      |
| J1                           | TO MAIN    | Amphenol T821116A1S100CEU         | back  | slot of the box at the gap in the printed outline        |
| J2                           | DISPLAY    | JST S8B-PH-K-S                    | back  | pin 1 at the printed dot, the opening at the double line |
| R1, R2                       | 47         | 0603WAF470JT5E                    | back  | either way                                               |
| R11, R12, R13, R21, R22, R23 | 330        | 0603WAF3300T5E                    | back  | either way                                               |
| R71                          | 1k5        | 0805W8F1501T5E                    | back  | either way                                               |
| SW1                          | HEADLIGHTS | Bourns PEC11R-4220K-S0024         | front | fits one way only                                        |
| SW2                          | MENU       | Bourns PEC11R-4220K-S0024         | front | fits one way only                                        |
| U1                           | 74LVC2G17  | Texas Instruments SN74LVC2G17DBVR | back  | pin 1 mark of the chip at the printed dot                |

**lid**

| Ref | Value    | Order number              | Side  | Which way round                                          |
| --- | -------- | ------------------------- | ----- | -------------------------------------------------------- |
| J1  | TO LEVER | JST S8B-PH-K-S            | back  | pin 1 at the printed dot, the opening at the double line |
| SW1 | TYL      | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                |
| SW2 | 0        | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                |
| SW3 | PRZOD    | ONPOW GQ16F-10E/J/W/12V/A | front | lamp pin + of the button at the printed +                |

**main**

| Ref                                         | Value             | Order number                       | Side  | Which way round                                                                  |
| ------------------------------------------- | ----------------- | ---------------------------------- | ----- | -------------------------------------------------------------------------------- |
| A1                                          | Pico 2            | Harwin M20-7822046                 | front | two strips of 20; the USB socket of the Pico at the printed USB                  |
| BZ1                                         | MLT-8530          | Huaneng MLT-8530                   | front | the leg + at the printed dot, the opening for the sound on the side away from it |
| C1, C2, C6, C15, C20, C21, C63              | 1u 50V            | CL21B105KBFNNNE                    | front | either way                                                                       |
| C3, C4                                      | 10u 50V           | Murata GRM32ER71H106KA12L          | front | either way                                                                       |
| C5, C24                                     | 220n              | CL21B224KBFNNNE                    | front | either way                                                                       |
| C7, C8, C10, C11                            | 22u 25V           | Murata GRM32ER71E226KE15L          | front | either way                                                                       |
| C14, C16, C17, C18, C30, C31, C33, C40, C41 | 100n              | CC0805KRX7R9BB104                  | front | either way                                                                       |
| C19, C36                                    | 10n               | CL21B103KBANNNC                    | front | either way                                                                       |
| C28                                         | 2u2 50V           | CL21A225KBQNNNE                    | front | either way                                                                       |
| C32, C34, C61, C62                          | 10u               | CL21A106KAYNNNE                    | front | either way                                                                       |
| C35                                         | 22u 10V           | Kyocera AVX TAJA226K010RNJ         | front | bar of the part at the printed +                                                 |
| C60                                         | 10u 25V           | CL21A106KAYNNNE                    | front | either way                                                                       |
| D1, D6                                      | SS34              | hongjiacheng SS34B                 | front | bar of the diode at the printed bar                                              |
| D3                                          | SMBJ20A           | Littelfuse SMBJ20A                 | front | bar of the diode at the printed bar                                              |
| D4                                          | ESDA25L           | STMicroelectronics ESDA25L         | front | fits one way only                                                                |
| D5                                          | SMBJ5.0A          | hongjiacheng SMBJ5.0A              | front | bar of the diode at the printed bar                                              |
| D7                                          | 1N4148W           | ST Semtech 1N4148W                 | front | bar at the printed bar                                                           |
| D11, D12, D13, D14                          | LED green         | Kento KT-0805G                     | front | bar of the diode at the printed bar                                              |
| F1                                          | 3A 24V            | Bel Fuse 0ZCF0300BF2C              | front | either way                                                                       |
| F2, F3                                      | 1.1A 33V          | Littelfuse 1812L110/33MR           | front | either way                                                                       |
| J1                                          | POWER             | GCT USB4105-GF-A-060               | front | fits one way only                                                                |
| J2                                          | BUS LEFT          | Amphenol T821110A1S100CEU          | front | slot of the box at the gap in the printed outline                                |
| J4                                          | DATA              | GCT USB4105-GF-A-060               | front | fits one way only                                                                |
| J5                                          | BUTTON PANEL      | JST B9B-PH-K-S                     | front | pin 1 at the printed dot, the deeper side of the plug at the double line         |
| J6                                          | DISPLAY AND KNOBS | Amphenol T821116A1S100CEU          | front | slot of the box at the gap in the printed outline                                |
| J7                                          | BUS RIGHT         | Amphenol T821110A1S100CEU          | front | slot of the box at the gap in the printed outline                                |
| J8                                          | CARD              | Hirose DM3AT-SF-PEJM5              | front | the opening for the card at the edge of the board                                |
| Q2                                          | SI4435DDY         | Vishay SI4435DDY-T1-GE3            | front | pin 1 mark of the chip (dot or notch) at the printed dot                         |
| Q3                                          | AO3400A           | Alpha Omega AO3400A                | front | fits one way only                                                                |
| R1                                          | 470               | 0805W8F4700T5E                     | front | either way                                                                       |
| R2                                          | 1k                | 0805W8F1001T5E                     | front | either way                                                                       |
| R3                                          | 68k 1%            | 0805W8F6802T5E                     | front | either way                                                                       |
| R4, R8, R16, R17, R20, R33                  | 10k 1%            | 0805W8F1002T5E                     | front | either way                                                                       |
| R5, R15, R35                                | 100k              | 0805W8F1003T5E                     | front | either way                                                                       |
| R6, R34                                     | 22k               | 0805W8F2202T5E                     | front | either way                                                                       |
| R7                                          | 130k 1%           | 0603WAF1303T5E                     | front | either way                                                                       |
| R9                                          | 100k 1%           | 0805W8F1003T5E                     | front | either way                                                                       |
| R10                                         | 9k1 1%            | 0805W8F9101T5E                     | front | either way                                                                       |
| R12                                         | 30k 1%            | 0805W8F3002T5E                     | front | either way                                                                       |
| R13                                         | 7k5 1%            | 0805W8F7501T5E                     | front | either way                                                                       |
| R14, R23, R24, R27, R30, R73, R82           | 3k3               | 0805W8F3301T5E                     | front | either way                                                                       |
| R18, R36                                    | 4k7               | 0805W8F4701T5E                     | front | either way                                                                       |
| R21, R22, R74                               | 1k5               | 0805W8F1501T5E                     | front | either way                                                                       |
| R31, R32                                    | 5k1 1%            | 0805W8F5101T5E                     | front | either way                                                                       |
| R37, R38, R47, R48, R81                     | 150               | 0805W8F1500T5E                     | front | either way                                                                       |
| R40, R41                                    | 120               | 0805W8F1200T5E                     | front | either way                                                                       |
| R50, R51, R60, R61                          | 330               | 0805W8F3300T5E                     | front | either way                                                                       |
| R71, R72, R83, R84                          | 10k               | 0805W8F1002T5E                     | front | either way                                                                       |
| R80                                         | 10                | HP06W2F100JT5E                     | front | either way                                                                       |
| RN1, RN2                                    | 4x 10k            | UNI-ROYAL 4D03WGJ0103T5E           | front | either way                                                                       |
| U1                                          | STUSB4500         | STMicroelectronics STUSB4500QTR    | front | pin 1 mark of the chip at the printed dot                                        |
| U2, U3                                      | TPSM33615         | Texas Instruments TPSM33615RDNR    | front | pin 1 mark of the module at the printed dot                                      |
| U4                                          | TPS1H200A         | Texas Instruments TPS1H200AQDGNRQ1 | front | pin 1 mark of the chip at the printed dot                                        |
| U5, U10                                     | SRV05-4           | ProTek SRV05-4-P-T7                | front | pin 1 mark of the chip at the printed dot                                        |
| U6, U7                                      | SN65HVD75         | Texas Instruments SN65HVD75DR      | front | pin 1 mark of the chip (dot or notch) at the printed dot                         |
| U8                                          | TCA9534A          | Texas Instruments TCA9534APWR      | front | pin 1 mark of the chip at the printed dot                                        |
| U9                                          | AMS1117-3.3       | AMS AMS1117-3.3                    | front | fits one way only                                                                |
| X1                                          | USB D+            | Xinyangze YZP0662-20138-01         | front | either way, the spring side up                                                   |
| X2                                          | USB D-            | Xinyangze YZP0662-20138-01         | front | either way, the spring side up                                                   |

**lever**

| Ref                               | Value       | Order number                      | Side  | Which way round                                                          |
| --------------------------------- | ----------- | --------------------------------- | ----- | ------------------------------------------------------------------------ |
| C1, C24, C25, C34, C35, C36       | 100n        | CC0603KRX7R9BB104                 | front | either way                                                               |
| C2, C3, C4, C5, C6, C14, C16, C19 | 1u          | CL10A105KB8NNNC                   | front | either way                                                               |
| C7, C8, C12, C15                  | 10u 50V     | Murata GRM32ER71H106KA12L         | front | either way                                                               |
| C9, C10                           | 10u 25V     | CL21A106KAYNNNE                   | front | either way                                                               |
| C11                               | 220n        | CL10B224KA8NNNC                   | front | either way                                                               |
| C13, C20, C21                     | 4u7         | CL10A475KO8NNNC                   | front | either way                                                               |
| C17, C18                          | 10u         | CL10A106KP8NNNC                   | front | either way                                                               |
| C22                               | 22u 10V     | Kyocera AVX TAJA226K010RNJ        | front | bar of the part at the printed +                                         |
| C23                               | 10u         | CL21A106KAYNNNE                   | front | either way                                                               |
| C26, C30, C31, C32                | 100n        | CC0805KRX7R9BB104                 | front | either way                                                               |
| C27                               | 100u 35V    | KNSCHA RVE100UF35V67RV0072        | front | black half of the can on the side away from the printed +                |
| C28                               | 10n         | 0603B103K500NT                    | front | either way                                                               |
| C29, C33                          | 12p         | CL10C120JB8NNNC                   | front | either way                                                               |
| D1                                | SMBJ20A     | Littelfuse SMBJ20A                | front | bar of the diode at the printed bar                                      |
| D2                                | B5819W      | JSCJ B5819W SL                    | front | bar at the printed bar                                                   |
| D3, D4, D5                        | 1N4148W     | ST Semtech 1N4148W                | front | bar at the printed bar                                                   |
| D11, D12                          | LED green   | Kento KT-0805G                    | front | bar of the diode at the printed bar                                      |
| D13                               | LED red     | NationStar NCD0805R1              | front | bar of the diode at the printed bar                                      |
| D14                               | LED yellow  | Kento KT-0805Y                    | front | bar of the diode at the printed bar                                      |
| J1                                | BUS LEFT    | Amphenol T821110A1S100CEU         | front | slot of the box at the gap in the printed outline                        |
| J2                                | BUS RIGHT   | Amphenol T821110A1S100CEU         | front | slot of the box at the gap in the printed outline                        |
| J3                                | BUTTONS     | JST B8B-PH-K-S                    | front | pin 1 at the printed dot, the deeper side of the plug at the double line |
| J4                                | MOTOR       | JST B4B-XH-A                      | front | pin 1 at the printed dot, the deeper side of the plug at the double line |
| J5                                | ENCODER     | JST B8B-XH-A                      | front | pin 1 at the printed dot, the deeper side of the plug at the double line |
| J6                                | MOTOR TEMP  | JST B2B-PH-K-S                    | front | pin 1 at the printed dot, the deeper side of the plug at the double line |
| L1                                | 33u 1.8A    | Bourns SRN6045TA-330M             | front | either way                                                               |
| Q1, Q2, Q3, Q4                    | AO4882      | Alpha Omega AO4882                | front | pin 1 mark of the chip (dot or notch) at the printed dot                 |
| Q5, Q6, Q7, Q9                    | NX3020NAK   | Nexperia NX3020NAK                | front | fits one way only                                                        |
| Q8                                | IRLML0060   | Infineon IRLML0060TRPBF           | front | fits one way only                                                        |
| Q10                               | SI2356DS    | Vishay SI2356DS-T1-GE3            | front | fits one way only                                                        |
| R1, R2, R3, R4                    | 50m 1%      | TA-I RLM12FTCMR050                | front | either way                                                               |
| R6                                | 130k 1%     | 0603WAF1303T5E                    | front | either way                                                               |
| R7, R34, R35, R36, R40            | 10k 1%      | 0603WAF1002T5E                    | front | either way                                                               |
| R8                                | 13k 1%      | 0603WAF1302T5E                    | front | either way                                                               |
| R9, R71                           | 10k         | 0805W8F1002T5E                    | front | either way                                                               |
| R20, R21, R22                     | 3k3         | 0805W8F3301T5E                    | front | either way                                                               |
| R23, R24, R25                     | 330         | 0805W8F3300T5E                    | front | either way                                                               |
| R26, R27, R30, R31                | 2k2 1%      | 0603WAF2201T5E                    | front | either way                                                               |
| R33                               | 1k 1%       | 0603WAF1001T5E                    | front | either way                                                               |
| R37, R38, R39                     | 47k 1%      | 0603WAF4702T5E                    | front | either way                                                               |
| R41, R44                          | 3k3 1%      | 0603WAF3301T5E                    | front | either way                                                               |
| R42, R43, R45                     | 33 2W       | YAGEO RC2512FK-7W33RL             | front | either way                                                               |
| R72, R73, R74                     | 1k5         | 0805W8F1501T5E                    | front | either way                                                               |
| SW1                               | MODULE NO   | Omron A6T-2104                    | front | the word ON on the switch on the side away from the dot                  |
| U1                                | TMC9660     | Analog Devices TMC9660ATB+T       | front | pin 1 mark of the chip at the printed dot                                |
| U3                                | AM26LV32E   | Texas Instruments AM26LV32EIPWR   | front | pin 1 mark of the chip at the printed dot                                |
| U4                                | SN65HVD75   | Texas Instruments SN65HVD75DR     | front | pin 1 mark of the chip (dot or notch) at the printed dot                 |
| U5                                | AMS1117-3.3 | AMS AMS1117-3.3                   | front | fits one way only                                                        |
| U6                                | TPS26625    | Texas Instruments TPS26625DRCR    | front | pin 1 mark of the chip at the printed dot                                |
| U7                                | 74LVC2G17   | Texas Instruments SN74LVC2G17DBVR | front | pin 1 mark of the chip at the printed dot                                |
| U8                                | M24C64      | STMicroelectronics M24C64-RMN6TP  | front | pin 1 mark of the chip (dot or notch) at the printed dot                 |
| Y1                                | 16 MHz      | YXC X322516MLB4SI                 | front | long side as printed, turned by 180° it is the same                      |

<!-- end: placement -->

## Warnings

- Unplug both USB-C cables before you flash the Pico through its own socket.
- The motor may move by itself as soon as the 20 V are there and a program runs. Keep your hand out of the lever until it stands still.

## First power-up

JLCPCB fits everything but the DIP switches, the buttons and the encoders. Solder the DIP switches, make the cables (`CABLES.md`), then check the boards one by one. Buttons and encoders are soldered only when they sit in their printed panels (`ASSEMBLY.md`): step 6 needs the finished display unit, steps 7 and 8 a finished lever unit, steps 9 and 10 all panels with buttons.

The control lamps of `main` show the supplies: 20V, 12V, 5V and 3V3 (the last one only with the Pico). The values below are measured at the plugs: **BUS LEFT** (J2) pin 1 is 20 V, pin 2 ground, pin 3 the 12 V behind U4.

1. **Main board alone, without the Pico.** Measure with no supply: no short between pins 1, 2 and 3 of J2. Then the diode test of the multimeter, red probe on the pad of C15 that leads to F1 (the input behind the fuse), black probe on ground: a beep means a solder bridge, about 0.6 V means that D3 is the wrong way round. Do not plug in then.
2. **First with an old USB-A charger and an A-to-C cable** at POWER, which can only give 5 V. Pin 1 of J2 shows 4.5 to 5.2 V, the lamp 12V stays dark.
3. **Now the USB-C charger with 20 V.** Pin 1 of J2 shows about 20 V, the lamps 20V, 12V and 5V are on. The pad of D1 away from its bar shows 4.85 to 5.2 V. Do not go on with other values. A new U1 may choose 15 V with some chargers: then there is no 12 V, until the Pico has written its memory.
4. Unplug. Load the firmware into the Pico if it has none yet ([src-firmware/README.md](../../src-firmware/README.md)): a blank one does nothing here. Push the Pico down onto its sockets and plug in: the lamp 3V3 is on. At this first start the Pico writes the memory of U1 and resets it. The charger takes the voltage away for a moment then, so the desk restarts once.
5. **The cable to the computer** into DATA: the computer finds the Pico. If it does not, push the Pico down once more. Pull the cable: the desk goes on.
6. Knob board with the display, then one lever board after the other **without its motor**, unplugged while you connect. Before the ribbon goes in, look at both of its headers: the slot of the box must be at the gap in the printed outline. A header soldered half a turn round takes the plug the wrong way and puts 20 V on the bus. On the lever board the lamps 20V and 3V3 are on. The steps from here on belong to the desk that is half built: see `ASSEMBLY.md`.
7. **Motor, encoder and sensor last**, the lever unit still on the bench and its grip free to move. Before the plugs go in: about 2.3 Ω between red and black and between yellow and blue of MOTOR, 8 to 15 kΩ between the two wires of MOTOR TEMP. Warm the sensor with your hand: its value must fall.
   **First motor only:** if the lever does not move freely to its zero mark and the display says "let go of the lever" or "moves the wrong way" although nobody touches it, and the plugs are right, the encoder may count against the motor. Set `ENCODER_INVERTED` in `src-firmware/firmware/motor.h` to 1 and build the firmware again. All motors of this type then need the same value.
8. **Back current:** push the lever fast to and fro with the motor on. Measure **on the lever board across D1**: its leg at the bar is the 20 V of the motor, the other one is ground. Pin 1 of the ribbon shows nothing of this, because U6 lets no current back. It must stay below 24 V. R45, R42 and R43 start to work at about 22.5 V. The peak is short: it takes an oscilloscope, a multimeter that holds peaks of 1 ms can still miss one.
9. **Lamps:** a USB-C power meter shows about 0.37 A at 20 V with all 18 lamps on (calculated, 14 mA for each lamp).
10. **Short of the 12 V, on purpose.** It takes one more PHR-9 housing with two contacts than the parts list has, and a crimping tool. Unplug. Join contacts 1 and 2 of a spare PHR-9 plug with a short crimped wire and put it into BUTTON PANEL (J5), +12 V and ground lie there. No clip: it slips onto the 3.3 V beside them. Plug in and switch the lamps on: they stay dark, the display stays on and names the short, and nothing gets hot. Unplug and take the plug out.
