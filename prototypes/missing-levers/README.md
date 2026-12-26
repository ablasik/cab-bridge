# Missing levers: Dragon train brake, local brake, Dragon cruise control, EN57

Preparation for modelling the levers that are not drawn yet. Nothing here changes a `*.sc` file. The facts are in the tables below, each with its
source; what no source gives is marked **GUESS**. "Away" is away from the driver; lever angle 0 is the middle, negative angles are away, positive
towards the driver (as in `segment-s1.sc`).

| File                                           | What                                                                                                         |
| ---------------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| [detent.py](detent.py)                         | detent geometry and force at the grip, calibrated on S1; `python3 -B detent.py`                              |
| [sketch.py](sketch.py), [sketches/](sketches/) | dimensioned SVG of every disc and of the grips; `python3 sketch.py`                                          |
| [MODELLING.md](MODELLING.md)                   | steps for SolidCraft for S11, S12, S13, S4, S2 and the plates N9 to N13, nothing drawn                       |
| [chain.py](chain.py)                           | notches through the real `lever.h` and `AxisMapping::output_value` (via `cargo test`); `python3 -B chain.py` |

## Summary

| Lever                  | Positions (away to the driver)                                         | Hold / spring back                                                                              | Segment                                                             | Grip    | New plate                                    |
| ---------------------- | ---------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- | ------------------------------------------------------------------- | ------- | -------------------------------------------- |
| Dragon train brake     | fill, decrease, maintain, increase, emergency                          | maintain and emergency hold; fill, decrease, increase spring back (GUESS for fill and decrease) | **S11, new** (S2 with a ramp instead of the first rest)             | G2 ball | N10                                          |
| Dragon local brake     | release, decrease, maintain, increase, full brake                      | release, maintain, full hold; decrease and increase spring back (GUESS, copied from the Traxx)  | **S2, as built**                                                    | G1 cone | N11 (shared with Traxx and Elf, own legends) |
| Dragon cruise control  | Vmax, Vmin, OFF (seen in the cab); 120 to 0 km/h between is GUESS      | stepless wedge, OFF holds (the stepless wedge is inferred)                                      | **S4, as built**                                                    | G2 ball | N9                                           |
| EN57 master controller | 6, 5, 4, 3, 2, 1, 0 = Biii, Bii, Bi, R, S, P, 0 (Steam guide)          | all hold (GUESS)                                                                                | **S13, new**: S3 with `s3_n = 7`, `s3_first = 30`, `s3_step = 70/6` | G3 T    | N12                                          |
| EN57 brake valve       | release EP, drive EP, drive, brake EP, drive PN, hold PN, brake PN, EB | release EP springs back to drive EP (the game, Steam guide), the other seven hold               | **S12, new**: S3, 7 notches 80/7 apart and a ramp                   | G2 ball | N13                                          |

Reuse: rotor, detent arm, guide, frame, housing, spring cup, magnet cap, stem H60 and the screws are unchanged. S2, S3 and S4 exist in
`other-levers.sc`. S11, S12 and S13 are copies of S2 and S3 with other parameters, one file each, so they are cheap to model. The new plates
(N9 to N13) are drawn like N7, only the legends differ.

## Method

`detent.py` does what DESIGN.md says: a segment is a cam of named points (lever angle, surface radius) joined by arcs, each through two points and their middle point (mean angle, mean radius) as in the part files, plus circular notches, the 623 roller has a
radius of 5 mm, the arm turns about a pivot 24 mm from the roller and the springs push 38 mm from the pivot (`detent-arm.sc`, `cad/bodies.json`).
The torque on the lever is the derivative of the spring energy by the lever angle; the force at the grip is that torque divided by the distance
of the grip from the axis (106.8 mm for G2, 103.6 mm for G3 T, from `cad/bodies.json`).

