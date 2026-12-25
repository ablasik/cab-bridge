# haptic board and its sensors: loads, bus, monostables, clamp, start and faults at the corners of the data sheets. Run it after a change of any value: python3 haptic_calc.py
# RP2350 RP-008373, TLV755P SBVS320C, 74HC123 Nexperia, TMC5160A rev. 1.18, MA600A rev. 0.8, SMBJ Littelfuse, NX3020NAK, BSS138P, Bel 0ZCJ, LM317 LM317/D. Bus model: prototypes/electronics-sim/signals.py
# Every line is asserted, so the script stops at the first limit that does not hold
import math
from boards import B

h, w = B['haptic'], B['power']


def ok(what, v, lo, hi, unit='V'):
    v = v if isinstance(v, tuple) else (v, v)
    print(f'{what}: ' + ' to '.join(f'{x:.4g}' for x in dict.fromkeys(v)) + f' {unit}, allowed {lo:g} to {hi:g}')
    assert lo <= min(v) and max(v) <= hi, what


def value(b, ref):  # what the board says, so this file never lags behind it
    v = next(q['val'] for q in b.parts if q['ref'] == ref).split()[0]
    for k, f in (('k', 1e3), ('R', 1.0), ('n', 1e-9), ('u', 1e-6), ('p', 1e-12)):
        if k in v:
            a, z = v.split(k)
            return float(f'{a}.{z or 0}') * f
    return float(v)


V = lambda r: value(h, r)
print('--- 5 V: pin 9 of the ribbon and U2 of the power board')
# at 3.3 V: processor at 150 MHz with both cores and the memory at work 60 mA assumed twice over, two sensors of 9.5 mA, driver module, pull-ups, lamp
i33 = 2 * 0.060 + 2 * 0.0095 + 0.002 + 3.3 / 4.7e3 * 2 + 1.3 / V('R5')
boards = 2
ok('one board on pin 9', i33 * 1000, 0, 350 * 0.8, 'mA')  # hold current of F1 at 40 degrees, about 0.8 of the one at 23
other = 0.5  # Pico and display, power_calc.py
ok('U2 of the power board with two haptic boards', other + boards * i33, 0, 3.0 * 0.5, 'A')  # half of the 3 A of the LMR33630
wire = 0.22 * 0.6  # ohm: 0.6 m of 28 AWG
low5 = 4.75 - 2 * wire * i33 - 1.2 * i33 - 0.4  # F1 after soldering, D1 cold
ok('input of the regulator', (low5, 5.25 - 0.2), 3.3 * 1.01 + 0.238, 5.5)  # dropout of the TLV75533 at its full 0.5 A
ok('its junction in a housing of 60 degrees', 60 + 231 * (5.05 - 3.3) * i33, 0, 125, 'C')  # 231 K/W in SOT23-5; i33 already counts the processor twice
back = i33 + 0.25 * 0.2  # a fifth of the motor current may come back through the ribbon instead of the ground of the 20 V plug
ok('ground of the ribbon, one contact alone', back, 0, 1.0, 'A')
print('--- I2C')
SW_OFF, SW_ON, CHIP, TRACK, RIBBON = 22.6, 100.4, 10.0, 0.1, 44.0  # pF, NX3020NAK off and on, input, per mm of track, per m of ribbon
own = SW_ON + CHIP + TRACK * 45 + RIBBON * 0.08  # tracks on both sides of the switch and a little more ribbon
absent = SW_OFF + TRACK * 15 + RIBBON * 0.08
desk = {1: 226.0, 4: 392.0}  # electronics-sim, left side with 1 and 4 modules, one angle sensor on
pull = 1 / (1 / 1500 + 1 / 4700)
for k, c in desk.items():
    for name, cap, r in (('without heartbeat', c + absent, pull), ('on the bus', c + own, 1 / (1 / pull + 1 / V('R11')))):
        t = 0.8473 * r * cap / 1e3
        f = 400 if k == 1 and cap < 300 else 100  # 298 ns of 300 at 400 kHz with one module and a haptic board: a side with a haptic board runs at 100 kHz. The 400 pF of the standard are passed with four modules, but the rise time is what they stand for
        print(f'{k} modules on the left ribbon, haptic board {name}: {cap:.0f} pF')
        ok(f'  rise time at {f} kHz', t, 0, {400: 300, 100: 1000}[f], 'ns')
