# Modelling steps for the missing levers

> Written for the desk with printed detents. Its levers have motors now, and the parts of the detents are gone from the model.

For the owner, who watches every step. Nothing here was drawn: no model was opened or changed. Names are the real ones from `hardware/platform/part-files/*.sc`
(read from `document.json`, read-only) and `hardware/platform/cad/README.md`. **GUESS** marks a value the owner should decide before drawing; the numbers of
the cams come from [detent.py](detent.py) and are checked there, the angles are guesses everywhere (see [README.md](README.md)).

## Rules for every step

- One part, one file, with its own timeline; the desk only links it. New files go to `hardware/platform/part-files/`, then "Update links" in the desk.
- Look for the ready-made command first (`find_commands`): `solid.hole` for screws, `solid.pattern.circular` for notch copies, `solid.emboss` for raised letters, `solid.fillet`. Check every step with a number (`measure`, `inspect.*`) before the next.
- Fillet every inner (concave) corner. Rims of the segments are filleted by the existing feature `<S> Rims` (`edge_r` = 0.2 mm). After the cam cut list the edges of the body (`body_topology`): every concave edge not on the list below gets a fillet, none stays sharp.
- Angle convention of the segment files: point at angle a, radius r is `x = axis_y - r*sin(a)`, `y = -r*cos(a)` (sketch plane YZ at `seat_x`, `axis_y = -16 mm`). Positive angle = towards the driver. A **panel** uses the opposite sign: N7 has `s10_fs = 40 deg` where the segment has `s10_fs_a = -41 deg`, and `s10_eb = -38 deg` against `s10_eb_a = 38 deg`. So plate angle = minus segment angle.
- Parameters that `segment-s10.sc` has and the copies keep: `axis_y -16`, `seat_x -2`, `seg_t 8`, `top_z -9.1`, `screw_y 12`, `screw_z -16.5`, `head_d 6.5`, `head_depth 3.2`, `end_a 78 deg`, `edge_r 0.2`, `no_h 5.5`, `no_depth 0.6`. It does **not** have `notch_r`, `disc_r`, `n_deep` and `n_std` (they are in `other-levers.sc` and `segment-s1.sc`): S12 and S13 create `notch_r 5.5 mm`, `n_std 34.9 mm` and, for S13, `disc_r 30 mm` first (`n_deep` is not used).
- Timeline: new features land at the end, after `Flat top` and `Rims`. Notches must come before them, so that `Rims` rounds their edges as in S3 (`S3 Blank`, `S3 notch`, `S3 notch pattern`, `S3 Flat top`, `S3 Rims`): roll the timeline back to just before `<S> Flat top`, add the feature, roll forward.
- Bounding box to expect after `Flat top`: x 8 mm; `S10`'s own is 8 x 56.8 x 21.7, a disc R30 gives about 8 x 57.2 x 20.9 (`2*sqrt(30^2 - 9.1^2)`, `30 - 9.1`). Measure the copy's blank before the cam, then the copy against these numbers.
- Inner corners: no concave corner of a cam stays sharp. In a sketch a concave corner is a valley between two arcs; fillet it with R4 (under the 5 mm of the roller, so the roller still bridges it) with `sketch.fillet` (**GUESS**: R4; the effect on the force is not in `detent.py`, which models the kinks; the roller radius 5 mm is larger than the fillet, so the contact point hardly moves).
- The segment's own number (S11, S12, S13) is engraved by `<S> Number` / `<S> Number engraving` (`no_depth 0.6`): redraw the digits, same size `no_h 5.5`.

## S11: Dragon train brake (new file `segment-s11.sc`, grip G2 ball, two springs)

Positions away to the driver: fill, decrease, maintain, increase, emergency. Maintain and emergency hold, the others spring back (**GUESS**, copied from the Traxx).

