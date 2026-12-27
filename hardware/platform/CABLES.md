# Making the cables

Every cable is **1:1**: pin 1 goes to pin 1, so every wire has the same number at both ends. The only exceptions are the cable of the display and the leads of the motor, whose far ends are bought parts with an order of their own, see below. The tables are generated from the boards and the model.

Words: **PH** and **XH** are two small plug families of JST with 2 and 2.5 mm between the contacts. The **housing** is the empty plastic plug, a **contact** is the metal piece on the end of a wire that clicks into it. **AWG** is
the thickness of a wire, a higher number is thinner. **Beeper** is the setting of a multimeter that beeps when its two probes are joined.

There is no USB cable inside the desk: two spring contacts on `main` press on the USB test points under the Pico.

## What to buy

There are two ways. The first needs no crimping tool.

| Way                           | Buy                                                                                                                                                                                                                                                                | Good for                         |
| ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------- |
| **A. Finished cables** (easy) | made to order by LCSC, with the plugs on, see below                                                                                                                                                                                                                | first desk, no tool, no practice |
| B. Make them yourself         | JST contacts SPH-002T-P0.5S (PH) and SXH-001T-P0.6 (XH, 28 to 22 AWG), their housings, wire 26 AWG in ten colours, flat ribbon with 10 and 16 wires, a crimping tool with a die for 0.08 to 0.5 mm² open barrel contacts, for example Engineer PA-09, a small vice | changes, more than one desk      |

### Way A: order the finished cables

[drawings/cable-order.pdf](drawings/cable-order.pdf) shows all cables of a desk, one kind on each page, with plugs, colours, lengths and quantities. A maker of cables needs nothing else.

