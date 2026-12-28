# main board: 12 V for the lamps, 5 V for the Pico, which feeds the display from its 3.3 V, 20 V for the motors. Limits at the corners, from the data sheets (TPSM33615 SNVSCB1, TPS1H200A, TCA9534A). Run it after a change of any value
# Every line is asserted, so the script stops at the first limit that does not hold
import itertools

VREF = 0.99, 1.0, 1.01


def ok(what, v, lo, hi, unit='V'):
    print(f'{what}: {v[0]:.2f} to {v[1]:.2f} {unit}, allowed {lo} to {hi}')
    assert lo <= v[0] and v[1] <= hi, what


def span(f, *r):  # corners of resistors with 1 %
    v = [f(*(x * s for x, s in zip(r, c))) for c in itertools.product((0.99, 1.01), repeat=len(r))]
    return min(v), max(v)


# TPSM33615, data sheet SNVSCB1. on: the shortest pulse it can make is 75 ns, off: 85 ns. farad: output capacitance it needs at the least (table 7-1), 2 x 22 uF of X7R 25 V keep about 10 uF each at 12 V and 18 uF each at 5 V
for name, vout, top, bottom, f, io, lo, hi, need, have, eff in (('12 V', 12, 100e3, 9.1e3, 2.2e6, 0.75, 11.4, 12.6, 5, 20, 0.92), ('5 V', 5, 30e3, 7.5e3, 1e6, 0.8, 4.75, 5.25, 25, 36, 0.88)):
    a, z = span(lambda t, b: 1 + t / b, top, bottom)
    ok(f'{name} rail', (a * VREF[0], z * VREF[2]), lo, hi)
    ok(f'{name} divider in parallel, kOhm', (top * bottom / (top + bottom) / 1e3,) * 2, 5, 10, 'k')
    ok(f'{name} pulse at 17.5 to 22 V', (vout / 22 / f * 1e9, vout / 17.5 / f * 1e9), 75, 1e9 / f - 85, 'ns')
    ok(f'{name} current', (0, io), 0, 1.5, 'A')
    ok(f'{name} output capacitors', (have, have), need, 10 * need, 'uF')
    # efficiency from figure 8-7, 24 V in; 54.1 degrees per watt on the test board of the standard, the board of the maker has 22
    ok(f'{name} chip in air of 50 degrees', (50, 50 + vout * io * (1 / eff - 1) * 54.1), 0, 125, 'C')
# start of the 12 V: 1.16 to 1.3 V at EN rising, 0.275 to 0.404 V less falling
on = span(lambda t, b: 1 + t / b, 130e3, 10e3)
rise, fall = (on[0] * 1.16, on[1] * 1.3), (on[0] * (1.16 - 0.404), on[1] * (1.3 - 0.275))
ok('12 V starts', rise, 15.8, 18.6)  # above a 15 V contract + 5 %, below 20 V - 5 % - the loss of a cable with 1.5 A
print(f'it stops at {fall[0]:.1f} to {fall[1]:.1f} V')
ok('V20_OK, from VCC of U3 through R17 and R35', (span(lambda t, b: 3.1 * b / (t + b), 10e3, 100e3)[0], span(lambda t, b: 3.5 * b / (t + b), 10e3, 100e3)[1]), 0.7 * 3.3, 5.5)
ok('VBUS_SENSE at 19 to 21 V', (span(lambda t, b: 19 * b / (t + b), 68e3, 10e3)[0], span(lambda t, b: 21 * b / (t + b), 68e3, 10e3)[1]), 0, 3.3)
ok('USB_OK with 4.4 to 5.5 V from a computer', (span(lambda t, b: 4.4 * b / (t + b), 10e3, 22e3)[0], span(lambda t, b: 5.5 * b / (t + b), 10e3, 22e3)[1]), 0.7 * 3.3, 5.5)
ok('gate of Q2 at 21.5 V, R5 and R6 with 5 %', (0, 21.5 * 105 / (105 + 20.9)), 0, 20)
# 1 oz copper: a track of 0.5 mm, 35 um thick, warms by 10 degrees at this current (IPC-2221, outer layer)
track = 0.048 * 10**0.44 * (0.5 / 0.0254 * 35 / 25.4) ** 0.725
ok('current at 20 V with everything on', (0, (12 * 0.75 + 5 * 0.5) / 0.85 / 19), 0, round(track, 2), 'A')
ok('current of the lamps', (0, 0.75), 0, round(track, 2), 'A')
# The whole desk behind one charger, at every voltage at which the firmware lets it run (MIN_VBUS_MV to MAX_VBUS_MV): the lamps, display and Pico behind their converters, and for each lever its motor
# and 0.04 A for the chips and lamps of its board (estimated). The firmware lowers what a motor may take with the voltage: motorWatts in src-firmware/firmware/protocol.h, the same count as here
DESK, BOARD, WATT_MAX, FUSE = (12 * 0.75 + 5 * 0.5) / 0.85, 0.04, 7, 2.2  # FUSE: F1 carries 2.22 A at 50 degrees


def watts(volt, amps, levers):
    amps = min(amps, FUSE)
    return min(WATT_MAX, 0.355 * volt, (amps * volt - DESK) / levers - BOARD * volt)


for levers, charger in ((1, 1.5), (2, 1.5), (3, 2.25), (4, 3)):
    V = [v / 10 for v in range(170, 221)]
    ok(f'desk with {levers} motor levers, 17 to 22 V', (0, max(DESK / v + levers * (watts(v, charger, levers) / v + BOARD) for v in V)), 0, min(charger, FUSE), 'A')
    # two modules on one side: the fuse holds 1.1 A at 23 degrees, 0.83 A at 50 and 0.73 A at 60 (data book of Littelfuse, 1812L110/33). The ribbon stands 1 A, and U6 lets about 0.5 A into a module
    if levers > 1:
        ok('  two of them on one ribbon, fuse F2 or F3 at 50 degrees', (0, max(2 * (watts(v, charger, levers) / v + BOARD) for v in V)), 0, 0.83, 'A')
    print(f'  a motor gets {watts(17, charger, levers):.1f} W at 17 V, {watts(19, charger, levers):.1f} W at 19 V, {watts(20, charger, levers):.1f} W at 20 V')
# the brake resistors of a lever board, 3 x 33 Ohm 1 % in series, should their transistor stay on: 21 V is the most a charger gives, at 22.5 V, 21.8 to 23.2 with the error of the chip, the chopper starts
ok('one brake resistor with its transistor stuck on, 21 V', (0, (21 / (3 * 33 * 0.99)) ** 2 * 33), 0, 2, 'W')
ok('one brake resistor at 23.2 V, the highest start of the chopper', (0, (23.2 / (3 * 33 * 0.99)) ** 2 * 33), 0, 2, 'W')
