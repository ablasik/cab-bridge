"""Display cable as a coupled line, I2C rise time, charge of a static discharge."""

import numpy as np
from scipy.linalg import expm

MU, EPS = 4e-7 * np.pi, 8.854e-12


def line_matrices(places, r=0.24e-3, er=2.0):
    """L and C per metre of round wires. The first place is the wire that all voltages count from."""
    p = np.array(places)

    def d(i, j):
        return max(np.hypot(*(p[i] - p[j])), 2.2 * r)  # insulation keeps them apart

    n = len(p)
    L = np.array([[MU / 2 / np.pi * np.log(d(i, 0) * d(j, 0) / ((r if i == j else d(i, j)) * r)) for j in range(1, n)] for i in range(1, n)])
    return L, MU * EPS * er * np.linalg.inv(L)


# wires in the order they lie side by side. GND2 is a second ground wire, joined to GND at both ends
PLUG = ['VCC', 'GND', 'DIN', 'CLK', 'CS', 'DC']  # J3 with eight contacts, up to revision 2 of the main board
FLAT = ['VCC', 'GND', 'CLK', 'GND2', 'DIN', 'DC', 'CS']  # flat cable, and J3 with nine contacts from revision 3 on
QUIET = 50.0  # ohm of a pin at 4 mA that holds its wire still


def display(cable, plug=PLUG, *, pitch=1.27e-3, twist=None, rout=120.0, t_edge=2e-9, drive='CLK', f_clk=15e6, length=0.21, end=0.012, places=None):
    """Highest voltage on every wire at the display while `drive` runs and the others rest. The wires lie as in `cable`, or twisted
    in the pairs of `twist`, and spread to the pitch of the plugs over `end` at both sides."""
    names = ['GND'] + [w for w in cable if w != 'GND']

    def flat(order, step, spare):
        x = {w: (i * step, 0.0) for i, w in enumerate(order)}
        x.setdefault('GND2', (x['GND'][0] + spare, 0.0))
        return [x[w] for w in names]

    def body(z):
        if places:
            return places(names)
        if not twist:
            return flat(cable, pitch, 0)
        x = {}
        for k, pair in enumerate(twist):
            a = 2 * np.pi * z / 0.028
            side = 0.65e-3 * np.array([np.cos(a), np.sin(a)])
            x[pair[0]], x[pair[1]] = np.array([k * 3.5e-3, 0]) + side, np.array([k * 3.5e-3, 0]) - side
        x.update({'CS': (5.5e-3, 0.0), 'DC': (4.5e-3, -2e-3)})
        return [tuple(x[w]) for w in names]

    # the display has the order VCC, GND, MISO, MOSI, SCLK, CS, DC, its pitch is assumed
    far = {'VCC': 0, 'GND': 1.25e-3, 'GND2': 1.4e-3, 'DIN': 3.75e-3, 'CLK': 5e-3, 'CS': 6.25e-3, 'DC': 7.5e-3}
    near = flat(plug, 2e-3, 0.2e-3)
    step, count = 0.007, round((length - 2 * end) / 0.007)
    parts = [(end / 2, near)] * 2 + [(step, body((k + 0.5) * step)) for k in range(count)] + [(end / 2, [(far[w], 0.0) for w in names])] * 2
    if places:
        parts = [(h, places(names)) for h, _ in parts]

    wires = names[1:]
    signals = [w for w in wires if w in ('CLK', 'DIN', 'CS', 'DC')]
    returns = [w for w in wires if w not in signals]
    n, S = len(wires), len(parts)
    nv, ni = (S + 1) * n, S * n
    N = nv + ni + 2 * len(returns)
    A, b = np.zeros((N, N)), np.zeros(N)
    matrices = [tuple(m * h for m in line_matrices(xy)) for h, xy in parts]
    for k, (L, _) in enumerate(matrices):
        i, inv = slice(nv + k * n, nv + k * n + n), np.linalg.inv(L)
        A[i, k * n : k * n + n] += inv
        A[i, (k + 1) * n : (k + 2) * n] -= inv
        A[i, i] -= inv * 0.15 * parts[k][0]
    for k in range(S + 1):
        v = slice(k * n, k * n + n)
        C = sum(m[1] / 2 for m in matrices[max(k - 1, 0) : k + 1])
        for w in signals:  # pad and track of the main board, input of the TXS0108E
            C[wires.index(w), wires.index(w)] += 10e-12 if k == 0 else 7e-12 if k == S else 0
        inv = np.linalg.inv(C)
        if k:
            A[v, nv + (k - 1) * n : nv + k * n] += inv
        if k < S:
            A[v, nv + k * n : nv + (k + 1) * n] -= inv
        if k == 0:
            for w in signals:
                j = wires.index(w)
                g = inv[:, j] / (rout if w in ('CLK', 'DIN') else QUIET)
                A[v, j] -= g
                if w == drive:
                    b[v] += g
        if k in (0, S):  # VCC reaches ground through its capacitors, a second ground wire through its joint
            for q, w in enumerate(returns):
                j, t = wires.index(w), nv + ni + 2 * q + (k == S)
                tie = 3e-9 if w == 'GND2' else 25e-9 if k == 0 else 6e-9
                A[v, t] -= inv[:, j]
                A[t, k * n + j] += 1 / tie
                A[t, t] -= 0.05 / tie
    dt, T = 5e-11, 1 / f_clk
    M = np.zeros((N + 1, N + 1))
    M[:N, :N], M[:N, N] = A * dt, b * dt
    step_ = expm(M)
    t = np.arange(0, 2.5 * T, dt)
    phase, edge = (t / T) % 1, t_edge / T
    u = 3.3 * np.where(phase < 0.5, np.clip(phase / edge, 0, 1), np.clip(1 - (phase - 0.5) / edge, 0, 1))
    x, out = np.zeros(N), np.empty((len(t), n))
    for i in range(len(t)):
        out[i] = x[S * n : S * n + n]
        x = step_[:N, :N] @ x + step_[:N, N] * u[i]
    return {w: float(np.abs(out[:, wires.index(w)]).max()) for w in signals} | {
        'high': float(out[(phase > 0.45) & (phase < 0.5), wires.index(drive)].min()),
        'wave': out[: round(T / dt), wires.index(drive)],
    }


