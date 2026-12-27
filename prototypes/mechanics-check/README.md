# Does the printed lever survive?

A check by calculation of the lever mechanism in `hardware/platform`, before anybody prints it. **Nothing here is measured on a part.**

## Verdict

**Nothing breaks at 100 N, so the first lever can be printed.** The M8 screw inside the stem carries a hard pull even when the plastic round it gives way. What fails is less dramatic: the plastic settles and the lever gets loose, an M3 screw tightened too hard pulls its insert out, and black plastic in the sun gets soft.

- **12 N as in the documents:** every part of the lever holds. The desk itself slides earlier when it is small or the table is smooth, as DESIGN.md already says.
- **60 to 100 N:** a desk that stands free slides at 15 N and tips at 16.5 N. Such a pull only reaches the lever when somebody holds the desk. The weakest place is then the rotor at the mouth of the stem socket, pushed sideways: margin 1.23 at 100 N with 25 % infill, 1.98 printed solid.
- **Against the end stop** at 100 N the rotor has 3.3, the frame 6.6.

## Changes, most useful first

All of them are in the model, the print settings and `ASSEMBLY.md`. The rows marked "pocket 2.0 mm" show the magnet cap before.

| Weak place                       | File                                                                                                              | From                      | To                                                                       | Effect                                                                                                                                                                                                                                                                       |
| -------------------------------- | ----------------------------------------------------------------------------------------------------------------- | ------------------------- | ------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Magnet too near the chip         | `part-files/magnet-cap.sc`, `magnet_in`                                                                           | 2 mm, magnet 0.5 mm proud | 2.5 mm, magnet flush                                                     | gap 0.95 to 1.45 mm. Worst stack: from touching to 0.4 mm of air. Field at the chip 52 to 42 mT, 34 to 50 mT for the likely stack, allowed 30 to 90 mT. Only at the worst far end it is 23 mT (30 today): more noise, but far above the 8 mT where the chip loses the magnet |
| Rotor, pushed sideways           | `print/README.md` and the slicer, only `rotor-x2`                                                                 | 25 % infill               | 100 % infill                                                             | margin 1.23 to 1.98. Test slicing: 111.5 g instead of 57 g and 43 minutes more per rotor. The lever needs 0.05 N more friction to stay at 40°                                                                                                                                |
| Stem creeps under the grip screw | `ASSEMBLY.md`, Tools and lever step 9                                                                             | 3 Nm                      | 2 Nm, disc springs stay the same way round                               | stress 13.1 to 8.7 MPa, below the limit of 9.5. The clamping force falls by a third, 1875 to 1250 N, after a year 740 to 490 N. The joint then gapes at 21 N at the grip instead of 32, still above the 12 N of the documents                                                |
| Ridge of S1 gets round           | `part-files/segment-s1.sc`, `ridge_w` and `s1_foot`: the radius has no parameter of its own, it follows from them | 0.57 mm                   | 1.06 mm: `ridge_w` 2 to 3°, `s1_foot` 2.4 to 3°, crest still 0.7 mm high | the roller no longer flattens it, 68 MPa of 69. The push into the emergency brake falls from 2.3 to 2.15 N (`ridge.py`)                                                                                                                                                      |
| M3 screws in inserts             | `ASSEMBLY.md`                                                                                                     | no torque given           | **0.2 Nm, never 0.5**                                                    | 0.5 Nm pulls with 833 N. That is more than an insert holds: 817 N in solid walls, 408 N in thin ones, so it can come out **while it is tightened**. 0.25 Nm is right at the limit, 0.2 Nm (333 N) leaves 1.23. The floor screws need 155 N at a pull of 100 N                |
| Springs of two-spring segments   | `ASSEMBLY.md`, spring adjuster                                                                                    | up to the stop, 1.45 mm   | only until it touches the cup                                            | at the touch the springs stay below their limit for endless life (0.95), and they keep 1 mm to the shortest length the maker allows                                                                                                                                          |
| Sun                              | `ASSEMBLY.md`, Safety                                                                                             | nothing                   | never in direct sun behind a window, or print the outer parts in ASA     | a black panel reaches 62 °C, and 68 °C with all lamps lit: above the 66 °C where PETG turns soft, the panel then loses its shape under its screws                                                                                                                            |

