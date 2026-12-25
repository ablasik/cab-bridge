# Printing and assembly

## Safety

- Unplug USB before you open the desk. The levers carry 20 V.
- **A lever can move by itself.** Keep fingers out of the slot of the lever panel while the desk has power, most of all during the full check: the stem closes it to 3 mm at both ends.
- If the desk got wet, smells or gets hot: unplug it and look for the reason before you use it again.
- Never leave a desk of black PETG in the sun behind a window. The panel gets to about 62 °C, with all lamps lit 68 °C, and PETG turns soft at 66 °C.

## Order of the whole desk

The order matters: some screws can only be reached before other parts are in. Directions are seen from the driver: left, right, front (towards the driver), rear. Checked on the model, not yet tried on printed parts. The torques, the solid rotor and the warning about the sun are calculated, not measured: [prototypes/mechanics-check](../../prototypes/mechanics-check/README.md).

1. Print the test pieces, then the parts, and melt in all inserts.
2. Solder the boards, make the cables (`CABLES.md`), load the firmware and check the boards on the bench (`WIRING.md`).
3. Build both lever mechanisms, the control panel, the display unit and the two button plates on the bench.
4. Left lever module, then the control module, then the right lever module. Each one is closed before the next is screwed to it.
5. First use.

## Tools

- A tap M5, a caliper, a spring scale or a weight of 280 g
- Hex keys 1.5, 2, 2.5, 4 and 6 mm, the 1.5 mm key with an arm of 45 mm or more and as a ball-end driver of 100 mm. A small torque wrench for the 6 mm key helps with the grip screw (about 2 Nm)
- Spanners or sockets: 5.5 mm (M3 nuts), 10 mm (encoder nuts, nut of the axle), 13 mm (M8 nuts), 19 mm (button nuts)
- Bench vice (ribbon sockets), side cutters, flush cutters, wire stripper, knife, sharp scissors
- Soldering iron, solder, flux, an insert tip of 5.8 mm or less
- Isopropanol, magnifier, needle, multimeter
- Heat gun or lighter for the heat-shrink tube
- Crimping tool for Molex Micro-Fit (20 V and motor cables), and for JST PH only with way B of `CABLES.md`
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

| File in `print/`               | Pieces | g each | Time each | Settings                            |
| ------------------------------ | ------ | ------ | --------- | ----------------------------------- |
| `housing-x2.step`              | 2      | 335    | 8 h 01    | brim 4 mm                           |
| `side-cover-x2.step`           | 2      | 63     | 1 h 34    | brim 4 mm                           |
| `control-housing.step`         | 1      | 441    | 10 h 39   | brim 4 mm                           |
| `control-side-cover.step`      | 1      | 66     | 1 h 36    | brim 4 mm                           |
| `control-top.step`             | 1      | 97     | 3 h 09    | brim 4 mm, supports everywhere, 20° |
| `end-cheek-r.step`             | 1      | 78     | 1 h 28    | brim 4 mm                           |
| `end-cheek-l.step`             | 1      | 78     | 1 h 28    | brim 4 mm                           |
| `frame-x2.step`                | 2      | 136    | 3 h 29    | -                                   |
| `rotor-x2.step`                | 2      | 130    | 2 h 25    | infill 100 %                        |
| `guide-x2.step`                | 2      | 9      | 0 h 15    | -                                   |
| `lever-sensor-bracket-x2.step` | 2      | 19     | 0 h 36    | -                                   |
| `motor-sensor-holder-x2.step`  | 2      | 6      | 0 h 27    | -                                   |
| `motor-magnet-cap-x2.step`     | 2      | 0.6    | 0 h 04    | -                                   |
| `friction-pad-x2.step`         | 2      | 0.3    | 0 h 03    | -                                   |
| `sensor-bracket-x2.step`       | 2      | 11     | 0 h 28    | -                                   |
| `magnet-cap-x2.step`           | 2      | 3      | 0 h 08    | -                                   |
| `driver-collar-x2.step`        | 2      | 1      | 0 h 06    | -                                   |
| `magnet-cap-nut-x2.step`       | 2      | 2      | 0 h 10    | -                                   |
| `spacer-x6.step`               | 6      | 0.7    | 0 h 03    | -                                   |
| `stem-h60-x2.step`             | 2      | 13     | 1 h 06    | brim 5 mm                           |
| `grip-g3-t.step`               | 1      | 38     | 1 h 05    | brim 4 mm, supports everywhere, 20° |
| `grip-g3-cap.step`             | 1      | 1      | 0 h 05    | -                                   |
| `grip-g2-ball.step`            | 1      | 24     | 0 h 44    | brim 4 mm                           |
| `grip-g2-cap.step`             | 1      | 1      | 0 h 05    | -                                   |
| `panel-n1-impuls-drive.step`   | 1      | 34     | 0 h 58    | -                                   |
| `panel-n7-train-brake.step`    | 1      | 34     | 0 h 58    | -                                   |
| `panel-n8-control.step`        | 1      | 52     | 1 h 29    | -                                   |
| `direction-plate.step`         | 1      | 12     | 0 h 28    | -                                   |
| `start-plate.step`             | 1      | 12     | 0 h 28    | -                                   |
| `display-plate.step`           | 1      | 26     | 0 h 53    | -                                   |
| `display-holder-x4.step`       | 4      | 0.7    | 0 h 04    | -                                   |

