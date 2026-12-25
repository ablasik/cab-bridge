# From the rig to the desk, on paper

Could a haptic lever live in the desk? Power, bus and space, worked out from the files in `hardware/platform`. Nothing in the desk was changed, nothing here is measured. The answer is on the [last page](#decision).

## 1. Power

**The desk asks the charger for 20 V and 3 A. Each haptic lever gets 20 V over its own locked cable, behind its own limit of 0.23 A.** What was built from this page is in `hardware/platform/HAPTIC.md`, which is right where both differ.

### What there is

|                                              | Figure                                                         | Source                                                                                                                     |
| -------------------------------------------- | -------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| IKEA SJÖSS 65 W, one USB-C socket, 79.99 PLN | 5, 9, 12 and 15 V at 3 A, 20 V at 3.25 A, PPS 5 to 16 V at 3 A | [manual AA-2584284-1](https://www.ikea.com/pl/pl/manuals/sjoess-65-w-ladowarka-usb-z-1-portem__AA-2584284-1-2.pdf), page 2 |
| an ordinary USB-C cable                      | 60 W, that is 20 V at 3 A. More needs a 240 W cable            | [USB-IF](https://www.usb.org/cable_connector): every certified cable is marked 60 W or 240 W                               |

So **60 W** is the ceiling, 3 A at 20 V. The last 5 W of the charger would need a special cable, and nothing here wants them.

### What everything takes at once

From `desk.py`, at the socket:

|                                                   | W        |
| ------------------------------------------------- | -------- |
| 24 lamps at 20 mA                                 | 6.7      |
| Pico and display                                  | 1.4      |
| gauge module, 0.2 A at 5 V                        | 1.1      |
| two haptic levers at their limit                  | 9.2      |
| their processors and sensors (assumed 0.5 W each) | 1.2      |
| **together**                                      | **19.6** |
| **left of 60 W**                                  | **40.4** |

That is the worst case with every limit reached, 1.0 A. Two levers held in the strongest click take about 2.7 W with their drivers.

### Why 20 V for the motor

The limiter and a diode take 2.5 V, so the driver gets about 17.5 V.

|                                                                 | 9 V       | 15 V         | **20 V**      |
| --------------------------------------------------------------- | --------- | ------------ | ------------- |
| voltage at the driver against the 10 V that 8 N at 5 rad/s need | 0.6 times | 1.2 times    | **1.7 times** |
| lowest voltage in a quick pull (the driver needs 10 V)          |           | 9 V, too low | **14 V**      |
| one step of the driver                                          | 0.06 N    | 0.12 N       | 0.17 N        |
| hiss of an awake lever, worst place                             |           | 0.10 N       | 0.11 N        |
| power of the charger                                            | 27 W      | 45 W         | **60 W**      |

- **15 V would give finer steps, but not more silence.** The hiss comes from the sensors, and the program passes the rest of each rounding on to the next step.
- PPS up to 16 V has the same trouble as 15 V, not every charger has it, and the maker of the power chip U1 (STUSB4500) names three fixed profiles and no PPS.
- **Heat** in the motor does not depend on the voltage, only on the force.
- 20 V are not the limit of any part here: the module stands 35 V, the capacitor 50 V.

### The force

**8 N instead of 4.5 N.** The strongest click of today keeps nearly half in reserve. Two reasons set the figure:

- **Heat beside PETG.** The motor may take 2 W on average over a minute, that is about 24 K above the air in the housing (85 cm², 10 W/m²K, assumed). This holds 6.9 N for ever and 8 N for less than a minute.
- **Fingers.** The desk stands 12 N, and a lever must not pinch harder than a hand would push it. 8 N keeps a third of distance. Even a wrong program gets no more than 11.2 N for a moment and 10.0 N lasting: the limiter lets 0.23 A through, and the capacitor behind it is small (see [RIG.md](RIG.md#what-makes-it-safe-without-software)).

### What the power board must do

| Part                           | Today                                              | Needed                                                                                                                                                                                                                                                                                                                                                                                                                      |
| ------------------------------ | -------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| U1, contract                   | asks for 9 V 1.5 A, has 20 V in its factory memory | 20 V 3 A. Everything at the input must stand 20 V, which is a rule already                                                                                                                                                                                                                                                                                                                                                  |
| U2, 5 V                        | step-down, up to 28 V                              | stays                                                                                                                                                                                                                                                                                                                                                                                                                       |
| U3, 12 V for the lamps         | can only step **up**, 20 V would destroy it        | a step-**down** converter, for example TI LMR33630ADDAR: 3.8 to 36 V, 3 A, 1.27 mm between its legs                                                                                                                                                                                                                                                                                                                         |
| Q2                             | switches the lamps' supply                         | stays, for 20 V                                                                                                                                                                                                                                                                                                                                                                                                             |
| new: one output for each lever |                                                    | **a limiter that cannot be programmed**: LM317 with 5.6 Ω as 0.23 A current source, and a Schottky diode that lets nothing back. In front of it a P-channel MOSFET with a 15 V Zener diode in its gate line, so that it is off below about 17 V **by itself**, and a transistor for the Pico. Not drawn or simulated yet. It replaces the electronic fuse TPS26600, which has fine legs and is sold out until February 2027 |
| new: plug for each lever       |                                                    | Molex Micro-Fit 3.0, 2 contacts, locked. 43650-0200 on the board, 43645-0200 on the cable                                                                                                                                                                                                                                                                                                                                   |

- **The cable of a lever**: two wires, 0.5 m, AWG 26 or thicker, loses 0.05 V. Contacts 3 mm apart and a housing of its own: it fits no 3.3 V or 5 V socket of the desk, those are JST PH (2 mm) and ribbon plugs (2.54 mm). Nothing changes on the ribbon, and pin 9 stays free.
- **What comes back.** A pull returns up to 3.5 W for a moment. The diode lets nothing back to the charger. In the module sits a clamp at 20 V, 5 W. It takes 0.2 W on average when somebody shakes the lever as fast as a hand can. **No large capacitor there**, it would undo the limit.
- **Processor and sensors of the module** take their 3.3 V from the ribbon like every module, not from the 20 V. So the module can still say why its motor is off.

### A weaker charger, or a computer

The motor is off, and there is nothing in between: no lower force, no single lever, no counting of lamps against levers. The display says **"The levers need a USB-C charger with 20 V 3 A (60 W or more)"**. This is safe without software, because the output stays off below 17 V. The lever then has friction, hard stops and its value for the game, but no detents.

With a step-down converter the lamps also need more than 12 V from the socket, so at a 5 V port they stay dark. Buttons, levers and display still work.

### One USB-C socket or two?

The desk has one socket. With the charger in it the data must go over Wi-Fi, so it needs a Pico 2 W.

**A second socket, only for data, is better.** The game then gets its data over a cable, without Wi-Fi, its password or its delays, and a Pico 2 is enough. The first version can live without it, because Wi-Fi works today. It should be planned when the power board and the rear wall are drawn again, because both change anyway. It needs:

- two resistors of 5.1 kΩ on CC1 and CC2, so that a computer sees a device
- **its 5 V must not feed anything.** They only go through a divider to a pin of the Pico, which switches its data lines on when a computer is there. A device with its own supply must not lift a data line of a computer that is off
- a protection chip against static discharge on both data lines, at the socket
- a clear mark, "data" and "power" on the rear wall. Mixing them up is harmless: a charger in the data socket finds nobody who asks for more than 5 V, and a computer in the power socket gives the message above
- one thing to test: both cables join the ground of computer and charger. A hum or a disconnect would show there

### Rules for the boards

For the haptic board and the new power board. JLCPCB makes and solders them.

- **Heavy copper.** Two-layer boards come with 1, 2, 2.5, 3.5 or 4.5 oz ([JLCPCB](https://jlcpcb.com/capabilities/pcb-capabilities), December 2026). **4 oz is not on the list, so order 4.5 oz**, or 3.5. 4.5 oz needs tracks and gaps of 0.30 mm, 3.5 oz 0.25 mm. Our rule of at least 0.3 mm for tracks, gaps and rings of vias therefore fits 4.5 oz exactly, without anything to spare.
- **JLCPCB solders everything except the switches**, so every part comes from its catalogue.
- **No fine legs where a part with wider ones exists.**
- **The driver module is not soldered.** JLCPCB fits only its two sockets, and the printed collar goes around them.

| Part                                      | Type                       | Legs apart | Catalogue                  | In stock |
| ----------------------------------------- | -------------------------- | ---------- | -------------------------- | -------- |
| 12 V converter                            | TI LMR33630ADDAR           | 1.27 mm    | C841384                    | 11296    |
| limiter                                   | onsemi LM317D2TR4G, TO-263 | 2.54 mm    | C12848                     | 15177    |
| monostable                                | Nexperia 74HC123D          | 1.27 mm    | C5597                      | 15116    |
| plug of the lever cable                   | Molex 43650-0200           | 3 mm       | C192562                    | 3723     |
| socket for the driver module, two of them | Samtec SSW-108-01-G-S      | 2.54 mm    | C6501387                   | 175      |
| angle sensor                              | MPS MA600AGQE-0000-Z       | **0.5 mm** | C49240579                  | 1795     |
| processor                                 | RP2350A                    | **0.4 mm** | C42411118                  | 5106     |
| power chip U1, as today                   | ST STUSB4500QTR            | **0.5 mm** | on the power board already |          |

**Two of the rules contradict each other.** The chips in bold have no version with wider legs. With 0.4 or 0.5 mm between the middles of two pads, pad and gap cannot both be 0.3 mm. So **a board with one of them cannot be made in 4.5 oz**:

- **Haptic board and sensor boards: 1 oz.** Nothing there carries more than 1 A, and a 0.5 mm track is enough for that. This needs an exception from the rule, which only the owner can make.
- **Power board: 4.5 oz only with another power chip.** WCH CH224K (C970725) has legs 1 mm apart and asks for 20 V by a resistor. But JLCPCB has none in stock, and it does not tell the Pico over I2C what the charger offers. The other way is to keep the STUSB4500 and take 2 oz.

## 2. The bus

**The haptic board is an addition. Node board and AS5600 stay as they are, and the main processor keeps reading the angle itself.** So the module has three angle sensors: the AS5600 for the game, and two fast ones for the motor.

| Address          | Who                                       | Change                    |
| ---------------- | ----------------------------------------- | ------------------------- |
| 0x20 to 0x23     | node board with buttons and lamps         | none                      |
| 0x36             | AS5600 of the lever                       | none                      |
| 0x24 to 0x26     | free, the gauge module wants 0x24         | none                      |
| **0x30 to 0x33** | haptic board, by the number of its module | new, free on both ribbons |

- **Firmware of today** sees a normal lever module and works. It does not know the haptic board, so the motor never gets its permission and stays off.
- **New firmware** writes the feel (points of the table), the permission and the position of the game; it reads state, reason and a counter that shows life, 8 bytes 100 times a second. That takes 3 % of the bus at 400 kHz and 13 % at 100 kHz. The angle takes 12 or 48 %.

### When the processor of the module is dead

| Question                                           | Answer                                                                                                                                                                                                                                                                                                                                                                     |
| -------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Does the emergency brake still work?               | **Yes, on one condition.** The angle goes from the AS5600 to the main processor without the dead one. The hard stop behind it is printed                                                                                                                                                                                                                                   |
| What is the condition?                             | An I2C chip that hangs may hold the clock low: the RP2350 does this until its program has answered (register description, `RD_REQ`). That would stop the whole ribbon, with the angle. **So two transistors must cut the haptic board off the bus** when its heartbeat stops. The second half of the 74HC123 can do it, with BSS138P as the node board uses for its sensor |
| What is missing?                                   | The ridge in front of the emergency brake, and every click. A hand that brakes fully can slide into it. That errs to the safe side                                                                                                                                                                                                                                         |
| What is **not** on the safe side?                  | Positions that spring back. Without the motor the lever of S10 stays in REL when let go, and the brake of the train stays released. So the main firmware must take REL as 0 while the module is dead, and say so on the screen                                                                                                                                             |
| And if the processor lives but calculates wrongly? | It can pull the lever out of the emergency brake with up to 10.0 N. The main firmware should keep the brake on until the module says that it is well                                                                                                                                                                                                                       |
| The main processor dies                            | The motor lets go after 0.3 s, friction and hard stops stay                                                                                                                                                                                                                                                                                                                |

All of the right column but the first line needs new code or parts. None of it exists.

## 3. Does it fit?

![Section of the lever module](plots/fit.svg)

`fit.py` cuts the real print files and compares the new parts with all bodies of the model.

**By volume yes, with 2 to 6 mm around the motor, and with the driver module standing in its socket. By our own design rules not yet.**

| Place                                      | Free   |
| ------------------------------------------ | ------ |
| motor to the reach of the rotor            | 3.6 mm |
| motor to the plug of the ribbon            | 5.8 mm |
| motor to the floor                         | 2.4 mm |
| motor to the side wall                     | 2.2 mm |
| second lever sensor to the side wall       | 4.0 mm |
| driver module in its socket to the ceiling | 8.4 mm |
| the same while somebody pulls it out       | 2.4 mm |

**The driver module stands upright and can be changed.** Socket, pins and module are 16 mm high over the board (2.5 mm for the plastic of the pins are assumed). In the drawing it stands just behind the opening, under the roof, with 2.4 mm to spare while it is pulled out. Whether two fingers reach it there has not been checked in the model. A heat sink would not fit, and the module does not need one.

**A longer motor does not pay.** The MS17HD6P would save a quarter of the heat, but its face would have to move by 8 mm towards the stem, and its detent torque is larger.

What has to be new or moved:

- **Rotor** with 60 teeth in place of the segment, and a **frame** without detent arm and springs, open for the belt. The two bearings can stay where they are.
- **Axle bolt** M8×55 instead of M8×65: at its left end the second magnet needs the room. Not a standard length in our list, to be checked.
- **Cables** of button plate and angle sensor run where motor and haptic board would stand, and the ribbon crosses the motor sensor. All three need a new way. The right module is a mirror image.
- **Assembly is unsolved.** A lever comes out upwards as one unit today, through an opening of 120 mm. Frame and motor together are 135 mm long. So the motor must go in first and the belt be joined inside, or the opening grows. The rule that every screw can be reached has not been checked.
- **Heat.** 0.8 W at the strongest click warm the motor by about 10 K, the limit of 2 W by 24 K, on top of the air in a housing without vents.

The haptic board has 64 × 44 mm above the motor. It carries an RP2350, the socket with its collar, a 74HC123, two transistors for the bus, the clamp, 10 µF, the 0.33 Ω for the supply current, and the plugs. The two sensor chips (MA600A) sit on small boards of our own at their magnets, **2.5 to 4 mm** away from them, and not 1 mm as the AS5600.

# Decision

**Settled, on paper**

- One 65 W charger with an ordinary cable feeds two haptic levers, 24 lamps, Pico, display and gauges, and two thirds of the 60 W stay free.
- The motor gets 20 V over its own cable, limited to 0.23 A. The energy of the hand stays in the module.
- The module can have a processor of its own without touching the way of the angle. The emergency brake works with a dead processor, if two transistors cut the module off the bus.
- Motor, belt, sensors, board and a driver module in a socket have room in the housing of today.
- The force is limited to 8 N, the strongest click of today needs 4.5 N. A wrong program gets 11.2 N at most.

**Only the rig can show**

- how the driver sounds, at rest, in a hand that trembles, and in motion
- whether a hand likes it better than the printed click
- whether the sensors keep the promise of their data sheet with real magnets and a real belt

**Open even if the rig succeeds**

- a new power board: 20 V, a step-down converter for the lamps, two outputs with limiters
- the thickness of the copper, see [the rules for the boards](#rules-for-the-boards)
- a new frame and rotor, new cable ways, and an order of assembly
- the haptic board, its firmware, and new code in the main firmware
- "The other modules have no processor" in DESIGN.md would have to go

**Should the money be spent now?** Yes for the rig, about 515 PLN and shipping, if the owner wants this feature at all. No for the desk.

1. **First settle the sensor boards**: ask DigiKey, or let JLCPCB make small ones with the chip it has in stock.
2. Then motor, driver module and Pico. They answer the question with the highest risk, the sound, before anything is printed.
3. Then the rest of the rig, for the feel.
4. **Before a power board is ordered: decide whether it should already have 20 V.** Only this must not wait for the rig, because a board made for 9 V would have to be made again. The two outputs for the levers can stay unfitted.

Building the desk with printed detents does not have to wait for any of this.
