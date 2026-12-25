# haptic board and its sensors: loads, bus, monostables, clamp, start and faults at the corners of the data sheets. Run it after a change of any value: python3 haptic_calc.py
# RP2350 RP-008373, TLV755P SBVS320C, 74HC123 Nexperia, TMC5160A rev. 1.18, MA600A rev. 1.1, SMBJ Littelfuse, NX3020NAK, BSS138P, Bel 0ZCJ, LM317 LM317/D. Bus model: prototypes/electronics-sim/signals.py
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
hot = D[1] * (1 + 9.5e-4 * 86) + 0.2  # its drift up to 111 degrees, see below, and the slope at the motor current
ok('clamp starts', D[0] * (1 - 9.5e-4 * 5), 21.5, 25)
ok('highest voltage at the driver while the motor works', hot + 0.3, 0, 28 / 1.033)  # Q4 at 0.25 A and 0.5 ohm when hot. The firmware lets go at 28 V (SUPPLY_MAX) after three steps in a row above it: no false alarm. It reads the voltage with 1.8 % from the resistors and 1.5 % from the 3.3 V
ok('  and once with Q4 open, through the diode inside it', hot + 1.2, 0, 35 * 0.85)  # 1.2 V at 1 A, Vishay 68980 page 2. The motor is let go by then; 35 V is the capacitor of the module, 15 % kept free for a single event, 60 V the chip
ok('GP26 there', (hot + 1.2) * V('R27') / (V('R26') + V('R27')) * 1.02, 0, 3.3)
peak = 0.25 * V('R24') * 1.01  # the ground of the driver module stands this far above ours
ok('GP27 at the limit of the supply', peak, 0, 3.3)
ok('VIO of the driver over the ground of its module', 3.3 * 0.985 - peak - 0.3e-3 * V('R16'), 3.05, 5.25)  # it needs 3.0 V
ok('R16 when a module stands one place off', 3.3**2 / V('R16') * 1000, 0, 125 * 0.7, 'mW')  # 0805
ok('current through D5 into a dead motor supply', 3.3 / V('R16') * 1000, 0, 100, 'mA')
ok('capacitors at 20 V', (V('C24') + 10e-6) * 1e6, 0, 20, 'uF')
# What comes back, simulated with plant.h of prototypes/haptic-lever and a firm hand: 0.51 W on average while the lever goes to and fro through its whole travel five times a second (sim.cpp, supply(); 0.16 W at three times), 0.07 J at most in one pull or throw.
# A wrong program that drives with the movement, while a hand shakes four times a second: 1.13 J in 0.3 s, 3.2 W on average, not proven to be the most
shaken, pull, wrong = 0.51, 0.07, 1.13 / 0.3
warm = 60 + shaken * 100  # junction to ambient 100 K/W on 5 x 5 mm of copper, SMBJ data sheet page 1
ok('clamp while the lever is shaken without end', warm, 0, 150 * 0.8, 'C')
pulse = 600 * 1.44e-3 * (150 - warm) / 125  # J: 600 W falling to one half in 1 ms, derated to the warm junction
ok('one pull against the pulse the warm clamp stands', pull / pulse, 0, 0.5, '')
ok('wrong program and one wild pull of 0.3 s', 60 + wrong * 20, 0, 150, 'C')  # 20 K/W junction to lead is what the junction can rise above the board at most
print('  wrong program and shaking without end is too much for it: 3.2 W on 100 K/W. A clamp of this kind fails as a short (data sheet page 1), the limit of the power board holds and switches off')
ok('mean power against the 0.9 W that bring the clamp to 150 degrees', shaken / 0.9, 0, 0.6, '')
gate = V('R22') / (V('R22') + V('R23'))
ok('gate of Q4', (hot * gate * 1.02), 4.5, 20)
ok('gate of Q4 with the 12 V of a low supply', 12 * gate * 0.98, 4.5, 20)
print('Q3 has its gate at 3.3 V and its source at the seat contact:')
ok('  module in place, contact at the voltage over R24', 3.3 * 0.97 - peak, 1.5 * 1.5, 12)
print('  no module: R17 pulls the contact to 3.3 V, Q3 is off. No 3.3 V: its gate is low, Q3 is off')
print('  module one place to the front: the contact meets nothing or VIO, both high. One place to the rear: VM of the socket meets no pin. Turned round: the collar')
slew = 1 / (1 / V('R22') + 1 / V('R23')) * V('C23') * 1e3
print(f'  gate rises with {slew:.2f} ms')
print('--- logic lines of the driver module, TMC5160A data sheet pages 25, 120 and 123, RP2350 pages 1336 and 1337')
line = 3.5 + 5 + 0.1 * 70  # pF: pin, contact and tracks on both boards
up = 1.2 * V('R32') * 1.01 * line / 1e3  # ns to 0.7 or 0.3 of the voltage
high, read = 133, 187  # ns in the compiled firmware: SCK high, falling edge to reading SDO. The internal clock allows 4 MHz (page 25)
ok('SCK, SDI and CS late by', up, 0, high / 4, 'ns')
ok('answer after the falling edge of SCK', up + 30 + 5 + 1.2 * V('R34') * 1.01 * (5 + line) / 1e3 + 14, 0, read * 0.85, 'ns')  # filter of the chip and its output; two cycles in the synchroniser of U1
ok('SCK high, less the edge', high - up, 1e3 / 11.5 + 10, 1e3, 'ns')  # one clock of 11.5 MHz and 10 ns
pullup = 3.3 * 1.02
ok('EN low at the module', 0.33 + (pullup - 0.33) * V('R30') / (V('R30') + V('R14')) + 10e-6 * V('R30'), 0, 0.3 * 3.05)  # output of the 74HC123 at 4 mA, pull-up, leakage. The module puts nothing else on EN (board file v1.5)
ok('CS low at the module', 0.5 + (pullup - 0.5) * V('R33') / (V('R33') + V('R15')) + 10e-6 * V('R33'), 0, 0.3 * 3.05)
ok('CS high at the module while U1 is held in reset, share of VIO', (V('R33') + 36e3) / (V('R33') + 36e3 + V('R15')), 0.7, 1, '')  # its pin pulls down with 36 k at least then
ok('SDO low at GP4 with the pull-up in U1', peak + 0.2 + (pullup - 0.2) * V('R34') / (V('R34') + 32e3), 0, 0.8)
ok('SEAT low at GP10 with the pull-up in U1 and its leakage', peak + (pullup / 32e3 + 120e-6) * V('R36'), 0, 0.8)  # RP2350-E9: the pin gives about 120 uA between low and high
ok('20 V off: current into each logic pin with VIO at nothing', (pullup - 0.5) / V('R32') * 1e3, 0, 5, 'mA')  # the data sheet names 500 mA for a moment
ok('module turned round: output of U6 into its ground', pullup / V('R30') * 1e3, 0, 4, 'mA')
gone = 3.3 * 1.02 - 0.9  # SEAT here opens Q3 (BSS138P, lowest threshold), so Q4 opens and the 20 V go
sink = (gone - 0.5) / V('R35') * 1e3 * 5 + 5e-1  # STEP with DIR, SDI, SCK, CS and EN, all low: more than ever happens
ok('  at rest: what the module can lose through its logic pins before Q3 opens', sink, 0, 18, 'mA')  # less than the 18 mA it draws, so its ground rises and SEAT sees it. A chip in reset might draw less, but then the motor is off
leak = 70e-6  # A: D6 at 3.3 V typically 7 uA (its data sheet, figure 2, drawn on), ten times that when hot
ok('SEAT without a module: gate over source of Q3', 3.3 * 1.02 - (3.3 * 1.02 - leak * V('R17')), 0, 0.9 * 0.5)  # lowest threshold of the BSS138P, half of it when hot


