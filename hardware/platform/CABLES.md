# Making the cables

All cables but those of the display and the motors are **1:1**: pin 1 goes to pin 1, so every colour has the same pin number at both ends. The display has a flat cable of its own, see [Display](#display). The tables below are generated from the boards and the model.

Words: **PH** is a small plug family of JST with 2 mm between the contacts. The **housing** is the empty plastic plug, a **contact** is the metal piece on the end of a wire that clicks into it. **AWG** is
the thickness of a wire, a higher number is thinner. **Beeper** is the setting of a multimeter that beeps when its two probes are joined.

## What to buy

There are two ways. The first needs no crimping tool.

| Way                          | Buy                                                                                                                                                                     | Good for                          |
| ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------- |
| **A. Ready contacts** (easy) | wires with a contact for JST PH (2.0 mm) already crimped on **both** ends, 26 AWG, 30 cm, ten colours, plus the empty JST housings from the table                       | first desk, no tool, no practice  |
| B. Crimp yourself            | JST contacts SPH-002T-P0.5S (30 to 24 AWG), wire 26 AWG in ten colours, a crimping tool with a die for 0.08 to 0.5 mm² open barrel contacts, for example Engineer PA-09 | exact lengths, more than one desk |

With way A one length does for all cables except the power cable, which needs 31 cm: make that one the way B or from 40 cm wires. A cable that is too long is folded once and tied. TME has no wires with contacts on both ends; buy them elsewhere or take way B.

For the ribbon cables and the display: grey 10-wire flat cable, 1.27 mm pitch, 28 AWG, with one red edge, and the sockets Amphenol T812110A101CEU. A small bench vice presses them on. The desk needs one of every cable, but **two lid cables, two sensor cables and two sets of the cables of a [haptic lever](#haptic-lever)**, one for each lever module.

## Cutting list

<!-- generated: cuts -->

| Cable        | From     | To                      | Wires | Housings           | Cables | Route in the model mm | Cut to mm |
| ------------ | -------- | ----------------------- | ----- | ------------------ | ------ | --------------------- | --------- |
| power        | power J2 | main J4                 | 10    | PHR-10 × 2         | 1      | 297                   | 320       |
| usb          | power J3 | Pico                    | 4     | PHR-4 × 1          | 1      | 283                   | 300       |
| display      | main J3  | display                 | 8     | PHR-8 × 1          | 1      | 178                   | 200       |
| knobs        | main J5  | knobs J1                | 7     | PHR-7 × 2          | 1      | 170                   | 190       |
| lid          | node J3  | lid J1                  | 8     | PHR-8 × 2          | 2      | 121                   | 140       |
| sensor       | node J5  | sensor J1               | 4     | PHR-4 × 2          | 2      | 220                   | 240       |
| ribbon left  | main J1  | node J2, then haptic J1 | 10    | T812110A101CEU × 3 | 1      | 224 + 269             | 240 + 290 |
| ribbon right | main J2  | node J1, then haptic J1 | 10    | T812110A101CEU × 3 | 1      | 249 + 268             | 270 + 290 |

<!-- end: cuts -->

The lengths already hold the spare length. With it the button panel opens by 70°, and the display unit, the button plates and the levers lift out until you can reach their plugs, without pulling at a cable.
`cad/service.py` checks this with 20 mm to spare. **Do not make a cable shorter than the table.**

Tie the cables to the small bridges in the side walls:

| Module      | Left wall                       | Right wall          |
| ----------- | ------------------------------- | ------------------- |
| control     | left ribbon, power and USB data | right ribbon        |
| lever, each | cable of the button plate       | cable of the sensor |

The ribbons hang in one loop beside the wall. The display cable and the knob cable are not tied, they move with their panels.

## PH cables, step by step

1. **Lay the wires out** in the order of the table, pin 1 first.
2. Way B only: strip 1.5 to 2 mm. Put the contact into the die with its open side up, the wire into the contact so that the bare copper lies under the two small wings and the insulation under the two
   large ones. Press until the tool opens. Pull at the wire with about 1 kg: it must hold.
3. **Find pin 1 of the housing.** Put the empty housing onto its header on the board: the hole next to the printed dot is pin 1. Mark it with a pen.
4. **Push the contact in** from the wire side, its small tongue towards the slots, until it clicks. Pull gently: it must not come out.
5. Slide a braided sleeve or a piece of heat-shrink tube over the wires, it no longer fits later. Then do the same at the other end: **the same colour in the same pin number**. Check: lay the finished cable flat, all wires side by side without crossing. Now one housing must show its slots and the
   other one its smooth back. If both show the slots, pin 1 is joined to the last pin: take one end apart and turn its order round.
6. **Measure with the beeper** before the cable goes into any board: pin 1 to pin 1, pin 2 to pin 2 and so on. Then check that neighbours do not beep. The probes are too thick for the contacts: push a cut
   resistor leg into the front of the contact and touch that.

A wrong contact comes out again: lift the plastic tongue of the housing a little with a needle and pull the wire.

## Wires of every cable

<!-- generated: cables -->

**power**, power J2 → main J4, 297 mm along the wires

| Pin    | 1    | 2    | 3     | 4      | 5     | 6      | 7    | 8     | 9       | 10         |
| ------ | ---- | ---- | ----- | ------ | ----- | ------ | ---- | ----- | ------- | ---------- |
| Wire   | red  | red  | black | orange | black | white  | blue | green | violet  | yellow     |
| Signal | +5 V | +5 V | GND   | +12 V  | GND   | +3.3 V | SDA0 | SCL0  | LAMP_EN | VBUS_SENSE |

**usb**, power J3 → Pico socket, 283 mm along the wires

| Pin    | 1     | 2     | 3     | 4    |
| ------ | ----- | ----- | ----- | ---- |
| Wire   | black | white | green | grey |
| Signal | GND   | D-    | D+    | GND  |

**display**, main J3 → display socket, 178 mm along the wires

| Pin                    | 1      | 2   | 3       | 4       | 5      | 6      | 7       | 8      |
| ---------------------- | ------ | --- | ------- | ------- | ------ | ------ | ------- | ------ |
| Wire of the flat cable | 1      | 2+4 | 5       | 3       | 6      | 7      | 8       | 9      |
| Signal                 | +3.3 V | GND | TFT_DIN | TFT_CLK | TFT_CS | TFT_DC | TFT_RST | TFT_BL |

**knobs**, main J5 → knobs J1, 170 mm along the wires

| Pin    | 1       | 2       | 3        | 4      | 5      | 6       | 7     |
| ------ | ------- | ------- | -------- | ------ | ------ | ------- | ----- |
| Wire   | white   | yellow  | green    | blue   | orange | violet  | black |
| Signal | LIGHT_A | LIGHT_B | LIGHT_SW | MENU_A | MENU_B | MENU_SW | GND   |

**lid**, node J3 → lid J1, 121 mm along the wires

| Pin    | 1     | 2      | 3     | 4    | 5      | 6      | 7     | 8     |
| ------ | ----- | ------ | ----- | ---- | ------ | ------ | ----- | ----- |
| Wire   | white | yellow | green | blue | orange | violet | black | red   |
| Signal | IN1   | IN2    | IN3   | OUT1 | OUT2   | OUT3   | GND   | +12 V |

**sensor**, node J5 → sensor J1, 220 mm along the wires

| Pin    | 1      | 2     | 3      | 4     |
| ------ | ------ | ----- | ------ | ----- |
| Wire   | red    | black | yellow | green |
| Signal | +3.3 V | GND   | SDA_S  | SCL_S |

<!-- end: cables -->

Both lid cables are the same. Contact and lamp 1 of a lid board belong to its **right** button, 3 to its left button:

| Contact and lamp | Left module, direction plate | Right module, start plate |
| ---------------- | ---------------------------- | ------------------------- |
| 1 (right button) | PRZÓD                        | PANTO ▼                   |
| 2                | 0                            | WS (main switch)          |
| 3 (left button)  | TYŁ                          | PANTO ▲                   |

### USB data

Cut a micro-B data cable (Botland IMP-18217) behind its micro-B plug and keep the piece with that plug: 270 mm long for way B, 170 mm for way A, where 100 mm of ready PH wire come on top. **Do not trust the colours inside**: find each wire with the beeper. Micro-B pin 2 is D-, 3 is D+, 5 is GND. Pin 1
is +5 V: cut this wire short and insulate it, the Pico gets its supply from the main board. Cut the bare shield short. Crimp the three wires for the PHR-4 housing, or solder them to
ready PH wires and shrink a tube over each joint: GND into pin 1, D- into pin 2, D+ into pin 3. Pin 4 is a second GND and may stay empty.

### Display

**The two long parts of this cable must be the flat 10-wire ribbon of the module bus** (28 AWG, 1.27 mm), not loose wires: the order of its wires keeps the clock away from the data. Peel off wire 10, nine are left. Wire 1 is the one at the red edge.

| Wire of the flat cable | Contact of the PHR-8, main J3 | Name on the display board | Contact of the display plug |
| ---------------------- | ----------------------------- | ------------------------- | --------------------------- |
| 1, red edge            | 1                             | VCC                       | 1                           |
| 2                      | 2                             | GND                       | 3                           |
| 3                      | **4**                         | SCLK                      | 6                           |
| 4                      | **joined to wire 2**          | **joined to wire 2**      |                             |
| 5                      | **3**                         | MOSI                      | 5                           |
| 6                      | 5                             | LCD_CS                    | 8                           |
| 7                      | 6                             | LCD_DC                    | 9                           |
| 8                      | 7                             | LCD_RST                   | 10                          |
| 9                      | 8                             | LCD_BL                    | 11                          |

Wires 3 and 5 cross wire 4 at both ends, so this cable is **not** 1:1 by position. In the table of the plug SCLK is CLK and MOSI is DIN.

The display comes with a cable whose plug fits its back. **Go by the names printed on the display board**, not by the colours of that cable. It has 15 contacts, the desk uses these eight. The names and numbers are from the maker's schematic (`L4`); which cable lies in the box has to be seen when it arrives.

**Seven contacts stay open:** 2 (3V3), 4 (MISO), 7 (SD_CS) and 12 to 15 (TP_SDA, TP_SCL, TP_INT, TP_RST). Cut their wires short and insulate each one.

**3V3 is not VCC.** It lies right beside VCC and is the output of the display's own voltage regulator. Nothing may be joined to it, the desk feeds VCC.

1. Cut the display cable **10 mm behind its plug** and keep the piece with the plug.
2. Cut the ribbon so that the finished cable is as long as the cutting list says, from plug to plug. Separate its wires **only over the last 12 mm** at each end, not more: there the clock is no longer beside its ground.
3. Display end: put a piece of heat-shrink tube on each short wire, solder wires 1, 2, 3 and 5 to 9 to the wires of the table (**not to 3V3**) and shrink the tubes. Solder wire 4 to the joint of wire 2, as close to the plug as it goes.
4. Main board end, way B: crimp a contact on wires 1, 2, 3 and 5 to 9 (the contacts take 28 AWG) and push them into the PHR-8 by the table. Way A: cut ready wires **10 mm behind the contact** and solder them on, with heat-shrink tube. Solder wire 4 to wire 2 close behind its contact, both ways. Two wires do not go into one contact.

**Test with the meter before the display gets power:**

1. Beeper, the cable in nothing: every contact of the PHR-8 beeps with the name of the table at the display plug, and with no other. Contact 2 beeps with GND only. **This does not find a plug that was read from the wrong end**, step 4 does.
2. Wire 4 needs a test of its own while you build, later wire 2 hides a break in it: solder it at the display end first, then beep from its free end to GND of the display plug, then solder the free end to wire 2.
3. No beep between contacts 1 and 2, 2 and 3, 2 and 4, 3 and 4, nor between any other two neighbours.
4. **Which end of the display plug is which?** Leave the PHR-8 out of J3 and plug the other end into the display, which has no power. One probe on the metal shell of the card slot on the display board, it is ground:
    - Contact 2 of the PHR-8 (GND) **must beep**.
    - Contact 1 (VCC) **must not**, nor any of the other six. A short chirp is only a capacitor that fills.
    - Look at the display plug: VCC is the **outermost** wire of its row, and between VCC and GND lies exactly **one** cut wire, 3V3. The beeper cannot tell VCC from 3V3, this look can.

    If one of the three is wrong, the plug was read from the wrong end or a wire sits one contact off. Do not go on. Take the plug out of the display again.

5. Plug the PHR-8 into J3, the display still off, and plug the desk in. At the display plug: **3.2 to 3.4 V from VCC to GND, plus at VCC**. No other contact shows more than 3.4 V to GND. A minus sign or another value: unplug and look for the crossed wires.
6. Unplug the desk, only then plug the display in.

### Ribbon

**Each ribbon is one piece with three sockets**: main board, node board, haptic board. The cutting list gives both parts of its length.

1. Cut the ribbon square with sharp scissors. The red edge is wire 1.
2. Slide it into the open socket, red edge at the small triangle. The wires must lie in the grooves.
3. Close the socket evenly in the vice until both sides click. Fold the ribbon back over the socket and push the strain relief on.
4. **Main board to node board: the two sockets sit on opposite faces of the ribbon.** Lay the ribbon flat with the red edge towards you to see it.
5. **The left and the right ribbon differ.** The ribbon leaves both sockets of the left one on the side with the key, both sockets of the right one on the smooth side. A ribbon made the other way passes the beeper test but points away from
   its slot. Hold it into the printed housing before you close the second socket, or against the drawing when the housing is not printed yet.
6. Beeper: contact 1, at the small triangle, to contact 1 at the other end, and no neighbours joined.
7. **One fold at 45 degrees** in each ribbon, 116 mm (left) or 141 mm (right) from the socket of the node board: hold the ribbon on edge with the red wire at the bottom, as it leaves the node board, and fold the long end down. Now the red
   edge is on the driver's side. Leave the fold loose, do not press it flat.
8. Between two lever modules on the same side: 150 mm of ribbon, both sockets on the same face, no fold. This desk has none.

## Haptic lever

- **Motor sensor and lever sensor:** JST GH, six wires, 1:1. Buy the leads with a contact pressed on by JST at both ends and push them into two housings GHR-06V-S. **All wires are black: count the contacts**, and test with the beeper. Never cut or lengthen them. The lead of the motor sensor has only 10 mm to spare.
- **Motor:** the lead of the motor maker has the plug for the motor. Its other end is bare: AWG 26, black 1, green 3, red 4, blue 6. Crimp the contacts Molex **43030-0010** (26 to 30 AWG), bare end 2.5 to 2.9 mm, pull at every one: its insulation may be at the limit of the contact (1.27 mm), measure it first. Then push them into the housing 43645-0400 by the table. Contacts 2 and 5 of the motor socket are empty. A swapped pair is found by the full check, the lever then stays off.
- **20 V:** two wires, 22 AWG, Molex Micro-Fit 43645-0200 with contacts 43030-0007 (20 to 24 AWG) at both ends, 1:1. Pin 1 is +20 V. Measure this cable before it is plugged in: a crossed one puts 20 V the wrong way round on the haptic board.
- **Ribbon at the haptic board:** the short end is folded upwards, so that wire 1 comes to contact 1.

<!-- generated: haptic -->

| Cable           | From      | To               | Wires | Cables | Route in the model mm | Length mm  |
| --------------- | --------- | ---------------- | ----- | ------ | --------------------- | ---------- |
| lever-20v-left  | power J5  | haptic J2        | 2     | 1      | 315                   | 330        |
| lever-20v-right | power J6  | haptic J2        | 2     | 1      | 261                   | 280        |
| motor-sensor    | haptic J4 | haptic-sensor J1 | 6     | 2      | 295                   | ready, 305 |
| lever-sensor    | haptic J3 | haptic-sensor J1 | 6     | 2      | 184                   | ready, 203 |
| motor           | haptic J8 | motor socket     | 4     | 2      | 257                   | ready, 300 |

**lever-20v-left**

| power J5  | 1   | 2   |
| --------- | --- | --- |
| Signal    | 20V | GND |
| haptic J2 | 1   | 2   |

**lever-20v-right**

| power J6  | 1   | 2   |
| --------- | --- | --- |
| Signal    | 20V | GND |
| haptic J2 | 1   | 2   |

**motor-sensor**

| haptic J4        | 1   | 2   | 3   | 4   | 5    | 6    |
| ---------------- | --- | --- | --- | --- | ---- | ---- |
| Signal           | 3V3 | GND | CS  | SCK | MISO | MOSI |
| haptic-sensor J1 | 1   | 2   | 3   | 4   | 5    | 6    |

**lever-sensor**

| haptic J3        | 1   | 2   | 3   | 4   | 5    | 6    |
| ---------------- | --- | --- | --- | --- | ---- | ---- |
| Signal           | 3V3 | GND | CS  | SCK | MISO | MOSI |
| haptic-sensor J1 | 1   | 2   | 3   | 4   | 5    | 6    |

**motor**

| haptic J8    | 1   | 2   | 3   | 4   |
| ------------ | --- | --- | --- | --- |
| Signal       | A+  | A-  | B+  | B-  |
| motor socket | 1   | 3   | 4   | 6   |

<!-- end: haptic -->