Together 2460 g and 63 h 51 for the desk of three modules, without the time for changing plates.

Test pieces and the optional ballast box:

| File in `print/`                | Pieces | g each | Time each | Settings |
| ------------------------------- | ------ | ------ | --------- | -------- |
| `test-t1-bearing-seats.step`    | 1      | 26     | 0 h 51    | -        |
| `test-t2-stem-sockets.step`     | 1      | 19     | 0 h 38    | -        |
| `test-t3-nuts-and-inserts.step` | 1      | 19     | 0 h 36    | -        |
| `test-t4-belt-and-fits.step`    | 1      | 32     | 1 h 03    | -        |
| `optional-ballast-box.step`     | 1      | 72     | 1 h 52    | -        |
| `optional-ballast-lid.step`     | 1      | 32     | 0 h 39    | -        |

<!-- end: printed -->

## Inserts

M3 brass inserts, pressed into the plastic with a soldering iron at about 240 °C until they are flush. Do this before anything else is fitted.

**M3 screws in inserts: 0.2 Nm, no more.** 0.5 Nm can already pull an insert out. Without a torque driver: push with one finger at the end of the long arm of the key, 5 to 6 cm from the screw, no harder than a full 0.33 l can weighs (360 g). Try that push on a kitchen scale first.

| Printed part        | Pieces | Inserts each | Used by                                                                |
| ------------------- | ------ | ------------ | ---------------------------------------------------------------------- |
| Housing             | 2      | 4            | 2 left panel screws, 2 side cover screws                               |
| Side cover          | 2      | 8            | 4 module joint or cheek screws, 2 right panel screws, 2 floor screws   |
| Control housing     | 1      | 6            | 2 left panel screws, 2 side cover screws, 2 screws of the display part |
| Control side cover  | 1      | 8            | as Side cover                                                          |
| Frame               | 2      | 13           | 5 floor screws, 4 panel lugs, 2 for each sensor bracket                |
| Motor sensor holder | 2      | 1            | belt tension: from the front, until it meets the step                  |

Together 66, and 8 more for the optional ballast box.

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

1. All inserts are in the bare parts.
2. Press the two 608 bearings into the frame from outside, one from each side. **The left one until it meets its floor**, it takes the push of the friction pad. **Leave the right one 0.5 mm proud**: pressed in fully, it leaves no room for the rotor with its two spacers. The axle nut pulls it to its place later.
3. From above into the middle of the frame, then sideways into their seats: spacers left and right with their narrow collar towards the bearing, and the friction pad into the left wall below the axle. The pad cannot go in later.
4. Prepare the small parts:
    - M8 lock nut into the rotor, its M8 washer on top, both held with a little grease: they can slide out of line with the hole. M3 nut into the slot next to it.
    - Angle sensor board (`sensor`, AS5600) onto its bracket with four M2×6 and M2 washers, its chip towards the lever and the plug J1 down.
    - One `haptic-sensor` board onto the lever sensor bracket, the other onto the motor sensor holder, two M2×6 with M2 washers each, the chip towards its magnet.
    - A drop of cyanoacrylate gel into the pocket of each magnet cap, then the magnet: `magnet-cap` for the head of the axle, `magnet-cap-nut` for its nut, `motor-magnet-cap` for the motor.
