# Printing and assembly

## Safety

- Unplug USB before you open the desk.
- If the desk got wet, smells or gets hot: unplug it and look for the reason before you use it again.
- Never leave a desk of black PETG in the sun behind a window. The panel gets to about 62 °C, with all lamps lit 68 °C, and PETG turns soft at 66 °C.

## Order of the whole desk

The order matters: some screws can only be reached before other parts are in. Directions are seen from the driver: left, right, front (towards the driver), rear. Checked on the model, not yet tried on printed parts. The torques, the solid rotor, the limit of the spring adjuster and the warning about the sun are calculated, not measured: [prototypes/mechanics-check](../../prototypes/mechanics-check/README.md).

1. Print the test pieces, then the parts, and melt in all inserts.
2. Solder the boards, make the cables (`CABLES.md`), load the firmware and check the boards on the bench (`WIRING.md`).
3. Build both lever mechanisms, the control panel, the display unit and the two button plates on the bench.
4. Left lever module, then the control module, then the right lever module. Each one is closed before the next is screwed to it.
5. First use.

## Tools

- Hex keys 1.5, 2, 2.5 and 6 mm, the 1.5 mm key also with a ball end. A small torque wrench for the 6 mm key helps with the grip screw (about 2 Nm)
- Spanners or sockets: 5.5 mm (M3 nuts), 10 mm (encoder nuts), two of 13 mm (both ends of the axle), 19 mm (button nuts)
- Bench vice (ribbon sockets), side cutters, flush cutters, wire stripper, knife, sharp scissors
- Soldering iron, solder, flux, an insert tip of 5.8 mm or less
- Isopropanol, magnifier, needle, multimeter
- Heat gun or lighter for the heat-shrink tube
- Crimping tool, only for way B of `CABLES.md`
- For the first power-up: an old USB-A charger with an A-to-C cable, then a USB-C charger with 20 V and 3 A (60 W or more). A USB-C power meter is useful

## Printing

- The print files are STEP files in `print/`, exact solids turned as they lie on the bed. The settings are in [print/README.md](print/README.md).
- Black PETG, Bambu Lab P1S, 0.4 mm nozzle, textured PEI plate, profile "0.20mm Strength" with six walls. Only `control-top.step` and `grip-g3-t.step` need supports. Push the support out of the socket of the grip through its hole and scrape the socket clean.
- The rotor is printed solid, infill 100 %.
- Letters are separate parts in a second colour (white, and red on the two lever panels).
- Clean plate, dry filament, and let the large parts cool with the door closed.

**Print the test pieces first:** the `print/test-t…` files. They show which seat, socket, slot and hole size your printer needs. The table is in [print/README.md](print/README.md).

The table comes from the test slicing of `cad/print_step.py`. It warns of parts that would print in mid-air.

<!-- generated: printed -->

