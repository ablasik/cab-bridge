# Why the desk is built this way

Read this before you change something. How to build the desk is in the other documents, see [README.md](README.md).

## What it has to do

- Use the same modules for a small and a wide desk: levers left and right, up to four lever modules per side, one control module in the middle.
- Fit the Impuls and the modern vehicles (Elf, Pendolino, Dragon, Traxx). The old locomotives with a wheel of 43 or 48 notches are not a goal: two clicks of a lever need about 10°.
- Take every lever type in one mechanism: only the detent segment, the plate and the grip change.
- Hold a push of 12 N at the grip without sliding or tipping, without a clamp.
- Run from one USB-C charger, with a second USB-C cable to the computer or, without that cable, over Wi-Fi. With a Pico 2 or, for Wi-Fi, a Pico 2 W. The first Pico (RP2040) is not supported.
- Be printable on a 256 mm bed and solderable by a normal person.
- Come apart without pulling at a cable.

## Rules for changes

- **No module on a board, nothing loose in a cable.** Chips sit on our own boards, boards join with keyed plugs, every board is held by screws in posts.
- **What a hand turns or pushes is held by the panel**, with a nut or screws, never by solder joints.
- **Every screw must be reachable** with a hand and a tool in the order of assembly. Sub-assemblies are built on the bench.
- **No sharp inner corners** in printed parts, except in seats that a bought part fills to the corner. A sharp corner weakens the print.
- **Equal features are patterns**, sizes are parameters. Symmetry comes before printing without supports.
- **One part, one file, one timeline.** The desk only links the parts.
- **Print files are STEP**, so roundings are printed as arcs.
- Bought parts are genuine, in production and the best for the job. The part decides, not the shop. Between equal parts, as few shops as possible.
- Letters need strokes of 0.42 mm or more for a 0.4 mm nozzle.

## Housing

- Lever module 100 mm wide, control module 151.2 mm, depth 246 mm. Four M3×10 screws join neighbours, cables pass through slots in the side walls.
- `module-housing.sc` holds housing, side cover, display part and end cheek as variants of one design. A change there reaches all modules.
- The housing is closed and its walls are 4 mm thick, because an open shell bent too much. The side cover sits 4 mm deep in a lip of the housing.
- The upper part of the control housing with the display is a part of its own: in one piece it would not fit on the bed, and another display needs only a new upper part and plate.
- The display and both knobs share one plate. The knobs stand on the right, away from the T grip.
- Six rubber feet per module, in two rows.

## Stability

Calculated from the sliced weights by `cad/stability.py`, push at the middle of the grip, about 175 mm above the table:

| Desk                                           | Weight | Tips at | Slides at, friction 0.5 |
| ---------------------------------------------- | ------ | ------- | ----------------------- |
| three modules                                  | 3.2 kg | 17.0 N  | 15.5 N                  |
| one lever and the control module               | 2.2 kg | 11.2 N  | 10.7 N                  |
| the same with the ballast box, 1.2 kg of balls | 3.5 kg | 19.8 N  | 17.0 N                  |

On a very smooth table (friction 0.27) the large desk already slides at 8.4 N. The strongest detent needs 4.5 N. The ballast box with steel balls is an optional print for a desk that moves.

## Levers

- The lever comes out upwards as one unit. Its frame stands on the floor of the housing, so a push goes straight into the desk.
- **The height is the least this mechanism allows.** Under the axle (65 mm above the table) the detent segment, the arm, the spring and its adjuster fill the room down to the floor. At the end of the travel 24 mm are left between the T grip and the panel for the fingers, so the stem cannot be shorter unless the panel comes down as well. A panel 10 mm lower is the limit: the slot then needs the whole flat part of the panel, and housings, frame, guide and all panels change.
- Travel ±40° with a hard stop just behind it. The axle is an M8×65 bolt in two 608 bearings, the detent arm turns on two 623 bearings.
- Every detent segment is a cam of a few named points (angle, radius). A 10 mm roller limits only how close two clicks can be, about 10°. The value for the game comes from the angle sensor.
- Segments with positions that spring back (S2, S8, S9, S10) were calculated with a jammed roller, 0.15 mm of print error and the weight of the lever. S2 has almost no reserve there: its roller must turn freely.
- One spring (RS PRO 821-368) for S1, S3, S4, S6, S7 and S8, two for S2, S5, S9 and S10. The spring adjuster goes in by 0.8 mm at most, its head stops it, and with two springs only until it touches. It is reached from below.
- The rotor is printed solid: it is the weakest part when the lever is pushed sideways.
- Calculated force at the grip: 2.5 N to leave zero on S1, 2.2 N over its ridge into the emergency brake.
- The left lever is the drive lever with a T grip, the right one the train brake with a ball grip, as in the Impuls cab. Which real lever each segment copies: [LEVERS.md](LEVERS.md).
- The emergency brake is the last position of a lever, there is no mushroom button. A desk with only the Dragon lever S6 has none and needs a brake lever as well.

## Controls

