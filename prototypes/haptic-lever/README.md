# Haptic lever: detents, end stops and spring-back from a motor

The study behind the haptic levers of the desk: a simulation, tests, and the wiring and test plan of a rig ([RIG.md](RIG.md)). [DESK.md](DESK.md) asks what the desk needs for them. The control law itself is firmware now: [src-firmware/haptic](../../src-firmware/haptic/README.md). Nothing here has run on hardware.

## Verdict

**On paper it works, and with better parts the technical doubts are small. What is left is taste: does it feel and sound right? Only the test rig answers that, for about 515 PLN and shipping.**

It works on paper, with margin:

- A NEMA 17 stepper motor with a 3:1 belt, driven like a brushless motor, gives the strongest click of today (4.5 N) with 0.8 W of heat. Holding BR on the train brake takes 0.2 W, an idle lever almost nothing. The limit is 8 N.
- One ready-made driver module with a TMC5160 sits in a socket and is changed without soldering. It runs in **StealthChop**, the silent mode that printers are known for.
- A lever that stands still gets a constant voltage, so the noise of the sensors does not reach the coils. In the simulation it is then silent.
- The loop needs 2000 steps per second and is planned for 5000. The calculation takes 109 µs of the 200 µs of each step on a RISC-V core of the Pico 2.
- A hung program and wrong wiring are harmless, if a few parts on the board see to it. The software alone cannot promise that.
- One module can feel like any lever of [LEVERS.md](../../hardware/platform/LEVERS.md), because the feel is a table. The game can move it, and a hand always wins.
- Two such levers, 24 lamps and all the rest take 20 W of the 60 W that a 65 W charger gives through an ordinary cable.

It does not replace the printed detents yet:

- **Whether it feels and sounds right, no simulation can say.** The freeze only helps a lever that stands still. While it moves, or while a hand trembles by 0.2° or more, the motor force still hisses, by 0.1 to 0.3 N. The driver itself switches at 35 kHz, above hearing.
- It needs a processor in the lever module. The ribbon to the control module is far too slow for this loop. That is against the present rule "the other modules have no processor".
- A desk would need a new frame, new cable ways, another board and a new power board, see [DESK.md](DESK.md).
- The printed detents cost a few zloty, make no noise and cannot fail in software.

### StealthChop against SpreadCycle

The version before drove the same motor type with a TMC2240 in SpreadCycle, where the chip holds the current. StealthChop puts a plain voltage on each coil, and the program calculates it. Simulated with the same sensors:

|                                               | SpreadCycle      | **StealthChop**                                            |                                                                 |
| --------------------------------------------- | ---------------- | ---------------------------------------------------------- | --------------------------------------------------------------- |
| hiss of an awake lever at rest                | 0.12 N           | **0.07 N**                                                 | better                                                          |
| hum of a slack belt, 35 Nm/rad                | 0.21 N           | **0.01 N**                                                 | better                                                          |
| hiss with the constant output at rest         | 0.00 N           | 0.00 N                                                     | same                                                            |
| force error of S1 and S10                     | 0.19 and 0.32 N  | 0.18 and 0.33 N                                            | same                                                            |
| **a program error can push with**             | 14.7 N for 40 ms | **11.2 N**, 10.0 N lasting                                 | better, by the parts around it                                  |
| one step of the output                        | 0.04 N           | 0.17 N                                                     | **worse**, so the rest of each rounding goes into the next step |
| both coils turned in use                      | 4.2 N            | 6.8 N                                                      | **worse**                                                       |
| hand pulls a resting lever away, extra force  | 0.03 N           | 0.25 N                                                     | **worse**                                                       |
| lever sent by the game ends beside its target | 0.7°             | 0.9°                                                       | **worse**                                                       |
| calculation                                   | 73 µs            | 109 µs                                                     | **worse**                                                       |
| fastest movement without a stop               | no limit found   | about 20 rad/s, 2 m/s at the grip                          | **worse**, from the small capacitor                             |
| current of the coils                          | held by the chip | not measured, so the resistance is learned from the supply | **one more thing to go wrong**                                  |

The rows that matter for the ear are better, the worse ones stay inside their limits. What the simulation cannot hear is the chopper itself: SpreadCycle regulates in every cycle and can hiss by that, StealthChop does not.

## What the feel needs