1. **Copy** `segment-s10.sc` to `segment-s11.sc` (same structure: `S10 Blank`, `S10 cam`, `S10 cam cut`, `S10 Flat top`, `S10 Rims`, `S10 Screws`, `S10 Screw holes`, `S10 Number`, `S10 Number engraving`). Rename every `S10` to `S11`, the body to `Segment S11 Dragon train brake`, delete the parameters `s10_*`. Measure: `Blank` radius 31.5, thickness `seg_t` = 8 (`measure` on the body: bounding box x 8, y and z 63 before the cam cut).
2. **Parameters** (names follow S2 in `other-levers.sc`; S11 is S2 without its first rest): `s11_start_a -46 deg`, `s11_start_r 30.5 mm` (**GUESS**: S2 has 30, the ramp starts 0.5 higher), `s11_knee1_a -12 deg`, `s11_knee1_r 28 mm`, `s11_zero_a 0 deg`, `s11_zero_r 26.2 mm`, `s11_knee2_a 12 deg`, `s11_knee2_r 28 mm`, `s11_ridge2_a 33 deg`, `s11_ridge2_r 30.5 mm`, `s11_full_a 40 deg`, `s11_full_r 28.8 mm`, `s11_end_a 46 deg`, `s11_end_r 30 mm`. Measure: `end_a` 78 deg unchanged.
3. **Sketch `S11 cam`**: it is a chain of 3-point arcs, each through two named points and the point between them (mean angle, mean radius); the first arc goes from `-end_a` to the start point at the start radius, the last from the end point to `+end_a`. Take the sketch of `S2 cam` in `other-levers.sc` as the pattern and keep the point formulas `x = axis_y - r*sin(a)`, `y = -r*cos(a)`. Move or delete points: `s2_free` and `s2_ridge1` (and their middle points) are **removed**, the arc `start -> knee1` takes their place with its own middle point (mean of -46 and -12 = -29 deg, mean of 30.5 and 28 = 29.25 mm). Points that must come out (sketch `pos`, y z): start (5.940, -21.187), knee1 (-10.178, -27.388), zero (-16.000, -26.200), knee2 (-21.822, -27.388), ridge2 (-32.611, -25.579), full (-34.512, -22.062), end (-37.580, -20.840). Measure: `sketch.solve` dof 0, point `zero` at distance 26.2 from the axis (-16, 0).
4. **`S11 cam cut`**: extrude intersect, distance `seg_t`. Measure: the roller path: radius of the surface at -29 deg is within 0.2 of 29.25 mm; the body is one solid.
5. **`S11 Flat top`, `S11 Rims`, screws, number**: unchanged formulas. Measure: `inspect.holes` shows two holes 3.4 mm through with a 6.5 counterbore at `axis_y -/+ 12`, y -16.5; no sharp concave edge left (`body_topology`); the concave corners of the cam are at `zero` (0 deg, valley between the two knees) and at `full` (40 deg, valley between ridge2 and end): fillet both with R4 (**GUESS**, see the rules); the kinks at the ridges are convex and stay as drawn. Bounding box after `Flat top`: x 8 and y z close to `S10`'s 8 x 56.8 x 21.7 (S10's highest point is 30.8, S11's 30.5): within 1 mm.
6. **Desk**: link `segment-s11.sc` onto the lever in place of `S10`'s place on a new rotor and detent arm pair; two springs (as S10 and S2). Measure with `joint.sweep` over -40 to +40 deg: no interference with the detent arm; `inspect.sweep_clearance` at least 0.5 mm.

Expected force numbers (calculated, `detent.py`): maintain 1.5 N to leave (worst 2.7), emergency 3.4 (worst 6.2); spring compressed at most 6.9 of 8.6 mm.

## S12: EN57 brake valve (new file `segment-s12.sc`, grip G2 ball, one spring)

Eight positions, release EP at -40 deg springs back to drive EP (the game says so, Steam guide 3157249257); the other seven hold. **GUESS**: whether brake EP should spring back too (not documented).