1. Open [lcsccable.com/customize](https://lcsccable.com/customize) and log in, the login of JLCPCB works there.
2. Choose the segment **IDC Cable**: it takes a drawing instead of a form. Upload the PDF, write "8 kinds of cables, quantities for one set on the drawing, please quote one set and two sets" into "More Requirements", 1 set.
3. Save to cart and send it for a price. LCSC checks it and names the price before you pay. There is no minimum quantity, the making takes 5 to 7 working days.
4. If LCSC does not make a cable, order the others and make this one by hand, see below.
5. The cables can travel with the boards: send both order numbers to cable@lcsc.com.

What stays to do: solder the tinned ends of the display cable, of the two short motor plugs and of the sensor leads, see [Display](#display) and [Motor and encoder](#motor-and-encoder). Test every cable with the beeper all the same.

## Cutting list

<!-- generated: cuts -->

| Cable   | From          | To             | Wires | Housings           | Cables | Route in the model mm | Cut to mm |
| ------- | ------------- | -------------- | ----- | ------------------ | ------ | --------------------- | --------- |
| panel   | main J5       | panel J1       | 9     | PHR-9 × 2          | 1      | 134                   | 150       |
| display | knobs J2      | display        | 8     | PHR-8 × 1          | 1      | 52                    | 70        |
| lid     | lever J3      | lid J1         | 8     | PHR-8 × 2          | 2      | 182                   | 200       |
| ribbon  | main J2 or J7 | lever J2 or J1 | 10    | T812110A101CEU × 2 | 2      | 94                    | 110       |
| knobs   | main J6       | knobs J1       | 16    | T812116A101CEU × 2 | 1      | 222                   | 240       |
| motor   | motor         | lever J4       | 4     | XHP-4 × 1          | 2      | 213                   | 230       |
| encoder | motor         | lever J5       | 8     | XHP-8 × 1          | 2      | 238                   | 260       |
| sensor  | motor         | lever J6       | 2     | PHR-2 × 1          | 2      | 183                   | 200       |

<!-- end: cuts -->

The lengths already hold the spare length. With it the button panel opens by 70°, and the display unit, the button plates and the levers lift out until you can reach their plugs, without pulling at a cable.
`cad/service.py` checks this with 20 mm to spare. **Do not make a cable shorter than the table.** The length of motor and encoder counts from the motor.

Tie the cables to the small bridges in the side walls:

| Module      | Left wall | Right wall                |
| ----------- | --------- | ------------------------- |
| control     | none      | none                      |
| lever, each |           | cable of the button plate |

The leads of motor and encoder lie in one loop above the motor, held together by one cable tie. The cable of the button panel and the wide ribbon hang free, they move with their panels.

## PH and XH cables, step by step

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

**panel**, main J5 → panel J1, 134 mm along the wires

| Pin    | 1     | 2     | 3      | 4     | 5     | 6     | 7     | 8     | 9         |
| ------ | ----- | ----- | ------ | ----- | ----- | ----- | ----- | ----- | --------- |
| Wire   | red   | black | orange | black | white | black | green | black | yellow    |
| Signal | +12 V | GND   | +3.3 V | GND   | SDA0  | GND   | SCL0  | GND   | PANEL_INT |

**display**, knobs J2 → display socket, 52 mm along the wires

| Pin    | 1      | 2     | 3       | 4       | 5      | 6      | 7       | 8      |
| ------ | ------ | ----- | ------- | ------- | ------ | ------ | ------- | ------ |
| Wire   | red    | black | yellow  | blue    | green  | orange | white   | violet |
| Signal | +3.3 V | GND   | LCD_CLK | LCD_DIN | TFT_DC | TFT_CS | TFT_RST | TFT_BL |

**lid**, lever J3 → lid J1, 182 mm along the wires

| Pin    | 1     | 2      | 3     | 4    | 5      | 6      | 7     | 8     |
| ------ | ----- | ------ | ----- | ---- | ------ | ------ | ----- | ----- |
| Wire   | white | yellow | green | blue | orange | violet | black | red   |
| Signal | IN1   | IN2    | IN3   | OUT1 | OUT2   | OUT3   | GND   | +12 V |

<!-- end: cables -->

Both lid cables are the same. Contact and lamp 1 of a lid board belong to its **right** button, 3 to its left button:

| Contact and lamp | Left module, direction plate | Right module, start plate |
| ---------------- | ---------------------------- | ------------------------- |
| 1 (right button) | PRZÓD                        | PANTO ▼                   |
| 2                | 0                            | WS (main switch)          |
| 3 (left button)  | TYŁ                          | PANTO ▲                   |

### Motor and encoder

The motor comes with two cables of 500 mm without plugs, both out of the same side. The colours are those of the maker, StepperOnline. **Compare them with the sheet in the box**, another motor may use others.

| Contact             | 1   | 2     | 3      | 4      | 5    | 6     | 7      | 8     |
| ------------------- | --- | ----- | ------ | ------ | ---- | ----- | ------ | ----- |
| MOTOR (J4), XHP-4   | red | black | yellow | blue   |      |       |        |       |
| signal              | A+  | A-    | B+     | B-     |      |       |        |       |
| ENCODER (J5), XHP-8 | red | black | brown  | orange | blue | green | yellow | white |
| signal              | 5 V | GND   | A+     | A-     | B+   | B-    | Z+     | Z-    |

1. Cut both cables, counted from the motor: way B to the length of the cutting list, way A 100 mm shorter, because the short plug of the order adds these 100 mm. Take 25 mm of the jacket off.
2. Way B: crimp the contacts and push them in. Way A: solder the wires to the short plugs of the order, colour to colour, a piece of heat-shrink tube on every joint.
3. Beeper, plug out of the board: red to black and yellow to blue of the motor show about 2.3 Ω each, red to yellow nothing. **A swapped pair is not harmless:** the chip steers the motor by its encoder, and with a wrong pair the lever runs to its stop or trembles. The program looks for that with little force at the first start. A wire of the encoder in the wrong place can break it: check red and black twice.
4. **Temperature sensor:** way A: solder its leads to the cable of the order, heat-shrink tube on both joints. Way B: make the leads longer with wire of 26 AWG up to the cutting list, then crimp a plug PHR-2. The two wires may be swapped. Its lug lies flat on the side of the motor, under a cable tie round the motor.
5. Lay all three leads in one loop above the motor and hold them with one cable tie.

### Display

This cable is short and never moves: display and knob board sit on the same plate. The clock runs through it over a few centimetres only, so loose wires are good enough. The long way to `main` is in the wide ribbon, with ground on both sides of the clock.

| Wire at DISPLAY (J2) of `knobs` | Name on the display board | Contact of the display plug |
| ------------------------------- | ------------------------- | --------------------------- |
| 1                               | VCC                       | 1                           |
| 2                               | GND                       | 3                           |
| 3                               | SCLK                      | 6                           |
| 4                               | MOSI                      | 5                           |
| 5                               | LCD_DC                    | 9                           |
| 6                               | LCD_CS                    | 8                           |
| 7                               | LCD_RST                   | 10                          |
| 8                               | LCD_BL                    | 11                          |

**Wires 3 and 4 and wires 5 and 6 change places** at the display. In the table of the plug SCLK is CLK and MOSI is DIN.

The display comes with a cable whose plug fits its back. **Go by the names printed on the display board**, not by the colours of that cable. It has 15 contacts, the desk uses these eight. The names and numbers are from the maker's schematic (`L4`); which cable lies in the box has to be seen when it arrives.

**Seven contacts stay open:** 2 (3V3), 4 (MISO), 7 (SD_CS) and 12 to 15 (TP_SDA, TP_SCL, TP_INT, TP_RST). Cut their wires short and insulate each one.

**3V3 is not VCC.** It lies right beside VCC and is the output of the display's own voltage regulator. Nothing may be joined to it, the desk feeds VCC.

1. Way B: cut the cable of the display to the length of the cutting list and crimp the eight wires for a PHR-8, in the order of the table. No joint is needed. Way A: cut it 10 mm behind its plug and solder the eight tinned ends of the ordered cable to it, a piece of heat-shrink tube on each joint.
2. Beeper, the cable in nothing: every contact of the PHR-8 beeps with the name of the table at the display plug, and with no other. No beep between any two neighbours.

**Test with the meter before the display gets power:**

1. **Which end of the display plug is which?** Leave the PHR-8 out of J2 and plug the other end into the display, which has no power. One probe on the metal shell of the card slot on the display board, it is ground:
    - Contact 2 of the PHR-8 (GND) **must beep**.
    - Contact 1 (VCC) **must not**, nor any of the other six. A short chirp is only a capacitor that fills.
    - Look at the display plug: VCC is the **outermost** wire of its row, and between VCC and GND lies exactly **one** cut wire, 3V3. The beeper cannot tell VCC from 3V3, this look can.

    If one of the three is wrong, the plug was read from the wrong end or a wire sits one contact off. Do not go on. Take the plug out of the display again.

2. Plug the PHR-8 into J2, the display still off, and plug the desk in. At the display plug: **3.2 to 3.4 V from VCC to GND, plus at VCC**. No other contact shows more than 3.4 V to GND. A minus sign or another value: unplug and look for the crossed wires.
3. Unplug the desk, only then plug the display in.

### Ribbons

Two ribbons with ten wires lead to the levers, **both are the same cable**. One ribbon with sixteen wires leads to the display and the knobs.

1. Cut the ribbon square with sharp scissors. The red edge is wire 1.
2. Slide it into the open socket, red edge at the small triangle. The wires must lie in the grooves.
3. Close the socket evenly in the vice until both sides click. Fold the ribbon back over the socket and push the strain relief on. **The end at the knob board gets no strain relief**, there is no room for it.
4. **Lay the ribbon flat with the red edge towards you, already folded back over every socket that gets a strain relief:**
    - Ribbons to the levers: both sockets open to the **same** side.
    - Ribbon to the knobs: the sockets open to **opposite** sides. It leaves the main board to the front, away from the Pico.

    A ribbon made the other way passes the beeper test but points away from its place. Hold it into the printed housing before you close the second socket.

5. Beeper: contact 1, at the small triangle, to contact 1 at the other end, and no neighbours joined.
6. **One fold at 45 degrees** in each ribbon, when it is in its place. Leave the fold loose, do not press it flat.
    - To a lever: the ribbon comes through the slot in the side wall with the red wire at the bottom and turns to the front along the wall. In line with its plug on `main`, fold it down. The red edge is then on the driver's side.
    - To the knobs: behind the display, level with the plug of the knob board, fold it to the right, seen from behind (to the left for the driver). The red edge is then at the bottom.
7. Between two lever modules on the same side: 90 mm of ribbon, straight through both slots, no fold, both sockets open to the same side. This desk has none.
