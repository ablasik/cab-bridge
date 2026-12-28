# Virtual desk

The whole chain without hardware: levers and buttons, the firmware, the app logic, the game, and back to the lamps
and the screen.

```bash
pnpm virtual-desk                 # all scenarios, over a minute, exit code 1 when one fails
pnpm virtual-desk cab-change      # one or more by name
VIRTUAL_DESK_MINUTES=60 pnpm virtual-desk long-run
pnpm virtual-desk soak            # three hours, not part of the normal run
```

It needs a C++ compiler and the Rust setup of the app, and has been run on macOS on Apple silicon only. Every scenario
has its own desk, app and game on free ports, so a running SimRail or DragonBridge is not touched.

## What is real

| Part     | Real                                                                                                                            | Replaced                                                                                                                                                                                |
| -------- | ------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Firmware | `firmware.ino`, `inputs.cpp`, `wires.cpp`, `net.cpp`, `web.cpp`, `display.cpp` and all their headers, unchanged, on two threads | Arduino, the Pico SDK and the libraries: `host.h`, `host.cpp`. `dhcp.c` is left out                                                                                                     |
| Desk     |                                                                                                                                 | register models of the MCP23017, TLC59108F, STUSB4500 and TCA9534A with the time of a 400 kHz bus, the motor chips and levers of `src-firmware/test/motor.h` on RS-485, flash as a file |
| Link     | the reader for the serial port and Wi-Fi                                                                                        | USB is a pseudo terminal, Wi-Fi a TCP connection on this computer                                                                                                                       |
| App      | `serial`, `mqtt`, `profile` and the commands for connecting, on Tauri's mock runtime                                            | the window                                                                                                                                                                              |
| Game     |                                                                                                                                 | `game.rs`, an MQTT 3.1.1 broker after `docs/SIMRAIL-MQTT-FIELDS.md`                                                                                                                     |

The protocol exists only in the firmware and in the app. The firmware is built with the address and undefined
behaviour sanitizers, so a bad memory access ends the run. A watchdog reset and a
write that would block count as failures too.

The hand on a lever is stiff, so the scenarios say where it is and feel no force; the forces are tested in `pnpm test:firmware`. It lets go
while the lever looks for its zero. The motor chip aligns its motor in 0.05 s and not in a second, to keep the scenarios short.

## Scenarios

| Name                                        | What happens                                                                                            |
| ------------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| `drive`, `screen`                           | every kind of control, gauges, lamps and a function chosen on the screen                                |
| `lamp-supply`                               | the lamps dim on their own, not with the screen, a short of their supply is named and goes away again   |
| `buzzer`                                    | Volume and mute work, SHP stops a song, a 5 V fault during SHP sounds once SHP clears                   |
| `power-lost`, `silent-cable`, `port-closed` | the link is lost in power with the horn on, and comes back                                              |
| `wifi-drop`                                 | the same on Wi-Fi, with a long and a short gap                                                          |
| `wifi-password`                             | the desk wants its password on port 7070 and on every page, and the app learns a new one over the cable |
| `game-start`, `game-restart`, `game-hangs`  | the game starts with the lever in power or in the emergency zone, restarts, stops reading               |
| `cab-change`                                | another cab in power                                                                                    |
| `brake-without-lever`                       | EU07 sends the first emergency command even without a separate brake lever                              |
| `emergency-brake`                           | end of the travel, with a lost link and a dead lever module on top                                      |
| `sensor-failure`, `module-failure`          | a cut ribbon, no module, a hanging I2C bus, and a lever that looks for its zero meanwhile               |
| `motor-fault`                               | a shorted motor: no force, but the lever goes on. Settings are saved while the other motor works        |
| `stuck-button`                              | a button that stays pressed, over a gap and a new game, and one that bounces                            |
| `pulse-and-disconnect`                      | the desk is disconnected while a function of the screen is pressed                                      |
| `restart-in-power`                          | the Pico restarts after new settings                                                                    |
| `checksum`                                  | a million damaged frames through the parser of the app, without a desk                                  |
| `damaged-frames`                            | lost, changed and random bytes in every read, then in every third                                       |
| `vehicles`                                  | start, power, emergency brake and lost link with all 11 desk profiles                                   |
| `press-in-a-gap`                            | the menu knob is pushed while the Wi-Fi takes nothing                                                   |
| `press-in-a-long-stall`                     | the menu knob is used while core 0 stands still for seconds                                             |
| `press-in-a-long-gap`, `frozen-app`         | presses while the link is away or the app hangs for more than a second                                  |
| `nobody-reads`                              | a program keeps the USB port open and stops reading, without the app                                    |
| `emergency-in-a-gap`                        | the emergency brake is pulled and released while the app hangs                                          |
| `calibrate-without-bus`                     | a new lever is set up while the I2C bus hangs, which takes the power from the modules                   |
| `knob-order`                                | the menu knob is pushed and then turned while core 0 is busy                                            |
| `button-panel`                              | the panel without a desk: buttons, key switch, calibration, lost power                                  |
| `long-run`                                  | a driver who never rests, across the wrap of the 32-bit clock after 49.7 days                           |