| Quantity                    | Value                                                     | Kind                                                                                                                   |
| --------------------------- | --------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| Spring RS PRO 821-368       | 1.67 N/mm, 20 mm free, 14.3 N at minimum length           | measured: [RS datasheet page](https://uk.rs-online.com/web/p/compression-springs/0821368)                              |
| Cams of S1, S2, S3, S4, S10 | the parameters of the part files                          | measured (read from the `*.sc` files, nothing changed)                                                                 |
| Spring preload              | 4.56 mm at roller distance 34.0 mm (spring 15.4 mm long)  | calculated: chosen so that S1 needs 2.5 N to leave zero, as DESIGN.md says                                             |
| Check                       | S1 over the ridge into EB: 1.9 N; strongest click 4.6 N   | calculated; DESIGN.md says 2.2 N, from the exact arcs, and 4.5 N (`python3 -B detent.py` asserts both, ±0.35 and ±0.2) |
| Lever weight                | about 0.05 N·m per radian of tilt                         | calculated from `cad/slice.json` and `cad/bodies.json` masses                                                          |
| Friction                    | friction pad 0.6 N at the grip; roller 0.05 (jammed: 0.3) | **assumed** (the pad: 0.6 N at the grip on S1, `ASSEMBLY.md`)                                                          |
| Print error                 | 0.15 mm of cam too high                                   | DESIGN.md (0.15 mm cam too high)                                                                                       |

The preload fits the model: `cad/bodies.json` draws the spring body 16.0 mm tall (the roller at 33.4 mm), the calibration gives 15.4 mm. The spring may be compressed by at most 8.6 mm
(20 mm minus the minimum length 11.4 mm); every segment here stays below 7.8 mm (`travel_ok`), S12 with its ramp and S10 are the highest.

Results of `python3 -B detent.py` (force to leave a position, hand on the grip, with the 0.6 N of the friction pad; ideal = no print error, no jam; worst = 0.15 mm error and a roller
that slides with 0.3; DESIGN.md: strongest click 4.5 N, S1 zero 2.5 N):

| Segment                    | Position                  | Ideal                   | Worst                   |
| -------------------------- | ------------------------- | ----------------------- | ----------------------- |
| S1 (check)                 | zero / EB                 | 3.1 / 2.0 N             | 4.4 / 3.5 N             |
| S10 (check)                | FS / RP / zero / EB       | 0.3 / 3.5 / 2.0 / 4.4 N | 2.5 / 6.6 / 3.7 / 7.6 N |
| S2, S11                    | maintain                  | 1.5 N                   | 2.7 N                   |
| S2, S11                    | release, full / emergency | 3.4 N                   | 6.2 N                   |
| S12 (7 notches and a ramp) | every notch               | 2.4 to 2.6 N            | 3.7 to 3.9 N            |
| S13 (7 notches)            | every position            | 2.5 to 2.7 N            | 3.8 to 4.1 N            |
| S4                         | OFF notch                 | 3.1 N                   | 4.2 N                   |
| S4                         | 0 km/h edge / the wedge   | 0.4 N / 0.3 N           | 1.8 N / 1.7 N           |

These come from `python3 -B detent.py`, which also asserts the three DESIGN.md figures (S1 zero 2.5 N fitted, S1 over the ridge 2.2 N, strongest click 4.5 N) and that every spring-back returns with a free roller.

Spring-back (S2, S11): from every spring-back position the lever returns all the way to maintain with a free roller (friction 0.05) and print
error. It stalls only when the roller friction passes **0.21 for S2, 0.11 for S11 and 0.09 for the S12 ramp** (a rolling 623 bearing is about 0.01 to 0.02 (assumed);
a roller that does not turn slides at 0.2 to 0.3, so as DESIGN.md says for S2: the roller must turn freely). S11 and the S12 ramp have a smaller reserve than S2; the pull near the rest is small in both (about 0.1 N at the grip), which is the neutral zone of the firmware (1.2°).

## Dragon 2 (ET25): train brake

- **Values:** `main_brake` 0 high flow, 1 decrease brake force, 2 maintain, 3 increase, 4 emergency: [SimRail wiki](https://wiki.simrail.eu/en/MQTT/Trains/Dragon2). The profile `profiles/dragon2-desk.json` uses the same five steps.
- **Name in the cab:** "Commande du frein indirect", in the middle of the desk next to the AFB lever and the drive/brake switch: [SimRail wiki FR](https://simrail-wiki.fr/fr/Trains/ET25). The pneumatic brake is Knorr-Bremse: [transportszynowy.pl](https://www.transportszynowy.pl/Kolej/e6acta-d).
- **Direction:** a guide says to release by holding the pneumatic brake switch forward, the most forward setting charges the pipe faster: [Steam guide](https://steamcommunity.com/sharedfiles/filedetails/?id=3038535766). So fill is away from the driver, as on the Traxx. The cold-start text says to hold the brake in "reduce braking force" until the force is 0 %: [SimRail wiki CZ](https://wiki.simrail.cz/Electric_locomotive_ET25).
- **Hold and spring back:** no source for the Dragon itself. The wiki says its drive and control are similar to the Traxx MS2 ([SimRail wiki FR](https://simrail-wiki.fr/fr/Trains/ET25)) and the Dragon fields are the Traxx service brake fields without "drive". On the Traxx the game shows fill, decrease and increase springing back and maintain and emergency holding: [handle picture](https://wiki.simrail.cz/subdom/wiki/images/8/88/Descriptions_of_Handles_for_TRAXX.png) on [the Traxx page](https://wiki.simrail.cz/Electric_locomotive_E186_Traxx), seen in the picture. **GUESS:** the Dragon copies that. Fill has no neighbour that holds (the Traxx has "drive" next to it), so it springs back through decrease to maintain.
- **Angles:** −40°, −20°, 0°, +20°, +40° (**GUESS**, as everywhere: no source gives a travel in degrees). Fill and emergency at the ends, the three middle ones on S11 as on S2.
- **Feel (calculated):** maintain needs 1.5 N to leave, the click into emergency 3.4 N (a ridge before the end rest, as S2 and S10), fill, decrease and increase pull back with about 0.1 N near the rest, more further out.
- **Grip:** G2 ball. The game cab picture ([ET25 wiki, numbered buttons](https://wiki.simrail.cz/subdom/wiki/images/8/8b/et25_tlacitka2.jpg)) shows the service brake (35) as a tall slim stem with a rounded oval black knob in a curved slot with about five marks, near G2 (seen in the picture, size not known).
- **Reuse:** all of the mechanism, S11 is S2 with the first rest replaced by one long ramp: points (−46, 30.5) (−12, 28) (0, 26.2) (12, 28) (33, 30.5) (40, 28.8) (46, 30), two springs. Disc: [sketches/s11-dragon-train-brake.svg](sketches/s11-dragon-train-brake.svg).
- **Plate N10:** from away: FILL (or the symbol), decrease, maintain, increase, EB (red). Legends on the desk of the game: fill, decrease, maintain, increase, emergency.

## Dragon 2 (ET25) and Traxx: local brake

- **Dragon values:** `local_brake` 0 released (stable position), 1 decrease, 2 maintain, 3 increase, 4 full braking: [SimRail wiki](https://wiki.simrail.eu/en/MQTT/Trains/Dragon2). The desk has a "Levier de frein direct" on the right: [SimRail wiki FR](https://simrail-wiki.fr/fr/Trains/ET25).
- **Traxx (seen in the game picture):** release holds at the end away from the driver, decrease and increase spring back to maintain, maintain holds, full brake holds at the other end: [handle picture](https://wiki.simrail.cz/subdom/wiki/images/8/88/Descriptions_of_Handles_for_TRAXX.png). The Traxx field text calls decrease "unstable": [SimRail wiki](https://wiki.simrail.eu/en/MQTT/Trains/Traxx). The MaSzyna code agrees ("less and more spring back to const"): [MaSzyna PR 1004](https://github.com/MaSzyna-EU07/maszyna/pull/1004), which cites the driver's manual and gives no angles.
- **Dragon: GUESS** that it is the same lever as the Traxx (same values, same desk family).
- **Elf:** LEVERS.md already says the two next to the middle spring back; that is the same pattern, so the Elf local brake is also S2.
- **Segment:** S2 as built (release and full brake rest at ±40°, maintain at 0°, ridges at ±33°). **Resolves "S2 or S5, to be checked": S5 is the eight-position Traxx drive, S2 is the local brake.**
- **Feel (calculated):** 3.4 N to leave release or full brake, 1.5 N to leave maintain, decrease and increase pull back. S2 has little reserve in the spring-back (about 0.1 N); a free roller is a must (see above).
- **Grip:** G1 cone. In the same cab picture ([wiki](https://wiki.simrail.cz/subdom/wiki/images/8/8b/et25_tlacitka2.jpg), number 8) the local brake is a short stick in a ribbed rubber boot with a black cylindrical flat-topped knob, the nearest of our grips is the cone (seen in the picture, size not known). Dragon and Traxx use different knobs, the segment is the same.
- **Plate N11:** release, decrease, maintain, increase, full brake. Dragon, Traxx and Elf use different legends (Elf: "Luzowanie", −, x, +, full brake symbol, "Hamowanie"), the segment is the same. Disc: [sketches/s2-local-brake.svg](sketches/s2-local-brake.svg).

## Dragon 2 (ET25): cruise control

- **Name in the cab:** "Commande de l'AFB (régulateur automatique de vitesse)": [SimRail wiki FR](https://simrail-wiki.fr/fr/Trains/ET25); "Cruise control handle" in [SimRail wiki CZ](https://wiki.simrail.cz/Electric_locomotive_ET25). A guide says to push the AFB/cruise control lever to the wanted speed and that the maximum AFB speed is seen on the display: [Steam guide](https://steamcommunity.com/sharedfiles/filedetails/?id=3038535766).
- **Value:** `speed_ctrl` −1 disabled, 0 to 120 (the wiki: "0–120 = 0%–100% given force"): [SimRail wiki](https://wiki.simrail.eu/en/MQTT/Trains/Dragon2). The Dragon's top speed is 120 km/h ([SimRail wiki CZ](https://wiki.simrail.cz/Electric_locomotive_ET25)), so km/h is a **guess**, only the percentage is stated. It is continuous: a stepless lever. No source states springs.
- **Different from the Traxx:** the Traxx cruise control has steps (disabled, decrease, maintain, increase, Vmax); the Dragon field is a number.
- **Segment:** S4 as built (smooth disc, one notch for OFF at +40°). One angle everywhere (script, sketch, text): the edge of the OFF notch is at +33°, so 0 km/h is **+30°**, Vmax −40°, 70° for 120 km/h, 0.58° per km/h (calculated; the picture shows a short curved slot, no scale readable). The wedge is held by the friction pad (0.5 N at the grip, as on S1); OFF is a click of 3.1 N (worst 4.2 N). **Software needed an option, now written:** with a linear −1 to 120 over the travel the 0 km/h place (+30°) gave 13 and the middle 59.5. The axis field `offBelow` (value at the neutral notch, here 0) sends `outputMin` (−1) below the neutral notch and runs linear from there to `outputMax` above it (`AxisMapping::level`, editor field "Off below", axis 2 of `dragon2-desk.json`). The 0 km/h place must be stored as the neutral stop in the lever calibration (type "with a neutral position", set it before storing: changing the type clears the range). The firmware reports 8192 for a lever it holds at neutral (no sensor, not calibrated), so up to and including 8192 is OFF (the zone of ±1.2° around the 0 km/h notch sends OFF, the first value above is about 1.4 km/h). **Safety, as for the drive lever:** `power_off` is −1 and `has_power` is any value above it, so the existing logic applies: after a connect, a cab change or a lost link nothing is sent but OFF until the lever was at OFF once, and a lost link sends OFF (`connected`, `cab_changed`, `link_lost` in `mqtt/mod.rs`, test `cruise_control_is_off_below_its_neutral_notch`). `chain.py` runs the real `lever.h` and the real `output_value`: −1 at OFF, −1 at the 0 km/h notch, 120 at Vmax.
- **Grip:** G2 ball. In the cab picture ([wiki](https://wiki.simrail.cz/subdom/wiki/images/8/8b/et25_tlacitka2.jpg), number 28) the cruise control is a short stem with a ball-like faceted knob in a short curved slot with small legends (too small to read); legends "Vmax, Vmin, OFF" seen in the cab give the order away to the driver: Vmax, Vmin, OFF.
- **Plate N9:** Vmax away, Vmin, OFF at the driver end; ticks every 20 km/h from 0 to 120 are a guess (the wiki says 0 to 120 is 0 to 100 % of given force, so km/h is a guess too). Disc: [sketches/s4-dragon-cruise.svg](sketches/s4-dragon-cruise.svg).

## EN57 / EN71

### Master controller (nastawnik jazdy)

- **Values:** `main_controller` 0 to 6, integers: [SimRail wiki](https://wiki.simrail.eu/en/MQTT/Trains/Kibel).
- **Real positions:** the lever controller has 0, "przetok" (P), series, parallel and three shunt positions: [transportszynowy.pl, 14WE](https://www.transportszynowy.pl/Kolej/14webudowa) (the page is about the modernised 14WE). The Steam guide ([guide 3157249257](https://steamcommunity.com/sharedfiles/filedetails/?id=3157249257), a comment in it) names all seven: 0 off, P start-up (shunt) position, S series, R parallel, Bi, Bii, Biii shunt 1 to 3 (weak field), and the game controller notches up by itself and goes down only by returning to a lower position.
- **Direction controller:** a separate switch, "w tył", off, 0, forward 1, forward 2 (14WE page above). It is on the desk already as TYŁ / 0 / PRZÓD.
- **Hold:** every position holds (**GUESS**: no source says a position springs back; the guide says the lever goes back only if you move it).
- **Angles:** the calibration goes to the hard stops at ±40°, and the game gets the notch from where the lever stands between them. Notches +30° to −30° every 10° gave the game 0, 1, 2, 3, 3, 4, 5 (`chain.py`, real `lever.h` and the real `en57-desk` profile: the last notch is short of the stop). So the last notch is at the stop: 0 at +30°, then every 70/6 = 11.67° to −40° (**GUESS**, angles).
- **Segment S13:** S3 with `s3_n = 7`, `s3_first = 30°`, `s3_step = 70/6`, one spring. Force to leave a position 2.5 to 2.7 N (worst 4.1 N); game values 0 to 6 at every notch and one degree each side (`python3 -B chain.py`). Disc: [sketches/s13-en57-drive.svg](sketches/s13-en57-drive.svg).
- **Grip:** G3 T, the drive grip of the desk. The real handle is a lever ("dźwigienkowy"); size not found.
- **Plate N12:** 0, P, S, R, Bi, Bii, Biii (Steam guide).

### Brake valve (Oerlikon FVel6)

- **Values:** `main_brake` 0 releasing EP, 1 driving EP, 2 driving, 3 braking EP, 4 driving PN, 5 maintain PN, 5.6 braking PN, 6 emergency, 7 disabled: [SimRail wiki](https://wiki.simrail.eu/en/MQTT/Trains/Kibel). The profile `profiles/en57-desk.json` has eight steps in this order.
- **Real valve:** positions I release EP, II drive EP, III brake EP, IV drive/release PN, V cut-off PN, VI brake PN gradual and emergency, VII off; EP release and EP brake have a single step, the driver moves the lever between I and II or III and IV to grade them, and brakes by turning counter-clockwise: [Wikipedia PL, Oerlikon FVel6](https://pl.wikipedia.org/wiki/Oerlikon_FVel6). The valve shaft is vertical and the lever turns in a horizontal plane, unlike our vertical lever (same page: "wałek pionowy zakończony jest dźwignią").
- **Game:** the guide says to move the service brake to the highest position (releasing EP) and let it go back to driving EP, and that moving it down from driving EP to braking EP applies force the longer you hold it: [Steam guide](https://steamcommunity.com/sharedfiles/filedetails/?id=3157249257). So **release EP springs back to drive EP** (documented for the game); braking EP is not documented as springing back (the force grows while the lever is held there). The real lever is not described.
- **Open:** how the game's "2 driving" fits the real order I to VII (the real valve has no position between drive EP and brake EP). The profile keeps the order of the values; the plate must follow the profile.
- **Decision (S12):** S3 with 8 positions 80/7 = 11.43° apart (`s3_first = 40°`), one spring, but no notch at release EP (−40°): there the disc rises from R30 at −33° to R31 at −46° and the lever rolls back to drive EP; the other seven hold. Calculated: the lever returns from −40° and −36° with a free roller and print error (stall 0°; it stalls with a roller friction above 0.09, a rolling 623 is about 0.01 to 0.02), the spring is compressed 7.7 mm of 8.6 (R31.2 would give 8.05). Force to leave a notch 2.4 to 2.6 N (worst 3.9 N). Braking EP holds as a notch; making it spring back too needs a second ramp and there is no room for it in 80° (an earlier try with 2 mm deep rests at this pitch missed the rests by 2.5°). `chain.py` sends the eight positions through the real `lever.h` and the profile: 0, 1, 2, 3, 4, 5, 5.6, 6.
- **Grip:** G2 ball, as the other brakes (real handle not found).
- **Plate N13:** REL EP, DRIVE EP, DRIVE, BRAKE EP, DRIVE PN, HOLD PN, BRAKE PN, EB (red), from away to the driver. Disc: [sketches/s12-en57-brake.svg](sketches/s12-en57-brake.svg).

## Settled entries of "Guesses" (details in `hardware/platform/LEVERS.md`)

| Entry                                            | Result                                                                                                                                                                                                                                                                                                  |
| ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Which positions of the Traxx cruise control hold | Solved: Vmax, maintain and disabled hold, increase and decrease spring back ([picture](https://wiki.simrail.cz/subdom/wiki/images/8/88/Descriptions_of_Handles_for_TRAXX.png)). The drive handle and both brakes in the same picture are also settled. This is the game; the real cab is not described. |
| FS on the brake holds                            | Partly: on the Traxx the game springs "fill" back to "drive"; for the Impuls 2 nothing says it. S10 keeps FS as a hold: the game then gets "fill" for as long as the lever is held there.                                                                                                               |
| Letters on the yellow field of the Traxx         | Not solved. The game labels the electrodynamic brake side "decrease, maintain, increase"; real letters not found.                                                                                                                                                                                       |
| Elf local brake S2 or S5                         | Solved: S2.                                                                                                                                                                                                                                                                                             |
| Traxx train brake and local brake "not seen yet" | Seen in the game picture; positions and spring-back in the table of LEVERS.md.                                                                                                                                                                                                                          |
| EN57 "not seen yet"                              | Positions of both levers from Wikipedia PL, transportszynowy.pl, the Steam guide (all seven controller letters) and the SimRail values; release EP springs back (game); angles and handles still guesses.                                                                                               |
| All angles                                       | Not solved: no drawing, manual or datasheet with a travel in degrees was found for any lever.                                                                                                                                                                                                           |
| EB on the Impuls 2, ridge before EB on S1        | Not solved: no source on how the lever feels or whether EB needs a gate.                                                                                                                                                                                                                                |

## Open questions for the owner

1. EN57 brake valve: does brake EP also spring back in the game? The model holds it; a second ramp needs more than 80°.
2. Dragon cruise control: is it stepless and is km/h the scale? A 20 s video of the cab is enough. The "off below" option is in the app (`offBelow`).
3. Grips: G2 ball (service brake, cruise control) and G1 cone (local brake) are picks from one picture, not measured.
4. FS on S10: keep the hold (feels like a train-brake handle held in fill) or make it spring back as on the Traxx.

## What I did not do

No real-cab photos of the Dragon or EN57 levers were found with a visible handle shape or angle; nothing was measured on hardware. Pictures from the
sources are not copied, only linked. The force numbers carry the assumptions in the table above (preload fitted to S1 zero, friction assumed).
