"""A short of the 12 V rail with each kind of protection: how hot D2 and the tracks get before it acts, and whether the Pico keeps its supply.
`python short.py` prints the comparison of ../power-board-r2/README.md."""

import math

import numpy as np

import power

AMB, ISRC = 50.0, 4.5  # inside the housing; a 3 A charger that cuts off at 150 %, assumed. F1 trips above 5.2 A at 23 C, 3.85 A at 50 C
# Vishay SS36, read from figure 6 of its data sheet; from 100 s on the board heats up as well, 55 K/W in the end (1000 s assumed)
ZTH = [(0.01, 1.1), (0.1, 3.3), (1, 7.3), (10, 14), (100, 20), (1000, 55)]
# Bel 0ZCG0110BF2B, average time to trip read from curve H of its data sheet
TRIP = [(1.6, 100), (2.2, 10), (3.9, 1), (7.9, 0.1), (20, 0.01)]
SLOW = 5  # its table allows 0.5 s at 8 A, the average curve shows 0.1 s
HOLD50 = 0.77  # 0ZCG: hold and trip current at 50 C


def line(points, x):
    p = np.log(np.array(points))
    return float(np.exp(np.interp(math.log(x), p[:, 0], p[:, 1])))


def vf(i):
    """SS36, hot: typical curve at 150 C times 1.36, the ratio of maximum to typical at 25 C and 3 A."""
    return max(0.5, 0.5 + 0.1 * (i - 2.2) / 2.3)


def d2(i, t=1000.0, amb=AMB):
    return amb + i * vf(i) * line(ZTH, t)


def ipc(i, width_mm, oz=1):
    """Heating of an outer track in K, IPC-2221, after a long time."""
    area = width_mm / 0.0254 * 1.378 * oz
    return (i / (0.048 * area**0.725)) ** (1 / 0.44)


def track(i, t, width_mm=0.5):
    """The same after t seconds: line source on FR4 (assumed 0.35 W/mK, 0.2 mm2/s), copper at 130 C. No help from the pour."""
    q = i**2 * 1.72e-8 * 1.43 / (width_mm * 1e-3 * 35e-6)
    rise = q / (2 * math.pi * 0.35) * (math.log(4 * 0.2e-6 * t / (width_mm * 1e-3 / 4) ** 2) - 0.577)
    return min(max(rise, 0), ipc(i, width_mm))


def fuse():
    """The 1.1 A fuse: worst D2 and track over all currents a charger can give, each held as long as the slowest fuse at 23 C."""
    amps = np.linspace(2.2, ISRC, 47)
    wait = [1000.0 if i < 2.21 else min(1000.0, SLOW * line(TRIP, i)) for i in amps]
    return max(d2(i, t) for i, t in zip(amps, wait)), max(track(i, t) for i, t in zip(amps, wait)), SLOW * line(TRIP, ISRC)


def bare(ohm, guard=0.0, vsrc=9.45, isrc=ISRC):
    """Nothing limits: steady current and VBUS from the resistances of the way: cable, F1, Q2, L2, D2, the guard, the short."""
    r = 0.030 + power.R_L2 + guard + ohm  # Q2: 0.030 ohm assumed at a low gate voltage
    i = min(isrc, (vsrc - power.VD12) / (r + 0.25 + power.F1))
    return i, i * r + power.VD12


def u4(ohm, vsrc=9.45, isrc=ISRC, limit=power.U4_MAX):
    """24 lamps lit, then a short of `ohm` that closes within 0.1 ms and stays for the longest attempt of U4, 45 ms."""
    return power.simulate(
        vsrc,
        isrc,
        start_on=True,
        load=lambda t: 0.48,
        short=lambda t: min(max(t - 2e-3, 0) / 1e-4, 1) / ohm,
        guard=(limit, power.U4_RON),
        t_end=47e-3,
        steps=2000,
    )


DUTY = 45 / (45 + 800)  # U4: longest attempt, shortest pause

if __name__ == '__main__':
    print('| Short | A, revision 1 | VBUS | D2 °C | A, fuse before it trips | VBUS | A, U4 | VBUS | D2 °C |\n' + '| --- ' * 9 + '|')
    for ohm in (0.05, 0.5, 1, 2, 4):
        i, v = bare(ohm)
        ip, vp = bare(ohm, 0.2)
        r = u4(ohm)
        iu = float(r['ig'][-1])
        print(f'| {ohm} ohm | {i:.1f} | {v:.1f} V | {d2(i):.0f} | {ip:.1f} | {vp:.1f} V | {iu:.2f} | {r["vb"].min():.1f} V | {d2(iu):.0f} |')
    a, b, t = fuse()
    print(f'fuse 1.1 A: D2 at most {a:.0f} °C, 0.5 mm track at most +{b:.0f} K, trips after at most {t:.1f} s at {ISRC} A')
    print(
        f'U4: {power.U4_MIN:.2f} to {power.U4_MAX:.2f} A; if it held that for ever: D2 {d2(power.U4_MAX):.0f} °C, 0.5 mm track +{ipc(power.U4_MAX, 0.5):.1f} K'
    )
