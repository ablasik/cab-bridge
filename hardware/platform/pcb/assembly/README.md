# Files for the assembly by JLCPCB

`desk-NAME-parts.csv` (BOM) and `desk-NAME-placement.csv` (CPL) order all parts of a board but the switches and encoders. How to order and what to check in the preview: [BOM.md](../../BOM.md#boards). `src/jlc.py` writes them.

## Angles

`src/jlc.py` compares our pads with the footprint that JLCPCB places at 0° and stops when they do not meet at one angle. A part on the back is counted as seen from the back. SOIC, SOT-23, QFN and the lying JST plugs are turned against the KiCad library, as in the [list of corrections](https://github.com/matthewlai/JLCKicadTools) of its users. The upright plugs, the ribbon headers, the sockets of the Pico and D1 are taken as in the KiCad library: that is assumed, the preview shows it. A new kind of part needs a line in `ZERO`, a new order number one in `PART`.

## Holes in pads

The paste of a machine-soldered pad would run into an open hole. `src/jlc.py` stops when a part in these files has a hole closer than 0.2 mm to one of its pads. Vias near the chips are covered by solder mask, the normal way at JLCPCB (at most 0.4 mm).