1. **Copy** `segment-s10.sc` to `segment-s12.sc` and rename to `S12`, body `Segment S12 EN57 brake valve`. Delete the parameters `s10_*`. Measure: body bounding box 8 x 63 x 63.
2. **Parameters** (first create `notch_r 5.5 mm` and `n_std 34.9 mm`): `s12_n 7`, `s12_first 40 deg`, `s12_step 80 deg / 7` (= 11.4286 deg), `s12_top_r 31 mm` (**GUESS**: 30.6 to 31.4 work in `detent.py`, 31.0 is 7.7 mm spring compression of 8.6, 31.2 would be 8.05), `s12_ramp_a -46 deg`, `s12_edge_a -33 deg`, `s12_edge_r 30 mm` (= `disc_r`). Measure: `s12_step` = 11.4286.
3. **Sketch `S12 cam`**: arcs as in `S10 cam`: points (angle, radius) `-end_a` 31 (start at `-78`), `s12_ramp_a` 31, `s12_edge_a` 30, `+end_a` 30; the last arc is the plain disc R30 from -33 to 78. Points (y z): (-78, 31) (14.323, -6.445), (-46, 31) (6.300, -21.534), (-33, 30) (0.339, -25.160), (78, 30) (-45.344, -6.237). Measure: `sketch.solve` dof 0. The corner at -33 deg (ramp meets the disc) is concave: fillet R4 (**GUESS**).
4. **`S12 cam cut`** (intersect, `seg_t`): as S10; `S12 Flat top` stays after it. Measure: radius at -40 deg (release EP place) is 30.5 to 31 mm, at 0 deg 30.000.
5. **Notches**: roll the timeline back to after `S12 cam cut` (before `S12 Flat top`), then `solid.cylinder` named `S12 notch`, axis x, base `seat_x - 1 mm`, `axis_y - n_std*sin(s12_first)`, `-n_std*cos(s12_first)`, radius `notch_r`, height `seg_t + 2 mm`, operation cut, as `S3 notch` in `other-levers.sc`; then `solid.pattern.circular` `S12 notch pattern`; roll forward (angle `(s12_n - 1)*s12_step`, count `s12_n`, axis x through `axis_y`, same as `S3 notch pattern`). Seven notches at 40, 28.571, 17.143, 5.714, -5.714, -17.143, -28.571 deg: centres (y z) (-38.433, -26.735), (-32.691, -30.650), (-26.287, -33.349), (-19.475, -34.727), (-12.525, -34.727), (-5.713, -33.349), (0.691, -30.650). Measure: the last notch centre is at 34.9 mm from the axis and at the angle -28.571 deg; no notch at -40 deg (point (3.284, -22.981) is solid); neighbouring centres 2 * 34.9 * sin(5.714 deg) = 6.950 mm apart; notch depth 30 - (34.9 - 5.5) = 0.6 mm (`measure`).
6. **Rims, screws, number**: as S11. Check `body_topology`: the notch floors are arcs of R5.5 (smooth); the edges between notch and disc are convex and are rounded by `S12 Rims` only if the notches come before it (step 5); the ramp corner has its R4.
7. **Desk**: link in place of S3 on the valve position. Measure: `joint.sweep` free over -40 to +40.

Calculated: force to leave a notch 2.4 to 2.6 N (worst 3.9), the lever returns from -40 and -36 deg when the roller turns freely (stall above friction 0.09 only).

## S13: EN57 master controller (new file `segment-s13.sc`, grip G3 T, one spring)

Seven notches 0, P, S, R, Bi, Bii, Biii from +30 deg (0) to -40 deg (Biii, at the hard stop): all hold (**GUESS**).