**Disc springs opposed is not worth it.** At 2 Nm one opposed spring carries the whole 1250 N and is flat at 1255 N, so no travel is left. Real travel, also with an oiled thread, needs 1.2 Nm: 750 N, 40 % of the clamping of today, and 400 N after a year. The same way round at 2 Nm keeps more.

**Sun and material.** Calculated with 500 W/m² on the panel. With all lamps lit, a black panel stays below 55 °C only up to about 320 W/m². PETG stays the right choice for a desk in the shade. For a place in the sun: housing, panels and top in ASA (heat deflection 92 °C at 1.8 MPa, quoted from the maker by planet3dp.com, the data sheet itself was not opened), or in white PETG (45 °C). The strength of the lever was not calculated for ASA.

The axle nut stays as it is: 30° past tight is right at the limit of the spacers, 90° is three times above it. The advice in ASSEMBLY.md is correct and matters.

## Table, worst first

Margin = limit / load. Below 1 means the last column happens. "For ever" compares with half of the strength, above which PETG keeps creeping.

| Part                                        | Load                                            | Value           | Limit | Margin | What happens                                        |
| ------------------------------------------- | ----------------------------------------------- | --------------- | ----- | ------ | --------------------------------------------------- |
| Gap, pocket 2.0 mm                          | worst stack                                     | 0.50 mm         | -0.10 | -0.20  | touches                                             |
| Grip joint, a year old, not tightened again | 100 N                                           | 100 N           | 32    | 0.32   | gapes                                               |
| Collars of the spacers                      | axle nut 90°, 1784 N                            | 29.6 MPa        | 9.5   | 0.32   | creeps                                              |
| M3 insert, tightening with 0.5 Nm           | at once, thin walls                             | 833 N           | 408   | 0.49   | pulls out                                           |
| M3 insert, tightened with 0.5 Nm            | for ever, solid walls                           | 833 N           | 408   | 0.49   | works loose                                         |
| Desk, three modules, smooth table           | 12 N, friction 0.27                             | 12.0 N          | 7.9   | 0.66   | slides                                              |
| Stem under the grip screw                   | 3 Nm, for ever                                  | 13.1 MPa        | 9.5   | 0.73   | creeps                                              |
| Disc springs opposed, 2 Nm                  | oiled thread, friction 0.15                     | 1.00 of flat    | 0.75  | 0.75   | no travel left, 0.75 is the usual limit of DIN 2093 |
| Field at the chip, pocket 2.5 mm            | farthest gap, worst stack                       | 30.0 mT         | 22.6  | 0.75   | too weak                                            |
| Disc springs the same way round, 3 Nm       | oiled thread, friction 0.15                     | 0.94 of flat    | 0.75  | 0.80   | no travel left, 0.75 is the usual limit of DIN 2093 |
| Gap, pocket 2.5 mm                          | worst stack                                     | 0.50 mm         | 0.40  | 0.80   | too near                                            |
| Grip joint, new                             | 100 N                                           | 100 N           | 81    | 0.81   | gapes                                               |
| Desk, lever and control module              | 12 N, friction 0.5                              | 12.0 N          | 10.3  | 0.86   | slides                                              |
| Black panel in the sun, all lamps lit       | 500 W/m², 25 K inside                           | 68.3 °C         | 62.0  | 0.91   | sags, glass transition 66 °C                        |
| Detent spring, endless life                 | S10, adjuster in by 1.45 mm                     | 1.05 of Goodman | 1.00  | 0.96   | breaks                                              |
| Collars of the spacers                      | axle nut 30° past tight, 595 N                  | 9.9 MPa         | 9.5   | 0.96   | creeps                                              |
| M3 insert, tightening with 0.5 Nm           | at once, solid walls                            | 833 N           | 817   | 0.98   | pulls out                                           |
| M3 insert, tightening with 0.25 Nm          | at once, thin walls                             | 417 N           | 408   | 0.98   | pulls out                                           |
| M3 insert, tightened with 0.25 Nm           | for ever, solid walls                           | 417 N           | 408   | 0.98   | works loose                                         |
| Field at the chip, pocket 2.0 mm            | farthest gap, worst stack                       | 30.0 mT         | 29.7  | 0.99   | too weak                                            |
| Black panel in the sun behind a window      | 500 W/m², room 26 °C                            | 62.5 °C         | 62.0  | 0.99   | sags, heat deflection at 1.8 MPa                    |
| Magnet beside the chip, likely stack        |                                                 | 0.25 mm         | 0.25  | 1.01   | angle error                                         |
| Disc springs opposed, 1.2 Nm                | oiled thread, friction 0.15                     | 0.74 of flat    | 0.75  | 1.01   | no travel left, 0.75 is the usual limit of DIN 2093 |
| Detent spring, endless life                 | S10, adjuster in by 0.5 mm                      | 0.98 of Goodman | 1.00  | 1.02   | breaks                                              |
| Ridge of S1 before EB                       | roller 22 N                                     | 67.2 MPa        | 69.3  | 1.03   | flattens, radius 1.06 mm                            |
| Detent spring, shortest length              | S10, adjuster at its stop                       | 11.3 mm         | 11.7  | 1.03   | below the length the maker allows                   |
| Detent spring, endless life                 | S10, adjuster in by 0 mm                        | 0.95 of Goodman | 1.00  | 1.05   | breaks                                              |
| Inside, all lamps on, warm room             | 30 °C and 25 K                                  | 55.0 °C         | 62.0  | 1.13   | sags, the 25 K of DESIGN.md                         |
| Gap magnet to chip, likely stack            | 0.95 mm less 0.38                               | 0.50 mm         | 0.57  | 1.13   | too near, AS5600: 0.5 to 3 mm                       |
| Field at the chip, pocket 2.5 mm            | farthest gap, likely stack                      | 30.0 mT         | 34.2  | 1.14   | too weak                                            |
| M3 insert, tightening with 0.2 Nm           | at once, thin walls                             | 333 N           | 408   | 1.23   | pulls out                                           |
| M3 insert, tightened with 0.2 Nm            | for ever, solid walls                           | 333 N           | 408   | 1.23   | works loose                                         |
| Desk, three modules                         | 12 N, friction 0.5                              | 12.0 N          | 14.7  | 1.23   | slides                                              |
| Rotor at the stem socket, between layers    | 100 N sideways                                  | 11.6 MPa        | 14.2  | 1.23   | splits                                              |
| Disc springs the same way round, 2 Nm       | oiled thread, friction 0.15                     | 0.61 of flat    | 0.75  | 1.24   | no travel left, 0.75 is the usual limit of DIN 2093 |
| White panel in the sun, all lamps lit       | 500 W/m², 25 K inside                           | 45.2 °C         | 62.0  | 1.37   | sags                                                |
| Desk, three modules                         | 12 N, feet 98 mm in front of the middle of mass | 12.0 N          | 16.5  | 1.37   | tips                                                |
| Rotor at the stem socket, along layers      | 100 N sideways                                  | 21.8 MPa        | 30.0  | 1.38   | tears                                               |
| Field at the chip, pocket 2.0 mm            | nearest gap, worst stack                        | 64.6 mT         | 90.0  | 1.39   | too strong                                          |
| Field at the chip, pocket 2.5 mm            | nearest gap, worst stack                        | 63.1 mT         | 90.0  | 1.43   | too strong                                          |
| Field at the chip, pocket 2.0 mm            | farthest gap, likely stack                      | 30.0 mT         | 43.9  | 1.46   | too weak                                            |
| Rotor, lever thrown into the stop           | 223 N at the grip                               | 20.3 MPa        | 30.0  | 1.48   | tears                                               |
| Upper key of the stem                       | 100 N at the end of the T                       | 11.5 MPa        | 18.0  | 1.57   | shears                                              |
| Cam of S10                                  | roller 44 N                                     | 43.7 MPa        | 69.3  | 1.59   | flattens, radius 26.71 mm                           |
| Stem and grip in the sun                    | the same                                        | 38.6 °C         | 62.0  | 1.61   | sags                                                |
| M3 insert, tightening with 0.25 Nm          | at once, solid walls                            | 417 N           | 817   | 1.96   | pulls out                                           |
| the same, 100 % infill, between layers      | 100 N sideways                                  | 7.2 MPa         | 14.2  | 1.98   | splits                                              |
| the same, 100 % infill, along layers        | 100 N sideways                                  | 14.7 MPa        | 30.0  | 2.04   | tears                                               |
| Gap, pocket 2.5 mm deep                     | 1.45 mm less 0.38                               | 0.50 mm         | 1.07  | 2.13   | too near                                            |
| M3 insert, tightening with 0.2 Nm           | at once, solid walls                            | 333 N           | 817   | 2.45   | pulls out                                           |
| Screw M8, alone                             | 100 N                                           | 259 MPa         | 640   | 2.47   | bends                                               |
| Floor inserts of the frame                  | 100 N                                           | 155 N           | 408   | 2.64   | pulls out                                           |
| Floor under a countersunk M3                | 100 N                                           | 3.20 MPa        | 8.55  | 2.67   | pulls through                                       |
| Detent arm, two springs                     | for ever                                        | 5.4 MPa         | 15.0  | 2.77   | creeps                                              |
| Rotor, along layers                         | 100 N against the stop                          | 9.1 MPa         | 30.0  | 3.30   | tears                                               |
| Rotor, between layers                       | 100 N against the stop                          | 2.27 MPa        | 14.25 | 6.29   | splits                                              |
| Frame, along layers                         | 100 N against the stop                          | 4.52 MPa        | 30.00 | 6.64   | tears                                               |
| Frame, between layers                       | 100 N against the stop                          | 1.56 MPa        | 14.25 | 9.11   | splits                                              |
| End stop, only half of the faces touch      | 100 N                                           | 3.12 MPa        | 30.00 | 9.63   | dents                                               |
| T grip, along layers                        | 100 N at one end                                | 2.48 MPa        | 30.00 | 12.09  | tears                                               |
| T grip, between layers                      | 100 N at one end                                | 0.92 MPa        | 14.25 | 15.49  | splits                                              |
| Bore of the rotor on the axle               | 100 N                                           | 1.59 MPa        | 30.00 | 18.88  | dents                                               |
| Cam                                         | stuck roller, 100 000 passes                    | 0.0059 mm       | 0.15  | 25.62  | wears, print error the segments were made for       |
| Seat of one 608 bearing                     | 100 N                                           | 0.83 MPa        | 30.00 | 36.35  | dents                                               |