def worst_noise(cable, plug=PLUG, **kw):
    """Peak of the clock, and the highest voltage any resting wire sees from the clock or the clock wire sees from the data."""
    clk, din = display(cable, plug, **kw), display(cable, plug, drive='DIN', **kw)
    return clk['CLK'], max(clk['DIN'], clk['CS'], clk['DC'], din['CLK'])


PULL_HIGH, PULL_LOW, PASS = 4e3, 40e3, 500.0  # ohm in a cell of the TXS0108E: pull-up per port while it passes a high or a low, pass gate


def static_low(source, pull=PULL_LOW):
    """Voltage at the input of the shifter and behind its pass gate while `source` ohm pull the input low, without its pulses."""
    g = np.array([[1 / source + 1 / pull + 1 / PASS, -1 / PASS], [-1 / PASS, 1 / pull + 1 / PASS]])
    return np.linalg.solve(g, [3.3 / pull] * 2)


def shifter(source, low=0.9, **kw):
    """Clock at the input of the TXS0108E with a driver of `source` ohm. Times in ns with the worst thresholds: a rising edge may count
    from 0.15 V on and does so at 2.9 V, a falling edge from 2.9 V on and does so where the pass gate alone brings the output to `low`."""
    wave = display(FLAT, rout=source, **kw)['wave']
    half, dt = len(wave) // 2, 0.05
    rise, fall = wave[:half], wave[half:]
    fall = fall + (3.3 - fall) * static_low(source, PULL_HIGH)[0] / 3.3  # the pull-ups are still strong

    def up(v):
        return float(np.argmax(rise >= v)) * dt if rise.max() >= v else np.inf

    def down(v):
        return float(np.argmax(fall <= v)) * dt if fall.min() <= v else np.inf

    level = low - (3.3 - low) * PASS / PULL_HIGH  # input that gives `low` behind the pass gate
    t2, skew, delay, edge = half * dt, 1.0, 3.9, 5.7 / 2  # half a clock; TXS0108E 5.13, half of the slowest output edge
    first, last, low_at = up(0.15), up(2.9) + delay + edge, down(level) + skew
    return {
        'slew': max(up(2.97) - up(0.33), down(0.6) - down(2.97)) / 2.64,  # ns/V
        'low': t2 - low_at + first,  # low time of the clock
        'high': t2 - last + down(2.9),  # high time, and data still after the rising edge
        'setup': t2 - max(low_at, last) + first,  # data still before the rising edge
        'pulse': t2 - (up(2.9) + 2 * delay + 10),  # from the end of the pulse at the input to the next edge, 10 ns long: SCEA044 section 4, TXS0108E 5.9
        'output': float(static_low(source, PULL_HIGH)[1]),
    }


def ribbon_pf_per_m(pitch=1.27e-3, r=0.19e-3, er=2.0):
    """One wire between two ground wires of a flat cable."""
    return 2 * np.pi * EPS * er / (1.5 * np.log(pitch / r) - 0.5 * np.log(2)) * 1e12


# pF per line. The chips and tracks are assumed
CHIP, TRACK = 10.0, 1.0  # each input, per 10 mm of track
# sensor switch, off: Ciss at most as gate to source, and Coss. On: the whole charge of the gate at most, 4.5 V, and Coss
BSS138P = 50.0 + 7.0, 800 / 4.5 + 7.0
NX3020NAK = 20.0 + 2.6, 440 / 4.5 + 2.6


def i2c(modules, side='left', switch=BSS138P, ribbon=0.24, between=0.15):
    """Capacitance of a line and its rise time 30 to 70 %. The sensor of one module is connected."""
    cable = 50.0  # pF/m of loose PH wires, assumed
    c = CHIP + 21.2 * TRACK if side == 'left' else CHIP + 11.5 * TRACK
    if side == 'left':  # expander of the main board, power cable, STUSB4500
        c += CHIP + 0.31 * cable + 3.6 * TRACK + CHIP
    # expander, memory, switch and track of every node board
    c += ribbon_pf_per_m() * (ribbon + between * (modules - 1)) + modules * (2 * CHIP + switch[0] + 6.1 * TRACK)
    r = 1 / (1 / 1500 + 1 / 4700)
    c_on = c - switch[0] + switch[1] + 0.22 * cable + CHIP + 3
    return c_on, max(0.8473 * r * c_on, 0.8473 * 1500 * c) / 1e3  # pF, ns
