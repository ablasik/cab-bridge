"""Every check of the desk electronics. Prints the table and writes it into README.md. `python run.py --check` only tests the models."""

import math
import pathlib
import sys

import numpy as np

import power
import short
import signals
from short import ipc

ROWS = []


def check(name, limit, worst, unit, source, kind, upper=True, note=''):
    """`upper`: the value has to stay below the limit. The margin is relative to the limit."""
    m = (limit - worst) / limit if upper else (worst - limit) / limit
    ROWS.append((m, name, ('≤ ' if upper else '≥ ') + f'{limit:.3g} {unit}', f'{worst:.3g} {unit}', f'{m * 100:+.0f} %', kind, source, note))
    return worst


# ---------------------------------------------------------------- loads
LAMP = 0.020  # A at 12 V, the planned value of the project. A seller names 15 mA, ONPOW nothing
V12 = 1.229 * (1 + 130 / 15)
I5 = 0.25  # A at 5 V: Pico 2 W with radio, display, expanders
AWG26, AWG28 = 0.134, 0.213  # ohm per metre of solid copper area


def port(vsrc, lamps, rcable, i5=I5):
    """Working point with constant power loads: current, voltage at VBUS behind the fuse."""
    p = lamps * LAMP * V12 / 0.85
    i = 0.0
    for _ in range(200):
        v = vsrc - i * (rcable + power.F1)
        i = p / v + (i5 if v < 5.2 else i5 * 5.08 / 0.9 / v)
    return i, v


def wire(i, r_m, d_mm, h=25.0):
    """Heating of a single wire in still air in K: copper loss against convection and radiation, h in W/m2K."""
    return i**2 * r_m / (h * math.pi * d_mm * 1e-3)


AMB = short.AMB  # inside the housing: 25 C and the 25 K of DESIGN.md
CABLE = 0.25  # ohm, USB Type-C allows 0.75 V at 3 A over both conductors

# ---------------------------------------------------------------- supply, steady
i, v = port(4.75, 24, CABLE)
check('5 V 3 A port, 24 lamps: input current', 3.0, i, 'A', 'USB Type-C 3 A', 'calc')
check('5 V 3 A port, 24 lamps: VBUS, buck U2 stays on', 3.9, v, 'V', 'TPS54302 5.5, falling lockout maximum', 'calc', False)
check('5 V 3 A port, 24 lamps: VBUS, U1 sees no unplug', 3.4, v, 'V', 'STUSB4500 table 22, VTHUSB', 'calc', False)
ADC = 0.017 + 0.02  # two 1 % resistors, and 2 % assumed for the 3.3 V reference
check('5 V 3 A port, 24 lamps: reading of GP28, dark below 3.9 V', 3.9, v * (1 - ADC), 'V', 'protocol.h portLamps', 'calc', False)
i16, v16 = port(4.75, 16, CABLE)
check('5 V 1.5 A port, 16 lamps: reading of GP28, dark below 4.1 V', 4.1, v16 * (1 - ADC), 'V', 'protocol.h portLamps', 'calc', False)
LOWEST = 4.1 / (1 + ADC)
check('5 V 1.5 A port, 16 lamps at the lowest voltage that keeps them on', 1.5, 16 * LAMP * V12 / 0.85 / LOWEST + I5, 'A', 'USB Type-C 1.5 A', 'calc')
check('5 V 1.5 A port, 16 lamps: input current', 1.5, i16, 'A', 'USB Type-C 1.5 A', 'calc')
i9, v9 = port(8.55, 24, CABLE)
check('9 V charger at -5 %, 24 lamps: input current', 1.5, i9, 'A', 'request in PD_MEMORY', 'calc')
check('9 V charger at -5 %, 24 lamps: reading of GP28, dark below 7.5 V', 7.5, v9 * (1 - ADC), 'V', 'protocol.h portLamps', 'calc', False)
check('9 V charger at +5 %, no lamps: reading of GP28', 10.0, 9.45 * (1 + ADC), 'V', 'protocol.h MAX_VBUS_MV', 'calc')
check('5 V port at 5.5 V, no lamps: reading of GP28', 5.8, 5.5 * (1 + ADC), 'V', 'protocol.h portLamps', 'calc')
check('fuse F1 at 50 °C', 3.0 * 0.74, i, 'A', 'Bel 0ZCF, hold 3 A, 74 % at 50 °C', 'calc')
check('boost U3: peak current at 4.3 V input', 3.0, 24 * LAMP * V12 / v / 0.85 + 0.65, 'A', 'TPS61175 6.5, smallest limit', 'calc')
check('GP28 at 21 V input', 3.3, 21 * 10.1 / (10.1 + 55.44), 'V', 'RP2350 ADC pins: IOVDD', 'calc')
check('Q2 gate at 21 V input', 20.0, 21 * 100 / 110, 'V', 'SI4435DDY, VGS', 'calc')
check('capacitance at VBUS when plugged in: C3 and C15, +10 %', 10.0, 11 * 1.1, 'µF', 'USB Type-C, sink bulk capacitance', 'calc')
sensors, contacts, nodes = 8, 12 + 48, 8
i33 = 63 + contacts * 3.3 / 3.63 + sensors * 6.5 + 4 * 3.3 / 1.5 + 4 * 3.3 / 4.7 + 9 + 2 * 2.6
check('3.3 V of the Pico, eight full modules, all contacts closed', 300, i33, 'mA', 'Pico 2 data sheet, 3V3 pin', 'calc')