## Found and fixed

The first rows are from the boards before the motors: their angle sensors and ribbons are gone.

| Bug                                                                                                                                                  | Fix                                                                                                                                  | Test                                                                  |
| ---------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------- |
| A hanging I2C bus kept the last position of a lever for good, full power included, while the desk looked connected                                   | `inputs.cpp`: a sensor nobody could ask for a second counts as lost                                                                  | `sensor-failure`                                                      |
| On a hanging bus a pressed button of a lever module stayed pressed for good                                                                          | `inputs.cpp`: it counts as released, like on a lost module                                                                           | `module-failure`                                                      |
| Without its magnet the angle sensor was believed for up to a second, so the lever could jump to full power                                           | `inputs.cpp`: the magnet is checked with every angle, in one transfer                                                                | `sensor-failure`                                                      |
| A frame that lost bytes could pass the checksum with its levers in the wrong places: the train brake was released for 8 ms                           | `protocol.rs`: every field has to be there and complete, and CRC-16 instead of XOR                                                   | `damaged-frames`, `a_cut_frame_moves_nothing`, `checksum`             |
| Disconnecting within half a second after a push function of the screen left it pressed in the game, such as the main switch                          | `reader.rs`: the reader lets go of it when it ends                                                                                   | `pulse-and-disconnect`, `a_disconnect_lets_go_of_the_screen_function` |
| A push of the menu knob was lost without a word while the link was busy, for example in a gap of the Wi-Fi of 0.1 s                                  | `net.cpp`: these lines wait, only frames are skipped                                                                                 | `press-in-a-gap`                                                      |
| Pushed and then turned while core 0 was busy, the knob used the next function on the screen, not the selected one                                    | `inputs.cpp`: turns and pushes in one queue                                                                                          | `knob-order`                                                          |
| After the app had hung or the link was away, everything done on the desk meanwhile was done late, the main switch too                                | `reader.rs`: after a second of silence the first data is old and does not count; `net.cpp`: a waiting line is dropped after a second | `frozen-app`, `press-in-a-long-gap`, `nobody-reads`                   |
| On a hanging bus a lever without calibration kept its old position, which could be stored as an end of the travel                                    | `inputs.cpp`: it counts as lost too                                                                                                  | `calibrate-without-bus`                                               |
| `Instant` of Rust stands still while a Mac sleeps (`CLOCK_UPTIME_RAW`; Windows counts the sleep), so a press from before the sleep was done after it | `clock.rs`: a clock that counts the sleep and that nobody can set                                                                    | `a_press_from_before_the_sleep_is_too_old`                            |
| A push of the menu knob was done up to three seconds late while core 0 waited for a Wi-Fi network                                                    | `inputs.cpp`: what waited for more than a second is dropped                                                                          | `press-in-a-long-stall`                                               |
| A frame that was read just before a disconnect was still handled after it and pressed a button again, which then stayed pressed in the game          | `reader.rs`: a closed connection is checked under the lock                                                                           | `soak`, `a_frame_after_the_disconnect_presses_nothing`                |
| After a silence, a few frames and another stall, the first old frame of the second stall counted                                                     | `reader.rs`: every stall starts the wait for new data again                                                                          | `a_press_from_a_second_stall_is_too_old`                              |
| On a busy computer a read of waiting data can take some milliseconds, and the app then took the data for new                                         | `reader.rs`: counts the frames in 100 ms instead of timing one read                                                                  | `a_press_from_a_slow_backlog_is_too_old`                              |
| An emergency brake pulled and released while the app hung never reached the game                                                                     | `reader.rs`: this one button is sent late, for half a second                                                                         | `emergency-in-a-gap`, `an_emergency_brake_from_a_gap_is_not_lost`     |
| A lever with a motor could not be calibrated, the desk refused every position                                                                        | `firmware.ino`: every lever in use has a range                                                                                       | `drive`                                                               |
| A pause of core 1 right before a question made the next missing answer look 25 ms old, and the module was thrown away                                | `motor.h`: the time starts after sending, and three answers have to be missing                                                       | `long-run`, `checkLosses` in `src-firmware/test/motor.cpp`            |
| After such a pause a quick movement looked like an angle that had started again                                                                      | `motor.h`: 25 degrees more are allowed                                                                                               | `vehicles` on a busy computer                                         |