def loose(amps, resets=True, store=5e-6, diode=True):
    """Ground contact J7.2 opens while the motor carries current. The module hangs on its own capacitor (10 uF, 5 left at 20 V) and on SEAT. When its ground has risen by a volt, VCC_IO is too low and the chip
    lets the coils go: their current then runs out of VM and wants back into the ground of the module. Returns the largest values: volts over the module, VCC_IO over its ground, SEAT; amps and mJ of D6 each way."""
    dt, henry, ohm, c24 = 5e-8, 8.9e-3, 4.0, 6e-6
    v, g, i, gate, low, on, duty = 20.0, 0.1, amps, 10.0, 0.0, True, amps * 4.0 / 20
    o = dict(module=0, vio=0, seat=0, back=0, through=0, back_mJ=0, through_mJ=0)
    for _ in range(int(3e-3 / dt)):
        m = v - g
        low = low + dt if 3.3 - g < 2.2 else 0
        on = on and m > 4 and not (resets and low > 10e-6)
        if on:
            i += (duty * m - ohm * i) / henry * dt
        elif i > 0:
            i = max(0, i - (m + 1.5 + ohm * i) / henry * dt)  # two body diodes
        take = duty * i + 0.024 if on else -i if i > 0 else 0.024 if m > 4 else 0
        d6 = 0 if not diode else (g - 5.36) / 4 if g > 5.36 else (g + 1.11) / 0.45 if g < -1.11 else 0  # at most 1.2 V at 0.2 A, its data sheet page 2
        pins = 5 * (g - math.copysign(0.6, g)) / V('R30') if abs(g) > 0.6 else 0
        vio = (g - 3.9) / V('R16') if g > 3.9 else 0
        home = d6 + pins + vio + (g - 3.3) / V('R17')
        gate += ((10 - gate) / 235e-6 if g < 2.4 else -gate / 470e-6) * dt  # Q3 and Q4
        top = hot if gate > 2 else hot + 1.2
        v += ((0.25 if gate > 2 and v < 20 else 0) - (max(v - top, 0) / 0.5) - home) / c24 * dt
        g = v - m - (home - take) / store * dt
        o['module'], o['vio'], o['seat'] = max(o['module'], v - g), max(o['vio'], 3.3 * 1.02 - g), max(o['seat'], g)
        o['back'], o['through'] = max(o['back'], -d6), max(o['through'], d6)
        o['back_mJ' if d6 < 0 else 'through_mJ'] += d6 * g * dt * 1e3
    return o