# ---------------------------------------------------------------- heat
i12 = 24 * LAMP
check('junction of U3', 125, AMB + 24 * LAMP * V12 * (1 / 0.85 - 1) * 45.2, '°C', 'TPS61175 6.4, 45 K/W, all loss in the chip', 'calc')
check('junction of D2', 150, AMB + i12 * 0.5 * 55, '°C', 'Vishay SS36, 55 K/W', 'calc')
P1 = 21 * 0.21e-3 + 21**2 / 4 / 1000  # own current, and the most R2 lets it take
check('junction of U1, discharging the input from 21 V', 145, AMB + P1 * 100, '°C', 'STUSB4500 7.1, table 22; 100 K/W assumed', 'calc')
check('junction of U2 at 0.5 A', 125, AMB + 0.5 * 5 * 0.12 * 118.9, '°C', 'TPS54302 5.4, 119 K/W', 'calc')
check('+12 V contact of J2 and J4', 1.0, i12, 'A', 'JST PH 2 A with AWG 24, halved for AWG 26', 'calc')
check('heat of a 0.5 mm track, 12 V rail', 20, ipc(i12, 0.5), 'K', 'IPC-2221, 35 µm', 'calc')
check('heat of a 0.5 mm track at the USB pins', 30, ipc(i / 2, 0.5), 'K', 'IPC-2221, two groups of pins', 'calc')
gnd = i12 + I5
r_gnd = (AWG26 * 0.31 + 0.02 * 2) / 2
drop12 = i12 * power.U4_RON + i12 * (AWG26 * 0.31 + 0.04) + i12 * 0.49e-3 * 2 * 494 + 0.24 * (AWG28 * 0.27 + 0.04) + gnd * r_gnd
check('12 V at the last lamp, all copper of the rail in series', 10.8, 11.43 - drop12, 'V', '12 V lamp -10 %, assumed', 'calc', False)

# ---------------------------------------------------------------- short circuit of the 12 V rail
ISC = power.U4_MAX  # as if U4 held its limit for ever; it tries for 45 ms at most and rests for 0.8 s
SHORT = '12 V shorted, any resistance: '
check('U4 at its lowest limit: all 24 lamps', power.U4_MIN, i12, 'A', 'TPS1H200A-Q1, ±15 % from 0.5 A', 'calc')
check('junction of U4, 24 lamps', 150, AMB + i12**2 * power.U4_RON * 47.4, '°C', 'TPS1H200A-Q1 5.4, 47 K/W', 'calc')
check(SHORT + 'junction of D2', 150, short.d2(ISC), '°C', 'Vishay SS36', 'calc')
check(SHORT + 'heat of a 0.5 mm track', 80, ipc(ISC, 0.5), 'K', 'IPC-2221, FR4 at 130 °C', 'calc')
check(SHORT + 'wire of the ribbon', 105, AMB + wire(ISC, AWG28, 0.9), '°C', 'PVC 105 °C', 'calc')
check(SHORT + '+12 V contact', 1.0, ISC, 'A', 'JST PH 2 A with AWG 24, halved for AWG 26', 'calc')
check(
    SHORT + 'junction of U4, mean of all attempts',
    150,
    AMB + V12 * ISC * short.DUTY * 47.4,
    '°C',
    'TPS1H200A-Q1 5.4 and 5.5',
    'calc',
    note='45 ms on, 0.8 s off; its own shutdown at 175 °C ends anything longer',
)
check(
    SHORT + 'lowest VBUS at 9 V, buck U2 stays on',
    3.9,
    min(short.u4(x)['vb'].min() for x in (0.05, 2)),
    'V',
    'TPS54302 5.5, falling lockout maximum',
    'sim',
    False,
)
check(
    SHORT + 'VBUS at a 5 V 3 A port, long cable',
    3.9,
    port(4.75, ISC / LAMP, CABLE)[1],
    'V',
    'TPS54302 5.5, falling lockout maximum',
    'calc',
    False,
    'typical lockout 3.6 V; below it the Pico restarts, no damage',
)
I5S = 6.0 * math.sqrt(5 / (5 + 32768 / 400))  # 5 ms attempts, 32768 clocks of pause
check('5 V shorted at the end of the ribbon: wire, U2 hiccups', 105, AMB + wire(I5S, AWG28, 0.9), '°C', 'TPS54302 5.5, limit 6 A; PVC', 'calc')

