"""Time domain model of the power board: USB-C source, cable, Q2, boost U3, buck U2. Averaged converters, no switching ripple."""

import numpy as np
from scipy.integrate import solve_ivp

# board values: hardware/platform/pcb/src/boards.py
R5, R6, C18, C19 = 100e3, 10e3, 100e-9, 10e-9
L2, R_L2, L1, R_L1 = 10e-6, 16.5e-3, 10e-6, 16.5e-3  # Bourns SRP1265A-100M, DCR maximum
R9, R10, R11, C9, C6SS = 130e3, 15e3, 4.7e3, 47e-9, 47e-9
F1 = 0.048  # Bel 0ZCF0300BF2C, highest resistance after soldering
# data sheets
CISS, CRSS, GFS, ID_GFS = 1350e-12, 185e-12, 23.0, 9.1  # Vishay SI4435DDY
KP = GFS**2 / (2 * ID_GFS)
RSENSE, GEA, VREF, ILIM, VC0 = 0.040, 340e-6, 1.229, 3.0, 0.95  # TPS61175, smallest current limit
RHS, VFB5 = 85e-3, 5.08  # TPS54302
# assumed: ceramic capacitors under their working voltage
C_VBUS = 11e-6  # C3, C15
C_VLAMP = 10e-6  # C4, C5
C_12V = 0.6 * 44e-6  # C7, C8
C_DESK = 0.35 * 40e-6  # behind U4: C6, C8 of main and C3 of two nodes
C_5V, C_VSYS = 0.85 * 44e-6, 0.7e-5
VD12, VD1 = 0.45, 0.40
# U4 of the power board r2, TPS1H200A-Q1: 0.8 V * 2500 / (R14 || R16), +-15 % and two 1 % resistors; 0.4 ohm is its maximum at 150 C
I_U4 = 0.8 * 2500 * (1 / 3300 + 1 / 56000)
U4_MIN, U4_MAX, U4_RON = I_U4 * 0.85 / 1.01, I_U4 * 1.15 / 0.99, 0.4