| File in `print/`             | Pieces | g each | Time each | Settings                            |
| ---------------------------- | ------ | ------ | --------- | ----------------------------------- |
| `housing-x2.step`            | 2      | 334    | 7 h 59    | brim 4 mm                           |
| `side-cover-x2.step`         | 2      | 63     | 1 h 34    | brim 4 mm                           |
| `control-housing.step`       | 1      | 441    | 10 h 39   | brim 4 mm                           |
| `control-side-cover.step`    | 1      | 66     | 1 h 36    | brim 4 mm                           |
| `control-top.step`           | 1      | 97     | 3 h 09    | brim 4 mm, supports everywhere, 20° |
| `end-cheek-r.step`           | 1      | 78     | 1 h 28    | brim 4 mm                           |
| `end-cheek-l.step`           | 1      | 78     | 1 h 28    | brim 4 mm                           |
| `frame-x2.step`              | 2      | 112    | 2 h 49    | -                                   |
| `rotor-x2.step`              | 2      | 112    | 2 h 02    | infill 100 %                        |
| `guide-x2.step`              | 2      | 9      | 0 h 15    | -                                   |
| `detent-arm-x2.step`         | 2      | 5      | 0 h 17    | -                                   |
| `pivot-sleeve-x2.step`       | 2      | 0.3    | 0 h 03    | -                                   |
| `spring-cup-x2.step`         | 2      | 0.3    | 0 h 03    | -                                   |
| `segment-s1.step`            | 1      | 6      | 0 h 12    | -                                   |
| `segment-s10.step`           | 1      | 6      | 0 h 12    | -                                   |
| `friction-pad-x2.step`       | 2      | 0.3    | 0 h 03    | -                                   |
| `sensor-bracket-x2.step`     | 2      | 12     | 0 h 32    | -                                   |
| `magnet-cap-x2.step`         | 2      | 4      | 0 h 11    | -                                   |
| `spacer-x6.step`             | 6      | 0.7    | 0 h 03    | -                                   |
| `stem-h60-x2.step`           | 2      | 13     | 1 h 06    | brim 5 mm                           |
| `grip-g3-t.step`             | 1      | 38     | 1 h 05    | brim 4 mm, supports everywhere, 20° |
| `grip-g3-cap.step`           | 1      | 1      | 0 h 05    | -                                   |
| `grip-g2-ball.step`          | 1      | 24     | 0 h 44    | brim 4 mm                           |
| `grip-g2-cap.step`           | 1      | 1      | 0 h 05    | -                                   |
| `panel-n1-impuls-drive.step` | 1      | 34     | 0 h 58    | -                                   |
| `panel-n7-train-brake.step`  | 1      | 34     | 0 h 58    | -                                   |
| `panel-n8-control.step`      | 1      | 52     | 1 h 29    | -                                   |
| `direction-plate.step`       | 1      | 12     | 0 h 28    | -                                   |
| `start-plate.step`           | 1      | 12     | 0 h 28    | -                                   |
| `display-plate.step`         | 1      | 26     | 0 h 53    | -                                   |
| `display-holder-x4.step`     | 4      | 0.7    | 0 h 04    | -                                   |

Together 2345 g and 60 h 19 for the desk of three modules, without the time for changing plates.

Test pieces and the optional ballast box:

| File in `print/`                | Pieces | g each | Time each | Settings |
| ------------------------------- | ------ | ------ | --------- | -------- |
| `test-t1-bearing-seats.step`    | 1      | 26     | 0 h 51    | -        |
| `test-t2-stem-sockets.step`     | 1      | 19     | 0 h 38    | -        |
| `test-t3-nuts-and-inserts.step` | 1      | 19     | 0 h 37    | -        |
| `optional-ballast-box.step`     | 1      | 72     | 1 h 52    | -        |
| `optional-ballast-lid.step`     | 1      | 32     | 0 h 39    | -        |

<!-- end: printed -->

## Inserts

M3 brass inserts, pressed into the plastic with a soldering iron at about 240 °C until they are flush. Do this before anything else is fitted.

**M3 screws in inserts: 0.2 Nm, no more.** 0.5 Nm can already pull an insert out. Without a torque driver: push with one finger at the end of the long arm of the key, 5 to 6 cm from the screw, no harder than a full 0.33 l can weighs (360 g). Try that push on a kitchen scale first.

| Printed part       | Pieces | Inserts each | Used by                                                                  |
| ------------------ | ------ | ------------ | ------------------------------------------------------------------------ |
| Housing            | 2      | 4            | 2 left panel screws, 2 side cover screws                                 |
| Side cover         | 2      | 8            | 4 module joint or cheek screws, 2 right panel screws, 2 floor screws     |
| Control housing    | 1      | 6            | 2 left panel screws, 2 side cover screws, 2 screws of the display part   |
| Control side cover | 1      | 8            | as Side cover                                                            |
| Frame              | 2      | 11           | 4 floor screws, 4 panel lugs, 2 sensor bracket screws, 1 spring adjuster |
| Rotor              | 2      | 2            | detent segment                                                           |

Together 64, and 8 more for the optional ballast box.

## Left and right lever

