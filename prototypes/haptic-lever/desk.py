#!/usr/bin/env python3
"""Sums behind DESK.md: motor voltage, power of the whole desk, and the load of the module bus. Run it to print them."""
import math

# Motor and driver: control.h, rig.h; losses assumed where said
KT, OHM, HENRY, POLES, RATIO, GRIP = 0.3394, 3.9, 8.9e-3, 50, 3, 0.105
DRIVER_OHM, PWM_HZ, DROP = 0.1, 35e3, 2.5  # transistors and sense resistor; StealthChop; V lost in limiter and diode
NEWTON = KT * RATIO / GRIP  # per A
AWG26, CONTACT = 0.134, 0.020  # ohm per metre, ohm per contact (assumed)

print('Motor voltage')
speed = 5 * RATIO  # rad/s of the motor: the lever at 5 rad/s, up to where the full force is allowed
amps = 8 / NEWTON
need = math.hypot(amps * (OHM + DRIVER_OHM) + KT * speed, amps * speed * POLES * HENRY)
for charger, offered in ((9, 27), (15, 45), (20, 60)):
    volts = charger - DROP
    duty = min(1, need / volts)
    ripple = volts * duty * (1 - duty) / HENRY / PWM_HZ
    step = volts / 256 / (OHM + DRIVER_OHM) * NEWTON
    print(f'   {charger} V, {volts} V at the driver: {volts / need:.1f} times the {need:.1f} V of 8 N at 5 rad/s, one step {step:.2f} N, ripple {ripple * NEWTON:.2f} N at {PWM_HZ / 1000:.0f} kHz, charger gives {offered} W')
assert (20 - DROP) / need > 1.5
print('Force')
for newton in (4.5, 6.9, 8):
    a = newton / NEWTON
    print(f'   {newton} N: {a:.2f} A, copper {a * a * OHM:.2f} W, motor +{a * a * OHM / (85e-4 * 10):.0f} K, driver {a * a * DRIVER_OHM + 0.025 * 17:.2f} W')

print('Power at the USB-C socket, everything at once')
parts = {
    '24 lamps at 20 mA': 24 * 0.02 * 11.88 / 0.85,
    'Pico and display': 0.25 * 5.08 / 0.90,
    'gauge module, 0.2 A at 5 V': 0.2 * 5.08 / 0.90,
    'two levers at their limit of 0.23 A': 2 * 0.23 * 20,
    'their processors and sensors': 2 * 0.5 / 0.85,
}
for name, watts in parts.items():
    print(f'   {name:38} {watts:5.1f} W')
total = sum(parts.values())
print(f'   {"together":38} {total:5.1f} W = {total / 20:.2f} A, {60 - total:.1f} W of 60 W left')
assert total < 0.5 * 60
drop = 0.23 * (AWG26 * 0.5 + 2 * CONTACT) * 2
print(f'   cable of a lever, 0.5 m, AWG 26, one wire each way: {drop:.3f} V lost')

print('Bus')


def share(bits, per_second, hertz):
    return 100 * bits * per_second / hertz


ANGLE, STATUS, TARGET = 5 * 9 + 3, (3 + 8) * 9 + 3, (2 + 4) * 9 + 2  # bits: address, register, address and data; start and stop
for hertz in (400e3, 100e3):
    print(
        f'   {hertz / 1e3:.0f} kHz: angle 1000 times a second {share(ANGLE, 1000, hertz):.0f} %, status 100 times {share(STATUS, 100, hertz):.1f} %, target 50 times {share(TARGET, 50, hertz):.1f} %'
    )
    assert share(ANGLE, 1000, hertz) + share(STATUS, 100, hertz) + share(TARGET, 50, hertz) < 80
