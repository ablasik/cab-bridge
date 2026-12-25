# Print files

One STEP file for every printed part: the exact solid, with real cylinders and roundings, not a mesh of triangles. The part already lies the right way in the file.

- Printer: Bambu Lab P1S, 0.4 mm nozzle, textured PEI plate
- Filament: PETG, black except the letters and one cap, see "Colours"
- Profile: "0.20mm Strength" (six walls). Its option "Arc fitting" is on: leave it on, then roundings are printed as arcs (G2 and G3)
- Supports only for two parts, "normal (auto)", threshold 20°. `control-top`: "On build plate only" **off**, because the upper edge of the display window is a bridge of 61 mm that needs a support standing on the part.
  `grip-g3-t`: the underside of both arms is almost flat. Do not turn a part and do not use "auto orient"
- `rotor`: Strength, "Sparse infill density" 100 %, pattern "Zig Zag" (the grid does not work at 100 %). It is the weakest part when the lever is pushed sideways
- `sensor-bracket`, `lever-sensor-bracket`, `magnet-cap-nut` and both grips: Quality, "Bridge counterbore holes": "Partially bridged"
- Lever panels, button panel and button plates: Quality, "Wall generator": "Arachne", for the thin strokes of the letters
- **The letters need a printer with several filaments** (an AMS or similar). They are separate solids in the same file, 0.6 mm deep, flush with the face: give them the second filament. Printed with one filament they cannot be read
- Colours: letters white, on the lever panels also red. The cap of the grip shows what the lever does: `grip-g3-cap` yellow (drive), `grip-g2-cap` black or red (brake)
- Brim: "Outer brim only", as wide as the table says
- `-x2` or `-x6` in a file name: print the file that many times

In Bambu Studio: "Import 3MF/STL/STEP/SVG/OBJ/AMF". If the window "Step file import parameters" opens, take a linear deflection of 0.003 mm or finer.

## Print the test pieces first

`test-t1-...` to `test-t4-...`. Dots count the variants from small to large. T2 has the real key slots of the rotor and the grip.

| Piece | What it tells                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| T1    | which seat holds the 608 bearing: 22.0, 22.1 (model), 22.2, 22.3 mm                                                                                                                                                                                                                                                                                                                                                                                                                              |
| T2    | which socket fits the stem (`stem-h60`, print it first): 16.3, 16.4 (model), 16.5 mm                                                                                                                                                                                                                                                                                                                                                                                                             |
| T3    | M8 nut slot 13.2, 13.3 (model), 13.4 mm; M3 insert holes 3.9, 4.0 (model), 4.1 mm; below: magnet pocket 6.10, 6.15 (model), 6.20 mm and a countersunk M3 seat                                                                                                                                                                                                                                                                                                                                    |
| T4    | whether the belt sits in the 60 teeth and the 8 mm shoulder turns in its 8.2 mm bore. Block, one to three dots, two are the model: motor shaft with its flat 5.0, 5.1, 5.2; end of the axle M6 6.0, 6.1, 6.2; shoulder 8.1, 8.2, 8.3; M6 nut 10.2, 10.3, 10.4 mm. Thin wall at the side, **one dot is the model**: thread for the M5 spring plunger 4.2, 4.3, 4.4 mm. The wall is 5.5 mm thick, as in the frame: the plunger must cut its thread with the 1.5 mm key and must not turn by itself |

**If another variant than "(model)" fits best**, change that size in the part files and write the print files again (see below), for the sizes named here. "X-Y hole compensation" in the slicer replaces that only for round holes that stand upright in the print: motor shaft, end of the axle, M6 nut, bore on the shoulder, magnet pockets, inserts from above or below. It does nothing for the 608 seat, the stem socket, the slot of the M8 nut, inserts from the side, the thread of the spring plunger, the belt wheel and the ring.

| Size                               | Parameter                                                           | Part files                                                          |
| ---------------------------------- | ------------------------------------------------------------------- | ------------------------------------------------------------------- |
| seat of the 608 bearing            | `brg_d`                                                             | `frame-haptic.sc`                                                   |
| socket of the stem                 | `stem_socket`, `socket_d`                                           | `rotor-haptic.sc`, `grip-g3.sc`, `grip-g2.sc`                       |
| slot of the M8 nut                 | `core_nut_w`                                                        | `rotor-haptic.sc`                                                   |
| holes of the M3 inserts            | `m3_insert`                                                         | `frame-haptic.sc`, `motor-sensor-holder.sc`, `../module-housing.sc` |
| pocket of the magnet               | `magnet_d`                                                          | `magnet-cap-haptic.sc`, `magnet-cap-nut.sc`, `motor-magnet-cap.sc`  |
| motor shaft and its flat           | `shaft_d` (5.1), `flat` (1.95)                                      | `motor-magnet-cap.sc`                                               |
| end of the axle, M6 nut            | `end_d` (6.1), `nut_af` (10.3), and the hexagon in its sketch "Nut" | `magnet-cap-nut.sc`                                                 |
| bore on the shoulder of the axle   | `bolt_bore` (8.2)                                                   | `rotor-haptic.sc`, `spacer-left.sc`                                 |
| belt wheel                         | `wheel_od` (37.69)                                                  | `rotor-haptic.sc`                                                   |
| ring that centres the lever sensor | `ring_d` (32.0 and 32.2)                                            | `frame-haptic.sc`, `lever-sensor-bracket.sc`                        |
| pocket for the head of the axle    | `head_d` (13.15)                                                    | `magnet-cap-haptic.sc`                                              |
| thread of the spring plunger       | `m5_pilot` (4.2)                                                    | `frame-haptic.sc`                                                   |

**Then print `driver-collar`, `magnet-cap` and `lever-sensor-bracket` once** and try them on the driver module, the axle and the first frame. They are small, and no test piece covers their fits. Try the stem in the first grip as well.

For the test pieces you need: one 608 bearing, one M8 lock nut, a few M3 inserts, one countersunk M3 screw, one magnet, and for T4 the belt, the motor, the shoulder screw, an M6 lock nut and a spring plunger, all from [BOM.md](../BOM.md).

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
