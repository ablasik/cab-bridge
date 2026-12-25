# Firmware of the haptic board

One board in every lever module with a motor: an RP2350A that reads two MA600A sensors and drives a TMC5160 at 5 kHz. The
interface to the desk (pins, plugs, addresses, what the hardware guarantees) is `hardware/platform/HAPTIC.md`. Why the control law
is as it is, and its simulation, is in [prototypes/haptic-lever](../../prototypes/haptic-lever/README.md).

**Status:** it compiles, and its logic runs in the simulation, in the tests and in the virtual desk. Nothing has run on hardware.

| File                        | Content                                                                                         |
| --------------------------- | ----------------------------------------------------------------------------------------------- |
| `control.h`                 | the control law: feel, damping, belt, rest, following                                           |
| `rig.h`                     | supply, coils, both checks, faults                                                              |
| `driver.h`                  | the settings of the TMC5160 and how it has to answer                                            |
| `board.h`                   | what the desk may ask for and what it is told, the learned values                               |
| `haptic.ino`                | the hardware: sensors, driver, ribbon, heartbeats, flash, service socket                        |
| `../firmware/haptic_bus.h`  | the registers, shared with the desk                                                             |
| `../firmware/haptic_link.h` | the side of the desk: finding boards, switching 20 V, retries, what counts for a dead lever     |
| `../firmware/feels.h`       | S1 to S10, written by `prototypes/haptic-lever/feels.py` from `cams.json` and `other-levers.sc` |

`pnpm build:firmware` builds it first and puts it into the firmware of the desk. The build uses 4 MB of the flash.

## On the ribbon

The board answers at 0x30 plus its module number. A ribbon with a haptic board runs at 100 kHz, and so does the search for one. Every message begins with a register, ends with a sum over register and data, and
counts only as a whole: a write that is cut off, too long or damaged changes nothing. A read is a copy of one moment.

| Register      | Direction | Content                                                                                             |
| ------------- | --------- | --------------------------------------------------------------------------------------------------- |
| 0x00 identity | read      | mark, protocol, firmware                                                                            |
| 0x10 status   | read      | counter of its life, state, reason, flags, both angles, voltage, the feel it has, the last order    |
| 0x20 control  | write     | permission, order with a number, wanted position. The permission ends after 0.3 s without a new one |
| 0x30 feel     | write     | eight points of the table at a time. It is used when it is complete and allowed                     |
| 0x40 update   | both      | 32 bytes of a new firmware, and how far it is                                                       |

The desk refuses a board with another protocol: no permission and no 20 V, only an update. Another firmware with the same protocol
works, and the desk offers the update.

## When the lever moves by itself

| Movement                                                                   | When                                                                                          |
| -------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| **Full check**, 20 s from stop to stop. Learns the middle and both sensors | only when the user starts it on the screen, the web page or in DragonBridge, and no game runs |
| **Short check**, by about 1.3° in 1.5 s                                    | by itself after every start of the board and after a fault                                    |

Neither runs while DragonBridge has a connection to the game, or within three seconds after somebody moved the lever. The board gets
its permission to move only then, and a game that starts takes it away in the middle of a check. During the full check the desk sends
neutral, and power comes back only after the lever was at neutral. A brake stays as it was.

An order for the full check is announced for three seconds, blinking on the screen, before the lever moves. One that cannot begin
within ten seconds is forgotten, so the lever never starts to sweep later. When
DragonBridge falls silent in a game, the game counts as running for another minute. A desk used as a USB gamepad without DragonBridge
knows no game: there the short check can run while somebody plays, but not within three seconds after a movement.

A lost ribbon or a pulled DATA cable needs no new check: the wiring was proved since the 20 V came.

## Faults

Off means no force: the lever has its friction and its stops. The desk then reads the AS5600 as before, and a hand can
still brake: a position that should spring back counts as its rest position only where that means more brake or less power, otherwise the
real angle counts. So REL of a train brake counts as 0 and T+ of a drive lever as its rest position, but BR brakes for as long as the
lever stands there. The screen, the web page and DragonBridge say that the lever does not spring back. An emergency brake stays applied
until a working motor or a hand has moved the lever by 3° out of it. When the motor works again, the position it springs back to counts
until the lever has been there once. So its way home gives no power and releases no brake, and a hand that holds it against the spring
has to let it go once. More brake counts at once.

| What happens                                                                                                                          | What the desk does                                                                        |
| ------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| no answer, or its life counter stands still for 0.25 s                                                                                | 20 V of this side off, looks for it once a second                                         |
| sensor, supply, driver, a restart of the board                                                                                        | 20 V off for 0.6 s, then again, three times in a minute. After that it waits for the user |
| the output of the power board switched itself off                                                                                     | asks again after 0.6 s, three times in a minute                                           |
| something held the lever during the short check                                                                                       | tries again after 3 s                                                                     |
| wrong wiring, a wrong travel, sensors that disagree                                                                                   | waits for the user                                                                        |
| the magnet of the motor sensor turns on its shaft, or the belt jumps a tooth: both angles differ by 0.5° more than the belt gives way | off, waits for the user: tighten it, then the full check                                  |
| its angle is 8° away from the AS5600 for half a second                                                                                | off, waits for the user                                                                   |
| 20 V arrive while its own output is off                                                                                               | the cables LEVER 1 and LEVER 2 are swapped: both off                                      |
| the power board does not answer                                                                                                       | counts as no 20 V. For 0.6 s after it is back no cable is taken for a swapped one         |
| no 20 V contract, or V20_OK missing                                                                                                   | both outputs off, goes on by itself when the charger is back                              |

The motor itself takes less when its supply falls: full power down to 14.5 V, nothing below 12.5 V, a pause below 12 V. The LM317 leaves
about 15 V at its 0.23 A, so the output is not pulled down to where it switches itself off.

## Update

The desk carries the firmware of its boards and sends it over the ribbon when the user asks for it. The board keeps the old one until
the new one is complete and its sum is right, and a power failure during the last step is repaired at the next start. It takes about half a
minute to two minutes (calculated), the other levers go on.

The way of last resort is the service socket: hold BOOT while plugging it in, and copy `dragonbridge-haptic.uf2`. It is needed for the first
firmware of a new board, and when a firmware that starts but does not answer was installed.

## Service socket

A serial port. `?` says what the board does and what its last fault was. The motor obeys it only without a desk on the ribbon, after `b`.
The commands and the test plan are in [RIG.md](../../prototypes/haptic-lever/RIG.md#commands).
