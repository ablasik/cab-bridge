# DragonBridge Controller Protocol

Version: 2.0

## Overview

Text lines from the controller (`src-firmware/`) to DragonBridge. Easy to read with any serial
monitor. The same lines arrive in two ways:

- USB CDC serial, on every Pico
- TCP port 7070 at `dragonbridge.local`, on a Pico 2 W with Wi-Fi set up. One client at a
  time, and only with the password of the desk, see [Password on Wi-Fi](#password-on-wi-fi). Frames are dropped when the link is slow.

## Pico → Bridge (every 8ms)

```
$A,<axis0>,<axis1>,...|B,<buttons_hex>|C,<checksum>\n
```

| Segment        | Format                                                                         | Example                |
| -------------- | ------------------------------------------------------------------------------ | ---------------------- |
| `$A,v0,v1,...` | 14-bit analog (0–16383) or -1, 3 values from the button panel, 9 from the desk | `$A,8192,4096,-1`      |
| `\|B,X...`     | 64-bit hex button bitmask, 16 digits                                           | `\|B,0000000000FF0000` |
| `\|C,XXXX`     | CRC-16 of all bytes before `\|C,`, 4 hex digits                                | `\|C,7F72`             |
| `\n`           | LF terminator                                                                  |                        |

### Analog Axes

Already calibrated: 0 = full brake, 8192 = neutral, 16383 = full throttle. A lever with two ends, such as a
train brake, has no neutral: 0 = brake released, 16383 = emergency brake. The sensor of each lever is chosen in the
web configurator. -1 means that the lever is not there or not calibrated, and DragonBridge then sends nothing for it,
so one profile fits desks with and without a lever. After the start a lever with a motor also gives -1 until it has found its zero.
Drive modules that require neutral report -1 and status 4 until the neutral point is valid.
S1 and S6 derive it from two valid end stops. Other drive curves with a neutral detent require the driver to store it.
A two-end brake works without a neutral point.

S4 (Dragon 2 cruise control) uses only the OFF and maximum stops. OFF reports 0. Active travel runs from
8193 to 16383 because the Dragon 2 profile maps the lower half of the axis to OFF with `offBelow`.
S4 has no neutral or emergency zone. After sensor loss, return the lever to OFF before applying power again.

On the desk axes 0 to 7 are levers 1 to 8, of which four can exist, and axis 8 is the headlight knob with its positions spread evenly over 0
to 16383. A lever whose sensor fails keeps its last position. After a second a lever with a neutral position gives no
power until it was at neutral again.

### Button Bitmask

Bit N = button index N. 1 = pressed, 0 = released.

Button panel wiring:

| Bit   | GPIO | Function            | Type             |
| ----- | ---- | ------------------- | ---------------- |
| 0     | GP2  | Czuwak              | momentary        |
| 1     | GP3  | SHP                 | momentary        |
| 2     | GP4  | SIFA                | momentary        |
| 3     | GP5  | Horn Low            | momentary        |
| 4     | GP6  | Horn High           | momentary        |
| 5     | GP7  | Sanding             | momentary        |
| 6     | GP8  | Emergency stop      | momentary        |
| 7     | GP9  | Pantograph Front I  | 3-pos (pos I)    |
| 8     | GP10 | Pantograph Front II | 3-pos (pos II)   |
| 9     | GP11 | Pantograph Rear I   | 3-pos (pos I)    |
| 10    | GP12 | Pantograph Rear II  | 3-pos (pos II)   |
| 11    | GP13 | Lights I            | 3-pos (pos I)    |
| 12    | GP14 | Lights II           | 3-pos (pos II)   |
| 13    | GP16 | Wipers              | 2-pos rotary     |
| 14    | GP18 | Heating             | 2-pos rotary     |
| 15    | GP19 | Cab Activate        | 2-pos key switch |
| 16–29 | —    | MCP23017 at 0x20    | button module    |

Modular desk wiring:

| Bit   | Input                                                      | Bundled profile `impuls2-desk`                                 |
| ----- | ---------------------------------------------------------- | -------------------------------------------------------------- |
| 0–2   | the three buttons of the module with the direction buttons | direction forward, neutral, reverse                            |
| 3     | button panel, GPA2                                         | doors left                                                     |
| 4     | button panel, GPB4                                         | doors close                                                    |
| 5     | button panel, GPB3                                         | doors right                                                    |
| 6     | button panel, GPA1                                         | SHP/CA acknowledge                                             |
| 7     | button panel, GPB5                                         | sanding                                                        |
| 8     | button panel, GPA0                                         | horn 1                                                         |
| 9     | end of a lever                                             | emergency brake                                                |
| 10    | button panel, GPB6                                         | horn 2                                                         |
| 11    | button panel, GPA3                                         | ETCS acknowledge                                               |
| 12–14 | the three buttons of the first module on the left          | free                                                           |
| 18–20 | the same of the second module on the left                  | free                                                           |
| 36–38 | the same of the first module on the right                  | main switch, pantographs, cab                                  |
| 42–44 | the same of the second module on the right                 | free                                                           |
| 60–63 | button panel, GPA5, GPA6, GPB0, GPB1                       | spring brake, unlock brake pipe, cruise control, shunting mode |

Every module has six bits from 12 on, four modules on each side, as on earlier boards. A module has three buttons and a side has room for two
modules, so the other bits stay 0.

A lever with an emergency brake zone sets bit 9 while it is pushed into that zone. The desk has no button for it.

Microchip lists GPA7 and GPB7 of the MCP23017 as outputs only, so they are not used. The module of the button
panel without a desk takes bits 16–29 in the order GPA0–GPA6, GPB0–GPB6.

All buttons: active LOW, internal pull-up, 20ms debounce.
3-pos rotary (M22-WRK3): 2 GPIOs, center = both bits 0.
2-pos rotary (M22-WRS) / key switch (M22-ES): 1 GPIO.

### Checksum

CRC-16/IBM-3740, also called CCITT-FALSE, of all bytes from `$` up to (not including) `|C,`, as four hexadecimal digits
in capitals. Both directions use it:

```
crc = 0xFFFF
for byte in "$A,8192,4096,-1|B,08000000FFFF0000":
    crc ^= byte << 8
    repeat 8 times:
        crc = (crc << 1) ^ (0x1021 if crc & 0x8000 else 0), kept to 16 bits
# 7F72, and 29B1 for "123456789"
```

A line with a wrong checksum is ignored. DragonBridge also drops a frame with another number of values than 3 or 9, a
value out of range, or not exactly 16 digits for the buttons.

## Bridge → Pico

DragonBridge still sends up to three gauges and eight lamp slots for compatibility. The IPS menu
uses the vehicle controls below. The monitor shows cab gauges and indicators. The firmware uses
lamp slots 0 and 1 for the SHP and CA buzzer signals. They stay empty on vehicles without them.

```
$G,<slot>,<fill>,<severity>,<value>,<name>|C,<checksum>\n
$L,<slot>,<on>,<color>,<name>|C,<checksum>\n
```

| Field      | Meaning                                                            |
| ---------- | ------------------------------------------------------------------ |
| `slot`     | telemetry slot: 0–2 for gauges, 0–7 for lamps                      |
| `fill`     | 0–1000, how full the bar is                                        |
| `severity` | 0 = normal, 1 = warning, 2 = critical, from the zones of the gauge |
| `value`    | text with unit, up to 12 characters                                |
| `on`       | 1 = lit                                                            |
| `color`    | first letter: r, o, y, g, b, w                                     |
| `name`     | UTF-8, up to 16 characters for a gauge and 12 for a lamp           |

The screen shows ASCII and the Polish letters, everything else becomes `?`. The checksum covers the
UTF-8 bytes.

Example: `$G,0,833,0,5.0 bar,Brake Pipe`. Changes go out at most every 100 ms, everything is repeated
once a second, and the controller drops an item it has not heard for three seconds. A controller without
a screen ignores these lines.

### Button lamps and headlight knob

```
$B,<buttons_hex>|C,<checksum>\n
$K,<positions>|C,<checksum>\n
```

`$B` has one bit per button, numbered as in the frames from the controller, and 1 lights the lamp in it. The
profile names the button of a lamp in `leds[].button`. The lamps go dark when nothing came for three seconds.
`$K` tells how many settings the headlight knob has, which is the number of step labels of axis 8.

### Language

`$T,<language>|C,<checksum>\n` with `pl` or `en` sets the language of the screen. DragonBridge sends it
once a second, also without the game, and sends every name in the same language. The controller keeps
it, so the screen stays in that language without DragonBridge.

### Password on Wi-Fi

```
$W,<text>|C,<checksum>\n
```

Every desk with a radio makes a password at its first start. Over the cable it sends it every two seconds, so DragonBridge
learns it by itself. On port 7070 it is the first line that DragonBridge sends, and the desk answers:

| Answer | Meaning                                                                       |
| ------ | ----------------------------------------------------------------------------- |
| `ok`   | the frames follow                                                             |
| `no`   | wrong password, the desk closes the connection                                |
| `busy` | another DragonBridge is connected and was heard within the last three seconds |

The web server wants the same password on Wi-Fi: in the header `X-DragonBridge-Key`, or as HTTP basic authentication with the
name `dragonbridge`. Neither link is encrypted: the password keeps other people in the same network out, not somebody who can
record its traffic.

### Game

`$S,1|C,<checksum>\n` says that DragonBridge is connected to the game. It comes once a second. While it does, the desk refuses to
calibrate a lever, to change its type and to switch its emergency brake zone on or off, from a browser or from DragonBridge. The settings page then saves nothing at all, because the desk restarts after that.

### Vehicle functions on the screen

DragonBridge also sends the `screenControls` of the profile, up to 32, and keeps their values, because
the game does not report inputs back:

```
$M,<slot>,<kind>,<confirm>,<value>,<label>|C,<checksum>\n
$N,<text>|C,<checksum>\n
```

`kind` is `p` (a press acts at once) or `e` (choose a value with the knob). `confirm` = 1 asks first.
`value` has up to 8 characters, `?` until the function was used once, and `label` up to 16.
`$N` shows a message of up to 38 characters for two seconds, such as the chosen light signal.

The controller answers with what the driver did:

```
$E,<slot>,<action>[,<steps>]|C,<checksum>\n
```

| Action | Meaning                                      |
| ------ | -------------------------------------------- |
| `E`    | start choosing a value                       |
| `T`    | knob turned by `steps`, negative to the left |
| `P`    | pressed: act, or send the chosen value       |
| `B`    | cancelled, nothing is sent                   |

A push function sends its second value and 0.5 s later the first.
