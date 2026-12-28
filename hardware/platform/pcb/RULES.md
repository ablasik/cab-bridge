# Rules for the boards

This is the only place for them. What the desk does and why stands in [DESIGN.md](../DESIGN.md), how the scripts work in [src/README.md](src/README.md), how to order in [BOM.md](../BOM.md#boards).

**How to use it.** Go through every rule for every board, with a picture of both sides open: parts 1 to 3 after the placement and **before any track is drawn**, all of it before an order. Clean rule checks only prove that a board keeps the rules of the program. A board is released when every rule is kept, or the reason why not stands under "Exceptions" at the end.

A rule with a link comes from that source. **Own** is a rule of this project.

## 1. Purpose and size

1. Every part, plug and square centimetre has a purpose **in this version**. When something is dropped from the desk, look for what was only there for it: parts, area, plugs, holes, wires. Own.
2. The outline follows from the fixed things (plugs, screws, buttons, housing) and the parts, never from the version before. When the parts fill less than about 40 %, say why. Own.
3. Plain rectangles, under 100 × 100 mm where possible: there the price jumps. Own.
4. Board, screws and heights are checked in the model of the housing. [azonenberg][azon]
5. No processor and no module on a board but the Pico. Own.
6. **The data sheet of every chip is read to its last page before its circuit is drawn, errata included.** It lies in [datasheets/](../datasheets/README.md). Own.
7. The size and the number of layers are chosen after a trial placement, not before. Own.

## 2. Placement

1. Order: what the housing fixes (plugs, screws, buttons, display), then the main chips and the power chips, then the capacitors and resistors of each chip, then the rest. [JLCPCB][place]
2. Parts of one function stand together. Power, digital and sensitive parts have areas of their own. [JLCPCB][place]
3. Current and signals run one way, from input to output. A plug sits at the edge where its cable comes from. [JLCPCB][place]
4. Noisy (converters, coils, clocks) stays away from sensitive (sensors, feedback, reset). [JLCPCB][place]
5. A supply capacitor stands at the supply pin, with a short wide way to the pin and to ground. Beyond about 3 mm look for a better place. [Bogatin][seven]; the 3 mm are our own.
6. Hot parts have copper round them and stand away from parts that mind heat. [42 checks][forty]
7. Ceramic capacitors and sensors keep away from screws and board edges, where the board bends. [JLCPCB][place], [azonenberg][azon]
8. Room for a finger at every plug, for its cable, for a screwdriver at every screw, and for the iron at every joint soldered by hand: at least 2 mm to plastic. [azonenberg][azon]; the 2 mm are our own.
9. No part under or in another one. Parts stand in rows and columns, neighbours exactly on one line, a group on the middle line of its plug or chip: `spacing.py` names those that miss it by a little. Own.
10. The antenna of the Pico 2 W: no copper under and beside it, on both sides, to the edge of the board, and no plug, cable or metal within 15 mm. [42 checks][forty], own.
11. **The placement is shown to the owner before routing.** Own.
12. **No part within 3 mm of the board edge while there is room further in.** Only plugs, sockets and what the housing fixes stand at the edge. The free area is shared out between the groups, not left in one piece beside a crowded corner: small parts keep 1 mm or more from each other, and only those that must stand at the legs of a chip come closer. `spacing.py` lists them. Own.
13. **The same circuit has the same layout everywhere.** One cell is drawn once and repeated at the same distance; two halves of a board mirror each other. Chips and plugs stand on the middle lines of the board or of the group they serve. When the reason for a place is gone, the place goes too: a changed board is laid out anew, not patched. Own.

## 3. Cables and plugs

1. No cable lies across a coil or a converter. Own, from [Analog Devices][coil]: a coil couples into what lies near it.
2. A plug has as close to one ground contact per fast line as it allows, with the ground next to the clock. [Bogatin][seven]
3. Every plug between boards is keyed and has pin 1 at the printed dot. Plugs that must not be swapped have different numbers of contacts. Own.
4. Cables run along the walls and are tied, with enough length to open the desk. [Passive Components][emc], own.
5. A plug, cable and contact carry their current with room to spare: 1 A for JST PH and the ribbon as we use them. Own.

## 4. Ground

1. Two layers: **parts, signals and supply on one side, ground on the other.** Where buttons need both sides, the side with fewer parts is the ground. [Bogatin][seven]
2. A track on the ground side is a short bridge. A long one gets a ground strap across it on the other side. [Bogatin][seven]
3. No fast line (display, USB) crosses a gap in the ground under it. [42 checks][forty], [Passive Components][emc]
4. Where a fast line changes sides, a ground via stands beside it. [Passive Components][emc]
5. Ground poured between the tracks does not count as the ground side. Loose islands of it are removed or tied down. [Bogatin][seven]
6. One ground for everything, not cut into parts. Own.
7. When this cannot be done on two layers, ask for the price of four instead of cutting the ground. Own, after [Texas Instruments][ti] and [Analog Devices][an139].

## 5. Tracks

1. Critical lines are drawn by hand before the router runs: converters, USB, display, supply. [JLCPCB][guide]
2. Tracks and gaps at least 0.2 mm, rings round holes at least 0.254 mm, so that every board can be made with 1 or 2 oz copper. No board needs more. Drawn wider where there is room. Own, limits of JLCPCB.
3. The width fits the current, with room to spare: signals 0.2 to 0.3 mm, **a supply that feeds something 1.0 mm or more**, branches that only measure or pull up 0.5 mm. Narrower only for the last millimetres at a narrow pin. By IPC-2221 a track of 1.0 mm warms by 10 °C at 2.4 A (1 oz, outer side), and no supply track carries more than 1 A; more than that runs in copper areas. Own, [Bogatin][seven]
4. Signals keep apart where there is room, that lowers what one puts into the next. [Bogatin][seven]
5. Corners at 45 degrees, few of them, tracks side by side on common lines. Own.
6. No copper within 3 mm of the middle of a screw, on both sides. Own.
7. Copper keeps at least 0.3 mm from the board edge. Own, checked by KiCad DRC.
8. **As few vias as possible.** First the pins of chips, plugs and the Pico are given out in the order in which their tracks arrive, so that nothing crosses; then the board is routed, and every net is laid once more with expensive vias. Small ground pads side by side share one. Vias stay where they carry heat or the current of a converter or motor. Own.

## 6. Converters

1. The loop of input capacitor, VIN and GND is the smallest on the board: the capacitor right at the two pins, on the same side, ground whole beneath. [Texas Instruments][ti], [Analog Devices][an139]
2. The capacitor of VCC and the one of BOOT stand at their pins, with short wide tracks. [Texas Instruments][ti]
3. The divider of FB stands at the FB pin. Its line to the output keeps away from SW and the coil. [Texas Instruments][ti]
4. The copper of SW is as small as the current allows. VIN, output and ground are wide. [Texas Instruments][ti]
5. No signal under or beside a coil, on either side. The ground beneath stays whole. [Analog Devices][coil]
6. Connect exposed ground pads to nearby ground vias with copper on the mounting side. Keep the holes outside the mask openings and paste. Check actual drilled holes against the stencil, and follow the chip manufacturer's thermal and solder coverage requirements. [Texas Instruments][ti], [JLCPCB][heat]
7. Two equal converters have the same layout. Own.

## 7. USB, static charge, buttons

1. D+ and D- side by side, equally long, over whole ground. 90 Ω: Raspberry Pi uses 0.8 mm lines 0.15 mm apart on a 1 mm board. Thicker boards do not reach it, there the slow USB of the Pico is forgiving. [Raspberry Pi][rp]
2. The protection chip stands at the plug, under 10 mm away. The line runs **through its pad**, no branch, no via before it. [JLCPCB][tvs], [Texas Instruments][esd]
3. Its ground pin has a short wide way and its own via to ground. [JLCPCB][tvs]
4. No unprotected line runs beside the piece between plug and protection. [Texas Instruments][esd]
5. Everything a hand touches has protection: each contact has a series resistor and a capacitor to ground. Own.

## 8. Making and soldering

1. The files keep the limits of JLCPCB, with room to spare. [azonenberg][azon]
2. Machine-soldered parts on one side only, also in Standard assembly, where a second side costs its own set-up. Own, from the order page.
3. At least 0.2 mm between pads of different parts, so that a web of mask stays. Own.
4. Keep the edge of every drill more than 0.2 mm from an SMD pad, including thermal vias near exposed pads. Own.
5. Ground pads soldered by hand hang on spokes, or they do not get hot. [azonenberg][azon], [42 checks][forty]
6. Parts are genuine, in production and in the catalogue of JLCPCB. Stock is checked before the order. Own.
7. Black solder mask, on every board. Own.
   JLCPCB assembles four layers in black only as Standard PCBA, so `lever` is ordered that way; the others are Economic. The colour is the owner's choice and is not changed to save money.
8. **Every kind of part outside the [list without feeder fee][basic] costs 3.09 USD more per board type, whatever the piece costs.** Resistors, capacitors, diodes and small protection chips come from that list, and equal parts take one value. With Standard PCBA (`lever`) every kind the machine places costs 1.55 USD, from the list or not. Converters, supply control, fuse, main switch, surge protection and power capacitors are chosen by quality, fee or not. Own, [JLCPCB][basic]
9. Lead-free: finish "LeadFree HASL" or ENIG, and lead-free solder by hand. What is sold in the EU has to be. Own.
10. The gate of every transistor has a resistor that holds it off while its chip starts or stands in reset: many pins pull up then. Own.
11. JLCPCB solders everything but the switches and encoders, so every other part must lie in its warehouse. Own.

## 9. Print

1. Every part has a number, 1 mm high, closer to it than to any other part and not on a pad. Without room for it, the placement is too tight. [azonenberg][azon], own.
2. Pin 1 and the bar of a diode are visible with the part fitted. [42 checks][forty]
3. Every plug has its name beside it, readable with the plug in. Own.
4. Name and revision of the board are printed, and go up with every change that is ordered. [azonenberg][azon]

## 10. Testing and repair

1. Every supply voltage and a ground next to it can be measured with the board in its place. [42 checks][forty], [Bogatin][seven]
2. **Every board with a chip has a control lamp on each supply it uses**, with its name printed beside it. [Bogatin][seven]
3. Chips have room round them for tweezers and an iron. [JLCPCB][place]

## 11. Last look

1. The Gerber files opened in a viewer: both sides, every layer, holes, outline, print. [42 checks][forty], [azonenberg][azon]
2. Board, order files, desk model and the file open in KiCad show the same revision. Own.
3. The placement preview of JLCPCB: side, angle and pin 1 of every part. [42 checks][forty]
4. Findings are ranked: the board does not work, it needs a new one later, it is only untidy. Nothing of the first two kinds may be open. [42 checks][forty]

## Not taken over

- **The sources disagree about poured ground.** [JLCPCB][pour] recommends it on both sides, Bogatin wants none on the side of the parts. We pour it on both: it carries heat away from the converters. Rule 4.5 keeps it from being mistaken for a ground.
- Marks for the assembly machine (fiducials): JLCPCB does not need them for Economic assembly. [JLCPCB][cap]
- Bogatin and azonenberg print and test for large series. Rails for panels, layer marks and impedance strips have no use here.

## Exceptions

What says "Stays" is meant.

| Board   | Rule     | What is wrong                                                                                                                                                                                                 |
| ------- | -------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `main`  | 4.3      | supplies and slow lines cross below D+ and D- on the ground side, about a third of their way lies over a gap: the pair divides the board from edge to edge. USB runs at 12 Mbit/s here and forgives it. Stays |
| `main`  | 7.1      | D+ and D- are 0.3 mm wide and 0.2 mm apart: 90 Ω needs more than a 1.6 mm board has room for. Stays                                                                                                           |
| `main`  | 6.6      | the modules U2 and U3 have four ground holes each, one of them below the chip: rings for 2 oz copper do not fit between its pads. Stays                                                                       |
| `main`  | 5.3      | supplies 0.7 mm wide outside the copper areas: 2 oz copper carries 3 A in them, the whole desk takes 2.2 A. Stays                                                                                             |
| `main`  | 4.2      | some bridges on the ground side are long, for slow signals and supplies: that saves half of the vias. Stays                                                                                                   |
| `panel` | 1.2, 1.3 | 130 mm wide and hardly filled: twelve buttons 36 mm apart set the size. Stays                                                                                                                                 |
| `lever` | 5.2      | four layers, 1 oz copper, gaps and rings from 0.15 mm: the legs of U1 stand 0.5 mm apart on all four sides. Stays                                                                                             |
| `lever` | 5.3      | supplies and motor outputs 0.6 mm wide outside the copper areas: 1.3 A at full force, a track of that width stands 1.6 A. Stays                                                                               |
| `lever` | 2.5      | the ground side of the shunts (CSN) goes to the common ground, not in a line of its own: about 1 % error of the current. Stays                                                                                |
| `panel` | 10.2     | no control lamp for the 12 V: the lamps of the buttons run on it. Stays                                                                                                                                       |
| `lever` | 7.1      | the RS-485 has 120 Ω on `main` only, none at the last module: some 30 cm of ribbon at 1 Mbit/s are far too short to need it. Stays                                                                            |
| `knobs` | 1.2      | J1 stands 1.6 mm over the edge: there the ribbon clears the bodies of the encoders                                                                                                                            |
| `lid`   | 1.2      | three buttons 27 mm apart set the size. J1 stands 1.2 mm over the edge, so that the iron reaches SW2. Stays                                                                                                   |

[basic]: https://jlcpcb.com/parts/basic_parts
[place]: https://jlcpcb.com/blog/pcb-component-placement-guide-2026
[guide]: https://jlcpcb.com/blog/pcb-layout-process-guide-2026-mastering-pcb-design
[pour]: https://jlcpcb.com/blog/complete-pcb-layout-guide
[cap]: https://jlcpcb.com/capabilities/pcb-assembly-capabilities
[seven]: https://www.signalintegrityjournal.com/blogs/12-fundamentals/post/1207-seven-habits-of-successful-2-layer-board-designers
[azon]: https://github.com/azonenberg/pcb-checklist/blob/master/layout-checklist.md
[forty]: https://github.com/badboyrio/pcb-design-review-checklist
[ti]: https://www.ti.com/document-viewer/TPSM33615/datasheet
[an139]: https://www.analog.com/en/resources/app-notes/an-139.html
[coil]: https://www.analog.com/en/resources/analog-dialogue/raqs/raq-issue-164.html
[heat]: https://jlcpcb.com/blog/pcb-thermal-pad-design
[emc]: https://passive-components.eu/emc-compliant-pcb-and-connector-design-guidelines/
[rp]: https://pip.raspberrypi.com/documents/RP-008280-DS-hardware-design-with-rp2350.pdf
[esd]: https://www.ti.com/document-viewer/lit/html/SLVA680
[tvs]: https://jlcpcb.com/blog/tvs-diode-placement
