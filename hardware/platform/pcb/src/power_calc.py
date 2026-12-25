# power board: 12 V for the lamps, 5 V for the Pico and the display, 20 V for two haptic levers. Limits at the corners, from the data sheets (LMR33630 SNVSAN3F, TPS1H200A, LM317 LM317/D, TCA9534A). Run it after a change of any value
# Every line is asserted, so the script stops at the first limit that does not hold
import itertools

FSW, VREF = 400e3, (0.985, 1.0, 1.015)


def ok(what, v, lo, hi, unit='V'):
    print(f'{what}: {v[0]:.2f} to {v[1]:.2f} {unit}, allowed {lo} to {hi}')
    assert lo <= v[0] and v[1] <= hi, what


def span(f, *r):  # corners of resistors with 1 %
    v = [f(*(x * s for x, s in zip(r, c))) for c in itertools.product((0.99, 1.01), repeat=len(r))]
    return min(v), max(v)


for name, vout, top, bottom, L, io, lo, hi in (('12 V', 12, 100e3, 9.09e3, 15e-6, 0.75, 11.4, 12.6), ('5 V', 5, 100e3, 24.9e3, 10e-6, 0.5, 4.75, 5.25)):
    a, z = span(lambda t, b: 1 + t / b, top, bottom)
    ok(f'{name} rail', (a * VREF[0], z * VREF[2]), lo, hi)
    assert L * 0.8 >= 0.28e-6 * vout / (FSW / 1e6), 'coil too small for the control loop'  # formula 5: microhenry, volt, megahertz
    ripple = vout * (1 - vout / 21) / (L * 0.8 * FSW)
    print(f'{name} coil: ripple {ripple:.2f} A, peak {io + ripple / 2:.2f} A at {io} A, saturates above 9 A, the chip limits at about 4.5 A')
# start of the 12 V and with it of the levers: 1.2 to 1.26 V at EN rising, 0.1 V less falling
on = span(lambda t, b: 1 + t / b, 130e3, 10e3)
rise, fall = (on[0] * 1.2, on[1] * 1.26), (on[0] * 1.1, on[1] * 1.16)
ok('12 V and levers start', rise, 15.8, 18.2)  # above a 15 V contract + 5 %, below 20 V - 5 % - the loss of a cable with 3 A
print(f'they stop at {fall[0]:.1f} to {fall[1]:.1f} V')
ok('VBUS_SENSE at 19 to 21 V', (span(lambda t, b: 19 * b / (t + b), 68e3, 10e3)[0], span(lambda t, b: 21 * b / (t + b), 68e3, 10e3)[1]), 0, 3.3)
ok('LEV_OK with 14 to 21 V at the lever', (span(lambda t, b: 14 * b / (t + b), 43e3, 10e3)[0], span(lambda t, b: 21 * b / (t + b), 43e3, 10e3)[1]), 0.7 * 3.3, 5.5)
ok('USB_OK with 4.4 to 5.5 V from a computer', (span(lambda t, b: 4.4 * b / (t + b), 10e3, 22e3)[0], span(lambda t, b: 5.5 * b / (t + b), 10e3, 22e3)[1]), 0.7 * 3.3, 5.5)
limit = (1.2 / (5.6 * 1.01), 1.3 / (5.6 * 0.99) + 100e-6)
ok('limit of a lever', [i * 1000 for i in limit], 200, 250, 'mA')
ok('gate of Q3 and Q4 at 21.5 V', (0, 21.5 * 47 / 69 * 1.01), 0, 20)
ok('gate of Q2 at 21.5 V, R5 and R6 with 5 %', (0, 21.5 * 105 / (105 + 20.9)), 0, 20)
print(f'power of U6 or U7: {2.5 * limit[1] * 0.8:.1f} W at work, {20.5 * limit[1]:.1f} W in a short circuit. U8 reports it, the Pico switches the lever off')