From [DESIGN.md](../../hardware/platform/DESIGN.md) and the model of the desk. The middle of the grip is 105 mm from the axle (104 mm for the T grip, 107 mm for the ball).

| Load                                      | At the grip | At the axle |
| ----------------------------------------- | ----------- | ----------- |
| friction that holds a stepless lever      | 0.6 N       | 0.063 Nm    |
| leaving zero on S1                        | 2.5 N       | 0.26 Nm     |
| strongest detent                          | 4.5 N       | 0.47 Nm     |
| limit of the motor in this design         | 8 N         | 0.84 Nm     |
| push the desk must stand, not for a motor | 12 N        | 1.26 Nm     |

**Why 8 N.** It must stay clearly below the 12 N the desk stands, because a finger can get between grip and housing, and the supply limits even a wrong program to 11.2 N for a moment and 10.0 N lasting. Heat allows 6.9 N for as long as you like (2 W, the motor warms by about 24 K, less than the PETG around it minds) and 8 N for less than a minute. The figure is our choice, no standard was used. So **the hard stops behind ±40° stay mechanical**, the motor only makes a soft one in front of them. The friction screw stays too: a lever without power must not fall over. Its weight pulls with up to 0.47 N at 40°, the screw holds 0.6 N.

## Ways to do it

Copper heat is calculated for 0.47 Nm at the axle. Prices are net, from the shop pages in December 2026.