| Part           | Left module (drive lever)                                                                            | Right module (train brake)        |
| -------------- | ---------------------------------------------------------------------------------------------------- | --------------------------------- |
| Detent segment | engraved S1                                                                                          | engraved S10                      |
| Lever panel    | N1 Impuls drive                                                                                      | N7 train brake                    |
| Grip and cap   | G3, the T grip                                                                                       | G2, the ball grip                 |
| Detent springs | **one**, in the right seat, under the roller. Keep the second as a spare: two make it twice as heavy | two                               |
| Button plate   | Direction plate: TYŁ, 0, PRZÓD                                                                       | Start plate: PANTO ▲, WS, PANTO ▼ |
| End cheek      | left                                                                                                 | right                             |

## Lever mechanism (twice)

1. All inserts are in the bare parts.
2. Press the two 608 bearings into the frame from outside, one from each side. **Leave each 0.5 mm proud**: pressed in fully, they leave no room for the rotor with its two spacers. The axle nut pulls them to their place later.
3. From above into the frame: spacers left and right with their narrow collar towards the bearing, friction pad, spring cup, detent springs (table above). The friction pad cannot go in later.
4. On the bench:
    - Roller: 623 bearing into the detent arm, held by an M3×12 socket head screw.
    - The other two 623 bearings and the pivot sleeve between them into the rear end of the arm.
    - M8 lock nut into the rotor, its M8 washer on top, both held with a little grease: they can slide out of line with the hole. M3 nut into the slot next to it.
    - Detent segment onto the rotor with two M3×10 socket head screws, 0.2 Nm. The engraved side with the recesses for the screw heads faces outwards: in the frame it is on the right, towards the sensor.
    - Sensor board onto its bracket with four M2×6 and M2 washers, its chip towards the lever and the plug J1 down.
    - A drop of cyanoacrylate gel into the pocket of the magnet cap, then the magnet.
5. One M3 washer into each of the two round recesses inside the frame, held with a little grease: on the arm they would not pass. Then the detent arm from above. M3×45 pivot screw from the left through arm and washers, one more M3 washer outside each wall of the frame, M3 lock nut on the right. The arm cannot go in after the rotor.
6. Rotor from above. Hold it down against the springs and push the axle, the M8×65 hex bolt, in from the right. On the left: the third spacer, its collar also towards the bearing, M8 washer, M8 lock nut. Tighten with two 13 mm spanners only until nothing rattles, then 30° more, half a flat of the nut, not more. Check it again after a week: the lock nut holds by itself, a hard pull crushes the plastic spacers. The rotor must turn freely and still move a little to the left and right. If it does not, a spacer is too thin: print the two inner ones again.
   Then the M3×10 set screw of the rotor from the rear, with the long arm of a 1.5 mm key.
7. Push the magnet cap onto the head of the axle **up to its stop**, then tighten its M3×5 set screw. Sensor bracket from the right with two M3×12 and washers, 0.2 Nm.
8. Black guide into the lever panel from below, panel onto the frame, four M3×12 socket head screws with washers through the lugs, 0.2 Nm.
9. Stem with the wide key down, grip, M8 washer, two disc springs stacked the same way round with the wide edge down, M8×100 screw, colour cap. The nut is a lock nut and brakes the screw: feel how much it needs to turn, then tighten 2 Nm more than that: a push of 2 kg, 10 cm out on the key.
   **Tighten this screw again after a week**: the plastic settles.
10. M4×8 friction set screw (it cuts its own thread in the plastic: turn it in straight and slowly), before the lever goes into its housing, later the wall is in the way. Drive lever (S1): turn it in until the lever just stays where you leave it, about 0.6 N at the grip; without it the lever creeps. Train brake (S10): leave it loose, or BR and REL no longer spring back.

The spring adjuster, an M3×10 socket head screw with an M3 washer, goes in from below, through the hole in the floor, when the lever is in its housing. Turn it until it touches the cup. From there it makes the lever heavier, until its head stops
after about 1.5 turns. Do not force it past the stop.
**A segment with two springs (S10, the train brake): stop as soon as it touches.** Turned in further, the springs wear out sooner.

## Boards