# ---------------------------------------------------------------- transients
a = [power.simulate(5.0 if x else 4.75, 1.5, vth=1.0, t_on=1e-3) for x in (1, 0)]
check('lamp supply on at a 5 V 1.5 A port: lowest VBUS', 3.9, a[1]['vb'].min(), 'V', 'TPS54302, falling lockout', 'sim', False)
n = power.simulate(8.55, 1.5, vth=1.0, t_on=1e-3)
seen, y = n['vb'][0], []
for v_ in n['vb']:  # R1 and C20 in front of U1
    seen += (v_ - seen) * n['t'][1] / (470 * 1e-6)
    y.append(seen)
check(
    'lamp supply on at 9 V 1.5 A: lowest VBUS as U1 sees it', 7.2, min(y), 'V', 'STUSB4500, low limit -20 %', 'sim', False, f'VBUS itself {n["vb"].min():.2f} V'
)
check('lamp supply on at 9 V 1.5 A: energy in Q2', 20, float(np.sum(n['pq']) * n['t'][1] * 1e3), 'mJ', 'SI4435DDY, avalanche energy of one pulse', 'sim')
check('lamp supply on: 12 V behind U4 charged within one attempt, 100 µF', 35, 100e-6 * V12 / power.U4_MIN * 1e3, 'ms', 'TPS1H200A-Q1 5.5, thic(on)', 'calc')
s5 = power.simulate(4.75, 3.0, start_on=True, load=lambda t: i12 * (t > 2e-3))
check('0 to 24 lamps at once at 4.75 V: lowest 12 V', 10.8, s5['vo'].min(), 'V', '12 V lamp -10 %, assumed', 'sim', False)
check('0 to 24 lamps at once at 4.75 V: lowest VSYS', 1.8, s5['vsys'].min(), 'V', 'Pico 2 data sheet', 'sim', False)
peak5 = power.hotplug(5.5, 11e-6)[0]
check('live 5 V cable plugged in: peak at U1', 28, peak5, 'V', 'STUSB4500, high voltage pins', 'sim')
peak20 = power.hotplug(20, 8e-6)[0]
check('faulty charger, 20 V without a request: peak at U1', 28, peak20, 'V', 'STUSB4500, high voltage pins', 'sim')
check('faulty charger, 20 V without a request: peak at U2', 30, peak20, 'V', 'TPS54302 5.1', 'sim')