def simulate(
    vsrc,
    ilim,
    *,
    rcable=0.25,
    lcable=0.8e-6,
    csrc=120e-6,
    vth=2.0,
    t_on=None,
    load=lambda t: 0.0,
    t_end=40e-3,
    start_on=False,
    i5=0.25,
    steps=4000,
    guard=(U4_MIN, U4_RON),
    short=lambda t: 0.0,
):
    """States: source cap, cable current, VBUS, gate, VLAMP, i(L2), V12 at C7, comp cap, soft start, i(L1), V5, VSYS, V12 of the desk.
    guard: (limit in A, ohm) between C7 and the plug, short: siemens across the 12 V of the desk."""

    def lamps(t, v12):
        # LED with a series resistor: 12 V rated, dark below about 8 V
        return load(t) * np.clip((v12 - 8.0) / 3.88, 0, 1.2)

    def through(v12, vo):
        return min((v12 - vo) / guard[1], guard[0])

    def parts(t, x):
        vs, ic, vb, vg, vl, il, v12, vcc, ss, i1, v5, vsys, vo = x
        vsg, vsd = vb - vg, vb - vl
        ov = max(vsg - vth, 0.0)
        if vsd >= 0:
            iq = KP * (ov * vsd - vsd**2 / 2) if vsd < ov else KP * ov**2 / 2
        else:
            iq = -KP * ov * -vsd - max(-vsd - 0.7, 0) / 0.05
        return iq

    def f(t, x):
        vs, ic, vb, vg, vl, il, v12, vcc, ss, i1, v5, vsys, vo = x
        iq = parts(t, x)
        isrc = np.clip((vsrc - vs) / 0.01, 0, ilim)
        dvs = (isrc - ic) / csrc
        dic = (vs - vb - (rcable + F1) * ic) / lcable
        # buck, 100 % duty when the input is low
        run5 = np.clip((vb - 3.5) / 0.1, 0, 1)  # falling lockout, typical 3.6 V
        d5 = run5 * np.clip(VFB5 / max(vb, 1) + 2.0 * (VFB5 - v5), 0, 1)
        di1 = (d5 * vb - v5 - (RHS + R_L1) * i1) / L1
        if i1 <= 0 and di1 < 0 and d5 < 0.98:  # fully on it also conducts backwards
            di1 = -i1 / 2e-6
        i_d1 = max(v5 - vsys - VD1, 0) / 0.05
        dv5 = (i1 - i_d1) / C_5V
        dvsys = (i_d1 - i5 * np.clip((vsys - 1.7) / 0.1, 0, 1)) / C_VSYS
        # boost: inner current loop as a first order lag, the diode carries what flows by itself
        enabled = vl > 2.6
        dss = 6e-6 / C6SS if enabled and ss < 3 else (0 if enabled else -ss / 1e-3)
        ref = min(VREF, VREF * ss / 1.8)
        err = GEA * (ref - v12 * R10 / (R9 + R10)) if enabled else 0.0
        vc = vcc + R11 * err
        top = VC0 + ILIM * RSENSE
        dvcc = err / C9
        if (vcc >= top and dvcc > 0) or (vcc <= VC0 - 0.02 and dvcc < 0):
            dvcc = 0.0
        iref = np.clip((vc - VC0) / RSENSE, 0, ILIM) if enabled else 0.0
        lo, hi = (vl - v12 - VD12 - R_L2 * il) / L2, max(vl - 0.13 * il, 0) / L2
        dil = np.clip((iref - il) / 4e-6, lo, max(hi, lo))
        if il <= 0 and dil < 0:
            dil = -il / 1e-6
        v_on = max(v12 + VD12, 0.1)
        idio = il * np.clip((vl - L2 * dil) / v_on, 0, 1)
        ig = through(v12, vo)
        dv12 = (idio - ig) / C_12V
        dvo = (ig - lamps(t, vo) - vo * short(t)) / C_DESK
        # node equations with the gate capacitors
        on = start_on if t_on is None else t >= t_on
        cgs, cgd = C18 + CISS - CRSS, C19 + CRSS
        i_gate = (vb - vg) / R5 - (vg / R6 if on else 0.0)
        A = np.array([[C_VBUS + cgs, -cgs, 0], [-cgs, cgs + cgd, -cgd], [0, -cgd, C_VLAMP + cgd]])
        b = np.array([ic - iq - d5 * i1 - vb / 66e3, i_gate, iq - il])
        dvb, dvg, dvl = np.linalg.solve(A, b)
        return [dvs, dic, dvb, dvg, dvl, dil, dv12, dvcc, dss, di1, dv5, dvsys, dvo]

    if start_on:  # settled with the supply on
        x0 = [vsrc, 0.3, vsrc - 0.1, vsrc * R6 / (R5 + R6), vsrc - 0.1, 0, 11.88, VC0, 3, i5, min(vsrc - 0.2, VFB5), min(vsrc - 0.2, VFB5) - VD1 - 0.01, 11.88]
    else:
        v5 = min(vsrc - 0.15, VFB5)
        x0 = [vsrc, i5, vsrc - 0.08, vsrc - 0.08, 0, 0, 0, VC0, 0, i5, v5, v5 - VD1 - 0.01, 0]
    s = solve_ivp(f, (0, t_end), x0, method='LSODA', max_step=2e-5, rtol=1e-5, atol=1e-7, t_eval=np.linspace(0, t_end, steps))
    if not s.success:
        raise RuntimeError(s.message)
    names = 'vs ic vb vg vl il v12 vcc ss i1 v5 vsys vo'.split()
    r = dict(zip(names, s.y), t=s.t)
    r['iq'] = np.array([parts(t, x) for t, x in zip(s.t, s.y.T)])
    r['ig'] = np.array([through(a, b) for a, b in zip(r['v12'], r['vo'])])
    r['pq'] = r['iq'] * (r['vb'] - r['vl'])
    return r


def unplug(vbus, p12=0.48 * 11.88 / 0.85, i5=0.25, dt=1e-7):
    """Cable pulled with all lamps on: time until the buck stops (3.6 V) and until the Pico stops (VSYS 1.8 V)."""
    vb, v5, vsys, t, t_buck = vbus, min(vbus - 0.05, VFB5), min(vbus - 0.05, VFB5) - VD1, 0.0, None
    while vsys > 1.8:
        if vb > 3.6:
            vb -= (p12 / vb + i5 * min(1, VFB5 / vb)) / (C_VBUS + C_VLAMP) * dt
            v5 = min(v5, vb)
        else:
            t_buck = t_buck or t
            v5 -= i5 / (C_5V + C_VSYS) * dt
        vsys = v5 - VD1
        t += dt
    return t_buck, t


def hotplug(vsrc, c, rcable=0.1, lcable=0.8e-6, r_ptc=0.010, tvs=True):
    """A source that is already live is plugged in: peak at the socket and behind F1. D3 as 24.5 V (highest) and 0.43 ohm."""

    def f(t, x):
        i, v = x  # everything behind F1 is one capacitor
        vin = v + r_ptc * i
        idz = max(vin - 24.5, 0) / 0.43 if tvs else 0.0
        # the clamp sits before the fuse: solve the node with its resistance
        if idz > 0:
            vin = (i + v / r_ptc + 24.5 / 0.43) / (1 / r_ptc + 1 / 0.43)
        return [(vsrc - vin - rcable * i) / lcable, (vin - v) / r_ptc / c]

    s = solve_ivp(f, (0, 1e-4), [0, 0], max_step=2e-8, rtol=1e-7)
    return s.y[1].max(), s.y[0].max()
