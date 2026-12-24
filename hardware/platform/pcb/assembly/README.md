# Files for the assembly by JLCPCB

`desk-NAME-parts.csv` (BOM) and `desk-NAME-placement.csv` (CPL) order all parts of a board but the switches and encoders. How to order and what to check in the preview: [BOM.md](../../BOM.md#boards). `src/jlc.py` writes them. On the power board they order only U1: its other parts are soldered by hand.

## Angles

`src/jlc.py` compares our pads with the footprint that JLCPCB places at 0° and stops when they do not meet at one angle. A part on the back is counted as seen from the back. SOIC, SOT-23, QFN and the lying JST plugs are turned against the KiCad library, as in the [list of corrections](https://github.com/matthewlai/JLCKicadTools) of its users. The upright plugs, the ribbon headers, the sockets of the Pico and D1 are taken as in the KiCad library: that is assumed, the preview shows it. A new kind of part needs a line in `ZERO`, a new order number one in `PART`.

## Power board

**No extra step and no question to JLCPCB is needed.** There is no hole in or beside a pad of U1: the nearest ground vias stand outside its legs and are covered by solder mask, the normal way at JLCPCB (at most 0.4 mm). The paste on the pad under U1 covers 65 % of it, 2.1 × 2.1 mm. `src/jlc.py` stops when a part in these files has a hole closer than 0.2 mm to a pad.

Holes in pads on all six boards, all open on both sides, pad on the front:

| Board   | Part | Holes      | Soldered                     |
| ------- | ---- | ---------- | ---------------------------- |
| `power` | U3   | 4 × 0.4 mm | by hand, through these holes |
| `power` | U4   | 2 × 0.4 mm | by hand, through these holes |

These holes must stay open for the soldering iron. **If a machine ever places U3 or U4**, take the board out of `HAND` in `src/jlc.py`: the script then refuses until the holes are out of the pad.
