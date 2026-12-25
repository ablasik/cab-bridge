# Modelling steps: magnet cap and ridge of S1

> Written for the desk with printed detents. Its levers have motors now, and the parts of the detents are gone from the model.

For the owner, in the open model. Nothing here is drawn yet: the `.sc` files were only read. The numbers are calculated, not measured. Why: [README.md](README.md), the ridge: [ridge.py](ridge.py).

The two changes do not depend on each other. Each is made in the part file; the desk links it.

## 1. Magnet cap: the magnet sinks in flush

| File                       | Where                                             | Old                                   | New                                         |
| -------------------------- | ------------------------------------------------- | ------------------------------------- | ------------------------------------------- |
| `part-files/magnet-cap.sc` | parameter `magnet_in`                             | 2 mm                                  | 2.5 mm                                      |
| the same                   | comment of `magnet_in`                            | "..., the magnet stands 0.5 mm proud" | "..., the magnet is flush"                  |
| `dragonbridge-desk.sc`     | feature `Magnet 6x2.5 diametric`, x of its base   | 27.8                                  | 27.3                                        |
| `dragonbridge-desk.sc`     | parameter `magnet_in` and its comment             | 2 mm                                  | 2.5 mm, only so that it does not contradict |
| `print/test-coupons.sc`    | feature `Magnet pocket` (T3), height, base z −0.2 | 2.2                                   | 2.7                                         |

- **The magnet does not follow by itself.** It is a body of the desk with plain numbers. Without the third row it stays 0.5 mm proud, with a gap behind it.
- In the cap only the hole `Magnet pocket` uses `magnet_in`. The length `cap_w` (10 mm), the pocket of the bolt head (4.8 mm) and the thread of the set screw are plain or have their own parameters and stay. In the desk no feature uses `magnet_in`: it is a leftover from before the parts had their own files.
- `docs.py` and the CAD scripts have no number of the pocket.

Steps: change the cap and save, "Update links" in the desk, move the magnet, then the test piece.

Measure:

- Cap: pocket Ø 6.15 × 2.5 mm, floor to the bolt head pocket 10 − 4.8 − 2.5 = 2.7 mm, volume 3701.4 → about 3686.5 mm³, outside still 10 × 24 × 24 mm.
- Desk, left lever: outer face of the cap and of the magnet both at x 30.7 mm. Gap from the magnet to `IC AS5600` 0.95 → **1.45 mm**. The same on the right lever, it is a copy.
- Overlap of magnet and cap: none.
- T3: pocket 2.5 mm deep. The nearest cut above it starts at 3 mm and lies beside it.

## 2. Segment S1: a rounder ridge

There is no parameter for the radius. It follows from the half width and the height of the ridge, so nothing in the sketch `S1 cam` has to be drawn.

| File                       | Parameter    | Old     | New       |
| -------------------------- | ------------ | ------- | --------- |
| `part-files/segment-s1.sc` | `ridge_w`    | 2 deg   | **3 deg** |
| the same                   | `s1_foot`    | 2.4 deg | **3 deg** |
| the same                   | `s1_ridge_h` | 0.7 mm  | stays     |

| ridge_w | s1_ridge_h | s1_foot | Radius mm | Pressure MPa, at most 69 | Sharpest corner | Into EB N | Out of EB N | Climb starts | Crest passed |
| ------- | ---------- | ------- | --------- | ------------------------ | --------------- | --------- | ----------- | ------------ | ------------ |
| 2       | 0.7        | 2.4     | 0.57      | 88                       | 7°              | 2.29      | 3.77        | 29.1°        | 33.0°        |
| 3       | 0.7        | 2.4     | 1.06      | 68                       | 25°             | 2.15      | 3.79        | 28.9°        | 32.9°        |
| 3       | 0.7        | 3       | 1.06      | 68                       | 3°              | 2.15      | 3.79        | 28.9°        | 32.9°        |

- `s1_foot` has to go along: with 2.4 the far side of the ridge gets a sharp inner corner of 25°. At 3 it still ends inside the notch, as its comment asks: the notch begins at 36.4°, the foot is at 37°.
- Only the sketch `S1 cam` uses these parameters. The desk has parameters with the same names that no feature uses: set them to the same values, so that they do not contradict.
- `other-levers.sc` has a `ridge_w` of its own for S8. It does not follow and is not part of this change.
- The marks of plate N1 stay: its `s1_ridge` (−32.6°) is a parameter of the plate, still on the rise of the ridge, which now begins at 31° instead of 32°. The firmware settings stay too: full service at 27.8° still comes before the climb at 28.9°.

Steps: change both parameters together, save, "Update links" in the desk.

Measure:

- Sketch `S1 cam`: solved, radius of the arc over the crest (`a3`) 0.573 → **1.056 mm**, crest at 30.7 mm from the axis.
- Volume of the segment 6664.1 → about 6666 mm³, one solid. `S1 Rims` still rounds both rims (`edge_r` 0.2 mm).
- List of edges: no concave edge sharper than before.
- Both levers over ±40° with `overlaps.py all`: nothing new.

## Afterwards

In `hardware/platform/cad/`, in the order of its README: `solidcraft.py` (`bodies.json`), `overlaps.py all`, `service.py`, then the print files:

```sh
python3 print_step.py raw
python3 print_step.py export
uv run --no-project --with trimesh --with numpy --with scipy --with networkx python print_step.py check
python3 print_step.py table
```

All parts, because `table` reads the results of all. The shape changes only in `magnet-cap-x2`, `segment-s1` and `test-t3-nuts-and-inserts`. Then `shots.py`, `drawings.py` (`drawings/dragonbridge-desk.pdf`), `publish.py` (`dragonbridge-desk-public.sc`) and `../docs.py`.

By hand:

- `DESIGN.md`, Levers: "2.4 N over its ridge" → 2.2 N.
- Here: `calc.py` reads the new `segment-s1.step`; the row "Ridge of S1" must then be above 1. `ridge.py` compares with the ridge of today, put the new values into its `check()`.
