# Controller firmware

Firmware for Raspberry Pi Pico 2 and Pico 2 W. It reads levers and buttons and sends them to DragonBridge over USB, or
over Wi-Fi on the Pico 2 W. It runs on the RISC-V cores of the RP2350: one core only reads the controls, the other one
does the screen and the network. The first Pico (RP2040) is not supported.

**Status:** both builds compile. The lever logic, the reading of the sensors and the pictures on the screen were run in
simulations on a PC. Nothing has been tested on a real board yet.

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

Calibrate each lever first. A **drive lever** has three positions: braking to
the stop (past the ridge of the emergency brake, when there is one), neutral and full throttle. A **train
brake** or any other lever has two ends: first the one where the brake releases, then the emergency brake, in the order
in which the game counts the positions. Move the lever there and press the matching button. This also sets the
direction, so `inverted` in a DragonBridge profile stays off.

The type matters when a sensor fails: a drive lever then gives no power, a brake stays where it was. Lever 1 starts as
a drive lever, all others with two ends. Changing the type clears the calibration of that lever.

## Wiring

Both layouts: an AS5600 magnetic sensor on GP20 (SDA) and GP21 (SCL), DIR to GND. A potentiometer goes
between ADC_VREF (pin 35) and AGND (pin 33), never 5 V.

| Function         | Button panel                                            | Modular desk                                                                                          |
| ---------------- | ------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| Potentiometers   | GP26, GP27, GP28                                        | none, those pins have other jobs                                                                      |
| Right ribbon     |                                                         | GP6 (SDA), GP7 (SCL)                                                                                  |
| Direct buttons   | GP2 to GP14, GP16, GP18, GP19                           | GP14 to GP19, GP26, GP27, see the protocol                                                            |
| Expander         | MCP23017 at 0x20 on GP20 and GP21: 14 more buttons      | MCP23017 at 0x27: four buttons and the button lamps                                                   |
| Calibrate levers | GP17, hold 3 s, then move every lever end to end in 5 s | on the screen                                                                                         |
| Menu knob        |                                                         | A GP11, B GP12, push GP13                                                                             |
| Headlight knob   |                                                         | A GP8, B GP9, push GP10, an axis of its own                                                           |
| Screen (ST7796S) |                                                         | SCK GP2, MOSI GP3, CS GP5, DC GP4, RST GP1, BL GP0                                                    |
| Lamp supply      |                                                         | GP22 switches 12 V on, GP28 reads the voltage at the USB-C socket, STUSB4500 at 0x28 on GP20 and GP21 |

The desk pins are those of the main board in `hardware/platform/WIRING.md`. The two layouts use the same pins
in opposite directions, so the firmware looks for the expander at 0x27 at every start and then takes the desk
layout by itself.

Store the neutral position of a drive lever, or it can send a little power at rest. The configurator
then asks for the neutral zone: set it as wide as the detent, so that power starts at its edge. For a
detent of 5 degrees to each side on 80 degrees of travel that is 6.2 %.

A drive lever of the desk can have the emergency brake at its end, as the Impuls has behind a ridge. Set
the share of the travel past full service: the lever then reaches full service there, and in the last 60 % of that
share the controller also presses the emergency brake (bit 9). Full service alone never does. Full service has to come
a little before the ridge, or a lever that rests at it brakes less than fully. The desk has its ridge at 29 degrees
with the crest at about 34 and its stops at 40.3: a share of 14.5 % gives full service at 27.8 degrees and the emergency
brake at 33.3.

The screen and the configurator speak Polish and English. DragonBridge sets the language while it is
connected, otherwise choose it in the configurator.

An MCP23017 gives 14 buttons: GPA7 and GPB7 are outputs only.

One click of the headlight knob is one light setting and a push switches the lights off. DragonBridge tells the
controller how many settings the vehicle has. The bundled `impuls2-desk` profile matches this desk.

The desk needs a USB-C charger with 20 V and at least 1.5 A. With a weaker one the screen, the buttons and the
levers work, but the button lamps stay off, and the screen and DragonBridge say what to connect instead.

At the first start the firmware writes this wish, with 5 V as the fallback, into the memory of the STUSB4500 on the power
board, reads it back and restarts the USB-C side and the Pico. After that the memory is only read.

The lamps go on only when the answer of the STUSB4500 and the voltage at the socket agree for 0.2 s. Without 20 V the
power board makes no 12 V for them, whatever the firmware does.

The button lamps have two levels, bright and dim, chosen in the settings and independent of the screen: for the dim one the
power board lowers the 12 V to 5 V.
When its switch reports a short of the lamps for half a second, the screen says so. Below four lit lamps the report
can also mean "too little load", so it does not count.

The configurator can light one lamp or all of them without the game, for the first start of a new desk. The same limits hold.

