# main board: 12 V for the lamps, 5 V for the Pico, which feeds the display from its 3.3 V, 20 V for the motors. Limits at the corners, from the data sheets (LMR33630 SNVSAN3F, TPS1H200A, TCA9534A). Run it after a change of any value
# Every line is asserted, so the script stops at the first limit that does not hold
import itertools

FSW, VREF = 400e3, (0.985, 1.0, 1.015)


def ok(what, v, lo, hi, unit='V'):
    print(f'{what}: {v[0]:.2f} to {v[1]:.2f} {unit}, allowed {lo} to {hi}')
    assert lo <= v[0] and v[1] <= hi, what


def span(f, *r):  # corners of resistors with 1 %
    v = [f(*(x * s for x, s in zip(r, c))) for c in itertools.product((0.99, 1.01), repeat=len(r))]
    return min(v), max(v)


for name, vout, top, bottom, L, io, lo, hi in (('12 V', 12, 100e3, 9.1e3, 15e-6, 0.75, 11.4, 12.6), ('5 V', 5, 30e3, 7.5e3, 15e-6, 0.5, 4.75, 5.25)):
    a, z = span(lambda t, b: 1 + t / b, top, bottom)
    ok(f'{name} rail', (a * VREF[0], z * VREF[2]), lo, hi)
    assert L * 0.8 >= 0.28e-6 * vout / (FSW / 1e6), 'coil too small for the control loop'  # formula 5: microhenry, volt, megahertz
    ripple = vout * (1 - vout / 21) / (L * 0.8 * FSW)
    print(f'{name} coil: ripple {ripple:.2f} A, peak {io + ripple / 2:.2f} A at {io} A, saturates above 9 A, the chip limits at about 4.5 A')
# start of the 12 V: 1.2 to 1.26 V at EN rising, 0.1 V less falling
on = span(lambda t, b: 1 + t / b, 56e3, 4.3e3)
rise, fall = (on[0] * 1.2, on[1] * 1.26), (on[0] * 1.1, on[1] * 1.16)
ok('12 V starts', rise, 15.8, 18.2)  # above a 15 V contract + 5 %, below 20 V - 5 % - the loss of a cable with 3 A
print(f'it stops at {fall[0]:.1f} to {fall[1]:.1f} V')
ok('VBUS_SENSE at 19 to 21 V', (span(lambda t, b: 19 * b / (t + b), 68e3, 10e3)[0], span(lambda t, b: 21 * b / (t + b), 68e3, 10e3)[1]), 0, 3.3)
ok('USB_OK with 4.4 to 5.5 V from a computer', (span(lambda t, b: 4.4 * b / (t + b), 10e3, 22e3)[0], span(lambda t, b: 5.5 * b / (t + b), 10e3, 22e3)[1]), 0.7 * 3.3, 5.5)
ok('gate of Q2 at 21.5 V, R5 and R6 with 5 %', (0, 21.5 * 105 / (105 + 20.9)), 0, 20)
# 1 oz copper: a track of 0.5 mm, 35 um thick, warms by 10 degrees at this current (IPC-2221, outer layer)
track = 0.048 * 10**0.44 * (0.5 / 0.0254 * 35 / 25.4) ** 0.725
ok('current at 20 V with everything on', (0, (12 * 0.75 + 5 * 0.5) / 0.85 / 19), 0, round(track, 2), 'A')
ok('current of the lamps', (0, 0.75), 0, round(track, 2), 'A')
# the whole desk at 20 V: lamps, display and Pico 0.71 A, a motor 0.25 A while it holds its full force (simulated). A charger may be 5 % low, so 5 % stay free
for levers, charger in ((1, 1.5), (2, 1.5), (3, 2.25)):
    ok(f'desk with {levers} motor levers', (0, 0.71 + 0.25 * levers), 0, round(charger * 0.95, 2), 'A')
# a side with two modules: 7 W is the most the firmware gives a motor (WATT_MAX), 0.04 A for the chips and lamps of a lever board (estimated). The fuse holds 1.1 A at 23 degrees and 72 % of it at 50
# in a closed housing (bel-0zcf.pdf, the table of a fuse of the same kind). The ribbon stands 1 A, and U6 lets 0.51 A into a module
ok('two lever modules on one ribbon, fuse F2 or F3 in a warm housing', (0, (7 / 20 + 0.04) * 2), 0, round(1.1 * 0.72, 2), 'A')