Each test failed before its fix.

## Measured here

With firmware 2.3.0. Since the motors came `soak` has run for four minutes only, without a failure.

On the simulated hardware, so only an order of magnitude for the real one:

- A silent link or a dead sensor takes the power off after 1.0 s. A closed port does so at once.
- A button reaches the game after about 20 ms, which is the debounce time.
- The emergency brake reaches the game 30 ms after a pull from full power to the end of the travel.
- After the Wi-Fi is back the controller joins again within 15 s, its retry time.

Two runs of `soak` on the same build, both without a failure: three hours with seed 20261224 (5178 steps) and 45 minutes
with seed 45 (1283 steps). Times in ms, three hours / 45 minutes:

| Time                                     | Count        | Half within | 99 % within | Longest     |
| ---------------------------------------- | ------------ | ----------- | ----------- | ----------- |
| Lever to game, first change              | 12070 / 3071 | 6 / 6       | 16 / 16     | 60 / 55     |
| Lever to game, new place                 | 12070 / 3071 | 60 / 60     | 82 / 82     | 111 / 106   |
| Button to game                           | 761 / 186    | 22 / 22     | 25 / 25     | 29 / 25     |
| Power off after silence or a dead sensor | 505 / 129    | 1009 / 1008 | 1033 / 1032 | 1037 / 1036 |
| Power off after a closed link            | 299 / 73     | 7 / 7       | 11 / 12     | 26 / 12     |

The memory that `soak` prints is what the process has in RAM. It says little about a leak: in the three hours the firmware
went from 29.5 to 35.2 MB, then fell to 9.2 MB within five minutes while the computer was swapping. The live heap,
counted by the address sanitizer every 10 s in a separate run of 24 minutes, stayed between 360 and 376 KB in the 16
minutes of its longest life. It rose once by about 5 KB and always came back to 365.5 KB in the last five minutes, while
the process grew by 4.8 MB. So no leak showed in 16 minutes. The live heap was not counted for hours.

## Damaged frames

Wrong frames the parser took, of 250,000 damages of each kind in pairs of desk frames (`damage.rs`):

| Damage                        | XOR, first parser | XOR, every field checked | CRC-16 |
| ----------------------------- | ----------------- | ------------------------ | ------ |
| 1 to 90 lost bytes            | 2546              | 152                      | 0      |
| 2 to 7 characters, new digits | 10620             | 8586                     | 0      |
| 1 to 8 random bytes           | 492               | 4                        | 0      |
| two flipped bits              | 6716              | 1674                     | 0      |

With ten times as many, CRC-16 let 10 of the 2,500,000 with new digits through and none of the others, as one chance in
65536 suggests. `VIRTUAL_DESK_DAMAGES=2500000 pnpm virtual-desk checksum` repeats that. The damages are worse than a
real link: USB and TCP have checksums of their own, so what is left are bytes lost on the PC.

## On a busy computer

The scenarios have to pass with other builds running. Most time limits only wait longer, but a click of the knob is
over after some milliseconds, and macOS can keep the thread of core 1 waiting for longer than that. The simulated hand
therefore waits for ticks of the firmware and not for a time, and a limit starts when the hand has finished. With 40
busy loops on 14 cores `screen`, `cab-change` and `pulse-and-disconnect` passed in 2 of 18 runs before that.

## What it cannot prove

- A real sleep of the computer: the test moves the clock. The clocks are chosen after the documentation of macOS, Linux
  and Windows, and only the one of macOS has run.
- An emergency brake that is pulled and released while the link itself takes nothing. The desk sends states, not a
  history, so nobody has seen it.
- That a chip, a cable or a solder joint works. The models answer as the data sheets say. Noise, bounce of the real
  buttons, slow edges on the ribbon and a chip that answers wrongly are not in them.
- Timing on the Pico. A Mac core is much faster, only the bus transfers and one flash erase of 45 ms take real time.
  Threads of macOS stand for the two cores.
- Memory of the Pico. The 4 KB stack of core 0 and the heap have no limit here.
- USB enumeration, the USB network, the gamepad, the DHCP server, the Wi-Fi radio and the web server's parsing.
- The picture on the screen: only its texts are kept, not pixels, colors or the SPI transfer.
- The window of the app. It starts the reconnects in real life, here the scenarios do.
- SimRail itself: that the topics and values are right, that its broker behaves like this one, and what the game does
  with a held button or a changed cab.
- A broken wire of a potentiometer on the button panel: the pin floats, and the firmware cannot tell it from a lever.
