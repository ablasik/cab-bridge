# Printing and assembly

## Safety

- Unplug USB before you open the desk.
- If the desk got wet, smells or gets hot: unplug it and look for the reason before you use it again.
- Never leave the desk in the sun behind a window. The panel gets to about 62 °C, with all lamps lit 68 °C. Plain PETG turns soft at 66 °C, for the blue PETG-CF the maker names no value we know.

## Order of the whole desk

The order matters: some screws can only be reached before other parts are in. Directions are seen from the driver: left, right, front (towards the driver), rear. Checked on the model, not yet tried on printed parts. The torques, the solid rotor, the belt tension and the warning about the sun are calculated, not measured.

1. Print the test pieces, build one lever mechanism as a trial, then print the other parts, and melt in all inserts.
2. Solder the DIP switches and the legs of the Pico, make the cables (`CABLES.md`), load the firmware and check `main` on the bench (`WIRING.md`, first power-up, steps 1 to 5).
3. Build the display unit, both lever mechanisms, the control panel and the two button plates on the bench, and go on with the first power-up.
4. Left lever module, then the control module, then the right lever module. Each one is closed before the next is screwed to it.
5. First use.

## Tools

- Hex keys 1.5, 2, 2.5, 4 and 6 mm, the 1.5 mm key also with a ball end, and an M5 tap with its wrench. A small torque wrench for the 6 mm key helps with the grip screw (about 2 Nm)
- Spanners: 5.5 mm (M3 nuts), 10 mm (nut of the axle), 8 mm (belt screw). Deep sockets, 17 mm or more: 10 mm (encoder nuts), 19 mm (button nuts)
- A caliper, sandpaper of grain 240, a little thread locker of medium strength
- A spring scale up to 5 N
- Bench vice (ribbon sockets), side cutters, flush cutters, wire stripper, knife, sharp scissors
- Soldering iron, solder, flux, an insert tip of 5.8 mm or less
- Isopropanol, magnifier, needle, multimeter
- Heat gun or lighter for the heat-shrink tube
- Crimping tool for JST XH and PH, only for way B of `CABLES.md`
- For the first power-up: an old USB-A charger with an A-to-C cable, then a USB-C charger with 20 V and at least 1.5 A. A USB-C power meter is useful

## Printing