# ---------------------------------------------------------------- display
F_SPI = 150e6 / 10  # what the SDK makes of the 15 MHz in display.cpp
check('display clock: write cycle of the ST7796S', 66, 1e9 / F_SPI, 'ns', 'ST7796S 7.4.3, TSCYCW', 'data sheet', False)
check('display clock: high and low time', 15, 0.5e9 / F_SPI, 'ns', 'ST7796S 7.4.3', 'data sheet', False)
check('display clock: data rate of its level shifter', 60, 2 * F_SPI / 1e6, 'Mbps', 'TXS0108E 5.13, 3.3 V to 3.3 V', 'data sheet')
# What a resting wire may see. Up to 0.15 V the TXS0108E guarantees its output, at most 0.55 V. The ST7796S takes 0.3 VDDI as low,
# 0.9 V with 3.0 V behind the regulator of the display board: 0.5 V at the input are left when the shifter adds the same 0.4 V.
SHIFTER, CONTROLLER = 0.15, 0.3 * 3.0 - (0.55 - 0.15)
for name, kind, kw in (
    ('display, wires in the order of the plug, 2 mA pins', 'sim', dict(cable=signals.PLUG, pitch=2e-3)),
    ('display, pairs CLK+GND and DIN+VCC, 2 mA pins', 'proposal', dict(cable=signals.PLUG, twist=[('CLK', 'GND'), ('DIN', 'VCC')])),
    ('display, flat cable with GND beside CLK, 2 mA pins', 'proposal', dict(cable=signals.FLAT)),
    ('display, flat cable and 0 ohm at the Pico', 'proposal', dict(cable=signals.FLAT, rout=50)),
    ('display, flat cable and 47 ohm at the Pico', 'proposal', dict(cable=signals.FLAT, rout=97)),
    ('display, flat cable and 100 ohm at the Pico', 'proposal', dict(cable=signals.FLAT, rout=150)),
    ('display, flat cable and 150 ohm at the Pico', 'proposal', dict(cable=signals.FLAT, rout=200)),
    ('display, flat cable, 150 ohm and a 9 pin plug in its order', 'proposal', dict(cable=signals.FLAT, plug=signals.FLAT, rout=200)),
):
    peak, noise = signals.worst_noise(**kw)
    noise += signals.static_low(kw.get('rout', 120))[0]  # the pull-ups of the shifter lift the low level
    check(f'{name}: peak of the clock', 3.8, peak, 'V', 'TXS0108E 5.1, VCCB + 0.5 V', kind)
    check(f'{name}: noise, level the display takes', CONTROLLER, noise, 'V', 'ST7796S 7.2, VIL; TXS0108E 5.5, VOLA', kind)
    check(f'{name}: noise, level the shifter guarantees', SHIFTER, noise, 'V', 'TXS0108E 5.3, VIL', kind)
fast = signals.worst_noise(signals.FLAT, rout=200, t_edge=1e-9)[1] + signals.static_low(200)[0]
check('display, flat cable and 150 ohm at the Pico, edges of 1 ns: noise, level the shifter guarantees', SHIFTER, fast, 'V', 'TXS0108E 5.3, VIL', 'proposal')
# The TXS0108E behind the flat cable, 4 mA pins of 50 ohm and the resistor; the last one with 2 mA pins
for name, source in (('0 ohm', 50), ('47 ohm', 97), ('100 ohm', 150), ('150 ohm', 200), ('150 ohm and 2 mA pins', 270)):
    x = signals.shifter(source)
    name = f'display shifter, {name}: '
    check(name + 'slope at its input', 10, x['slew'], 'ns/V', 'TXS0108E 5.3', 'proposal')
    check(name + 'low time of the clock', 15, x['low'], 'ns', 'ST7796S 7.4.3', 'proposal', False)
    check(name + 'high time of the clock', 15, x['high'], 'ns', 'ST7796S 7.4.3', 'proposal', False)
    check(name + 'data still before the clock', 10, x['setup'], 'ns', 'ST7796S 7.4.3', 'proposal', False)
    check(name + 'pulse of 10 ns over before the next edge, share of half a clock', 100, 100 - x['pulse'] / 33.33 * 100, '%', 'SCEA044 section 4', 'proposal')
    check(name + 'low level at the display through the pass gate alone', 0.9, x['output'], 'V', 'TXS0108E 7.3; ST7796S 7.2, VIL', 'proposal')

# ---------------------------------------------------------------- I2C
for m in (1, 2, 3, 4):
    c, t = signals.i2c(m)
    khz, longest = (400, 300) if m == 1 else (100, 1000)  # busHz in protocol.h
    check(f'I2C left, {m} module{"s" * (m > 1)}: rise time at {khz} kHz', longest, t, 'ns', 'UM10204 table 11', 'calc')
check('I2C left, 4 modules: capacitance', 400, signals.i2c(4)[0], 'pF', 'UM10204 table 11', 'calc')
for m, khz, longest in ((1, 400, 300), (4, 100, 1000)):
    c, t = signals.i2c(m, switch=signals.NX3020NAK)
    name = f'I2C left, {m} module{"s" * (m > 1)} with NX3020NAK: '
    check(name + 'capacitance', 400, c, 'pF', 'UM10204 table 11', 'proposal')
    check(name + f'rise time at {khz} kHz', longest, t, 'ns', 'UM10204 table 11', 'proposal')