5. **Belt onto the wheel of the rotor first**, the wall behind the wheel is closed above it. Feed the free end of the belt down into the frame and to the rear through the opening in the right wall, then lower the rotor. The axle, the 8×50 shoulder screw, comes from the right (4 mm key). On the left: the third spacer, its collar also towards the bearing, M6 washer, M6 lock nut. Tighten only until nothing rattles: a hard pull crushes the plastic spacers. The rotor must turn freely, without play to the left and right. If it rubs, a spacer is too thin: print the two inner ones again.
   Then the M3×10 set screw of the rotor from the rear, with the long arm of a 1.5 mm key.
6. Pulley onto the motor shaft, **the middle of its teeth 17.65 mm from the face of the motor**, one of its two set screws on the flat of the shaft. **Measure the pulley before you use it:** hub and flange up to 17 mm across, from the middle of the teeth 4.2 to 4.75 mm to the front end and at most 15 mm to the hub end. Its front end then stands 21.85 to 22.4 mm from the motor, and 25.35 mm minus this figure is the gap between magnet and chip. When it is tight, take the tightest cap variant of T4 that still goes on. Put glue on the flat of the shaft and on the front face of the pulley, none on its set screws. Press the motor magnet cap on until its disc lies on the pulley, turn it against the flat of the shaft and hold it until the glue is hard. **It must not turn later, not even a little:** 2° take the force away from the motor, and the desk does not find every small turn.
7. **Motor sensor holder first**, with its board on, straight down from above: later the pulley is in its way. Then the motor from the left through frame and holder, belt over the pulley, three M3×14 with washers from the right. Hold the loose belt aside while the holder goes down. The fourth hole, behind the belt, stays empty. Leave the screws loose. A pulley of more than 15 mm across: slip the belt over it with the motor pushed forward, before its collar enters the slot.
8. **Tension the belt** with the M3×30 and its washer from the rear: 280 g, pressed at right angles on the middle of the upper strand (spring scale, or tilt the frame until the strand lies level and hang a weight on it), must move it by 1.3 mm (41 N in each strand). Not tighter: the shaft of the motor carries both strands. Tighten the two motor screws that can be reached (upper rear, lower front), take the M3×30 out, tighten the third (lower rear), and put the M3×30 back until it touches. The motor screws get 0.3 Nm. **Tighten them again after a day and after the first warm hour**, the plastic settles. The lower rear one needs the M3×30 out each time.
9. Push both magnet caps of the axle on **up to their stop**, the left one until the end of the axle sits in its bore, and tighten their M3×5 set screws, **the left one now, its bracket covers it later**. Angle sensor bracket from the right. Lever sensor bracket from the left over the ring of the frame, it must lie flat. Two M3×12 with washers each, 0.2 Nm. Push the sensor board to the middle of its play before its M2 screws are tight. Each magnet of a `haptic-sensor` stands 3 mm in front of its chip (2.5 to 4 mm) and within 0.5 mm of its middle.
10. Black guide into the lever panel from below, panel onto the frame, four M3×12 socket head screws with washers through the lugs, 0.2 Nm.
11. Stem with the wide key down, grip, M8 washer, two disc springs stacked the same way round with the wide edge down, M8×100 screw, colour cap. The nut is a lock nut and brakes the screw: feel how much it needs to turn, then tighten 2 Nm more than that: a push of 2 kg, 10 cm out on the key.
    **Tighten this screw again after a week**: the plastic settles.
12. Spring plunger M5 (1.5 mm key) into the left wall, before the lever goes into its housing, later the wall is in the way. Cut the thread with the M5 tap first, by hand and straight. Turn the plunger in until its pin touches the friction pad, then on until the spring scale shows **0.6 N at the grip, 0.5 to 0.7 N are right**. That holds the lever up to 37°, with the ball grip everywhere. One turn adds 0.2 to 0.4 N. **From 0.8 N on it is too much:** the lever may stop beside its position, and with still more it no longer springs back by itself. Never more than 2.5 turns after the first touch: then the spring is solid. **Both levers need it:** without power nothing else holds the weight of the lever, and a drive lever that sinks forward gives more power.

