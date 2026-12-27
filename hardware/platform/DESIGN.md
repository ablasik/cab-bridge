# Why the desk is built this way

Read this before you change something. How to build the desk is in the other documents, see [README.md](README.md).

## What it has to do

- Use the same modules for a small and a wide desk: levers left and right, up to four lever modules per side, one control module in the middle.
- Fit the Impuls and the modern vehicles (Elf, Pendolino, Dragon, Traxx). The old locomotives with a wheel of 43 or 48 notches are not a goal: two clicks of a lever need about 10°.
- Take every lever type in one mechanism: only the plate, the grip and the feel in the firmware change.
- Hold a push of 12 N at the grip without sliding or tipping, without a clamp.
- Run from one USB-C charger, with a second USB-C cable to the computer or, without that cable, over Wi-Fi. With a Pico 2 or, for Wi-Fi, a Pico 2 W. The first Pico (RP2040) is not supported.
- Be printable on a 256 mm bed and solderable by a normal person.
- Come apart without pulling at a cable.

## Rules for changes

- **No module on a board, nothing loose in a cable.** Chips sit on our own boards, boards join with keyed plugs, every board is held by screws in posts.
- **As few cables as possible.** Boards that can be one board are one board, and a chip sits where its signals are. Between two modules runs one cable with one plug that carries everything. A cable of its own is only for a part that moves or comes out. Count the cables before a board is drawn.
- **What a hand turns or pushes is held by the panel**, with a nut or screws, never by solder joints.
- **Every screw must be reachable** with a hand and a tool in the order of assembly. Sub-assemblies are built on the bench.
- **No sharp inner corners** in printed parts, except in seats that a bought part fills to the corner. A sharp corner weakens the print.
- **Equal features are patterns**, sizes are parameters. Symmetry comes before printing without supports.
- **One part, one file, one timeline.** The desk only links the parts.
- **Print files are STEP**, so roundings are printed as arcs.
- Bought parts are genuine, in production and the best for the job. The part decides, not the shop. Between equal parts, as few shops as possible.
- Letters need strokes of 0.42 mm or more for a 0.4 mm nozzle.

## Housing

- Lever module 100 mm wide, control module 151.2 mm, depth 246 mm. Four M3×10 screws join neighbours, cables pass through slots in the side walls.
- `module-housing.sc` holds housing, side cover, display part and end cheek as variants of one design. A change there reaches all modules.
- The housing is closed and its walls are 4 mm thick, because an open shell bent too much. The side cover sits 4 mm deep in a lip of the housing.
- The upper part of the control housing with the display is a part of its own: in one piece it would not fit on the bed, and another display needs only a new upper part and plate.
- The display and both knobs share one plate. The knobs stand on the right, away from the T grip.
- Six rubber feet per module, in two rows.
- **The rating label sits under the control module** (`drawings/label.pdf`, written by `cad/label.py`): name, input, serial number, name and address of the maker, crossed-out bin. The CE mark may only be added after the desk was assessed and its declaration of conformity is signed, never before.

## Stability

Calculated from the sliced weights by `cad/stability.py`, still without cables and motors, push at the middle of the grip, about 175 mm above the table:

| Desk                                           | Weight | Tips at | Slides at, friction 0.5 |
| ---------------------------------------------- | ------ | ------- | ----------------------- |
| three modules                                  | 3.1 kg | 16.7 N  | 15.1 N                  |
| one lever and the control module               | 2.1 kg | 11.0 N  | 10.3 N                  |
| the same with the ballast box, 1.2 kg of balls | 3.4 kg | 18.0 N  | 16.7 N                  |