1. **Copy** `segment-s10.sc` to `segment-s13.sc`, rename to `S13`, body `Segment S13 EN57 master controller`. **First** delete the features `S13 cam cut` and `S13 cam` (they use the `s10_*` parameters), **then** delete `s10_*`. Create `notch_r 5.5 mm`, `n_std 34.9 mm`, `disc_r 30 mm`; set the radius of `S13 Blank` to `disc_r`, like `S3 Blank`. Measure: body is a plain disc R30, thickness 8.
2. **Parameters**: `s13_n 7`, `s13_first 30 deg`, `s13_step 70 deg / 6` (11.6667). Measure: `s13_first + (s13_n - 1) * (-s13_step)` = -40 deg.
3. **Notch and pattern**: as S12 step 5 with `s13_*` (before `S13 Flat top`). Centres (y z): 0 (-33.450, -30.224), P (-26.978, -33.129), S (-20.052, -34.664), R (-12.958, -34.767), Bi (-5.991, -33.434), Bii (0.564, -30.719), Biii (6.433, -26.735). Measure: the last centre is at -40.000 deg (that is the hard stop: calibration low/high are the stops; `chain.py` proves the game then gets 0 to 6); neighbours 2 * 34.9 * sin(5.833 deg) = 7.094 mm apart; notch depth 0.6 mm.
4. **Flat top, Rims, screws, number**: as S11. Measure: `inspect.holes`.
5. **Desk**: replace S3 or S1 at the drive position of the EN57 module (grip G3 T). Measure: `joint.sweep` -40 to +40 no interference.

Calculated: force to leave 2.5 to 2.7 N (worst 4.1 N).

## S4 with its new use: Dragon cruise control (no change to the segment)

Segment S4 in `other-levers.sc` (`S4 Blank` R30, `S4 zero notch`, parameters `s4_zero_a 40 deg`, `s4_zero_d 33.9 mm`) is used as built; only plate N9 and grip are new. **GUESS** (owner decides): grip G2 ball (the cab picture shows a ball-like knob), angles +40 OFF / +30 0 km/h / -40 Vmax.

1. **Check the existing segment, measure only**: notch centre at 33.9 mm from the axis at +40 deg (centre (-37.790, -25.969) from `axis_y - 33.9*sin(40)` and `-33.9*cos(40)`); notch depth 30 - (33.9 - 5.5) = 1.6 mm; the edge of the notch on the disc at 33.03 deg (point (-32.351, -25.152)). Number engraved `S4` stays.
2. **Marks the plate needs**: 0 km/h at +30 deg (point on the disc (-31.000, -25.981)), Vmax at -40 deg (3.284, -22.981); OFF notch at +40.
3. **Software**: `offBelow` is in the app (axis 2 of `dragon2-desk.json`). On the controller's page set the type of the lever to "Driving, with a neutral position" **first** (changing it clears the range), then store OFF, the 0 km/h place as neutral and Vmax. Up to and including the 8192 the firmware reports at neutral the app sends OFF; the drive-lever rule applies (nothing but OFF after a connect or a lost link, until the lever was at OFF once).

## S2 with its new use: Dragon local brake (no change to the segment)

`S2` as built, two springs. New: plate N11 shared by Dragon, Traxx and Elf (own legends), grip G1 cone (**GUESS**, the cab picture shows a short stick in a rubber boot with a cylindrical knob). Measure only: the five rests at -40, -20 (spring back), 0, 20 (spring back), 40 deg; `s2_zero_r 26.2` at 0 deg means the point (-16.000, -26.200).

## Plates N9 to N13 (new files `panel-n9.sc` to `panel-n13.sc`)

Each is a copy of `panel-n7.sc` (features `N7 Panel plate`, `N7 Panel rim`, `N7 Panel screws`, `N7 Panel screw hole(s)`, `N7 Slot`, `N7 Slot cut`, `N7 Guide lp_seat(+cut)`, `N7 Slot edge`, `N7 Lug outline`, `N7 Lugs right`, `N7 Lug roots right`, `N7 Lug screws`, `N7 Lug screw holes right`, `N7 Lugs left`, `N7 Lug inner roots`, the legend features and the two last chamfer and fillet). Slot, lugs, screws, fillets stay (all lever plates are the same part, `lp_*` parameters). Per plate:

1. Copy `panel-n7.sc`, rename `N7` to `N9`..`N13`, body `Panel N9 Dragon cruise control` and so on. Measure: plate 99.8 x 119.6 x 4 mm (`lp_panel_w` x `lp_panel_l` x `lp_panel_t`), slot 29.4 x 100.4 with corner radius 8.2 (`lp_slot_r`, no sharp inner corner), lug roots R2.5 (`lp_lug_r`) and inner roots R1.5, slot edge 0.4, guide seat root 0.6, unchanged.
2. Replace the parameters `s10_fs`, `s10_rp`, `s10_rel`, `s10_0`, `s10_br`, `s10_eb` by the plate's own angles (plate angle = -segment angle), same names pattern `n9_*` ... Marks: `lp_mark_x`, width `lp_mark_w` 4.5, height `lp_mark_h` 0.8, label from `lp_label_x`.
3. Redraw the sketches `N<k> Legend N<k> white sketch` and `... red sketch` (red only for emergency), pockets `bp_ink_t + 0.1 mm` (0.6 mm ink), then `solid.emboss` or extrude as in N7; join into `Panel N<k> legend white` (combine) and red. Measure: legend bodies lie 0.6 mm in the plate, none above `bp_top` 34 mm.
4. **Texts** (**GUESS** wherever it says so; legends of the game in English, plate in the same language as N7):
    - N9 cruise control, from away: `VMAX`, ticks every 20 km/h from 120 to 0 (**GUESS**: km/h scale), `VMIN` at the 0 km/h mark, `OFF` at the driver end.
    - N10 Dragon train brake, from away: fill (symbol), `-`, `0` (maintain), `+`, `EB` (red).
    - N11 local brake, from away: `RELEASE`, `-`, `0`, `+`, `FULL`; Elf variant `LUZOWANIE`, `-`, `x`, `+`, symbol, `HAMOWANIE` (own file or one with two legends: **GUESS**).
    - N12 EN57 master controller, from the driver: `0`, `P`, `S`, `R`, `Bi`, `Bii`, `Biii` (Steam guide).
    - N13 EN57 brake valve, from away: `REL EP`, `DRIVE EP`, `DRIVE`, `BRAKE EP`, `DRIVE PN`, `HOLD PN`, `BRAKE PN`, `EB` (red).
5. Measure per plate: `inspect.thickness` of the legend ribs at least 0.4 mm, `inspect.interference` plate vs lever (the lever sweeps freely in the slot at -40 to +40 deg), marks: centre `y = axis_y + bp_top * tan(angle)` (plate angle, `bp_top` 34 mm, `axis_y` -16 mm), x from `-(lp_mark_x + lp_mark_w)` to `-lp_mark_x`, height `lp_mark_h` 0.8; the red EB mark is 5.4 mm high; labels start at `lp_label_x`. Measure: mark centre y for 40 deg is `-16 + 34*tan(40 deg)` = 12.53 mm, for -40 deg -44.53 mm; the first and last marks lie inside the slot ends (slot length 100.4 mm).

## Open decisions for the owner before drawing

1. All angles (travels of 80 deg, +/-40, the 30 deg for 0 km/h) are **guesses**, as in the README.
2. S11: `s11_start_r` 30.5; S12: `s12_top_r` 31.0 and whether brake EP springs back too; S13: that all positions hold.
3. Grips: G2 for the Dragon train brake and cruise control, G1 for the local brake, G3 T for the EN57 controller, G2 for the EN57 valve.
4. Whether the Elf plate gets its own file.
5. A fillet in the ramp of S12 changes the modelled force slightly: leave the arcs as simulated (recommended) or fillet 5 mm and run `detent.py` again.