JLCPCB fits every part but the buttons, the encoders and the DIP switches. Solder the DIP switches now, the word ON on the side away from the dot. The buttons and encoders come last, in their panels (see below). Clean the flux off. Which part goes where and which way round: `WIRING.md`.

Load the firmware into the Pico through its own USB socket, with the desk's USB-C cable unplugged, before it goes onto the board: [src-firmware/README.md](../../src-firmware/README.md).

## Control panel

1. Push the twelve buttons into the panel from above, lamp pin + where the board has its printed +, nuts finger-tight. The colours are in `WIRING.md`.
2. Lay the main board onto the legs and turn the buttons until it drops on all 48. Lift it off and tighten the nuts with a deep 19 mm socket (17 mm or more). Hold each button from the front, it must not turn.
3. Main board on again, six M2×6. **Solder the legs only now**, so that no force stays in the joints.
4. Pico into its sockets, its USB socket at the printed USB.

## Display unit

Everything is built on the bench and screwed from behind. The M2×6 screws cut their own thread in the plastic, so stop as soon as the head touches.

1. Display plate face down on a soft cloth. A strip of closed-cell foam, 0.5 mm thick and 4 mm wide, along all four edges of the glass seat. Display onto it, four holders over the corners, one M2×6 each.
2. Both encoders into the plate with washer and nut (10 mm deep socket). Knob board onto their legs, two M2×6, **then solder**. Knobs onto the shafts.
3. Plate into the window of the display part from the front, four M2×6 from behind at its left and right edge.
4. Plug the display cable and the knob cable in and let them hang.

## Button plates (direction and start)

Both plates are built the same way and each has its own `lid` board.

1. Push the three white buttons into the plate from the front, nuts finger-tight.
2. Push the button board onto the legs, lamp pin + at the printed +. Turn the buttons until it drops on all twelve legs. Lift it off and tighten the nuts with a 19 mm socket while you hold the button. Board on again, two M2×6, then solder. Cut the legs of the plug J1 flush on the front: two of them stand close to the middle button.
3. Plug the lid cable into J1.

## Left lever module

Side cover off. It is the leftmost module, so the cheek comes first.

1. Left end cheek: four M3×16 countersunk screws from outside, lock nuts with M3 washers from inside. Later nobody reaches these nuts: a further module on the left side means taking the left side of the desk apart.
2. Node board: both poles of the DIP switch off (one module per side). Four M2×6 into the posts of the rear wall. Do this before the lever mechanism goes in: then the screwdriver has a straight way.
3. Ribbon into **J2, BUS OUT**, sensor cable into J5.
4. Direction plate into the window: two hooks behind the left edge, fold the plate down, two M2×6 from inside into its right edge. Its cable goes into **J3**,
   while the side is still open. Tie it to the bridge of the left wall and tie the sensor cable to the bridge of the side cover now, later there is no room for the hand. Leave the loops free.
5. **Thread the free end of the ribbon through the small slot at the rear of the side cover**, then push the side cover into its seat until it stops: two M3×10 countersunk screws from the right, two from below, 0.2 Nm. Lay the cables so that
   no wire sits on an edge.
6. Six rubber feet.
7. Lower the finished drive lever from above. Plug the sensor cable in while the lever still stands on the edge, then lower it fully. Four M3×10 countersunk screws from above through the panel, four from below through
   the floor into the frame, 0.2 Nm.
8. Set the detent springs from below (see lever mechanism).

## Control module

Side cover off.

1. **Thread the free end of the left ribbon through the small slot at the rear of the left wall**, before the two modules touch.
2. Screw the control module to the left module: four M3×10 socket head screws with washers from inside, into the side cover of the left module, 0.2 Nm.
3. Only if the desk slides: ballast box onto the floor, four M3×10 countersunk screws from below. Fill it with steel balls, lid on, four M3×10 countersunk screws, all 0.2 Nm.
4. Power board: lower it about 11 mm in front of its place, a ledge of the rear wall is above it, then slide it back onto its four posts. Its two USB-C sockets stand just behind the openings POWER and DATA of the rear wall. Four M2×6 from above, the two rear ones with a ball-end key. Plug the power cable and the USB cable in.
5. Tie the left ribbon, the power cable and the USB cable to the bridge of the left wall. Leave the loops free.
6. Right ribbon: **thread the end for the node board through the small slot of the side cover.** Tie it to the side cover. Then push the side cover into its seat: two M3×10 countersunk screws from the right, two from below, 0.2 Nm.
   Six rubber feet.