On a very smooth table (friction 0.27) the large desk already slides at 8.1 N. The strongest detent needs 3.8 N. **The desk with one lever does not reach the 12 N without the ballast box**, the desk with three modules needs it on a smooth table. The feet are tried on the own table before anything large is printed: [print/README.md](print/README.md#try-the-feet-on-your-table).

## Levers

- **Every lever has a motor in place of printed detents.** It makes the clicks, the spring-back and a soft stop. The feel is a table in the firmware, so another vehicle is another table and not another lever.
- **What must work without power is mechanical:** the hard stops, and the friction pad that holds the weight of the lever.
- **Friction comes from a spring, never from the position of a screw:** wear, creep and heat of a few hundredths of a millimetre must not change the feel.
- **The motor is a bought one with its encoder inside:** StepperOnline 17HS15-1504-ME1K, 43.5 mm long, 0.45 Nm. No sensor board, magnet or bracket of our own. Broken, it is replaced as a whole.
- The motor drives the rotor through a closed belt, 3:1 (Gates 252-2MGT3-6, pulleys with 20 and 60 teeth). The small pulley sits with its set screws at the end of the shaft: there the shaft is flat, and a key reaches them from the side.
- **The belt is tightened with one screw** (M3×40, at the rear). It pulls the tensioner under the two lower motor screws. Frame, rotor, motor and belt are one unit, built and tensioned on the bench. Left and right are the same unit.
- **A motor never gets more than the desk stands:** 8 N at the grip by software, the desk stands 12 N. The current limit is set in the motor chip, so it also holds when the Pico sends nonsense.
- **The program keeps every motor below 7 W** (copper and push together) and below 2 W on average. Without the first limit the supply breaks down when a lever is pushed along fast, and the lever goes limp (simulated).
- **After power-on a lever does not know its angle** until the index of the encoder has passed once. The index lies inside the travel: the belt is put on by the tooth, 18° of the motor each.
- The lever comes out upwards as one unit. Its frame stands on the floor of the housing, so a push goes straight into the desk.
- Travel ±40° with a hard stop just behind it. The axle is an 8×50 shoulder screw (ISO 7379) in two 608 bearings.
- S1 to S10 are the names of the feels, each a line through a few points (angle, force). Which real lever each feel copies: [LEVERS.md](LEVERS.md).
- Calculated for all ten with this motor, its encoder and the supply of the board: the force at the grip is at most 0.2 N off at a normal speed and 0.4 N at a fast one, nothing trembles, every lever comes to rest. Nothing has run on hardware yet.
- The rotor is printed solid: it is the weakest part when the lever is pushed sideways.
- The left lever is the drive lever with a T grip, the right one the train brake with a ball grip, as in the Impuls cab.
- The emergency brake is the last position of a lever, there is no mushroom button. A desk with only the Dragon lever S6 has none and needs a brake lever as well.

## Controls

- Controls used while driving are physical. Rare functions are on the display. Emergency brake and alerter never depend on a menu.
- The alerter is a button on the panel. A raised yellow ring round it lets the thumb find it without a look, no other button has one. The nut of the button holds the ring. The desk needs nothing outside its housing, no pedal and no other add-on.
- Control panel, front row nearest to the hand: CZUWAK/SHP, SYRENA 1, SYRENA 2, PIASEK. Middle row: ETCS, DRZWI L, ZAMKNIJ, DRZWI P. Back row: HAM. SPR., ODBL. HAM., TEMPOMAT, MANEWRY.
- One function has one button: the same button switches it on and off.
- Every knob has its name on the plate, ŚWIATŁA and MENU. The name below a knob keeps 4.4 mm from it, because from the seat the knob hides the plate right under it.
- Direction (TYŁ, 0, PRZÓD) and start (PANTO ▲, WS, PANTO ▼) sit on the raised rear of the lever modules, because they are hardly used while driving.
- Buttons are ONPOW GQ16 with a lit ring, 16 mm. The rings of the start plate stay dark on the Impuls 2, the game does not report these states.
- The sloped front is a wrist rest and stays empty.

## Electronics

**The rules for the boards themselves** (size, placement, ground, tracks, soldering, print) stand in [pcb/RULES.md](pcb/RULES.md) and only there.

### One architecture

| Board   | Place                                | Does                                                                |
| ------- | ------------------------------------ | ------------------------------------------------------------------- |
| `main`  | control module, behind the rear wall | both USB-C sockets, all supplies, the Pico, all plugs               |
| `panel` | control module, under the buttons    | twelve buttons with their lamps                                     |
| `knobs` | control module, beside the display   | both knobs, the plug of the display                                 |
| `lever` | every lever module, on the rear wall | drives the motor, reads its encoder, three buttons with their lamps |
| `lid`   | every lever module, on the slope     | carries these three buttons, has no chip                            |

- **One processor:** the Pico on `main`. Every other board only carries out what it says.
- **One supply comes in, 20 V.** `main` makes 12 V for the lamps and 5 V for the Pico. `lever` makes its own 3.3 V from the 20 V, so no module takes a small voltage out of a ribbon.
- **One cable from module to module**, ten wires: 20 V, 12 V, ground, the RS-485 pair and two reset lines. The left and the right one are alike.
- **One protocol between modules: RS-485**, a digital serial link on a pair of wires, which the motors do not disturb. The TMC9660 speaks nothing else reliably: its maker advises against SPI (manual, erratum PM-8). I2C and SPI stay inside the control module and on short ways on a board.
- **Reset is the safe state.** A TMC9660 runs only while its reset line is high, and the resistor for that stands on `main`. A cut ribbon or a pulled plug stops the motor. At the start the Pico releases one module after the other and gives each its address; the switch on `lever` chooses the line.
- **All buttons have the same circuit**: 3.3 kΩ to 3.3 V, 100 nF to ground, 330 Ω in series.
- **All lamps have the same circuit**: 12 V on one side, switched to ground on the other by the chip of their board. **One place dims all of them:** the Pico switches the 12 V on `main` 200 times a second. So all lamps are equally bright, and no board needs a dimmer. No large capacitor may stand on the 12 V behind that switch.
- **Control lamps show at a glance what is missing when a housing is open**, all with the same circuit, about 1 mA: green for every supply voltage on `main` (20 V, 12 V, 5 V, 3.3 V) and on `lever` (20 V, 3.3 V), green for the 3.3 V on `panel` and `knobs`. On `lever` a red one lights with a fault of the motor chip, also while it stands in reset, and a yellow one with every answer the module sends. They face into the housing: the driver does not see them.
- **Every lever module is the same**, left or right, whatever lever it carries.

### Reasons

- What a module does is chosen on the display, not with solder jumpers.
- **Everything is designed ready for three motor levers**: supply, plugs, bus, addresses and room. A desk without motors uses the same boards.
- **A specialised chip or a ready-made module comes before a circuit of our own.** Search for it, read its data sheet and look at its stock at JLCPCB before drawing anything. A circuit of single parts needs a reason.
- **A lever has one angle sensor, the encoder in its motor.** It drives the motor and gives the angle to the game. A second one on the axle would only help while the motor is broken, and a broken motor is replaced. There is no sensor on the axle.
- **One board in every lever module, on the rear wall.** It drives the motor, reads its encoder and the buttons and lights the lamps. No second board beside it. The ribbon plugs stand right in front of the slots in the side walls, so a ribbon goes from module to module without a fold. The plugs of motor, encoder and buttons stand in one row at the top, above the motor.
- **Motor and encoder have JST XH plugs (2.5 mm), the buttons JST PH (2 mm):** they cannot be mixed up, and one kind of contact fits the wires of motor and encoder.
- **The encoder signals travel as pairs** and meet in a line receiver on `lever`, because they run beside the wires of the motor. Its 5 V come from the motor chip, which survives a short of them.
- **100 µF at the motor supply (C27) and 0.51 A for one motor (U6):** full force held takes 0.25 A. With the ceramic capacitors alone the supply broke down in the simulation when the force came in one step.
- **No step-up converters.** The supply is 20 V, everything else is made from it by stepping down: less current, less heat.
- **Power Delivery with 20 V, nothing else, and 1.5 A are enough.** All 24 lamps, the display and the Pico take at most 0.71 A at 20 V. The IKEA SJÖSS 65 W is the reference. The chip never asks for 9, 12 or 15 V.
- **A weak or old port is no reason to make a function weaker:** there the function stays off, and the display names the charger it needs. At 5 V the Pico, the display and the buttons work.
- **Below 20 V the lamps are off by hardware**, without any software: U3 makes the 12 V only above about 17.2 V (16.5 to 18 V), and reports it with V20_OK. After that the Pico switches them on, and only when the power chip and the measured voltage agree.
- Everything on `main` that sees the input stands well over 20 V. The two converters are the same circuit twice.
- The lamp supply is planned for 24 lamps at 20 mA. A switch with a current limit (U4) stands between the converter and the plugs: 0.68 to 0.94 A, because the plugs and ribbons behind it stand 1 A and the converter gives 3 A.
- **A short of the lamps is reported**, not only limited: U4 tells it over U8, and the display names it. It is asked while the lamps are fully bright. The same signal comes with fewer than four lit lamps, so it counts only from four lamps up.
- **Two USB-C sockets: POWER and DATA.** The charger occupies the first one. The 5 V of the computer feed nothing, they only tell the desk that a computer is there. A mix-up is harmless.
- R1, C20 and R2 on `main` let short dips of the input voltage pass, as in the circuit of the maker. The diode of that circuit is left out: it only speeds up the rise.
- The desk feeds the Pico at VSYS through a Schottky diode, VBUS stays open. A computer at the socket of the Pico cannot feed the desk.
- **USB reaches the Pico through two spring contacts on `main`**, which press on its test points TP2 and TP3. Its maker names them for this use. The 40 pins do not carry USB, and a cable from one board to a plug on the same board is one cable too many.
- **The display and both knobs share one ribbon** with ground on both sides of the clock. R37 and R38 (150 Ω) beside the Pico slow the edges, and U1 on `knobs`, a buffer with a wide threshold, makes clock and data clean again right before the display.
- **A cable leaves its plug away from what has to come out.** The wide ribbon goes to the front and back high above the Pico, so the Pico can be changed without unplugging it.
- **A plug has room only when its counterpart, the bent cable and the hand fit.** The header alone says nothing. It is checked in the model with everything plugged in, also against screw posts and walls.
- **The USB-C sockets are the version with short pegs (0.60 instead of 0.95 mm)**, because JLCPCB has it in stock and solders it. The pads are the same, so the longer version fits as well.
- **Boards are black, and the models show the real board.** The desk gets outline, holes and print from the Gerber files the maker gets, never a drawn copy, and all parts are on it. PCBCraft and SolidCraft use the same 3D models of the parts. Order the boards with black solder mask.
- **JLCPCB fits everything but the switches and encoders**, so parts come from its catalogue, genuine and in stock. `pcb/src/jlc.py` writes its files and checks them.

## Accepted

- A module in the middle cannot be pulled out alone, the desk comes apart from the right end.
- A sideways push at the knob tips a small desk at 9 to 11 N. The lever does not move that way.
- M2 screws have 3 mm of thread in the plates, the plates are too thin for more.
- The seat of the side covers has a sharp inner corner. It is a stop of 1 mm and carries nothing.
- The housing has no vents: the estimate stays below 25 K above the room with all lamps lit.
- A fall from 0.5 m breaks the joint of the grip or an edge of the display part.