## Boards

JLCPCB fits every part but the buttons, the encoders and the DIP switches. Solder the DIP switches now, the word ON on the side away from the dot. The buttons and encoders come last, in their panels (see below). Clean the flux off. Which part goes where and which way round: `WIRING.md`.

Load the firmware into the Pico through its own USB socket, with the desk's USB-C cable unplugged, before it goes onto the board: [src-firmware/README.md](../../src-firmware/README.md).

**Haptic boards:** each needs its first firmware through SERVICE, on the bench, with nothing else plugged in. Hold BOOT while you plug the USB cable in, then copy `dragonbridge-haptic.uf2`. Later updates come from the desk.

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
3. Middle socket of the ribbon into **J2, BUS OUT**, sensor cable into J5. The short end runs along the right wall to the haptic board.
   **Haptic board:** both poles of its switch MODULE NO off. Press the driver collar over its two sockets and push the driver module in: it goes in one way only. Plug in the short end of the ribbon (BUS, folded upwards, wire 1 at contact 1), the 20 V cable, MOTOR, MOTOR SENSOR and LEVER SENSOR. Then the board onto its four posts in front, SERVICE to the rear, four M2×6 with a long key. **Later the plugs are reached only with the lever unit out.**
4. Direction plate into the window: two hooks behind the left edge, fold the plate down, two M2×6 from inside into its right edge. Its cable goes into **J3**, the upper of the two equal plugs J3 and J4,
   while the side is still open. Tie it to the bridge of the left wall and tie the sensor cable to the bridge of the side cover now, later there is no room for the hand. Leave the loops free.
5. **Thread the free end of the ribbon through the small slot at the rear of the side cover, and the free end of the 20 V cable through its large opening**, then push the side cover into its seat until it stops: two M3×10 countersunk screws from the right, two from below, 0.2 Nm. Lay the cables so that
   no wire sits on an edge.
6. Six rubber feet.
7. The finished drive lever from above, its front turned up, the motor end first. Plug in on the way down: motor and motor sensor while the unit is above the opening, angle sensor and lever sensor when it is about 53 mm above its place. Then lower it fully, the last 7 mm straight down. Four M3×10 countersunk screws from above through the panel, five from below through
   the floor into the frame, 0.2 Nm: lay the module on its side for them, the right module together with the desk.

## Control module

Side cover off.

1. **Thread the free end of the left ribbon through the small slot at the rear of the left wall, and the left 20 V cable through the large opening**, before the two modules touch.
2. Screw the control module to the left module: four M3×10 socket head screws with washers from inside, into the side cover of the left module, 0.2 Nm.
3. Only if the desk slides: ballast box onto the floor, four M3×10 countersunk screws from below. Fill it with steel balls, lid on, four M3×10 countersunk screws, all 0.2 Nm.
4. Power board: lower it about 11 mm in front of its place, a ledge of the rear wall is above it, then slide it back onto its four posts. Its two USB-C sockets stand just behind the openings POWER and DATA of the rear wall. Four M2×6 from above, the two rear ones with a ball-end key. Plug the power cable, the USB cable and the two 20 V cables in: LEVER 1 (J5) goes to the left lever, LEVER 2 (J6) to the right one. The firmware finds swapped cables and leaves both levers off.
5. Tie the left ribbon, the power cable and the USB cable to the bridge of the left wall. Leave the loops free.
6. Right ribbon: **thread the end for the node board through the small slot of the side cover, and the free end of the right 20 V cable through its large opening.** Tie it to the side cover. Then push the side cover into its seat: two M3×10 countersunk screws from the right, two from below, 0.2 Nm.
   Six rubber feet.
7. Display unit: hold it above its place, lead its two cables down into the module, and lower it: the two guides at its front corners slide down inside the side walls. Two M3×10 countersunk screws from the rear, 0.2 Nm.
8. Set the button panel with its rear edge on the housing, front edge up, and plug in: left ribbon into **J1, BUS LEFT**, right ribbon into **J2, BUS RIGHT**, power into J4, display into J3, knobs into J5, USB into the Pico.
   The names are printed next to the plugs.
9. Lower the panel. The loops slide down beside the walls. Four M3×10 countersunk screws, 0.2 Nm.

