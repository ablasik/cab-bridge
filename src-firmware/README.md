# Controller firmware

Firmware for Raspberry Pi Pico 2 and Pico 2 W. It reads levers and buttons and sends them to DragonBridge over USB, or
over Wi-Fi on the Pico 2 W. It runs on the RISC-V cores of the RP2350: one core only reads the controls, the other one
does the screen and the network. The first Pico (RP2040) is not supported.

**Check the main board before flashing.** Firmware 3.2.0 uses GP0 for the buzzer, GP11 for the MENU push and an RC reset for the display. Use it with main r10 or r9. A development board marked r8 with BZ1, R83 and C63 has the same pin assignments. The earlier r8 without BZ1 uses GP0 for MENU and GP11 for reset. Keep its matching pre-buzzer firmware. The version number 3.0.0 alone does not distinguish those two builds. The separate button panel is unaffected.

**Status:** both builds compile. The lever logic, the motors with their start and their faults, and the pictures on the screen were run
in simulations on a PC. Nothing has been tested on a real board yet.

## Build and flash

Needs [Arduino IDE 2](https://www.arduino.cc/en/software) or `arduino-cli`. The first build downloads
the toolchain.

```bash
pnpm build:firmware   # build/firmware/dragonbridge-<board>.uf2
pnpm test:firmware    # lever maths and settings, runs on the PC
```

Hold BOOTSEL while plugging the Pico in and copy the file for your board onto the drive that appears.
Later updates start from the web configurator, without opening the case.

## Web configurator

The controller is also a small network adapter, so its settings page needs no extra software:

- **<http://192.168.7.1>** over the USB cable, on every board
- **<http://dragonbridge.local>** over Wi-Fi, on the Pico 2 W
- **<http://192.168.4.1>** in the controller's own network, to choose the home network with a phone

A desk with a Pico 2 W and no saved network opens a network called `DragonBridge`. Its password is on the screen and
changes at every start. Join it with a phone, open the address above, choose your network from the list and enter
its password. The page shows whether it worked, and why not: a wrong password, a network out of range or one that does
not answer. Only a network that works is stored. The controller then ends its own network. Settings, Set up Wi-Fi on the
screen opens it again. Over the USB cable the same list works without that network, and nothing restarts. The button panel has no screen, so its first setup needs the cable.

It shows every lever and button live, picks the sensor of each lever, calibrates, and sets the wiring,
screen, gamepad and Wi-Fi. The controller makes the HTML itself, in Polish or English, and
[htmx](https://htmx.org) swaps the parts that change. The library is in the firmware, so the page needs no internet. The gamepad has buttons 0 to 31 only, so the start plate and the back row of the desk do not reach MaSzyna. The range, zones and type of a lever can also be set in DragonBridge, on the
Levers page. Windows 11 has the driver for the USB network built in, Windows 10
does not. The controls themselves work on both.

The page **Diagnosis** helps with a freshly soldered desk: it names the part that does not work and what to do about it, and
lists what still has to be tried, such as every button, lamp and lever. How sure each verdict is stands in
`prototypes/bringup/README.md`.

Over Wi-Fi the page asks for a name and a password. The name is `dragonbridge`, the password is on the page Status of the
screen, and on the Wi-Fi page over the cable, where you can also make a new one. DragonBridge needs no typing: it learns the
password when the DATA cable is plugged in once. The connection is not encrypted, so do not use the desk in a network of
strangers. The page never shows the saved password of your Wi-Fi.

Before starting the game, choose the lever type and feel. On the IPS or web page store both hard stops
in order. On a drive lever, use full braking (past the emergency ridge) and full throttle. On a train
brake, use release and emergency. This sets the direction, so leave `inverted` off in the profile.

For S1 (Impuls drive) and S6 (Dragon 2 drive), the screen, web page and desktop API calculate
neutral from the two stops using the same midpoint as the motor. The index used at startup may be
elsewhere. The measured travel must pass the motor's travel check. These curves reject manual
neutral readings. The S4 cruise control and a train brake need only their two ends.
For other drive modules store the actual neutral detent after both ends. A reading too close
to an end stop is rejected without replacing the saved calibration.

For Dragon 2 cruise control (S4), store OFF at the low stop and maximum at the opposite stop.
There is no neutral or emergency zone. Use the profile axis with `offBelow`. The low stop and
its 1% margin report 0 (OFF). The active stroke reports 8193–16383 because DragonBridge reserves
the entire lower half for OFF. Half travel gives about 60 km/h, maximum gives 120 km/h.
After losing the sensor, return the lever to OFF before setting a speed again.

Changing a drive module's feel keeps the two stops. S1 and S6 recalculate neutral immediately if
the stops are valid. Otherwise neutral is cleared. The motor can still produce its detent with both
stops stored, but the desk withholds the axis of any drive requiring neutral until that point is
valid. Store the new neutral with the game closed, then verify zero at rest.

The type matters when a sensor fails: a drive lever then gives no power, a brake stays where it was. Lever 1 starts as
a drive lever, all others with two ends. Changing the type clears the calibration of that lever.

## Wiring

Button panel: an AS5600 magnetic sensor on GP20 (SDA) and GP21 (SCL), DIR to GND, or potentiometers
between ADC_VREF (pin 35) and AGND (pin 33), never 5 V. In the desk the encoder in the motor of each lever gives the angle.

| Function         | Button panel                                            | Modular desk                                                                                                  |
| ---------------- | ------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| Potentiometers   | GP26, GP27, GP28                                        | none, those pins have other jobs                                                                              |
| Lever modules    |                                                         | RS-485. Left: TX GP16, RX GP17, DE GP18. Right: TX GP4, RX GP5, DE GP3. Reset lines GP14 and GP15             |
| Direct buttons   | GP2 to GP14, GP16, GP18, GP19                           | none                                                                                                          |
| Buttons on I2C   | MCP23017 at 0x20 on GP20 and GP21: 14 more buttons      | MCP23017 at 0x20 with its interrupt on GP22, lamps on two TLC59108F at 0x44 and 0x45                          |
| Calibrate levers | GP17, hold 3 s, then move every lever end to end in 5 s | on the screen                                                                                                 |
| Menu knob        |                                                         | A GP2, B GP1, push GP11                                                                                       |
| Headlight knob   |                                                         | A GP9, B GP8, push GP6, an axis of its own                                                                    |
| Screen (ST7796S) |                                                         | SCK GP26, MOSI GP27, CS GP19, DC GP13, BL GP10                                                                |
| Buzzer           |                                                         | GP0, PWM                                                                                                      |
| Supply           |                                                         | GP7 switches the 12 V of the lamps, GP28 reads the voltage at the socket, STUSB4500 at 0x28, TCA9534A at 0x38 |

The desk pins are those of the main board in `hardware/platform/WIRING.md`. The two layouts use the same pins
in opposite directions, so the firmware looks for the chips at 0x38 and 0x28 at every start and then takes the desk
layout by itself.

Verify that the drive lever gives zero at rest. The web page shows the distance and direction back
to the stored neutral point, even inside the dead zone. Set the neutral zone as wide as the detent,
so that power starts at its edge. For a
detent of 5.5 degrees to each side on 88.6 degrees of travel that is 6.2 %.

A drive lever of the desk can have the emergency brake at its end, as the Impuls has behind a ridge. Set
the share of the travel past full service: the lever then reaches full service there, and in the last 60 % of that
share the controller also presses the emergency brake (bit 9). Full service alone never does. Full service has to come
a little before the ridge, or a lever that rests at it brakes less than fully. The desk has its ridge at 32 degrees
with the crest at about 37 and its stops at 44.3: a share of 14.5 % gives full service at 30.6 degrees and the emergency
brake at 36.6.

The screen and the configurator speak Polish and English. DragonBridge sets the language while it is
connected, otherwise choose it in the configurator.

An MCP23017 gives 14 buttons: GPA7 and GPB7 are outputs only.

One click of the headlight knob is one light setting and a push switches the lights off. DragonBridge tells the
controller how many settings the vehicle has. The bundled `impuls2-desk` profile matches this desk.

The desk needs a USB-C charger with 20 V and at least 1.5 A for up to two motors, 2.25 A for three and 3 A for four. With a weaker one
the screen, the knobs and the button panel work. The lever modules have no power then, so levers, their buttons and all lamps
are off, and the screen and DragonBridge say what to connect instead.

At the first start the firmware writes this wish, with 5 V as the fallback, into the memory of the STUSB4500 on the main
board, reads it back and restarts the USB-C side and the Pico. After that the memory is only read.

Lamps and motors go on only when the answer of the STUSB4500 and the voltage at the socket agree for 0.2 s, and off within 0.02 s when they do
not.

The button lamps have two levels, bright and dim, chosen in the settings and independent of the screen: for the dim one the
12 V are on for a fifth of the time, 200 times a second. A second setting lets buttons with a dark lamp glow faintly.
When the 5 V converter no longer holds its voltage, the screen says so for at least ten seconds and the buzzer sounds. That counts
only with more than 8 V at the socket: a 5 V charger cannot give the Pico its full 5 V.
When the switch of the lamps reports a short for half a second, the screen says so. Below four lit lamps the report
can also mean "too little load", and dim lamps switch it off all the time, so it does not count then.

The configurator can light one lamp or all of them without the game, for the first start of a new desk. The same limits hold.

The desk has no emergency brake button. A new desk therefore starts with the values of the Impuls lever, and a red
line on top of the screen appears every other two seconds as long as a lever with an emergency brake zone is not calibrated or its sensor fails.
The same line names a module or lever that does not work, and a lever that must go to 0 before it gives power again.

### Lever modules

Two lever modules fit on each side of the control module. The switch MODULE NO on the lever board tells the first from the second one:
pole 1 on for the first, pole 2 on for the second. The Pico keeps every motor chip (TMC9660) in reset, releases one after the other,
gives each its address and settings, and then talks to all of them at 1 Mbit/s, both sides at the same time.

At the first start with 20 V every module found becomes a lever, counted from the left, and the first one has
the direction buttons. Settings on the screen or the configurator change that. Another module for a lever means another range, so
calibrate that lever again.

**After every start a lever looks for its zero.** It does not know its angle before the zero mark of its encoder has passed once, so it
moves by itself, 20 degrees in a second and with at most 2.5 N, up to one stop and then the other way, and back to where it stood. Until then
the game gets nothing from it. A hand that holds it stops it, and it tries again after ten seconds.

**The zero mark comes once in a turn of the motor, that is every 90 degrees of the lever**, and the travel has 88.6. So on one of the
16 teeth of the small pulley the mark can lie outside the travel. The lever then goes from stop to stop, gives up after three tries and the screen
says "no zero mark": move the belt by one tooth, and store the range of the lever again, because it counts from the mark. That is 5.6 degrees, more than the gap of 1.4, so it is always enough. The travel stays below 90 degrees on purpose: with two marks in it the angle could be 90 degrees off.

**The force** follows a table of points for each feel, S1 to S10 (`feels.h`), and is chosen for each lever in the settings. Choosing one also sets the share for the emergency brake: 14.5 % for S1 and S8, 0 for the others. The spring that
holds the lever runs in the motor chip, 20000 times a second. The Pico only moves its other end, about every millisecond, and takes the weight of the lever off. Limits:
8 N at the grip, 7 W for copper and push together, 2 W in the copper on average over a minute, and less force from 60 to 70 degrees of the
motor. The belt has 64 and 16 teeth: both numbers stand in `lever.h`, and current, speed, power and angle follow from them.

**Any doubt means no force:**

| What happens                                     | What the desk does                                                                                |
| ------------------------------------------------ | ------------------------------------------------------------------------------------------------- |
| no message to a motor chip for 25 ms             | the chip switches its motor off by itself                                                         |
| a module stops answering for 25 ms               | its buttons are released. After a second a drive lever gives no power, a brake stays where it was |
| broken or shorted wire of the temperature sensor | no force, the lever still works. A shorted sensor looks like a motor above 75 degrees             |
| encoder dead or unplugged at the start           | no zero, so no angle for the game and no force. The desk says "let go of the lever"               |
| motor at 70 degrees                              | no force until it is below 60                                                                     |
| short at the motor, chip or motor too hot        | no force until the desk starts again, the lever still works                                       |
| range not calibrated or not the whole travel     | no force                                                                                          |
| charger gone or too weak                         | both reset lines go down                                                                          |

The screen, the page Diagnosis and the settings of the lever name the reason. A side that fails does not disturb the other one. A module that
comes back is started again by itself, unless another one runs on the same side, or the other side has two: then the desk has to be
restarted.

**Known limit:** an encoder that dies or loses its plug while the desk runs is not noticed. The game keeps the last position of the lever, and
the force is wrong but within its limits. To the motor chip this looks like a lever that stands still: it has no error flag for the encoder, and a
zero mark that is there all the time is also right for a lever that rests on its mark. Start the desk again if a lever stops counting.

When a drive lever was lost, it gives power again only after it was at neutral.

Up to 24 lamps are lit at once. Beyond that the ones with the highest bits go dark first.

The first module on the right has three buttons: main switch, pantographs and
cab, from right to left like the direction buttons. The pantographs and the cab switch on and off by turns. SimRail does not report them, so
their lamps show what DragonBridge sent last. The cab is also on the Controls page of the screen, and so are single pantographs on most vehicles. Any other function can go on any
free button: set its number under Buttons in the DragonBridge editor.

## IPS screen and MENU knob

The 480 × 320 screen starts on Controls. Press MENU to select a function, turn to move the highlight,
then press to operate it. Five rows fit on the screen. The footer shows the selected position and
the number of available functions. The icons by the hints mean turn (arrows), press (concentric
circles), and hold (clock). The five marks under the heading show the current page.

Set opens a value selector. Toggle switches a function on or off. Pulse sends a momentary command.
Once set, the displayed value is the last command from DragonBridge. SimRail does not report it back.
An amber arrow marks a command that needs confirmation.

For a choice, turn to change the proposed value and press to send it. Some commands require another
press on a separate confirmation screen. Hold MENU for 0.7 seconds to cancel a pending command.
Hold again to leave the list. Outside a list, turn to change pages or hold to return to Controls.
Turn while pressing to adjust brightness. Close SimRail before calibration, module changes or restart.

Ten minutes without a game and without a hand on the desk switch the screen off. Any control wakes it, the first
step of the menu knob only does that.

The functions on the Controls page are set in the DragonBridge editor under Screen. Decoupling and
switching off a safety system ask first. Emergency brake and SHP/CA acknowledge are not there on
purpose: they need a real button.

Cab gauges and lamps stay on the simulator monitor. Desk faults and short messages temporarily replace the illustrated header.
Physical button lamps still follow the profile. The buzzer sounds a steady tone for SHP and a broken one for CA.
Four short notes report
a new fault once after three seconds. Each input has its own timer. If SHP or CA takes priority, the fault tone
starts again when both signals stop. Several pending faults share one tone. The screen still identifies the faults. The volume is in the settings, 0 is silent. "Play Merry
Christmas" and "Play Jingle Bells" stand there too, SHP and CA end a song. More songs go into `firmware/sound.h`.

| Page     | Shows                                                                                                                                        |
| -------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| Controls | vehicle functions in profile order, value selection and command confirmation                                                                 |
| Status   | levers, headlight knob, link to DragonBridge, Wi-Fi, lamp supply                                                                             |
| Levers   | state, motor and its temperature for every lever                                                                                             |
| Buttons  | every button                                                                                                                                 |
| Settings | calibration, lever types, modules and feels, brightness of the screen, volume, bright or dim lamps, glow, USB gamepad, Wi-Fi, songs, restart |

## Settings and updates

The phone layout puts the five tabs at the bottom. The Tests tab opens the diagnostic report.
The page works over the desk network without internet access. Fonts and illustrations come from
the same [artwork](art/README.md) as the IPS.

On the web page choose Levers and select a lever. Store the numbered calibration points in order.
Each point takes effect immediately. Open the module and response section for sensor assignment,
lever type and feel. Save those changes with Save and restart. Undo only discards pending form edits.

A firmware update keeps the settings: calibration, modules, Wi-Fi and the rest. Only from before version 3.0.0, for boards without motors, the range of a desk lever is dropped: it came from another sensor. They are stored as records with a
number each (`settings.h`), so a newer firmware reads what an older one wrote and the other way round. There are two
copies, written in turn: a power failure while saving costs the last change, not the settings.

## When the link breaks

DragonBridge takes the power away when no frame came for one second, or when it is disconnected or closed. The
drive lever goes to zero, pressed buttons are released, and brakes and the emergency brake stay as they are. Back
online the train does not pull until the drive lever was at zero once. The app keeps looking for a controller on
Wi-Fi until it is back.

What was pressed on the desk during such a break, or while the app hung, is not done later. A press in a shorter gap is. Only an
emergency brake that the app finds in the waiting data is sent late, for half a second.

The same holds for every start of the game: power comes only after the drive lever was at zero. An emergency brake that
is already pressed is sent at once.

## Changing the cab

One second after DragonBridge sends a change of cab, it sends every lever and the headlight knob again, because the
other cab does not know them. Power comes back only after the drive lever was at zero. A change made with the keyboard
in the game is not noticed.

## LED on the Pico

Off = fine, slow blink = a lever has no angle, no power or no calibration, fast blink = calibrating.

## Files

| File           | Content                                                                                                       |
| -------------- | ------------------------------------------------------------------------------------------------------------- |
| `lever.h`      | calibration, filter and sweep, tested on the PC                                                               |
| `config.h`     | settings and the pin tables                                                                                   |
| `settings.h`   | settings in flash that survive an update, tested on the PC                                                    |
| `inputs.cpp`   | core 1: buttons, levers, supply, USB report at 125 Hz                                                         |
| `motor.h`      | force of the levers, start, zero search and faults of the motor chips, tested on the PC with a simulated chip |
| `feels.h`      | the feels as points of angle and force                                                                        |
| `tmc9660.h`    | frames and numbers of the motor chip, with the pages of its manuals                                           |
| `motor_text.h` | what the user reads about a motor, tested on the PC                                                           |
| `wires.cpp`    | core 1: RS-485 and reset lines                                                                                |
| `net.cpp`      | core 0: USB network, Wi-Fi, Wi-Fi stream                                                                      |
| `web.cpp`      | core 0: web server, answers of the page and for the app                                                       |
| `display.cpp`  | core 0: screen and menu                                                                                       |
| `health.h`     | what both cores note for the diagnosis, tested on the PC                                                      |
| `diagnosis.h`  | its verdicts and advice, tested on the PC                                                                     |
| `telemetry.h`  | gauges and lamps from DragonBridge, tested on the PC                                                          |
| `polish.h`     | Single-byte glyph encoding for the IPS screen                                                                 |
| `ips.h`        | RGB565 renderer and variable-width text layout                                                                |
| `ips_assets.h` | Font masks, icons and illustrations in flash, generated by [the artwork tool](art/README.md)                  |
| `page.h`       | the configurator page as HTML, tested on the PC                                                               |
| `texts.h`      | its Polish texts, tested on the PC                                                                            |
| `head.html.h`  | its styles                                                                                                    |
| `wifi.h`       | list of networks, tested on the PC                                                                            |
| `htmx.js.h`    | htmx 4.0.2, unchanged (Zero-Clause BSD)                                                                       |

The frame format is in `docs/SERIAL-PROTOCOL.md`.

## Digital twin in firmware 3.2

The settings API reports the two encoder phases, knob switches, lamp output mask, supply faults and available drive temperatures.
Only the configurator can request the bounded lamp test or save haptics. A haptics write requires the current settings revision and an idle game.
The motor must be ready to enable a curve. Selecting a different numbered curve applies its emergency
zone (14.5% for S1 and S8, zero for the other presets). Adjusting strength or damping alone keeps
the stored neutral and any custom emergency zone.
Strength scales the table to 25–100%. Extra damping withholds 0–100% of speed compensation. The drive still limits heat, torque and power.
Older settings default to 100% strength and zero extra damping. The selected values apply to the physical lever across vehicle profiles.
