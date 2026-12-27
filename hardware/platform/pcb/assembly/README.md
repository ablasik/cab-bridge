# Files for the assembly by JLCPCB

`desk-NAME-parts.csv` (BOM) and `desk-NAME-placement.csv` (CPL) order all parts of a board but the switches and encoders. How to order and what to check in the preview: [BOM.md](../../BOM.md#boards). `src/jlc.py` writes them.

## Angles

`src/jlc.py` compares our pads with the footprint that JLCPCB places at 0° and stops when they do not meet at one angle. A part on the back is counted as seen from the back. The footprints are read from the part viewer of JLCPCB, one by one, also for the upright plugs, the sockets of the Pico and every diode: `ZERO` names them by order number, because JLCPCB turns two parts of one package differently. Diodes go by the names K and A. A part with two unlike ends and without an entry stops the script.

**Three parts have no footprint there: the ribbon headers C7500615 and C7500633 and the motor chip C46628628.** Their angles are taken as in the KiCad library. Look at them and at the plus of C27 on `lever` with special care. In the preview pin 1 must lie at the printed dot, and the slot of its box at the gap in the printed line. If not, turn it by 180°.

A new kind of part needs a line in `ZERO`, a new order number one in `PART`.

## Holes in pads

The paste of a machine-soldered pad would run into an open hole. `src/jlc.py` stops when a part in these files has a hole closer than 0.2 mm to one of its pads. Vias near the chips are covered by solder mask, the normal way at JLCPCB (at most 0.4 mm).