## Right lever module

Side cover off.

1. **Thread the free end of the right ribbon through the small slot at the rear of the left wall, and the right 20 V cable through the large opening**, before the two modules touch.
2. Screw the module to the control module: four M3×10 socket head screws with washers from inside, 0.2 Nm. The lower rear screw cannot be reached past the node board, so the board must not be in yet.
3. Node board with both DIP poles off. Ribbon into **J1, BUS IN**, sensor cable into J5.
4. Start plate with its cable into J3, side cover, feet, brake lever: as the left module, steps 4 to 7, with the haptic board as in step 3. No ribbon goes through this side cover.
5. Right end cheek: four M3×10 countersunk screws from outside, 0.2 Nm.

## First use

1. Plug the USB-C charger (20 V, 3 A) into POWER. The screen lights up. Plug the cable from the computer into DATA. With a Pico 2 W the desk works over Wi-Fi as well, after DragonBridge has been connected with this cable once.
2. Install DragonBridge, connect the desk and turn on External input in SimRail: [root README](../../README.md#get-started). The profile for this desk is `impuls2-desk`. It sets the language of the desk, too; without the app: Settings, Język / Language.
3. Calibrate both levers on the screen (Settings). **Push the lever firmly against both stops**, past the ridge of the emergency brake: the places of full brake and emergency brake are counted from there. How a drive lever and a brake lever are calibrated: [src-firmware/README.md](../../src-firmware/README.md#web-configurator).
4. **Keep speakers 20 cm away from the left side of the desk**, and no phone or headphones against it: their magnets turn the angle that the left lever sensor sees, and the motor goes off. After moving a speaker run the full check again.
5. Start the **full check** of each lever in its settings, on the screen or in DragonBridge: hands off, the lever moves from stop to stop for 20 s and learns its motor. Then the lever has its clicks.
6. Press every button once and check in the app that it does what its legend says.

## Service

**Once a year**, and after the first summer: unplug the desk and leave each lever at 30° forward and 30° back. If it sinks, the pad is worn: turn its spring plunger further in, to 0.6 N. Run the full check: when it reports the belt, tension it again.

| Job                             | What has to come off                                                                                                                                                                                                                            |
| ------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Main board, Pico                | USB unplugged, four screws of the button panel, front edge up. The cables are long enough to open it by 70° and unplug them                                                                                                                     |
| Power board                     | the button panel and the display unit (two screws at the rear), then four screws                                                                                                                                                                |
| Display, knobs                  | the button panel first, then two screws at the rear, lift the display unit by up to 60 mm and unplug its two cables                                                                                                                             |
| Grip                            | colour cap and M8 screw                                                                                                                                                                                                                         |
| Lever unit                      | four panel screws, five floor screws. 7 mm straight up, then back and up with the front turned up by about 40°. Unplug the angle sensor and the lever sensor at about 53 mm, motor and motor sensor above the opening                           |
| Driver module, haptic board     | the lever unit, and the 20 V off first. The two front screws of the haptic board need the 100 mm ball-end driver, 25° off their axis                                                                                                            |
| Belt                            | the lever unit, on the bench: spring plunger two turns out, both sensor brackets and magnet caps, axle with its nut and the rotor set screw, M3×30 and motor screws loose. Then steps 5 to 9 and 12 of the lever mechanism again, and calibrate |
| Motor                           | the lever unit, M3×30 and three motor screws. The motor comes out to the left with its pulley and cap                                                                                                                                           |
| Sensor boards, spring plunger   | the lever unit                                                                                                                                                                                                                                  |
| Side cover                      | everything to the right of this module (before a lever module on the right comes off, its button plate has to be out), then the two right panel screws, two side screws and two floor screws                                                    |
| Node board, button plate        | the side cover of its module, as above. The button plate lifts by 50 mm before its cable has to come off                                                                                                                                        |
| A module off its left neighbour | its node board and its button plate out first: they stand in front of the two rear joint screws                                                                                                                                                 |
| Bearing                         | the lever unit, spring plunger two turns out, then taken apart. Step 12 again at the end                                                                                                                                                        |

A module in the middle cannot be pulled out alone. Take the desk apart from the right end; the levers can stay in.