The desk has no emergency brake button. A new desk therefore starts with the values of the Impuls lever, and a red
line on top of the screen appears every other two seconds as long as a lever with an emergency brake zone is not calibrated or its sensor fails.
The same line names a module or lever that does not work, and a lever that must go to 0 before it gives power again.

### Lever modules

Up to four lever modules sit on each side of the control module, counted from it: the left ribbon is GP20 and GP21,
the right one GP6 and GP7. Each has an MCP23017 at 0x20 plus its number on the DIP switch (0 to 3):

| Pins         | Use                                                                                                                                                 |
| ------------ | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| GPA0 to GPA5 | contacts, bits 12 to 17 on the first module on the left, the next six on the next. The node board has a plug for GPA0 to GPA2, the others stay open |
| GPB0         | connects the AS5600, because every AS5600 has the same address                                                                                      |
| GPB1 to GPB6 | lamps of the contacts                                                                                                                               |

One module has the direction buttons. Its GPA0 to GPA2 are forward, neutral and reverse and always use bits 0 to 2.

At the first start every module with an angle sensor becomes a lever, counted from the left, and the first one has
the direction buttons. Settings on the screen or the configurator change that. A module without a sensor is just six
more buttons. Another module for a lever means another sensor, so calibrate that lever again. Modules are searched
at every start, not while running.

There can be as many levers as modules, eight at most. Levers on one ribbon take turns, a thousand readings a second
in total, and the filter allows for that. When a module or its sensor is lost for a second, a lever with a neutral
position goes to zero power and gives power again only after it was at neutral. A braking lever stays where it was.

Up to 24 lamps are lit at once. Beyond that the ones with the highest bits go dark first.

The first module on the right has three buttons on its contacts GPA0 to GPA2: pantographs down, main switch and
pantographs up, from right to left like the direction buttons. SimRail does not report their state, so their lamps stay dark. The same functions and the cab are also on the
Controls page of the screen, so a desk without a right module can start the vehicle too. Any other function can go on any
free contact: set its number under Buttons in the DragonBridge editor.

## Screen

Turn the knob to change the page, press it to enter Controls or Settings, hold it to go back.
Turn it while pushed to change the brightness of the screen. On the drive page a press opens the first function of the vehicle,
which is the cruise control where the vehicle has one.
Ten minutes without a game and without a hand on the desk switch the screen off. Any control wakes it, the first
step of the menu knob only does that.

The functions on the Controls page are set in the DragonBridge editor under Screen. Decoupling and
switching off a safety system ask first. Emergency brake and SHP/CA acknowledge are not there on
purpose: they need a real button.

SHP and CA, the first two lamps, appear in red on top of every other page while they are lit. Messages
use the same line, so the pressures below stay live.

| Page     | Shows                                                                                                            |
| -------- | ---------------------------------------------------------------------------------------------------------------- |
| Drive    | pressures and warning lamps from the game, such as SHP and CA                                                    |
| Controls | rarely used vehicle functions from the profile, such as wipers, spring brake or isolation                        |
| Status   | levers, headlight knob, link to DragonBridge, Wi-Fi, lamp supply                                                 |
| Levers   | raw sensor values and magnet gain                                                                                |
| Buttons  | every button                                                                                                     |
| Settings | calibration, lever types and modules, brightness of the screen, bright or dim lamps, USB gamepad, Wi-Fi, restart |

## Settings and updates

A firmware update keeps the settings: calibration, modules, Wi-Fi and the rest. They are stored as records with a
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

Off = fine, slow blink = a lever has no sensor, no magnet or no calibration, fast blink = calibrating.

## Files

| File          | Content                                                    |
| ------------- | ---------------------------------------------------------- |
| `lever.h`     | calibration, filter and sweep, tested on the PC            |
| `config.h`    | settings and the pin tables                                |
| `settings.h`  | settings in flash that survive an update, tested on the PC |
| `inputs.cpp`  | core 1: sensors, buttons, USB report at 125 Hz             |
| `net.cpp`     | core 0: USB network, Wi-Fi, Wi-Fi stream                   |
| `web.cpp`     | core 0: web server, answers of the page and for the app    |
| `display.cpp` | core 0: screen and menu                                    |
| `health.h`    | what both cores note for the diagnosis, tested on the PC   |
| `diagnosis.h` | its verdicts and advice, tested on the PC                  |
| `telemetry.h` | gauges and lamps from DragonBridge, tested on the PC       |
| `polish.h`    | Polish letters for the screen, tested on the PC            |
| `page.h`      | the configurator page as HTML, tested on the PC            |
| `texts.h`     | its Polish texts, tested on the PC                         |
| `head.html.h` | its styles                                                 |
| `wifi.h`      | list of networks, tested on the PC                         |
| `htmx.js.h`   | htmx 4.0.2, unchanged (Zero-Clause BSD)                    |

The frame format is in `docs/SERIAL-PROTOCOL.md`.
