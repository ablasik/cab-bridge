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
| main  | [Parts](desk-main-parts.csv)  | [Placement](desk-main-placement.csv)  |                  121 |
| lever | [Parts](desk-lever-parts.csv) | [Placement](desk-lever-placement.csv) |                  105 |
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

## Motor controller

Use **exactly one** of these BOMs with the [lever CPL](desk-lever-placement.csv). Each contains U1 once. The [Analog Devices ordering table](https://www.analog.com/media/en/technical-documentation/data-sheets/tmc9660.pdf) lists TMC9660ATB+ and TMC9660ATB+T in the same 64-pin 9 × 9 mm package. T denotes tape and reel.

1. [Reel BOM](desk-lever-parts.csv) for the public [C46628628](https://jlcpcb.com/partdetail/AnalogDevices-TMC9660ATBT/C46628628) only when available. The old local catalogue is a snapshot.
2. [Tray BOM](desk-lever-tray-bom.csv) for TMC9660ATB+. Its U1 order code is blank on purpose. In [JLCPCB Global Sourcing](https://jlcpcb.com/help/article/how-to-use-jlcpcb-global-sourcing-parts-service) search for the full MPN including the plus sign. Request [DigiKey 175-TMC9660ATB+-ND](https://www.digikey.com/en/products/detail/maxim-integrated/TMC9660ATB-/25803460) if offered. On 2026-12-28 DigiKey listed 686 pieces, from one piece at USD 18.80. [ADI direct](https://www.analog.com/en/products/TMC9660/sample-buy.html) rounded a two-piece request up to a full tray of 260.

Confirm minimum quantity, losses, handling of partial trays and the assembly fee. Wait for receipt in the private parts library, match U1 manually to that inventory, then check the pin-1 dot in the preview. Do not assign the reel code to a tray or pay with U1 omitted. If global sourcing cannot quote this part, ask JLCPCB to confirm [consignment](https://jlcpcb.com/help/article/consignment-part-terms-conditions) before buying. Another option is a local assembler using the tray BOM, the same CPL and a reflow process for the exposed pad.

## Fabrication and preview

- Use the matching Gerbers from `main r10` and `lever r5`. Standard PCBA for the black four-layer lever board with ENIG requires [edge rails and fiducials](https://jlcpcb.com/help/article/how-to-add-edge-rails-fiducials-for-pcb-assembly-order). Request supplier-added rails or panelization to reach at least 70 × 70 mm. The individual board stays 80 × 56 mm. Choose lead-free HASL for the black two-layer boards. Confirm the finished dimensions and avoid depanelizing tabs at protruding headers.
- Check IDC keys at J2/J7/J6 on main, J1/J2 on lever and J1 on knobs. Check the positive ends of C22 and C27 on lever, C35 and BZ1 on main. For the Bottom boards, confirm the opening of J2 on knobs and J1 on lid faces the cable exit. The two headers overhang their edges by design. Check a real encoder on a 1.6 mm sample before ordering a series. See [assembly](../../ASSEMBLY.md).
- `jlc.py` rejects any drill within 0.20 mm of an SMD land, including an exposed pad. `gread.py` also compares both paste layers with finished Excellon holes and slots. Thermal vias are outside the solderable lands, under solder mask. There is no requirement for via-in-pad filling on these revisions.
- Agree the stencil with the assembler. For main U4 ask for at least 85% solder coverage after reflow and a first-article X-ray per [TI SLVSEE0E, page 23](https://www.ti.com/lit/ds/symlink/tps1h200a-q1.pdf#page=23). Stencil area is not the final joint coverage. Verify temperatures of U4, lever U1 and U6 at sustained load before a production run.