- Controls used while driving are physical. Rare functions are on the display. Emergency brake and alerter never depend on a menu.
- The alerter is a button on the panel. The desk needs nothing outside its housing, no pedal and no other add-on.
- Control panel, front row nearest to the hand: CZUWAK/SHP, SYRENA 1, SYRENA 2, PIASEK. Middle row: ETCS, DRZWI L, ZAMKNIJ, DRZWI P. Back row: HAM. SPR., ODBL. HAM., TEMPOMAT, MANEWRY.
- One function has one button: the same button switches it on and off.
- Direction (TYŁ, 0, PRZÓD) and start (PANTO ▲, WS, PANTO ▼) sit on the raised rear of the lever modules, because they are hardly used while driving.
- Buttons are ONPOW GQ16 with a lit ring, 16 mm. The rings of the start plate stay dark on the Impuls 2, the game does not report these states.
- The sloped front is a wrist rest and stays empty.

## Electronics

**The rules for the boards themselves** (size, placement, ground, tracks, soldering, print) stand in [pcb/RULES.md](pcb/RULES.md) and only there.

- The Pico in the control module does everything, the other modules have no processor.
- Left and right ribbon are two separate I2C buses, so the same node board works on both sides. A DIP switch numbers further modules on one side. All angle sensors have the same address, so the Pico switches them on one after the other.
- What a module does is chosen on the display, not with solder jumpers.
- **Power Delivery with 20 V and 3 A, nothing else.** The IKEA SJÖSS 65 W is the reference, an ordinary cable carries these 60 W. The chip never asks for 9, 12 or 15 V.
- **A weak or old port is no reason to make a function weaker:** there the function stays off, and the display names the charger it needs. At 5 V the Pico, the display and the buttons work.
- **Below 20 V the lamps are off by hardware**, without any software: U3 makes the 12 V only above about 17.2 V (16.5 to 18 V), and reports it with V20_OK. After that the Pico switches them on, and only when the power chip and the measured voltage agree.
- Everything on the power board that sees the input stands well over 20 V. The two converters are the same circuit twice.
- The lamp supply is planned for 24 lamps at 20 mA. A switch with a current limit (U4) stands between the converter and the plug: 0.68 to 0.94 A, because the plugs and ribbons behind it stand 1 A and the converter gives 3 A.
- **Two USB-C sockets: POWER and DATA.** The charger occupies the first one. The 5 V of the computer feed nothing, they only tell the desk that a computer is there. A mix-up is harmless.
- R1, C20 and R2 on the power board let short dips of the input voltage pass, as in the circuit of the maker. The diode of that circuit is left out: it only speeds up the rise.
- The desk feeds the Pico at VSYS through a Schottky diode, VBUS stays open. A computer at the socket of the Pico cannot feed the desk.
- **The display hangs on a flat cable with a ground wire on both sides of the clock**, and R37 and R38 (150 Ω) beside the Pico slow the edges of clock and data. Otherwise the clock disturbs the data wire (calculated: 0.61 V). The plug J3 has nine contacts in the order of the wires, so the grounds stay beside the clock up to the board. With all this 0.12 V are left: 22 % below the 0.15 V up to which the level shifter of the display (TXS0108E) guarantees a low, far below the 0.5 V that the display accepts. The pins of the Pico then need their normal 4 mA, 2 mA with 150 Ω is too slow. The calculation and the test on a breadboard are in `prototypes/electronics-sim`.
- **The USB-C sockets are the version with short pegs (0.60 instead of 0.95 mm)**, because JLCPCB has it in stock and solders it. The pads are the same, so the longer version fits as well.
- **Q1 and Q2 of the node board are NX3020NAK**, because the sensor switch loads the bus, most of all the one that is on: its gate charge hangs on the line. Four modules on one side make up to 398 pF, with the BSS138P 580 pF, the standard allows 400 pF. **400 kHz does not work with three or more modules on a side** (edges of 330 ns with three, 383 ns with four, limit 300 ns), so the firmware uses 100 kHz on a side with more than one module. Its resistance (at most 13 Ω at 2.5 V) costs 0.04 V at 3 mA.
- Every contact on the main board has 3.3 kΩ to 3.3 V, 100 nF to ground and 330 Ω in series: the buttons are metal and a hand carries static charge.
- GPA7 and GPB7 of the MCP23017 are outputs only.
- **Boards are black, and the models show the real board.** The desk gets outline, holes and print from the Gerber files the maker gets, never a drawn copy, and all parts are on it. PCBCraft and SolidCraft use the same 3D models of the parts. Order the boards with black solder mask.
- **JLCPCB fits everything but the switches and encoders**, so parts come from its catalogue, genuine and in stock. `pcb/src/jlc.py` writes its files and checks them.

## Accepted

- A module in the middle cannot be pulled out alone, the desk comes apart from the right end.
- A sideways push at the knob tips a small desk at 9 to 11 N. The lever does not move that way.
- M2 screws have 3 mm of thread in the plates, the plates are too thin for more.
- The seat of the side covers has a sharp inner corner. It is a stop of 1 mm and carries nothing.
- The housing has no vents: the estimate stays below 25 K above the room with all lamps lit.
- A fall from 0.5 m breaks the joint of the grip or an edge of the display part.