![Margins below 5](margins.svg)

How to read some rows:

- **Grip joint gapes:** the plastic joint opens by a hair and the grip moves a little. The M8 screw holds on, margin 2.5. With the joint loose, the stem can tilt in its socket (16.4 on 15.9 mm) by about 1.3°, that is 1.5 mm at the grip. Tighten it again after a week as ASSEMBLY.md says, then every few months.
- **Ridge of S1:** 67 MPa of 69 with the adjuster fully in. If the plastic is softer than its data sheet, the ridge settles a little and the step into the emergency brake gets softer, it does not vanish.
- **Spring, endless life:** a margin of 1 is for a million full strokes and more. No document gives a number of cycles. Assumed here: 100 000 passes, 1000 hours of driving with 100 moves an hour.
- **Magnet beside the chip:** more than 0.25 mm makes the angle a little uneven, the lever still works after calibration.

## Pictures

|                                              |                                               |
| -------------------------------------------- | --------------------------------------------- |
| ![Rotor pushed sideways](fem-rotor-side.png) | ![Rotor against the stop](fem-rotor-pull.png) |
| ![Frame](fem-frame-stop.png)                 | ![Detent arm](fem-detent-arm.png)             |

![Force in the grip screw over a year](preload.svg)

![Push at the grip over the travel](detent-force.svg)

