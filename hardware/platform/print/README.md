# Print files

One STEP file for every printed part: the exact solid, with real cylinders and roundings, not a mesh of triangles. The part already lies the right way in the file.

- Printer: Bambu Lab P1S, 0.4 mm nozzle, textured PEI plate. **The blue filament holds carbon fibre and needs a nozzle of hardened steel**
- Filament: **`frame` in black ASA**; **`housing`, `side-cover`, `control-housing`, `control-side-cover`, `control-top` and the three `panel-…` in Creality Hyper PETG-CF Dusk Blue**; everything else in black PETG, also the end cheeks. Letters and caps see "Colours"
- Before the large blue parts: print one `side-cover` and look at the colour in daylight, print T3 in the blue filament too, because it may come out in another size, and hold the cover against the running Pico: carbon fibre can weaken its Wi-Fi
- Profile: "0.20mm Strength" (six walls). Its option "Arc fitting" is on: leave it on, then roundings are printed as arcs (G2 and G3)
- Supports only for three parts, "normal (auto)", threshold 20°. `control-top`: "On build plate only" **off**, because the upper edge of the display window is a bridge of 61 mm that needs a support standing on the part.
  `frame`: small edges at the bearings, the screw seats and the slots of the motor. Push all of it out, the bearings must sit flat.
  `grip-g3-t`: the underside of both arms is almost flat. Do not turn a part and do not use "auto orient"
- `rotor`: Strength, "Sparse infill density" 100 %, pattern "Zig Zag" (the grid does not work at 100 %). It is the weakest part when the lever is pushed sideways
- Both grips and `frame`: Quality, "Bridge counterbore holes": "Partially bridged"
- Lever panels, button panel, button plates and display plate: Quality, "Wall generator": "Arachne", for the thin strokes of the letters
- **The letters need a printer with several filaments** (an AMS or similar). They are separate solids in the same file, 0.6 mm deep, flush with the face: give them the second filament. Printed with one filament they cannot be read
- Colours: letters white, on the lever panels also red. The cap of the grip shows what the lever does: `grip-g3-cap` yellow (drive), `grip-g2-cap` black or red (brake). `alerter-ring` yellow
- Brim: "Outer brim only", as wide as the table says
- `-x2` or `-x6` in a file name: print the file that many times

In Bambu Studio: "Import 3MF/STL/STEP/SVG/OBJ/AMF". If the window "Step file import parameters" opens, take a linear deflection of 0.003 mm or finer.

## Print the test pieces first

`test-t1-...`, `test-t2-...` and `test-t3-...`. Dots count the variants from small to large. T2 has the real key slots of the rotor and the grip.

| Piece | What it tells                                                                                                                                                   |
| ----- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| T1    | which seat holds the 608 bearing: 22.0, 22.1 (model), 22.2, 22.3 mm                                                                                             |
| T2    | which socket fits the stem (`stem-h60`, print it first): 16.3, 16.4 (model), 16.5 mm                                                                            |
| T3    | M8 nut slot 13.2, 13.3 (model), 13.4 mm; M3 insert holes 3.9, 4.0 (model), 4.1 mm; below: a countersunk M3 seat. The three small pockets beside it are not used |

**If another variant than "(model)" fits best**, change that size in the part files and write the print files again (see below), for the sizes named here. "X-Y hole compensation" in the slicer replaces that only for round holes that stand upright in the print: inserts from above or below. It does nothing for the 608 seat, the stem socket, the slot of the M8 nut and inserts from the side.

| Size                    | Parameter                 | Part files                                     |
| ----------------------- | ------------------------- | ---------------------------------------------- |
| seat of the 608 bearing | `brg_d`                   | `frame.sc`                                     |
| socket of the stem      | `stem_socket`, `socket_d` | `rotor.sc`, `grip-g3.sc`, `grip-g2.sc`         |
| slot of the M8 nut      | `core_nut_w`              | `rotor.sc`                                     |
| holes of the M3 inserts | `m3_insert`               | `frame.sc`, `rotor.sc`, `../module-housing.sc` |

For the test pieces you need: one 608 bearing, one M8 lock nut, a few M3 inserts and one countersunk M3 screw, all from [BOM.md](../BOM.md).

## Try the feet on your table

The desk must stand a push of 12 N (1.2 kg on a luggage scale) without sliding. That depends on your table, so try it before the housings are printed:

1. Stick six of the rubber feet from [BOM.md](../BOM.md) under a board or a tray.
2. Load it until everything weighs 3.8 kg, the weight of the desk.
3. Pull it sideways with a luggage scale, slowly and close to the table.

It slides below 1.2 kg on the scale: print the ballast box as well.

## Files of the desk

Pieces, weight, time and brim of every file are in the table of [ASSEMBLY.md](../ASSEMBLY.md#printing). `optional-ballast-box` and `optional-ballast-lid` are only for a desk that slides on its table.

## Making these files again

In `../cad/`:

```sh
python3 print_step.py raw
python3 print_step.py export
uv run --no-project --with trimesh --with numpy --with scipy --with networkx python print_step.py check
python3 print_step.py table
```

`raw` takes every part as its file is now, also when the saved desk still holds an older copy. `check` first compares all print files with their parts, volume and size, and stops when one is older. `python3 print_step.py verify` does only that.

The slicing is only a test: the command line of Bambu Studio cannot read STEP, so it slices a fine mesh of the same part and reports weight, time and warnings.
