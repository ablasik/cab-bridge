"""Every check of the desk electronics. Prints the table and writes it into README.md. `python run.py --check` only tests the models."""

import math
import pathlib
import sys

import signals

ROWS = []


def check(name, limit, worst, unit, source, kind, upper=True, note=''):
    """`upper`: the value has to stay below the limit. The margin is relative to the limit."""
    m = (limit - worst) / limit if upper else (worst - limit) / limit
    ROWS.append((m, name, ('≤ ' if upper else '≥ ') + f'{limit:.3g} {unit}', f'{worst:.3g} {unit}', f'{m * 100:+.0f} %', kind, source, note))
    return worst


LAMP = 0.020  # A at 12 V, the planned value of the project. A seller names 15 mA, ONPOW nothing
I5 = 0.25  # A at 5 V: Pico 2 W with radio, display, expanders
AWG26 = 0.134  # ohm per metre of solid copper area
gnd = 24 * LAMP + I5
r_gnd = (AWG26 * 0.31 + 0.02 * 2) / 2

# ---------------------------------------------------------------- 3.3 V of the Pico
sensors, contacts = 8, 12 + 48
i33 = 63 + contacts * 3.3 / 3.63 + sensors * 6.5 + 4 * 3.3 / 1.5 + 4 * 3.3 / 4.7 + 9 + 2 * 2.6
check('3.3 V of the Pico, eight full modules, all contacts closed', 300, i33, 'mA', 'Pico 2 data sheet, 3V3 pin', 'calc')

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
check('GP22 floats with the E9 leakage: gate of Q1', 0.9, 120e-6 * 4700, 'V', 'RP2350-E9; BSS138P threshold', 'calc')
check('lamp driver input while the expander resets', 0.6, 1e-6 * 33e3, 'V', 'TBD62083A: 33 kohm inside; MCP23017 1 µA', 'calc')
v_esd = 8000 * 150e-12 / (100e-9 * 0.8)
check('8 kV on a contact: voltage across its 100 nF', 50, v_esd, 'V', 'IEC 61000-4-2, 150 pF; capacitor 50 V', 'calc')
check('8 kV on a contact: current into the pin', 50, (v_esd - 3.9) / 330 * 1e3, 'mA', 'pin clamp, assumed 50 mA for 30 µs', 'calc')


def self_check():
    """The models against results that are known without them."""
    pair = signals.line_matrices([(0, 0), (2e-3, 0)])[0][0, 0]
    assert abs(pair - signals.MU / math.pi * math.log(2 / 0.24)) < 1e-9, 'inductance of two wires'
    assert abs(signals.display(signals.PLUG)['high'] - 3.3) < 0.1, 'the clock settles'

    def apart(names):  # the clock beside its ground, the others beside VCC, far away
        x = {'GND': 0, 'CLK': 1e-3, 'VCC': 9, 'DIN': 9 + 1e-3, 'CS': 9 + 2e-3, 'DC': 9 + 3e-3}
        return [(x[w], 0.0) for w in names]

    assert signals.worst_noise(signals.PLUG, places=apart)[1] < 0.3 * signals.worst_noise(signals.PLUG)[1], 'distance removes the noise'
    assert abs(signals.static_low(200)[0] - 3.3 * 200 / (200 + 1 / (1 / 40e3 + 1 / 40.5e3))) < 1e-9, 'pull-ups against the driver'
    assert 42 < signals.ribbon_pf_per_m() < 60


if __name__ == '__main__':
    self_check()
    order = sorted(r for r in ROWS if r[5] != 'proposal') + [r for r in ROWS if r[5] == 'proposal']
    out = '| Check | Limit | Worst case | Margin | From | Source | Note |\n| --- | --- | --- | --- | --- | --- | --- |\n'
    out += ''.join('| ' + ' | '.join(r[1:]) + ' |\n' for r in order)
    print(out)
    if '--check' not in sys.argv:
        f = pathlib.Path(__file__).with_name('README.md')
        a, b = '<!-- generated: checks -->\n\n', '\n<!-- end: checks -->'
        t = f.read_text()
        f.write_text(t[: t.index(a) + len(a)] + out + t[t.index(b) :])