- The print files are STEP files in `print/`, exact solids turned as they lie on the bed. The settings are in [print/README.md](print/README.md).
- **The frame in black ASA, housings, side covers, `control-top` and the three panels in PETG-CF Dusk Blue**, everything else in black PETG. The test pieces: [print/README.md](print/README.md#print-the-test-pieces-first). For the frame: the motor gets hotter than PETG stands. ASA needs a closed printer and fresh air in the room.
- Bambu Lab P1S, 0.4 mm nozzle, textured PEI plate, profile "0.20mm Strength" with six walls. Only `control-top.step`, `frame-x2.step` and `grip-g3-t.step` need supports. Push the support out of the socket of the grip through its hole and scrape the socket clean.
- The rotor is printed solid, infill 100 %. The frame gets infill 50 % and a brim of 5 mm: its base is large and solid, and ASA likes to lift at the corners.
- Letters are separate parts in a second colour (white, and red on the two lever panels).
- Clean plate, dry filament, and let the large parts cool with the door closed.

**Print the test pieces first:** the `print/test-t…` files. They show which seat, socket, slot and hole size your printer needs. The table is in [print/README.md](print/README.md).

The table comes from the test slicing of `cad/print_step.py`. It warns of parts that would print in mid-air.

<!-- generated: printed -->

| File in `print/`             | Pieces | g each | Time each | Settings                                         |
| ---------------------------- | ------ | ------ | --------- | ------------------------------------------------ |
| `housing-x2.step`            | 2      | 333    | 7 h 55    | brim 4 mm                                        |
| `side-cover-x2.step`         | 2      | 63     | 1 h 33    | brim 4 mm                                        |
| `control-housing.step`       | 1      | 442    | 10 h 38   | brim 4 mm                                        |
| `control-side-cover.step`    | 1      | 66     | 1 h 37    | brim 4 mm                                        |
| `control-top.step`           | 1      | 97     | 3 h 07    | brim 4 mm, supports everywhere, 20°              |
| `end-cheek-r.step`           | 1      | 78     | 1 h 28    | brim 4 mm                                        |
| `end-cheek-l.step`           | 1      | 78     | 1 h 28    | brim 4 mm                                        |
| `frame-x2.step`              | 2      | 192    | 4 h 52    | brim 5 mm, supports everywhere, 20°, infill 50 % |
| `rotor-x2.step`              | 2      | 205    | 3 h 13    | infill 100 %                                     |
| `guide-x2.step`              | 2      | 9      | 0 h 15    | -                                                |
| `friction-pad-x2.step`       | 2      | 0.3    | 0 h 03    | -                                                |
| `spacer-x6.step`             | 6      | 0.7    | 0 h 03    | -                                                |
| `stem-h60-x2.step`           | 2      | 13     | 1 h 05    | brim 5 mm                                        |
| `grip-g3-t.step`             | 1      | 39     | 1 h 04    | brim 4 mm, supports everywhere, 20°              |
| `grip-g3-cap.step`           | 1      | 1      | 0 h 05    | -                                                |
| `grip-g2-ball.step`          | 1      | 24     | 0 h 43    | brim 4 mm                                        |
| `grip-g2-cap.step`           | 1      | 1      | 0 h 05    | -                                                |
| `panel-n1-impuls-drive.step` | 1      | 33     | 0 h 56    | -                                                |
| `panel-n7-train-brake.step`  | 1      | 33     | 0 h 56    | -                                                |
| `panel-n8-control.step`      | 1      | 52     | 1 h 29    | -                                                |
| `direction-plate.step`       | 1      | 12     | 0 h 28    | -                                                |
| `start-plate.step`           | 1      | 12     | 0 h 28    | -                                                |
| `alerter-ring.step`          | 1      | 0.4    | 0 h 03    | -                                                |
| `display-plate.step`         | 1      | 25     | 0 h 53    | -                                                |
| `display-holder-x4.step`     | 4      | 0.7    | 0 h 04    | -                                                |

Together 2631 g and 63 h 54 for the desk of three modules, without the time for changing plates.

Test pieces and the optional ballast box:

| File in `print/`                | Pieces | g each | Time each | Settings |
| ------------------------------- | ------ | ------ | --------- | -------- |
| `test-t1-bearing-seats.step`    | 1      | 26     | 0 h 51    | -        |
| `test-t2-stem-sockets.step`     | 1      | 20     | 0 h 38    | -        |
| `test-t3-nuts-and-inserts.step` | 1      | 25     | 0 h 46    | -        |
| `optional-ballast-box.step`     | 1      | 72     | 1 h 52    | -        |
| `optional-ballast-lid.step`     | 1      | 32     | 0 h 39    | -        |

<!-- end: printed -->

## Inserts

M3 brass inserts, pressed into the plastic with a soldering iron at about 240 °C until they are flush. Do this before anything else is fitted.

**M3 screws in inserts: 0.2 Nm, no more.** 0.5 Nm can already pull an insert out. Without a torque driver: push with one finger at the end of the long arm of the key, 5 to 6 cm from the screw, no harder than a full 0.33 l can weighs (360 g). Try that push on a kitchen scale first.

| Printed part       | Pieces | Inserts each | Used by                                                                |
| ------------------ | ------ | ------------ | ---------------------------------------------------------------------- |
| Housing            | 2      | 4            | 2 left panel screws, 2 side cover screws                               |
| Side cover         | 2      | 8            | 4 module joint or cheek screws, 2 right panel screws, 2 floor screws   |
| Control housing    | 1      | 6            | 2 left panel screws, 2 side cover screws, 2 screws of the display part |
| Control side cover | 1      | 8            | as Side cover                                                          |
| Frame              | 2      | 10           | 6 floor screws, 4 panel lugs                                           |

Together 58, and 8 more for the optional ballast box.

## Left and right lever

| Part         | Left module (drive lever)                    | Right module (train brake)        |
| ------------ | -------------------------------------------- | --------------------------------- |
| Feel         | S1, chosen by the firmware for a drive lever | S10, for a brake                  |
| Lever panel  | N1 Impuls drive                              | N7 train brake                    |
| Grip and cap | G3, the T grip                               | G2, the ball grip                 |
| Button plate | Direction plate: TYŁ, 0, PRZÓD               | Start plate: PANTO ▲, WS, PANTO ▼ |
| End cheek    | left                                         | right                             |

## Lever mechanism (twice)

Both are the same, only the grip and the panel differ. Everything here happens on the bench.

1. All inserts are in the bare parts. Sand the face of the friction pad and its place on the rotor smooth: both rub on each other all their life.
2. Press the two 608 bearings into the frame from outside, one from each side. **The left one until it meets its floor**, it takes the push of the friction pad. **Leave the right one 1 mm proud**: pressed in fully, it leaves no room for the rotor with its two spacers. The axle nut pulls it to its place later.
3. From above into the middle of the frame, then sideways into their seats: spacers left and right with their narrow collar towards the bearing, and the friction pad into the left wall below the axle. The pad cannot go in later. **Two strips of foam**, 16 × 8 mm, cut from a self-adhesive EVA sheet of 2 mm, into the two shallow seats in the floor: they stand 0.5 mm out and quieten the end stops, the plastic beside them is the stop.
4. Heat-set insert M8 into the bottom of the round socket of the rotor, straight and until it lies just below the plastic: the stem has to stand on the plastic, not on the insert.
5. **Belt onto the wheel of the rotor first**, the wall behind the wheel is closed above it. Feed the free end of the belt down into the frame and to the rear into its tunnel, until its loop shows in the large hole for the motor, then lower the rotor. The axle, the 8×50 shoulder screw, comes from the right (4 mm key). On the left: the third spacer, its collar also towards the bearing, M6 washer, M6 lock nut. Tighten only until nothing rattles: a hard pull crushes the plastic spacers. The rotor must turn freely, without play to the left and right. If it rubs, a spacer is too thin: print the two inner ones again.
   **Now the friction, before the belt is tight,** the motor would hide it: spring plunger M5 (1.5 mm key) into the left wall. Cut the thread with the M5 tap first, by hand and straight. Turn the plunger in until its pin touches the friction pad, then on until the lever, with its stem and grip put in loosely, needs 0.6 to 0.7 N at the grip (T grip) or 0.5 to 0.7 N (ball grip) on the spring scale. One turn adds 0.2 to 0.4 N. **From 0.8 N on it is too much:** the lever may stop beside its position. Never more than 2.5 turns after the first touch: then the spring is solid. **Both levers need it:** without power nothing else holds the weight of the lever.
   Then the M3×10 set screw of the rotor from the rear, with the long arm of a 1.5 mm key: it cuts its thread into the plastic. Stop when it touches the axle.
6. Pulley onto the motor shaft, **its hub with the set screws away from the motor, the middle of its teeth 13.65 mm from the flat square face of the motor** (not from the raised ring; the far end of the hub is then 23.7 mm from that face), one of its two set screws on the flat of the shaft, a drop of thread locker on both. Tighten both with the short arm of the key.
   Lay the lug of the temperature sensor flat on the side of the motor that will face up, with a little heat paste or grease, and hold it with a cable tie round the motor.
7. Turn the rotor until its socket for the stem points to the front: at the rear its edge then leaves room for the motor. Motor from the left through the plate of the frame, its leads to the top. **Hold it at the front end of its slots**, there the belt is slack, and put the belt over the pulley: hold its loop open through the large hole in the right wall. From the right three M3×12 with the wide washers (DIN 9021, 9 mm): two into the lower holes of the motor, one into the upper rear one. The fourth hole, behind the belt, stays empty. Leave the screws loose.
8. **Tension the belt with the belt screw:** M5×25 hexagon screw with its nut run up to the head, its tail into the hole in the rear edge of the left wall, near its foot, its head against the motor. Turn the nut away from the head with an 8 mm spanner: it leans on the frame and pushes the motor to the rear. Check: 280 g, pressed at right angles on the middle of the upper strand (spring scale, or tilt the frame until the strand lies level and hang a weight on it), must move it by 1.3 mm (41 N in each strand). Not tighter: the shaft of the motor carries both strands. Then tighten the three motor screws, 0.3 Nm. **The belt screw stays in**, a drop of thread locker on its nut: the motor cannot slide back even when the plastic settles. **Check the tension and these screws again after a day, after the first warm hour and once a year.**
9. Black guide into the lever panel from below, panel onto the frame, four M3×12 socket head screws with washers through the lugs, 0.2 Nm.
10. Stem into the socket of the rotor, grip on top, M8 washer, two disc springs stacked the same way round with the wide edge down, M8×100 screw with a drop of medium thread locker, colour cap. Hold the grip straight and tighten with 2 Nm: a push of 2 kg, 10 cm out on the key.
    **Tighten this screw again after a week**: the plastic settles.
11. Shorten the cables of motor, encoder and sensor, put their plugs on and lay all three in one loop above the motor with a cable tie: [CABLES.md](CABLES.md#motor-and-encoder).
12. **Position of the belt:** the zero mark of the encoder must lie inside the travel. Build the display unit first, see below. Then join both to their boards on the bench ([first power-up](WIRING.md#first-power-up), steps 6 and 7) and look at the display: when the lever finds no zero mark between its stops, loosen the belt and shift it by one tooth on the pulley, that always helps. Each tooth turns the lever by 5.6°. After every shift store the range of the lever again.

## Boards

JLCPCB fits every part but the buttons, the encoders and the DIP switches. Solder with lead-free solder. If the Pico came without legs, solder them now: the strips into the sockets of `main` as a jig, the Pico on top, the plastic strips between. Solder the DIP switches now, the word ON on the side away from the dot. The buttons and encoders come last, in their panels (see below). **Cut the legs of J1 on the two `lid` boards flush on the front now**, two of them stand close to the middle button and cannot be reached later. Clean the flux off. Which part goes where and which way round: `WIRING.md`.

Check the revision before flashing. The main r10 and r9 boards use firmware 3.1.0. Two prototypes bore the same r8 marking. Only the one with BZ1, R83 and C63 uses the new pin assignments. Keep the matching older firmware on an r8 without BZ1.

Load the firmware into the Pico through its own USB socket, with the desk's USB-C cable unplugged, before it goes onto the board: [src-firmware/README.md](../../src-firmware/README.md).

## Control panel

1. Lay the yellow alerter ring into its deeper seat at CZUWAK/SHP, its thin foot down: the button goes through it and its nut holds it.
   Push the twelve buttons into the panel from above, lamp pin + where the board has its printed +, nuts finger-tight. The colours are in `WIRING.md`.
2. Lay the panel board onto the legs and turn the buttons until it drops on all 48. Lift it off and tighten the nuts with a deep 19 mm socket (17 mm or more). Hold each button from the front, it must not turn.
3. Panel board on again, six M2×6. **Solder the legs only now**, so that no force stays in the joints.
4. Its cable into **TO MAIN**.

## Display unit

Everything is built on the bench and screwed from behind. The M2×6 screws cut their own thread in the plastic, so stop as soon as the head touches.

1. Display plate face down on a soft cloth. A strip of closed-cell foam, 0.5 mm thick and 4 mm wide, along all four edges of the glass seat. Display onto it, four holders over the corners, one M2×6 each.
2. Fit both PEC11R-4220K-S0024 encoders with the washers and nuts (10 mm deep socket). Before soldering, align the five pins and both spring tabs of each encoder and test the fit with the knob board. The tabs flex inward as they enter the slots. Stop if the laminate bows or the board does not sit flat against both posts. Do not pull it into place with the screws. Fit the two M2×6 screws and check that both knobs turn freely, click and return without touching the plate. **Only then solder.** ŚWIATŁA is the upper knob and MENU is the lower one.
3. Now the cables, later they are hard to reach: the display cable into **DISPLAY** and into the display, tested as in [CABLES.md](CABLES.md#display), and the wide ribbon into **TO MAIN**, the end without strain relief. The ribbon goes to the left behind the display, is folded there at 45 degrees and hangs down.
4. Plate into the window of the display part from the front, four M2×6 from behind at its left and right edge.

## Button plates (direction and start)

Both plates are built the same way and each has its own `lid` board.

1. Push the three white buttons into the plate from the front, nuts finger-tight.
2. Push the button board onto the legs, lamp pin + at the printed +. Turn the buttons until it drops on all twelve legs. Lift it off and tighten the nuts with a 19 mm socket while you hold the button. Board on again, two M2×6, then solder.
3. Plug the lid cable into J1.

## Left lever module

Side cover off. It is the leftmost module, so the cheek comes first.

1. Left end cheek: four M3×14 countersunk screws from outside, lock nuts without washers from inside. Later nobody reaches these nuts: a further module on the left side means taking the left side of the desk apart.
2. Lever board onto its four posts on the rear wall, the plugs upwards, four M2×6. Do this before the lever mechanism goes in: then the screwdriver has a straight way. Switch MODULE NO: pole 1 on, pole 2 off. **Exactly one pole of every lever board is on**, and two boards on one ribbon never the same one.
3. Ribbon into **BUS RIGHT**. It goes straight through the slot beside it, without a fold.
4. Direction plate into the window: two hooks behind the left edge, fold the plate down, two M2×6 from inside into its right edge. Its cable goes into **BUTTONS**, the right one of the three plugs at the top,
   while the side is still open. Tie it to the bridge of the side cover before the cover goes on, later there is no room for the hand. Leave the loop free.
5. **Thread the free end of the ribbon through the small slot at the rear of the side cover**, then push the side cover into its seat until it stops: two M3×10 countersunk screws from the right, two from below, 0.2 Nm. Lay the cables so that
   no wire sits on an edge.
6. Six rubber feet.
7. The finished drive lever from above, the motor end first and the front turned up. Plug in MOTOR TEMP, ENCODER and MOTOR while it is above the opening. **Turn the front up steeply, by about 70° while the unit is 6 to 8 cm above its place**, then let the front come down slowly on the way in, so that the motor slides below the plugs. The last centimetre goes almost straight down. There are 1.5 mm of room on this way (checked in the model, with all plugs in): never use force. Keep the wires flat against the board. Four M3×10 countersunk screws from above through the panel, six from below through
   the floor into the frame, 0.2 Nm: lay the module on its side for them, the right module together with the desk.

## Control module

Side cover off.

1. **Thread the free end of the left ribbon through the small slot at the rear of the left wall**, before the two modules touch.
2. Screw the control module to the left module: four M3×10 socket head screws with washers from inside, into the side cover of the left module, 0.2 Nm.
3. Only if the desk slides: ballast box. Fill it with steel balls on the table, lid on, four M3×10 countersunk screws. Then set it on the floor at the front and fix it with four M3×10 countersunk screws from below, all 0.2 Nm. The front screws of the lid lie under the roof, so the lid cannot be closed inside.
4. Main board with the Pico on its sockets, **pushed down all along**, its USB socket at the two spring contacts X1 and X2. Lower the board about 11 mm in front of its place, a ledge of the rear wall is above it, then slide it back onto its six posts. Its two USB-C sockets stand just behind the openings POWER and DATA of the rear wall. Six M2×6 from above, the two rear ones with a ball-end key.
5. Label: print `drawings/label.pdf` at 100 % on weatherproof film, write the serial number and your address on it, and stick it under the floor of this module, clear of the feet and the screws. The free corner is for the CE mark, see [BOM.md](BOM.md#marks-on-the-desk).
6. Left ribbon along the left wall to the front, folded down at 45 degrees beside its plug, into **BUS LEFT**.
7. Right ribbon: into **BUS RIGHT**, folded up at 45 degrees beside the plug, to the rear along the side cover. **Thread its free end through the small slot of the side cover.** Then push the side cover into its seat: two M3×10 countersunk screws from the right, two from below, 0.2 Nm.
   Six rubber feet.
8. Display unit: hold it above its place, lead the wide ribbon down to the front of the Pico and into **DISPLAY AND KNOBS**, then lower the unit: the two guides at its front corners slide down inside the side walls. Two M3×10 countersunk screws from the rear, 0.2 Nm. The ribbon lies high above the Pico and leaves its plug to the front.
9. Set the button panel with its rear edge on the housing, front edge up, and plug its cable into **BUTTON PANEL**.
   The names are printed next to the plugs.
10. Lower the panel. The loop of the cable goes to the rear. Four M3×10 countersunk screws, 0.2 Nm.

## Right lever module

Side cover off.

1. **Thread the free end of the right ribbon through the small slot at the rear of the left wall**, before the two modules touch.
2. Screw the module to the control module: four M3×10 socket head screws with washers from inside, 0.2 Nm. The lower rear screw cannot be reached past the lever board, so the board must not be in yet.
3. Lever board with pole 1 of its switch on. Ribbon into **BUS LEFT**.
4. Start plate with its cable into BUTTONS, side cover, feet, brake lever: as the left module, steps 4 to 7. No ribbon goes through this side cover.
5. Right end cheek: four M3×10 countersunk screws from outside, 0.2 Nm.

## First use

On the bench, check the display on a cold start, a quick power cycle and a Pico restart. The screen should initialise each time and a press of MENU should work without resetting it. Check BZ1 with POWER connected. Keep its side opening clear of wiring. Try mute, then increase the volume and check that the sample is audible with the housing closed. Confirm SHP gives a steady tone and CA a pulsed one. A fault that persisted for three seconds during either signal should be heard afterwards.

**Hands off the levers:** each one moves by itself, slowly, to find its zero, as soon as it has power. Beforehand measure every button and knob once with the beeper: pressed it beeps, released it does not, and no leg beeps to its neighbour.

1. Plug the USB-C charger (20 V, 1.5 A or more, 2.25 A for three levers) into POWER. The screen lights up. Plug the cable from the computer into DATA. With a Pico 2 W the desk works over Wi-Fi as well, after DragonBridge has been connected with this cable once.
2. Install DragonBridge, connect the desk and turn on External input in SimRail: [root README](../../README.md#get-started). The profile for this desk is `impuls2-desk`. It sets the language of the desk, too; without the app: Settings, Język / Language.
3. Calibrate both levers on the screen (Settings). **Push the lever firmly against both stops**, past the ridge of the emergency brake: the places of full brake and emergency brake are counted from there. How a drive lever and a brake lever are calibrated: [src-firmware/README.md](../../src-firmware/README.md#web-configurator).
4. Press every button once and check in the app that it does what its legend says.

## Service

**Once a year**, and after the first summer: unplug the desk and leave the drive lever forward and back. If it sinks, the friction pad is worn: turn its spring plunger further in, to 0.6 N (step 5 of the lever mechanism). Check the tension of the belt, the three screws of the motor (step 8) and the M8 screw of the grip (step 10) too, and renew the foam strips when the stops get loud.

**Another vehicle:** choose its feel on the display. Only the panel with the legend, and the grip if you like, are changed.

| Job                             | What has to come off                                                                                                                                                                             |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Pico                            | USB unplugged, four screws of the button panel, front edge up by 70°, unplug its cable. Bend the wide ribbon to the front, the Pico lies free                                                    |
| Main board                      | as for the Pico, then the display unit (two screws at the rear), the ribbons, six screws                                                                                                         |
| Display, knobs                  | the button panel first, then two screws at the rear, lift the display unit by up to 60 mm and unplug the wide ribbon                                                                             |
| Grip                            | colour cap and M8 screw                                                                                                                                                                          |
| Ballast box, added later        | the button panel. Fill the box with steel balls and close its lid on the table. It goes in through the opening and to the front, four screws from below                                          |
| Lever unit                      | four panel screws, six floor screws, lift it and unplug ENCODER, MOTOR and MOTOR TEMP when they come into reach                                                                                  |
| Belt                            | the lever unit, on the bench: spring plunger two turns out, axle with its nut and the rotor set screw, motor screws loose, belt screw out. Then steps 5 to 8 and 12 of the lever mechanism again |
| Buttons, encoders               | the panel or plate with its board, all legs of the board desoldered with wick, then the nut of the part                                                                                          |
| Friction pad                    | the lever unit, belt and rotor out as for the belt, a new pad, step 5 of the lever mechanism again                                                                                               |
| Motor                           | the lever unit, three motor screws, cut the cable ties of its leads. The motor comes out to the left with its pulley                                                                             |
| Spring plunger                  | the lever unit                                                                                                                                                                                   |
| Side cover                      | everything to the right of this module (before a lever module on the right comes off, its button plate has to be out), then the two right panel screws, two side screws and two floor screws     |
| Lever board, button plate       | the lever unit first, then the side cover of its module, as above; for the left module also the control module. The button plate lifts by 50 mm before its cable has to come off                 |
| A module off its left neighbour | its lever board and its button plate out first: they stand in front of the two rear joint screws                                                                                                 |
| Bearing                         | the lever unit, spring plunger two turns out, then taken apart. Step 5 again at the end                                                                                                          |

**A third lever module on the right:** right end cheek off, a ribbon of 90 mm from BUS RIGHT of the module that was the last one through both side walls, pole 2 of the switch on the new `lever` board. The new module joins like the first one, then the cheek. The charger then needs 20 V and 2.25 A, and the label says so (`cad/label.py --three`).

| What you see                             | Look here first                                                                                         |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| nothing at all, no lamp on `main`        | charger and cable, then the fuse F1: it cools down in a minute without power                            |
| display on, buttons dark, no lever moves | the charger gives no 20 V. The display names it                                                         |
| buttons dark, levers work                | a short of the 12 V. The display names it: unplug the ribbons and the panel one by one                  |
| one lever limp, ERR lights               | plug MOTOR TEMP, then the DIP switch (exactly one pole), then a motor that is too hot: wait ten minutes |
| one lever limp, no lamp on its board     | its ribbon                                                                                              |
| a lever runs to its stop or trembles     | a swapped pair of the motor or the encoder                                                              |
| a lever moves with jumps                 | belt tension, the two set screws of the pulley                                                          |
| the computer does not find the desk      | the cable must carry data; push the Pico down onto its sockets                                          |

A module in the middle cannot be pulled out alone. Take the desk apart from the right end; the levers can stay in.
