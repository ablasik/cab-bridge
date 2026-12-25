# Haptic lever: the interface between mechanics, boards and firmware

Both lever modules of the desk carry a motor in place of the printed detents. This page fixes what the parts must agree on. The reasons and the calculations are in [`prototypes/haptic-lever`](../../prototypes/haptic-lever/README.md). Nothing here has run on hardware.

## What each lever module contains

| Part                  | Type                                                                                                           |
| --------------------- | -------------------------------------------------------------------------------------------------------------- |
| motor                 | MOONS' MS17HD2P4100, NEMA 17, 39.8 mm long                                                                     |
| belt                  | Gates 2GT, 6 mm, pulley 20 teeth on the motor, 60 teeth on the rotor (3:1)                                     |
| driver                | Watterott SilentStepStick TMC5160 in a socket, StealthChop, changed by hand                                    |
| haptic board          | RP2350A with 16 MB of flash, one per module                                                                    |
| fast sensors          | two equal `haptic-sensor` boards with an MA600A: one at the motor shaft, one at the left end of the lever axle |
| node board and AS5600 | unchanged. **The main processor reads the angle for the game from the AS5600, never through the haptic board** |

- The hard stops behind ±40° and the friction pad with its spring plunger stay mechanical. The motor makes the clicks, the spring-back and a soft stop in front of the hard one.
- The force at the grip is at most 8 N by software. The parts without a register hold a wrong program to 11.2 N for a moment and 10.0 N lasting (simulated).
- The right module is the same as the left one, only moved, not mirrored: the same prints, boards and directions of motor and sensors on both sides.
- Frame, rotor, motor and belt are one unit. It is built and tensioned on the bench with a closed belt and comes out through the opening of the lever.
- Each strand of the belt has 41 N, so the slack one stays tight up to 11 N at the grip. The shaft of the motor carries 81 N, 2.8 times the 29 N MOONS' allows for 20 000 hours at 1000 rpm. The lever turns it by less than one turn per throw, so the bearing never sees that life.

## Space

Axes of a lever module: x to the right, y to the rear, z up, zero in the middle at the height of the axle, which lies at y = -16. The belt (Gates 252-2MGT3-6, closed) runs beside the disc of the rotor, at x 13.65.

| Part                                                                                      | x           | y            | z                                                   |
| ----------------------------------------------------------------------------------------- | ----------- | ------------ | --------------------------------------------------- |
| motor, shaft at y 61.51, z -35; tensioning moves it by -3.3 to +1.7 in y                  | -43.8 to -4 | 40.4 to 82.7 | -56.2 to -13.9                                      |
| haptic board, flat on posts on the floor in front of the frame, top of the board at z -52 | -32 to 32   | -115 to -71  | plugs and driver module up to 32 mm above the board |
| motor sensor board, chip side at x 27.9, looks to the left, plug upwards                  | from 27.9   | middle 61.5  | middle -35                                          |
| lever sensor board, chip side at x -40.8, looks to the right, plug downwards              | from -40.8  | middle -16   | middle 0                                            |

- **Haptic board:** 64 × 44 mm, 1.6 mm thick, four layers with two full ground areas inside, because tracks on the back of a two-layer board cut the ground under the processor into islands. Four screw holes 4 mm from both edges of each corner, the same hole and screw as the node board. A point (u, v) of the layout in `boards.py` lies at x = u, y = -93 + v of the module. BUS sits at the right wall (x 26.7), where the ribbon runs, 20 V (x -27.5) and MOTOR (x -20.5) at the left. Both sensor plugs stand upright at the front edge (y -111.2). SERVICE and the switch for the module number sit at the rear edge (y -71).
- **`haptic-sensor`:** 26 × 26 mm, the chip in the middle, two holes for M2×6 at (-9.5, +9.5) and (+9.5, -9.5) from it. All parts sit on the chip side, at most 4.5 mm high; within 6 mm of the middle only the chip and capacitors up to 1 mm high. The back is flat. The plug lies at the middle of one edge and opens outwards. The magnet (6 × 2.5 mm, diametric) sits 3 mm in front of the chip (2.5 to 4 mm are allowed) and within 0.5 mm of its middle.
- The driver module needs 16 mm above the board and 6 mm more to be pulled out. A printed collar around its socket lets it in one way only.

## Plugs of the haptic board