The detent force comes from the exact cams in the STEP files. It agrees with DESIGN.md: 2.6 N to leave zero on S1 (document 2.5), 3.8 N for the strongest detent of S10 with the adjuster at the cup. S10 springs back with 0.64 N, 0.55 N with 0.15 mm of print error. The weight of the lever needs 0.59 N of friction at 40° (document about 0.6). No document was proved wrong.

## How sure is it

|                      |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| -------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| From the maker       | Bambu PETG HF, Technical Data Sheet V1.0: strength 34 ± 4 MPa along and 23 ± 4 MPa between layers, stiffness 1810 and 1540 MPa, 62 °C heat deflection at 1.8 MPa, glass transition 66 °C. It is the filament of the slicer profile in `cad/slice.py`; BOM.md only says PETG. Spring RS PRO 821-368: 1.67 N/mm, 14.3 N at 11.3 mm. AS5600 data sheet v1-06: gap 0.5 to 3 mm, axis within 0.25 mm, 30 to 90 mT perpendicular to the die on a circle of 1 mm radius, die 0.459 ± 0.1 mm below the top |
| From tests of others | Creep of printed PETG: 5 % of the elastic strain after 5 h and 10 % after 20 h at half of the strength ([Polymers 2025, 17, 2075](https://www.mdpi.com/2073-4360/17/15/2075)). Ruthex M3 insert: 181 kg out of solid PLA ([CNC Kitchen](https://www.cnckitchen.com/blog/threaded-inserts-for-3d-prints-cheap-vs-expensive))                                                                                                                                                                        |
| Calculated           | stresses, forces, tolerance stacks, temperatures                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| Assumed              | a quarter less strength between layers than in the data sheet; stiffness of the 25 % grid 0.2 of the solid; the creep curve carried on from 20 h to a year; insert strength in PETG; 500 W/m² of sun; remanence of the magnet 1.19 T; friction of threads 0.2, oiled 0.15; print errors of 0.1 to 0.2 mm per seat; hand of 0.5 kg at 1 m/s; Poisson 0.38; fatigue and strength of the spring wire                                                                                                  |

The finite element model (`fem.py`) reads the STEP print files and gives the six walls full stiffness and the inside that of the grid. The share of solid plastic it finds in the rotor, 34 %, fits the sliced weight (57 g at 25 % infill against 117 g solid, 31 %). Three mesh sizes per part: the largest tension in the walls differs by less than 10 % between the two finest. The stem as a cantilever agrees with the beam formula to 1 %. Not in the model: contact that opens, creep, and the difference between the directions of the layers in stiffness.

## Test pieces that settle the uncertain numbers

1. **Creep of the grip joint.** Stem, rotor and grip, tightened as in ASSEMBLY.md, with a mark on the screw head. After 1, 7 and 30 days turn it back to the mark's torque and note the angle. This tells whether the curve in `preload.svg` is right.
2. **Rotor sideways.** One rotor with stem and screw, axle in a vice, a luggage scale at the grip: 60 N, then up to breaking. Expected first crack at the slot of the key at the mouth of the socket, above 120 N.
3. **Ridge of S1.** One segment, 1000 passes by hand. Measure the height of the ridge before and after with a caliper over the screw hole.
4. **M3 insert.** `test-t3` first a screw tightened until the insert moves, then others at 0.2 Nm for a week and the torque to loosen them.
5. **Gap of the sensor.** A strip of 0.5 mm card between magnet and chip must pass with the lever pushed to both sides. The register AGC of the chip shows whether the field is in range.

## Run it

```sh
alias py='uv run --no-project --python 3.12 --with-requirements requirements.txt python'
py calc.py          # table and SVG
py calc.py --check  # self-check only
py ridge.py         # the ridge of S1 from its parameters
py fem.py           # about a minute, writes fem.json and the PNG files
```

## Open, for the owner

- Which PETG will be used? Another brand needs its own numbers at the top of `calc.py` and `fem.py`.
- How many hours should a lever last?