7. Display unit: hold it above its place, lead its two cables down into the module, and lower it: the two guides at its front corners slide down inside the side walls. Two M3×10 countersunk screws from the rear, 0.2 Nm.
8. Set the button panel with its rear edge on the housing, front edge up, and plug in: left ribbon into **J1, BUS LEFT**, right ribbon into **J2, BUS RIGHT**, power into J4, display into J3, knobs into J5, USB into the Pico.
   The names are printed next to the plugs.
9. Lower the panel. The loops slide down beside the walls. Four M3×10 countersunk screws, 0.2 Nm.

## Right lever module

Side cover off.

1. **Thread the free end of the right ribbon through the small slot at the rear of the left wall**, before the two modules touch.
2. Screw the module to the control module: four M3×10 socket head screws with washers from inside, 0.2 Nm. The lower rear screw cannot be reached past the node board, so the board must not be in yet.
3. Node board with both DIP poles off. Ribbon into **J1, BUS IN**, sensor cable into J5.
4. Start plate with its cable into J3, side cover, feet, brake lever: as the left module, steps 4 to 8. No ribbon goes through this side cover.
5. Right end cheek: four M3×10 countersunk screws from outside, 0.2 Nm.

## First use

1. Plug the USB-C charger (20 V, 3 A) into POWER. The screen lights up. Plug the cable from the computer into DATA. With a Pico 2 W the desk works over Wi-Fi as well, after DragonBridge has been connected with this cable once.
2. Install DragonBridge, connect the desk and turn on External input in SimRail: [root README](../../README.md#get-started). The profile for this desk is `impuls2-desk`. It sets the language of the desk, too; without the app: Settings, Język / Language.
3. Calibrate both levers on the screen (Settings). **Push the lever firmly against both stops**, past the ridge of the emergency brake: the places of full brake and emergency brake are counted from there. How a drive lever and a brake lever are calibrated: [src-firmware/README.md](../../src-firmware/README.md#web-configurator).
4. Press every button once and check in the app that it does what its legend says.

## Service

**Once a year**, and after the first summer: unplug the desk and leave the drive lever forward and back. If it sinks, the friction pad is worn: turn its set screw further in (step 10 of the lever mechanism).

| Job                             | What has to come off                                                                                                                                                                         |
| ------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Main board, Pico                | USB unplugged, four screws of the button panel, front edge up. The cables are long enough to open it by 70° and unplug them                                                                  |
| Power board                     | the button panel and the display unit (two screws at the rear), then four screws                                                                                                             |
| Display, knobs                  | the button panel first, then two screws at the rear, lift the display unit by up to 60 mm and unplug its two cables                                                                          |
| Grip                            | colour cap and M8 screw                                                                                                                                                                      |
| Spring force                    | nothing, a 2.5 mm key from below                                                                                                                                                             |
| Lever, sensor                   | four panel screws, four floor screws, lift by up to 75 mm, unplug the sensor cable                                                                                                           |
| Detent segment                  | lever out, adjuster back, sensor bracket off (two M3×12), lever at 0: two screws out through the holes in the frame, then lever tilted 25 to 40°, arm pushed down, segment out to the front  |
| Side cover                      | everything to the right of this module (before a lever module on the right comes off, its button plate has to be out), then the two right panel screws, two side screws and two floor screws |
| Node board, button plate        | the side cover of its module, as above. The button plate lifts by 50 mm before its cable has to come off                                                                                     |
| A module off its left neighbour | its node board and its button plate out first: they stand in front of the two rear joint screws                                                                                              |
| Bearing                         | lever out and taken apart                                                                                                                                                                    |

A module in the middle cannot be pulled out alone. Take the desk apart from the right end; the levers can stay in.