ok('current into a low bus line', (3.3 * 1.02 - 0.4) / (1 / (1 / pull + 1 / V('R11'))) * 1000, 0, 3.0 * 1.05, 'mA')
print('--- monostables')
for name, r, c in (('motor', 'R18', 'C21'), ('bus', 'R19', 'C22')):
    t = tuple(0.47 * k * V(r) * V(c) * 1e3 for k in (0.99 * 0.9 * 0.85, 1.01 * 1.1 * 1.15))  # resistor, X7R capacitor, spread of the chip
    ok(f'{name} stays on after the last beat', t, 1.0, 5.0, 'ms')
ok('longest pause between two beats the firmware may make', 0.8, 0, 1.67 / 2, 'ms')  # both pins change at least every 0.4 ms
print('--- 20 V')
D = (22.2, 24.5)  # SMBJ20A at 1 mA
hot = D[1] * (1 + 9.5e-4 * 75) + 0.2  # its drift up to 100 degrees and the slope at the motor current
ok('clamp starts', D[0] * (1 - 9.5e-4 * 5), 21.5, 25)
ok('highest voltage at the driver', hot, 0, 35 * 0.8)  # the 35 V capacitor of the module, SUPPLY_MAX of the firmware is 28 V
ok('GP26 there', hot * V('R27') / (V('R26') + V('R27')) * 1.02, 0, 3.3)
peak = 0.25 * V('R24') * 1.01  # the ground of the driver module stands this far above ours
ok('GP27 at the limit of the supply', peak, 0, 3.3)
ok('VIO of the driver over the ground of its module', 3.3 * 0.985 - peak - 0.3e-3 * V('R16'), 3.05, 5.25)  # it needs 3.0 V
ok('R16 when a module stands one place off', 3.3**2 / V('R16') * 1000, 0, 125 * 0.7, 'mW')  # 0805
ok('current through D5 into a dead motor supply', 3.3 / V('R16') * 1000, 0, 100, 'mA')
ok('capacitors at 20 V', (V('C24') + 10e-6) * 1e6, 0, 20, 'uF')
ok('clamp while a hand shakes the lever', 60 + 0.2 * 100, 0, 150 * 0.8, 'C')  # 100 K/W on the pads alone
ok('clamp after one pull, 3.5 W for 0.3 s', 60 + 3.5 * 15, 0, 150, 'C')  # 15 K/W at 0.3 s, assumed
gate = V('R22') / (V('R22') + V('R23'))
ok('gate of Q4', (hot * gate * 1.02), 4.5, 20)
ok('gate of Q4 with the 12 V of a low supply', 12 * gate * 0.98, 4.5, 20)
print('Q3 has its gate at 3.3 V and its source at the seat contact:')
ok('  module in place, contact at the voltage over R24', 3.3 * 0.97 - peak, 1.5 * 1.5, 12)
print('  no module: R17 pulls the contact to 3.3 V, Q3 is off. No 3.3 V: its gate is low, Q3 is off')
print('  module one place to the front: the contact meets nothing or VIO, both high. One place to the rear: VM of the socket meets no pin. Turned round: the collar')
slew = 1 / (1 / V('R22') + 1 / V('R23')) * V('C23') * 1e3
print(f'  gate rises with {slew:.2f} ms')
print('--- start and switch-off by the power board')
lim = (1.2 / (5.6 * 1.01), 1.3 / (5.6 * 0.99))
fill = (V('C24') + 10e-6) * 1.2 * 20.5 / (lim[0] - 0.024 - 0.02)  # the driver takes 24 mA at rest
hold = value(w, 'R37') * 0.99 * value(w, 'C34') * 0.6 * math.log(3.2 / 1.5)  # 1 uF 50 V X7R left with 0.6 by age, tolerance and bias; Q8 opens at 1.5 V at most
ok('time to fill against the time the output is given', fill / hold, 0, 0.2, '')
stay = 1.5 * (43 * 1.01 + 10 * 0.99) / (10 * 0.99)
ok('LEV_OK of the power board while the clamp works', hot * 10 * 1.01 / (43 * 0.99 + 10 * 1.01), 0, 5.5 * 0.95)  # returned energy lifts its output as well
ok('the output stays on above', stay, 0, 10)  # SUPPLY_MIN of the haptic firmware less 2 V: the motor is off before
ok('a short is off again after', value(w, 'R37') * 1.01 * value(w, 'C34') * 1.1 * math.log(3.4 / 0.9) * 1e3, 20, 200, 'ms')
print('a dip below that voltage of up to %.0f ms does not switch it off' % (hold * 1e3 * 0.5))
print('hot plug: the 20 V plug sees 10 uF behind Q4, which opens only %.2f ms after contact, and the limit of the power board' % slew)