| Plug                       | Type                                                | Contacts                                                                                                                                                       |
| -------------------------- | --------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| BUS                        | box header 2×5, as on the node board                | the ribbon of the desk with one more plug pressed on. The node board does not change                                                                           |
| 20 V                       | Molex Micro-Fit 3.0, 2 contacts, upright            | 1: +20 V, 2: ground, as J5 and J6 of the power board                                                                                                           |
| MOTOR                      | Molex Micro-Fit 3.0, 4 contacts in one row, upright | A+, A-, B+, B-. Never JST PH: the angle sensor of the desk has a PH plug with four contacts                                                                    |
| MOTOR SENSOR, LEVER SENSOR | JST GH, 6 contacts, locked, on both ends            | 3.3 V, ground, CS, SCK, MISO, MOSI. Never JST PH with 6 contacts: the motor itself has that socket, and its lead would put the motor supply on the sensor chip |
| SERVICE                    | USB-C, data and 3.3 V supply for the bench only     | first programming, with BOOT and RESET buttons. It never feeds the ribbon or the motor                                                                         |

- **The 3.3 V of the board come from the 5 V of the ribbon (pin 9) through a regulator of its own**, not from the 3.3 V of the Pico, which supplies all other modules.
- Everything behind the 20 V plug bears 21.5 V and more, the clamp starts above 21.5 V. It gets about 15 V at the full limit of 0.23 A.
- Lead of the motor, from its PH socket to MOTOR: 1 to A+, 3 to A-, 4 to B+, 6 to B-; 2 and 5 are empty.
- On the power board R25 and R29 are 43 kΩ, so that LEV_OK stays below 5.5 V when the clamp of the haptic board works.
- No more than 20 µF hang on the motor supply, the capacitor of the driver module included.

## Pins of the RP2350A

| Pin                    | Net                                                                                                                |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------ |
| GP2, GP3, GP4, GP5     | driver SCK, SDI, SDO, CS. GP4 (SDO) takes the pull-up: the pull-down of the RP2350 does not hold (erratum E9)      |
| GP6                    | heartbeat of the bus                                                                                               |
| GP7                    | heartbeat of the motor                                                                                             |
| GP8, GP9               | module number, poles 1 and 2, closed to ground                                                                     |
| GP10                   | the driver module is seated (its second ground pin), through 2.2 kΩ                                                |
| GP12, GP13, GP14, GP15 | lever sensor MISO, CS, SCK, MOSI                                                                                   |
| GP16, GP17, GP18, GP19 | motor sensor MISO, CS, SCK, MOSI                                                                                   |
| GP20, GP21             | SDA, SCL                                                                                                           |
| GP25                   | state lamp                                                                                                         |
| GP26                   | motor supply, 82 kΩ over 10 kΩ                                                                                     |
| GP27                   | supply current of the driver over 0.33 Ω, more would lift the ground of the module until its VIO falls below 3.0 V |

## Safety without software

- One half of a 74HC123 holds EN of the driver low only while GP7 keeps toggling, the other half keeps the board on the I2C bus only while GP6 keeps toggling, with a rising edge at least every 0.8 ms. A hung processor loses the motor and leaves the bus free.
- The 20 V reach the driver only while it is seated. The clamp stands in front of the switch.
- 1 kΩ in EN, SDI, SCK, CS and SDO protect the driver while it has 3.3 V and no 20 V, and both sides when it is put in the wrong way round.
- The motor switches off when both fast sensors differ by 0.5° of the lever more than the stretch of the belt explains: a magnet that turned on its shaft would turn the force round.
- After power-up motor and bus are off.

## Bus

- The haptic board is an I2C target at 0x30 plus the number of the module, on the ribbon of its side. A ribbon with a haptic board runs at 100 kHz.
- The register map lives in one header that both firmwares include. It carries a protocol version, a counter that shows life, state and reason of the last fault, both angles, the permission, the table of the feel and the position wanted by the game.
- The main firmware switches the 20 V of a side on only with the 20 V contract and V20_OK, and only for a side where a haptic board answers. Before it tries again after a fault it holds LEV_EN off for at least 0.5 s.
- The board switches its motor off by itself when the voltage falls too low, when no permission arrives for a short time, and on every fault of a sensor, coil or belt.
- **Without a healthy haptic board** the lever stays usable. A position that should spring back counts as its rest position when that means more brake or less power, otherwise the real angle counts, so a hand can still brake, the screen names the reason, and an emergency brake stays applied until the lever is moved out of it by a healthy module or by a hand.