| Way                                           | Force                     | Heat at 4.5 N | Can push and move       | Noise                                             | Fingers                  | Price and source                                                                                                                               |
| --------------------------------------------- | ------------------------- | ------------- | ----------------------- | ------------------------------------------------- | ------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| printed cam and spring, today                 | 4.5 N                     | none          | spring-back only        | a click                                           | safe                     | spring 2.22 PLN, one print per lever                                                                                                           |
| gimbal motor on the axle, T-Motor GB54-2      | 0.45 Nm in the data sheet | 25 W          | yes                     | lowest                                            | force limited            | [74.90 USD](https://store.tmotor.com/product/gb54-2-gimbal-type.html), not at TME                                                              |
| the same with a 3:1 belt                      | 4.5 N and more            | 2.8 W         | yes                     | low                                               | force limited            | as above and a belt                                                                                                                            |
| **stepper motor, field oriented, 3:1 belt**   | 8 N (limit set by us)     | **0.8 W**     | yes                     | cogging 0.43 N, cancelled by calculation; to hear | force limited            | **37.50 USD**, [MOONS' MS17HD2P4100](https://www.moonsindustries.com/p/nema-17-standard-hybrid-stepper-motors/ms17hd2p4100-000004611110008899) |
| geared DC motor, for example Pololu 4753 50:1 | far more than needed      | small         | badly: gears rub, play  | gear noise (assumed)                              | worst: hard to push back | 283.11 PLN, 0 in stock at TME                                                                                                                  |
| hysteresis brake, Magtrol HB-50M              | 0.35 Nm, too little       | needs 24 V    | **no**, it only resists | none                                              | safest                   | about 653 EUR, quoted by a search result, not at TME                                                                                           |

Why the stepper wins: per watt of heat it makes more torque than a gimbal or flat motor of its size. The torque for the square root of a watt is 0.17 Nm for the MS17HD2P, 0.11 for the FIT0278, 0.10 for the GB54-2 and 0.10 for a maxon EC 60 flat (calculated from their data sheets). A brake cannot spring back and cannot follow the game, so it is out.

**The belt stays.** It divides the torque by three and the heat by nine. Without it even the 63 mm long MS17HDBP would turn 3.9 W into heat at 4.5 N, and beside the 16 mm stem there are only about 38 mm for a motor on the axle. 80° of lever are 240° of the motor, so the motor sensor stays absolute and no homing is needed.

### Power from USB-C

The desk is planned for a 65 W charger such as IKEA SJÖSS at 20 V. The sums, the supply of a lever and the changes to the power board are in [DESK.md](DESK.md#1-power). The rig has its own supply.

![Loop rate and heat](plots/margins.svg)

## How it works

`control.h` is the control law, `rig.h` adds the checks, the currents of the coils and the faults. Both are in `src-firmware/haptic` and plain C++ without hardware: the simulation and the board run the same code.

- **Feel**: a list of points (angle, force), like the points of the printed cams. Straight lines join them. `feels.py` makes S1 to S10 from the cams of the printed segments, in `cams.json` and `part-files/other-levers.sc`. A table that is steeper than 15 Nm/rad, out of order or not a number is refused.
- **Damping** only on flanks that pull back, so free travel stays light.
- **Two angle sensors**, one on the motor, one on the axle. Their average, weighted by inertia, is the centre of mass of motor and lever. It does not move when the belt rings. With the motor sensor alone the gain margin fell to between 0 and 3.5, depending on the belt, which nobody has measured yet.
- **Detent torque of the motor**: cancelled by calculation. Taken from the motor angle alone the correction came too late for the belt and kept it ringing at 200 Hz, even without any noise (0.34 N). So the lever tells the fast part and the stretch of the belt follows slowly.
- **Rest**: a lever that stays within 0.1° for 0.3 s gets the coil voltages it had on average, and nothing else, until it has moved by 0.2°. It fades in within 0.2 s and out within 10 ms.
- **Following**: at most 1.5 N and 60° per second. If the lever is 6° behind, a hand holds it, and the motor lets go. The game does report the levers of the cab, for example `drive_handle` and `speed_ctrl` in [SIMRAIL-MQTT-FIELDS.md](../../docs/SIMRAIL-MQTT-FIELDS.md).
- **One TMC5160 as a voltage source.** It takes a signed 9-bit voltage for each coil over SPI, in every step. The program calculates it from resistance, inductance and speed. The driver measures no current, but its supply current tells the resistance, also while the copper gets warm. The current may change by 0.08 A in a step and the coils may take 2.6 W, because the supply is limited. Between 14.5 and 12.5 V that falls to nothing, so the motor lets go before the voltage breaks down.
- **A short check** after every start moves the lever by 1.3° and proves both coils, both sensors and the belt. In the simulation it finds every wrong wire from every place of the travel.
- **Full check** at 0.3 A when a lever is new: both coils, both sensors, the belt, and all the right way round. It also learns the error of both sensors. At every full step the motor knows its place, and through the belt that of the lever, in both directions so that friction cancels. For the motor 1° is 50° of the electrical angle. For the lever it decides where the clicks are, because its sensor makes 93 % of the angle.
- **Above 7 rad/s the motor does nothing**, the full force ends at 5 rad/s. The strongest click snaps with 2.6 rad/s, that is 3 mJ.

### The constant voltage at rest

Hiss is the noise of the motor force at the grip, RMS. 48 runs are both levers at different places.

| Noise of a sensor | Hiss without | Hiss with | Silent runs of 48 |
| ----------------- | ------------ | --------- | ----------------- |
| 0.015° (MA600A)   | 0.07 N       | 0.00 N    | 48                |
| 0.068°            | 0.26 N       | 0.00 N    | 48                |
| 0.10°             | 0.32 N       | 0.00 N    | 48                |
| 0.15°             | 0.37 N       | 0.13 N    | 39                |
| 0.20°             | 0.41 N       | 0.41 N    | 0                 |

- It does not creep, also not in a minute. A hand that pulls it away feels at most 0.25 N more than without it, and no extra jump.
- **Where it does not help:** a hand that trembles by 0.2° or more keeps the lever awake, and so does every movement.
- With the MA600A it is no longer needed to pass, only to be silent.

### Why this driver

- **TMC5160**: chapter 21 of its [data sheet](https://www.analog.com/media/en/technical-documentation/data-sheets/TMC5160A_datasheet_rev1.18.pdf) (rev. 1.18, page 110) describes exactly this use. `en_pwm_mode` = 1, `pwm_autoscale` = 0, `PWM_OFS` = 255, `PWM_GRAD` = 4, `IHOLD` = 31 and `direct_mode` = 1 make it a "4-quadrant power supply" for each coil. The sense resistors must be 150 mΩ or less, the module has 75.
- **TMC2240**: has the same registers, and its sheet uses the same words for `direct_mode`. But it only speaks of coil **current** there, and it has no such chapter. It may well work. We do not build on what the maker does not describe.
- **TMC2209**: does not fit. It has only a UART, and one write takes more than half of a step.
- **15 V instead of 20 V** gives finer steps (0.12 instead of 0.17 N) but nearly the same hiss (0.10 instead of 0.11 N, worst place), because that comes from the sensors. A quick pull then drops the supply to 9 V, and the driver needs 10. So 20 V stay.

What the table for the lever sensor does, simulated with 0.015° of noise. The error is a slow wave over the turn, the same size in both sensors, and the limit is 0.45 N:

| Sensors wrong by | Angle of the lever wrong by, without and with the table | S1 without, N | S1 with, N | S10 without, N | S10 with, N |
| ---------------- | ------------------------------------------------------- | ------------- | ---------- | -------------- | ----------- |
| 0.5°             | 0.3° and 0.1°                                           | 0.22          | 0.18       | 0.32           | 0.33        |
| 1.0°             | 0.6° and 0.2°                                           | 0.28          | 0.18       | 0.39           | 0.34        |
| 1.5°             | 0.8° and 0.2°                                           | 0.34          | 0.19       | **0.46**       | 0.33        |
| 2.0°             | 1.1° and 0.2°                                           | 0.40          | 0.18       | **0.57**       | 0.32        |
| 2.5°             | 1.4° and 0.1°                                           | **0.47**      | 0.18       | **0.69**       | 0.33        |
| 3.0°             | 1.7° and 0.2°                                           | **0.53**      | 0.19       | **0.81**       | 0.35        |

Bold: fails.
The MA600A is wrong by at most 0.6° without it. The table still pays, because a magnet off its centre adds to that.

![Feel of two levers](plots/feel.svg)

![Spring-back and following](plots/motion.svg)

### When something fails

| Fault, simulated                                                     | What happens                                                                                                                                                                                       |
| -------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| a sensor does not answer                                             | motor off after 1 ms                                                                                                                                                                               |
| belt jumps a tooth or tears                                          | the sensors disagree by more than 2°: off after 3 ms                                                                                                                                               |
| the magnet of the motor sensor turns on its shaft                    | from 1.8° on the coils push the wrong way. The sensors differ by 0.5° of the lever more than the belt explains: off. Turns of 2.3° and more are always found, one of 2.2° almost always, see below |
| motor sensor freezes                                                 | the lever sticks with less than 4.5 N, and the motor goes off as soon as a hand has moved it by 2°                                                                                                 |
| link to the game lost                                                | the lever stops following, its detents stay                                                                                                                                                        |
| somebody leans on the soft stop                                      | the force falls until the copper takes 2 W                                                                                                                                                         |
| **processor hangs**                                                  | with the monostable: no current after 2.4 ms, the hand feels at most 1.7 N. **Without it the driver keeps the last voltages**, 4.4 N, until something restarts the chip                            |
| **no driver module, no 20 V, or a wire of its bus broken**           | the start-up check stops with the reason and nothing moves. In use: off after 2.8 ms, at most 1.7 N                                                                                                |
| **a coil or the motor sensor the wrong way round, or coils swapped** | the start-up check stops with the reason, the lever has moved by 4 to 6°                                                                                                                           |
| both coils turned                                                    | harmless, passes                                                                                                                                                                                   |
| a coil missing                                                       | the start-up check stops with the reason, the lever has moved by less than 1°                                                                                                                      |
| a sensor or the belt missing                                         | the same, the lever does not move                                                                                                                                                                  |
| a coil comes off, gets turned or swapped **in use**                  | **not noticed.** At most 5.0 N, and 0.9 rad/s when let go                                                                                                                                          |
| both coils turned **in use**                                         | **not noticed.** At most 6.8 N, and 1.4 rad/s when let go                                                                                                                                          |

**What hardware must guarantee, because software may not run:** a monostable between a pin that toggles in every step and the enable input of the driver, a current limit in the supply with only a small capacitor behind it, a clamp for returned energy, and the mechanical stops and friction. The parts and their figures are in [RIG.md](RIG.md#what-makes-it-safe-without-software). The watchdog of the chip is only a second layer. The last rows of the table need locked connectors.

After a fault the motor stays off until a new short check. The lever then has friction and hard stops, but no detents: **an emergency brake position has no ridge then.** The game value comes from the AS5600.

## Stability

Worst case: the steepest flank allowed, no friction to help, belt stiffness 70 Nm/rad (assumed). `sim.cpp` finds the edge by raising the gain until a small push no longer dies out. A formula for the open loop gives the same margins within 3 % at 5 kHz.

| Steps per second | Gain margin, worst hand | Phase margin, no hand | Delay it survives, no hand |
| ---------------- | ----------------------- | --------------------- | -------------------------- |
| 500              | 2.4                     | 18°                   | 1.7 ms                     |
| 1000             | 2.6                     | 26°                   | 2.4 ms                     |
| 2000             | 4.1                     | 29°                   | 2.8 ms                     |
| **5000**         | **7.0**                 | **32°**               | **3.0 ms**                 |

At 5000 steps the gain margin stays above 2.5 for any belt from 35 to 600 Nm/rad together with 60 to 140 % of the inertia.

**A magnet that turns on the shaft of the motor.** The motor has 50 electrical turns, so 1.8° of its shaft take the torque away and 3.6° turn it round. The old limit of 2° between both sensors let most turns of up to 5° pass: the lever was then pushed out of its click with up to 4.8 N, or along with the hand with up to 8.5 N, and that did not end. Simulated now, belts of 70 and 150 Nm/rad, S1, S2 and S10, both directions, at once and within a second:

| Turn of the shaft | Lever at rest, held or in a click                             | A hand moves it                                   |
| ----------------- | ------------------------------------------------------------- | ------------------------------------------------- |
| up to 1°          | seldom found; the force gets weaker by up to 36 %             | 0.5° never, 1° in 69 %                            |
| 1.5° and 1.8°     | found in 51 to 85 %, else up to 1.7 N the wrong way, for long | always found, up to 3.5 N the wrong way           |
| 2.2°              | found but in 2 of 480 cases, see below                        | always found, 5 to 7 N for 0.4 s, 8.3 N for 35 ms |
| 2.3° to 3.6°      | always found, a sudden turn within 50 ms                      | always found, 5 to 7 N for 0.4 s, 8.3 N for 35 ms |
| 5° and 8°         | always found, a sudden turn within 10 ms                      | always found within 12 ms, 5 N for 8 ms           |

**A lever held against its spring can hide a turn of 2.2°.** The wrong force bends the belt the other way, and that takes away what the turn adds. S10 held at -26° with a belt of 140 Nm/rad: 0.38 to 0.39° are left, below the limit of 0.5°, and the motor pushes with 1.7 N the wrong way instead of 3.9 N the right way for as long as it is held. No limit closes this, as the softest healthy belt leaves 0.34°. Held at 20 places from -38 to 38°, with S1, S2 and S10, belts of 70, 140, 300 and 600 Nm/rad and both directions, 2 of 480 turns of 2.2° stayed hidden, both with a force the wrong way, and none of 3360 from 2.3 to 5°. When the lever is let go the force ends, and with it the hiding place. So a magnet has to be locked on its shaft, the check is only the second line.

A turn of 2.2° and more that takes a second is found within 1.5 s of its start, one of 1.5° or 1.8°, where it is found, within 2.8 s. The lever never got faster than 2.4 rad/s the wrong way from 2.2° on, a click makes 4. In 60 simulated minutes of a restless hand, with belts of 70 to 600 Nm/rad, sensors of 0.3 to 1° error and coils of 0.9 to 1.3 times their resistance, nothing was off by more than 0.40° and the motor never stopped. A belt that jumps a tooth, 18° of the motor, is found within 3 ms in both directions.

### Time on the Pico 2

| Part of one step                                | Time        | Kind                                                              |
| ----------------------------------------------- | ----------- | ----------------------------------------------------------------- |
| whole calculation in `board.h`, worst case      | 109 µs      | calculated: 16375 cycles at 150 MHz                               |
| both sensors, voltage and current of the supply | 7 µs        | calculated: 16 bits at 8 MHz, two conversions                     |
| two datagrams to the driver                     | about 34 µs | estimated from the compiled loop: 40 bits of about 62 cycles each |
| from reading to the new voltage                 | 140 µs      | what the simulation allows, about 130 are used                    |
| one step at 5 kHz                               | 200 µs      |                                                                   |

`cycles.cpp` runs the compiled RISC-V code instruction by instruction with the [timings of the Hazard3 core](https://github.com/Wren6991/Hazard3/blob/stable/doc/sections/instruction_timings.adoc), always the slow case, for code in RAM. The firmware keeps the loop in RAM, but the floating point routines of the compiler in flash behind the cache, so it logs its longest step. The result is the same number as on a PC. The core has no floating point unit: with the usual `sin`, `sqrt` and divisions the first version took 324 µs. Today's firmware reads its sensors 1000 times a second over I2C, so this loop needs a processor of its own.

## Numbers behind the simulation

| Value                                         | Number                                                                                                                                                                                         | Kind                                                                                                                                            |
| --------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| motor MOONS' MS17HD2P4100                     | 0.48 Nm with 1 A in both phases, so 0.339 Nm/A; 3.9 Ω ±10 %, 8.9 mH, detent torque 15 mNm, 57 g cm², 39.8 mm                                                                                   | [maker's page](https://www.moonsindustries.com/p/nema-17-standard-hybrid-stepper-motors/ms17hd2p4100-000004611110008899); per ampere calculated |
| gimbal motor GB54-2                           | KV 26, 15 Ω, 0.45 Nm                                                                                                                                                                           | maker's page; its 22 W limit agrees with the torque per ampere calculated from KV                                                               |
| sensor MPS MA600A                             | 16 bits, noise 0.002 to 0.015° RMS by filter, error at most 0.6° and 0.1° after its own table, 12 kHz with the filter used, which makes up for its delay at constant speed; magnet 20 to 80 mT | MPS data sheet rev. 1.1. The simulation takes the worst noise and error, and 40 µs of delay                                                     |
| driver TMC5160 on a Watterott SilentStepStick | 10 to 35 V, 75 mΩ sense resistors, 25 mA for itself, 9-bit voltage                                                                                                                             | data sheet rev. 1.18, shop page and board file                                                                                                  |
| its switching                                 | 35 kHz (2/683 of 12 MHz). 167 ns between two transistors cost 0.2 V of 17 V, which the program adds                                                                                            | data sheet; the volts are calculated, the simulated driver loses half as much again                                                             |
| monostable 74HC123                            | 2.2 ms with 100 kΩ and 47 nF at 3.3 V                                                                                                                                                          | Nexperia data sheet rev. 13; calculated                                                                                                         |
| inertia of the lever                          | 7.2e-4 kg m²                                                                                                                                                                                   | calculated from sliced weights and the model                                                                                                    |
| belt 70 Nm/rad                                |                                                                                                                                                                                                | assumed                                                                                                                                         |
| hand: 0.1 kg and 300 N/m, 0.4 kg and 1500 N/m |                                                                                                                                                                                                | assumed                                                                                                                                         |
| forces between the points of a cam            | straight lines                                                                                                                                                                                 | calculated from the cam and its spring                                                                                                          |

The simulated motor is 30 K warmer (12 % more resistance) and has 20 % more inductance than its data sheet, and the current sensor reads 9 mA too much with 5 mA of noise, in counts of 2.4 mA (assumed: 3 mV beside, two counts of noise).

## The smallest test rig

Parts, wiring, commands and the test plan with its limits are in [RIG.md](RIG.md). The bracket holds the lever on its two 608 bearings, the motor beside it, and the old hard stops and friction screw. The wheel of the lever needs 60 teeth on only 80°, so it is printed as part of the rotor and the open belt is clamped to it. The sensor boards need a mount that holds their chip in front of the magnets, on the end of the motor shaft and on the axle.

Four of its tests can kill the idea: the noise of the sensor, its linearity after the correction, a motor that is heard at rest, and three people who dislike the feel. The first two are now backed by a data sheet, the last two by nothing.

## Open questions

- Should a lever move by itself at all? No source was found that it does so in the real cabs. The clear use is to bring the desk in line with the cab after a start or a change of vehicle.

## Run it

```sh
python3 prototypes/haptic-lever/run.py
```

It checks the tables of the feels, compiles and runs the simulation with its checks, counts the cycles, and draws the plots. It needs a C++17 compiler, and for the cycles the RISC-V compiler that `pnpm build:firmware` downloads. Work files go to `build/haptic-lever`.

`python3 prototypes/haptic-lever/feels.py` writes the tables again after a change of a cam. `pnpm build:firmware` builds the firmware of the board, which also runs on the Pico 2 of the rig.

`desk.py` prints the sums behind DESK.md. `fit.py` checks the space against the model and draws the section:

```sh
python3 prototypes/haptic-lever/desk.py
uv run --no-project --python 3.12 --with build123d python prototypes/haptic-lever/fit.py
```
