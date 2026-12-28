# JLCPCB assembly from KiCad 11

Save the project in KiCad first. In the project manager open [JLCPCB.kicad_jobset](../kicad/JLCPCB.kicad_jobset) and run **JLCPCB assembly**. This job calls `python3` and `kicad-cli` locally. Its output log is in `../src/p/jlc-job/`. No upload or order is made.

From `hardware/platform/pcb/src`, the equivalent commands are:

```bash
python3 jlc.py main             # one board
python3 jlc.py                  # all five boards
python3 jlc.py --check          # compare with the saved assembly files
python3 test_jlc.py             # offline regression tests
```

Set `KICAD_CLI` if KiCad is outside PATH and the standard macOS location. The exporter checks ERC, DRC and schematic parity, then reads `sch export bom` and `pcb export pos` with DNP excluded. Board geometry is read from the same KiCad files to verify orientation and pad centres. The default CLI exports alone do not account for socket splitting or supplier rotations.

| Board | BOM                           | CPL                                   | Placements per board |
| ----- | ----------------------------- | ------------------------------------- | -------------------: |
| main  | [Parts](desk-main-parts.csv)  | [Placement](desk-main-placement.csv)  |                  111 |
| lever | [Parts](desk-lever-parts.csv) | [Placement](desk-lever-placement.csv) |                  102 |
| panel | [Parts](desk-panel-parts.csv) | [Placement](desk-panel-placement.csv) |                   46 |
| knobs | [Parts](desk-knobs-parts.csv) | [Placement](desk-knobs-placement.csv) |                   21 |
| lid   | [Parts](desk-lid-parts.csv)   | [Placement](desk-lid-placement.csv)   |                    1 |

Use the [BOM](https://jlcpcb.com/help/article/bill-of-materials-for-pcb-assembly) and [CPL](https://jlcpcb.com/help/article/pick-place-file-for-pcb-assembly) with the matching board revision. The Pico socket footprint becomes A1A and A1B, two 20-pin parts. The original switches and rotary encoders have `Assembly=Manual` and stay out of both order files. Refer to [the desk parts list](../../BOM.md#boards) for quantities and hand assembly.

## Catalogue and availability

The [project library](../kicad/JLCPCB.kicad_sym) is a curated set of orderable parts. The schematic fields must match the PCB and the library. Set `Assembly=JLCPCB` for automated assembly and keep the original manufacturer code in `MPN`. `Package` is the project footprint code, matching the STEP file stem. For two-pin diodes, `Cathode` names the pad marked K. A mismatched code or missing placement stops the export before any order CSV is replaced.

Export works offline. If `../src/p/jlc-db/parts.sqlite3` exists, each export checks manufacturer part numbers and writes a dated `desk-NAME-stock.csv` in `../src/p/`. Run `python3 parts.py` in `src/` to fetch or refresh the community catalogue. The optional CLI argument `--catalogue PATH` selects another copy. Quantities are per board. A cached count does not reserve parts or confirm today's inventory. Check the supplier before ordering, particularly [F1 C6063387](https://jlcpcb.com/partdetail/BELFUSE-0ZCF0300BF2C/C6063387) and the motor controller C46628628.

## Angles

`src/jlc.py` compares our pads with the footprint that JLCPCB places at 0° and stops when they do not meet at one angle. A part on the back is counted as seen from the back. The footprints are read from the part viewer of JLCPCB, one by one, also for the upright plugs, the sockets of the Pico and every diode: `ZERO` names them by order number, because JLCPCB turns two parts of one package differently. Diodes go by the names K and A. A part with two unlike ends and without an entry stops the script.

**Three parts have no footprint there: the ribbon headers C7500615 and C7500633 and the motor chip C46628628.** Their angles are taken as in the KiCad library. Look at them and at the plus of C27 on `lever` with special care. In the preview pin 1 must lie at the printed dot, and the slot of its box at the gap in the printed line. If not, turn it by 180°.

For a new order number, update the local KiCad library and verify the pin directions in `ZERO`. Only packages with interchangeable ends use the symmetric fallback.

## Holes in pads

The paste of a machine-soldered pad would run into an open hole. `src/jlc.py` stops when a part in these files has a hole within 0.2 mm of one of its pads, except thermal vias inside exposed pads. Vias near the chips are covered by solder mask, the normal way at JLCPCB (at most 0.4 mm).