print('ground contact J7.2 opens while the motor carries current, 0.83 A as the firmware allows in one phase, and 1.17 A, the sum of both, in one coil (more energy than two hold):')
bare = loose(0.83, diode=False)
print(f'  without D6: {bare["module"]:.0f} V over the module, VCC_IO {bare["vio"]:.0f} V over its ground')
O = [loose(a, k, c) for a in (0.83, 1.17) for k in (True, False) for c in (3e-6, 5e-6)]  # also with a chip that does not reset
top = {k: max(o[k] for o in O) for k in O[0]}
ok('  with D6: over the module', top['module'], 0, 35 * 0.85)
ok('  VCC_IO over its ground', top['vio'], 0, 5.25)
ok('  SEAT', top['seat'], 0, 7)  # above 5.5 V only when the chip does not reset; R36 limits what GP10 then gets
# GP10 has no diode to the 3.3 V: without current in R36 its pad follows SEAT. Its limits are -0.5 and 5.5 V (RP-008373 table 1680), so the case of a chip that does not reset passes them for less than a
# millisecond. Accepted: that needs an open contact and a second fault at once. Below ground its diode takes what R36 lets through
ok('  SEAT, and with it the pad of GP10, when the chip resets as it should', max(o['seat'] for o, (a, k, c) in zip(O, [(a, k, c) for a in (0.83, 1.17) for k in (True, False) for c in (3e-6, 5e-6)]) if k), 0, 5.5)
ok('  out of the pad of GP10 through R36 while SEAT is below ground', (1.11 + 0.45 * top['back'] - 0.3) / V('R36') * 1e3, 0, 1, 'mA')
ok('  D6 backwards, forwards of the diode', top['back'], 0, 1.5, 'A')
ok('  D6 in all', top['back_mJ'] + top['through_mJ'], 0, 10, 'mJ')  # its curve: 200 W for 1 ms, about 200 mJ, typical at 25 degrees
print('  module turned round: its SDI stands on VIO of the socket and holds SEAT high through its own supply, so Q4 stays open')
print('20 V turned round: with the ribbon plugged in the grounds are joined, LEVER stays near ground and the limit of the power board trips')
print('  without the ribbon D3 conducts in front of Q4 and holds LEVER at about -0.8 V. Only leakage pulls VM along, through the diode inside Q4 (0.3 to 0.4 V): about -0.5 V, the limit of the TMC5160, and not the -0.8 V that D3 behind Q4 gave')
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