sink = 3.3 / 1500 + 3.3 / 4700
check('I2C: current of a low level', 3.0, sink * 1e3, 'mA', 'UM10204, 3 mA', 'calc')
check('I2C: low level of the Pico at U1, 12 mA pins', 0.35, 0.5 / 12e-3 * sink + gnd * r_gnd, 'V', 'STUSB4500 table 22, VIL; RP2350 14.9, VOL', 'calc')
check('I2C: low level of an MCP23017 at the Pico', 0.8, 0.8 / 3e-3 * sink, 'V', 'MCP23017 D080; RP2350 VIL', 'calc')

# ---------------------------------------------------------------- start of the Pico, discharge, back-feeding
check('GP12 floats with the E9 leakage: gate of Q1', 0.9, 120e-6 * 4700, 'V', 'RP2350-E9; BSS138P threshold', 'calc')
check('lamp driver input while the expander resets', 0.6, 1e-6 * 33e3, 'V', 'TBD62083A: 33 kohm inside; MCP23017 1 µA', 'calc')
v_esd = 8000 * 150e-12 / (100e-9 * 0.8)
check('8 kV on a contact: voltage across its 100 nF', 50, v_esd, 'V', 'IEC 61000-4-2, 150 pF; capacitor 50 V', 'calc')
check('8 kV on a contact: current into the pin', 50, (v_esd - 3.9) / 330 * 1e3, 'mA', 'pin clamp, assumed 50 mA for 30 µs', 'calc')


def self_check():
    """The models against results that are known without them."""
    r = power.simulate(9.0, 3.0, start_on=True, load=lambda t: i12, t_end=20e-3)
    assert abs(r['v12'][-1] - V12) < 0.05, 'the 12 V loop settles'
    assert abs(r['ic'][-1] - port(9.0, 24, CABLE)[0]) < 0.15, 'steady current agrees with the static sum'
    assert abs(power.hotplug(5, 11e-6, r_ptc=1e-4, rcable=1e-4, tvs=False)[0] - 10) < 0.2, 'a lossless LC doubles the step'
    pair = signals.line_matrices([(0, 0), (2e-3, 0)])[0][0, 0]
    assert abs(pair - signals.MU / math.pi * math.log(2 / 0.24)) < 1e-9, 'inductance of two wires'
    assert abs(signals.display(signals.PLUG)['high'] - 3.3) < 0.1, 'the clock settles'

    def apart(names):  # the clock beside its ground, the others beside VCC, far away
        x = {'GND': 0, 'CLK': 1e-3, 'VCC': 9, 'DIN': 9 + 1e-3, 'CS': 9 + 2e-3, 'DC': 9 + 3e-3}
        return [(x[w], 0.0) for w in names]

    assert signals.worst_noise(signals.PLUG, places=apart)[1] < 0.3 * signals.worst_noise(signals.PLUG)[1], 'distance removes the noise'
    assert abs(signals.static_low(200)[0] - 3.3 * 200 / (200 + 1 / (1 / 40e3 + 1 / 40.5e3))) < 1e-9, 'pull-ups against the driver'
    assert 42 < signals.ribbon_pf_per_m() < 60
    i, v = short.bare(2)
    x = power.simulate(9.45, 4.5, start_on=True, short=lambda t: min(max(t - 2e-3, 0) / 1e-4, 1) / 2, guard=(1e3, 0.03), t_end=8e-3)
    assert abs(x['ig'][-1] - i) < 0.1 and abs(x['vb'][-1] - v) < 0.2, 'short of revision 1: model and sum of resistances agree'
    assert abs(ipc(1.0, 0.3) - 10) < 3, 'IPC-2221: 0.3 mm carries 1 A at 10 K'


if __name__ == '__main__':
    self_check()
    order = sorted(r for r in ROWS if r[5] != 'proposal') + [r for r in ROWS if r[5] == 'proposal']
    out = '| Check | Limit | Worst case | Margin | From | Source | Note |\n| --- | --- | --- | --- | --- | --- | --- |\n'
    out += ''.join('| ' + ' | '.join(r[1:]) + ' |\n' for r in order)
    print(out)
    buck, pico = power.unplug(8.6)
    print(f'Unplugged at 9 V with 24 lamps: the 5 V converter stops after {buck * 1e6:.0f} us, the Pico after {pico * 1e3:.2f} ms.')
    if '--check' not in sys.argv:
        f = pathlib.Path(__file__).with_name('README.md')
        a, b = '<!-- generated: checks -->\n\n', '\n<!-- end: checks -->'
        t = f.read_text()
        f.write_text(t[: t.index(a) + len(a)] + out + t[t.index(b) :])
