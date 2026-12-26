# Making the cables

All cables are **1:1**: pin 1 goes to pin 1, so every colour has the same pin number at both ends. The flat cable of the display is 1:1 at the main board, its other end is soldered by name, see [Display](#display). The tables below are generated from the boards and the model.

Words: **PH** is a small plug family of JST with 2 mm between the contacts. The **housing** is the empty plastic plug, a **contact** is the metal piece on the end of a wire that clicks into it. **AWG** is
the thickness of a wire, a higher number is thinner. **Beeper** is the setting of a multimeter that beeps when its two probes are joined.

## What to buy

There are two ways. The first needs no crimping tool.

| Way                           | Buy                                                                                                                                                                     | Good for                         |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------- |
| **A. Finished cables** (easy) | made to order by LCSC, with both plugs on, see below                                                                                                                    | first desk, no tool, no practice |
| B. Crimp yourself             | JST contacts SPH-002T-P0.5S (30 to 24 AWG), wire 26 AWG in ten colours, a crimping tool with a die for 0.08 to 0.5 mm² open barrel contacts, for example Engineer PA-09 | changes, more than one desk      |

### Way A: order the finished cables

[drawings/cable-order.pdf](drawings/cable-order.pdf) shows all eight cables of a desk, one on each page, with plugs, colours, lengths and quantities. A maker of cables needs nothing else.

1. Open [lcsccable.com/customize](https://lcsccable.com/customize) and log in, the login of JLCPCB works there.
2. Choose the segment **IDC Cable**: it takes a drawing instead of a form. Upload the PDF, write "8 cables, one set, quantities on the drawing" into "More Requirements", 1 set.
3. Save to cart and send it for a price. LCSC checks it and names the price before you pay. There is no minimum quantity, the making takes 5 to 7 working days.
4. If LCSC does not make a cable, order the others and make this one by hand, see below. The first four are ordinary for them: PHR-10, PHR-7, PHR-8 and PHR-4 were about 2 to 5 USD per kind in their calculator.
5. The cables can travel with the boards: send both order numbers to cable@lcsc.com.

What stays to do: solder the tinned end of the display cable to the plug piece of the cable that comes with the display, eight joints, see [Display](#display). Test every cable with the beeper all the same.

For the ribbon cables and the display: grey 10-wire flat cable, 1.27 mm pitch, 28 AWG, with one red edge, and the sockets Amphenol T812110A101CEU. A small bench vice presses them on. The desk needs one of every cable, but **two lid cables and two sensor cables**, one set for each lever module.

## Cutting list

<!-- generated: cuts -->

| Cable        | From     | To        | Wires | Housings           | Cables | Route in the model mm | Cut to mm |
| ------------ | -------- | --------- | ----- | ------------------ | ------ | --------------------- | --------- |
| power        | power J2 | main J4   | 10    | PHR-10 × 2         | 1      | 281                   | 300       |
| usb          | power J3 | Pico      | 4     | PHR-4 × 1          | 1      | 274                   | 290       |
| display      | main J3  | display   | 9     | PHR-9 × 1          | 1      | 174                   | 190       |
| knobs        | main J5  | knobs J1  | 7     | PHR-7 × 2          | 1      | 169                   | 190       |
| lid          | node J3  | lid J1    | 8     | PHR-8 × 2          | 2      | 187                   | 210       |
| sensor       | node J5  | sensor J1 | 4     | PHR-4 × 2          | 2      | 202                   | 220       |
| ribbon left  | main J1  | node J2   | 10    | T812110A101CEU × 2 | 1      | 224                   | 240       |
| ribbon right | main J2  | node J1   | 10    | T812110A101CEU × 2 | 1      | 249                   | 270       |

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

Steps 1 to 5 are for way B, step 6 is for every cable.

1. **Lay the wires out** in the order of the table, pin 1 first.
2. Strip 1.5 to 2 mm. Put the contact into the die with its open side up, the wire into the contact so that the bare copper lies under the two small wings and the insulation under the two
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

**power**, power J2 → main J4, 281 mm along the wires

| Pin    | 1    | 2    | 3     | 4      | 5     | 6      | 7    | 8     | 9       | 10         |
| ------ | ---- | ---- | ----- | ------ | ----- | ------ | ---- | ----- | ------- | ---------- |
| Wire   | red  | red  | black | orange | black | white  | blue | green | violet  | yellow     |
| Signal | +5 V | +5 V | GND   | +12 V  | GND   | +3.3 V | SDA0 | SCL0  | LAMP_EN | VBUS_SENSE |

**usb**, power J3 → Pico socket, 274 mm along the wires

| Pin    | 1     | 2     | 3     | 4    |
| ------ | ----- | ----- | ----- | ---- |
| Wire   | black | white | green | grey |
| Signal | GND   | D-    | D+    | GND  |

**display**, main J3 → display socket, 174 mm along the wires

| Pin                    | 1      | 2   | 3       | 4   | 5       | 6      | 7      | 8       | 9      |
| ---------------------- | ------ | --- | ------- | --- | ------- | ------ | ------ | ------- | ------ |
| Wire of the flat cable | 1      | 2   | 3       | 4   | 5       | 6      | 7      | 8       | 9      |
| Signal                 | +3.3 V | GND | TFT_CLK | GND | TFT_DIN | TFT_DC | TFT_CS | TFT_RST | TFT_BL |

**knobs**, main J5 → knobs J1, 169 mm along the wires

| Pin    | 1       | 2       | 3        | 4      | 5      | 6       | 7     |
| ------ | ------- | ------- | -------- | ------ | ------ | ------- | ----- |
| Wire   | white   | yellow  | green    | blue   | orange | violet  | black |
| Signal | LIGHT_A | LIGHT_B | LIGHT_SW | MENU_A | MENU_B | MENU_SW | GND   |

**lid**, node J3 → lid J1, 187 mm along the wires

| Pin    | 1     | 2      | 3     | 4    | 5      | 6      | 7     | 8     |
| ------ | ----- | ------ | ----- | ---- | ------ | ------ | ----- | ----- |
| Wire   | white | yellow | green | blue | orange | violet | black | red   |
| Signal | IN1   | IN2    | IN3   | OUT1 | OUT2   | OUT3   | GND   | +12 V |

**sensor**, node J5 → sensor J1, 202 mm along the wires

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

Cut a micro-B data cable (Botland IMP-18217) behind its micro-B plug and keep the piece with that plug, 300 mm long. Way A brings this cable finished. **Do not trust the colours inside**: find each wire with the beeper. Micro-B pin 2 is D-, 3 is D+, 5 is GND. Pin 1
is +5 V: cut this wire short and insulate it, the Pico gets its supply from the main board. Cut the bare shield short. Crimp the three wires for the PHR-4 housing: GND into pin 1, D- into pin 2, D+ into pin 3. Pin 4 is a second GND and may stay empty. **Twist the D- and the D+ wire round each other**, about one turn per 2 cm, up to 1 cm from both ends.

### Display

**The two long parts of this cable must be the flat 10-wire ribbon of the module bus** (28 AWG, 1.27 mm), not loose wires: the order of its wires keeps the clock away from the data. Peel off wire 10, nine are left. Wire 1 is the one at the red edge.

| Wire of the flat cable | Contact of the PHR-9, main J3 | Name on the display board | Contact of the display plug |
| ---------------------- | ----------------------------- | ------------------------- | --------------------------- |
| 1, red edge            | 1                             | VCC                       | 1                           |
| 2                      | 2                             | GND                       | 3                           |
| 3                      | 3                             | SCLK                      | 6                           |
| 4                      | 4                             | **GND, joined to wire 2** |                             |
| 5                      | 5                             | MOSI                      | 5                           |
| 6                      | 6                             | LCD_DC                    | 9                           |
| 7                      | 7                             | LCD_CS                    | 8                           |
| 8                      | 8                             | LCD_RST                   | 10                          |
| 9                      | 9                             | LCD_BL                    | 11                          |

At the main board every wire goes to the contact with its number. **At the display the order is another one:** wires 3 and 5 and wires 6 and 7 change places there. In the table of the plug SCLK is CLK and MOSI is DIN.

The display comes with a cable whose plug fits its back. **Go by the names printed on the display board**, not by the colours of that cable. It has 15 contacts, the desk uses these eight. The names and numbers are from the maker's schematic (`L4`); which cable lies in the box has to be seen when it arrives.

**Seven contacts stay open:** 2 (3V3), 4 (MISO), 7 (SD_CS) and 12 to 15 (TP_SDA, TP_SCL, TP_INT, TP_RST). Cut their wires short and insulate each one.

**3V3 is not VCC.** It lies right beside VCC and is the output of the display's own voltage regulator. Nothing may be joined to it, the desk feeds VCC.

1. Cut the display cable **10 mm behind its plug** and keep the piece with the plug.
2. Cut the ribbon so that the finished cable is as long as the cutting list says, from plug to plug. Separate its wires **only over the last 12 mm** at each end, not more: there the clock is no longer beside its ground.
3. Display end: put a piece of heat-shrink tube on each short wire, solder wires 1, 2, 3 and 5 to 9 to the wires of the table (**not to 3V3**) and shrink the tubes. Solder wire 4 to the joint of wire 2, as close to the plug as it goes.
4. Main board end, way B: crimp a contact on each of the nine wires (the contacts take 28 AWG) and push wire 1 into contact 1 of the PHR-9 and so on. Way A: this end comes finished.

**Test with the meter before the display gets power:**

1. Beeper, the cable in nothing: every contact of the PHR-9 beeps with the name of the table at the display plug, and with no other. Contacts 2 and 4 both beep with GND. **This does not find a plug that was read from the wrong end**, step 4 does.
2. Test wire 4 before you solder it to wire 2 at the display: later wire 2 hides a break in it. Beep from its free end to contact 4 of the PHR-9.
3. No beep between any two neighbours. Contacts 2 and 4 beep with each other, they are both ground.
4. **Which end of the display plug is which?** Leave the PHR-9 out of J3 and plug the other end into the display, which has no power. One probe on the metal shell of the card slot on the display board, it is ground:
    - Contacts 2 and 4 of the PHR-9 (GND) **must beep**.
    - Contact 1 (VCC) **must not**, nor any of the other six. A short chirp is only a capacitor that fills.
    - Look at the display plug: VCC is the **outermost** wire of its row, and between VCC and GND lies exactly **one** cut wire, 3V3. The beeper cannot tell VCC from 3V3, this look can.

    If one of the three is wrong, the plug was read from the wrong end or a wire sits one contact off. Do not go on. Take the plug out of the display again.

5. Plug the PHR-9 into J3, the display still off, and plug the desk in. At the display plug: **3.2 to 3.4 V from VCC to GND, plus at VCC**. No other contact shows more than 3.4 V to GND. A minus sign or another value: unplug and look for the crossed wires.
6. Unplug the desk, only then plug the display in.

### Ribbon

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
