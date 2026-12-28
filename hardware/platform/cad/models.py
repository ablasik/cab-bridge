# Every part of the boards as a 3D model, drawn from the data sheets: ../pcb/kicad/3dmodels/FOOTPRINT.step. KiCad shows them on the boards, board_parts.py puts the same shapes into the desk.
# The board lies on z 0, seen from the side of the part; the middle and the direction are those of the pads (canon in ../pcb/src/boards.py).
# uv run --no-project --python 3.12 --with build123d python models.py
import os, sys

sys.path.insert(0, '../pcb/src')
sys.dont_write_bytecode = True
from boards import canon
from build123d import *
from jst import bx, ph_side, ph_top, xh_top

COLOURS = dict(
    blk=(0.11, 0.115, 0.125),
    tin=(0.79, 0.8, 0.82),
    cer=(0.62, 0.5, 0.36),
    gold=(0.85, 0.69, 0.29),
    ptc=(0.12, 0.35, 0.2),
    white=(0.93, 0.93, 0.91),
    ivory=(0.93, 0.91, 0.87),
    green=(0.12, 0.42, 0.23),
    coil=(0.24, 0.25, 0.27),
)


def soft(s, r):  # upper and standing edges cut
    lo = s.bounding_box().min.Z
    return chamfer([e for e in s.edges() if e.center().Z > lo + 1e-6], r)


def leg(x0, x1, y, w, z, t=0.15):  # bent leg from the body at x0, height z, to its toe at x1
    k = 1 if x1 > x0 else -1
    a, b = abs(x0) - 0.05, abs(x1)
    m = a + (b - a) * 0.38
    P = [(a, z - t / 2), (m - t / 2, z - t / 2), (m, 0), (b, 0), (b, t), (m + t, t), (m + t / 2, z + t / 2), (a, z + t / 2)]
    s = extrude(Plane.XZ * make_face(Polyline(*[(k * u, v) for u, v in P], close=True)), w / 2, both=True)
    return Pos(0, y, 0) * s


def chip(P, w, h, z, w_leg, toe, t=0.15, dot=0.3):  # P: pads; w across the legs, h along them; toe: tip to tip
    body = soft(bx(-w / 2, -h / 2, 0.08, w / 2, h / 2, z), 0.12)
    x, y = P[0][1:3]
    k = 1 if x > 0 else -1
    s = 1 if y > 0 else -1
    body -= Pos(k * (w / 2 - dot - 0.25), s * (h / 2 - dot - 0.25), z) * Cylinder(dot, 0.12)
    return [('', 'blk', body)] + [(' lead', 'tin', leg((w if p[1] > 0 else -w) / 2, (toe if p[1] > 0 else -toe) / 2, p[2], w_leg, z / 2, t)) for p in P if p[0] != 'EP']


def turned(parts, a):
    return [(n, c, Rot(0, 0, a) * s) for n, c, s in parts]


def dual(P, *a, **k):  # chip() with its legs on the two sides where the pads lie
    if len({round(abs(p[1]), 2) for p in P if p[0] != 'EP'}) == 1:
        return chip(P, *a, **k)
    return turned(chip([(p[0], -p[2], p[1]) for p in P], *a, **k), -90)


def two(P, L, W, H, e, col, top=None):  # two caps on a small block, along x
    out = [('', col, bx(-L / 2 + e, -W / 2 + 0.02, 0.03, L / 2 - e, W / 2 - 0.02, H - 0.03))]
    if top:
        out = [('', 'white', bx(-L / 2 + e, -W / 2 + 0.02, 0.03, L / 2 - e, W / 2 - 0.02, H - 0.08)), (' top', top, bx(-L / 2 + e, -W / 2 + 0.06, H - 0.08, L / 2 - e, W / 2 - 0.06, H - 0.02))]
    out += [(' end', 'tin', soft(bx(min(k * L / 2, k * (L / 2 - e)), -W / 2, 0, max(k * L / 2, k * (L / 2 - e)), W / 2, H), 0.04)) for k in (-1, 1)]
    return out if abs(P[0][1]) > abs(P[0][2]) else turned(out, 90)


def diode(P, L, W, H, w, band):  # moulded, its legs bent under it; band: name of the pad with the bar
    k = 1 if sum(next(p for p in P if p[0] == band)[1:3]) > 0 else -1
    mark = bx(min(k * 0.29, k * 0.37) * L, -W / 2 + 0.25, H - 0.03, max(k * 0.29, k * 0.37) * L, W / 2 - 0.25, H + 0.01)
    body = soft(bx(-L / 2, -W / 2, 0.1, L / 2, W / 2, H), 0.25) - mark
    out = [('', 'blk', body), (' mark', 'white', mark)]
    for s in (-1, 1):
        a, b = s * L / 2, s * (L / 2 + 0.42)
        g = bx(min(a, b), -w / 2, 0, max(a, b), w / 2, H * 0.55) - bx(min(a, a + s * 0.24), -w, 0.2, max(a, a + s * 0.24), w, H * 0.55 - 0.18)
        out.append((' lead', 'tin', g))
    return out if abs(P[0][1]) > abs(P[0][2]) else turned(out, 90)


def jst(fp, P, plug=False):  # header of JST, or the plug in it: pin 1 at x -, the opening or the deeper half to y -
    kind = 'XH' if '_XH' in fp else 'PH'
    h, pins, p = (xh_top if kind == 'XH' else ph_side if fp[4] == 'S' else ph_top)(len(P))
    x, y = (round((P[-1][i] - P[0][i]) / 2 / (len(P) - 1)) for i in (1, 2))
    return turned([(f' {kind} plug', 'ivory', p)] if plug else [(f' {kind}', 'ivory', h)] + [(f' {kind} pin {i + 1}', 'gold', g) for i, g in enumerate(pins)], {(1, 0): 0, (-1, 0): 180, (0, 1): 90, (0, -1): -90}[x, y])


def flat(P, r, h, w, d=0.4):  # leads under the edge of a square body: r half its side, h height, w half a lead, d its length
    k = [1 if v > 0 else -1 for v in P[0][1:3]]
    body = soft(bx(-r, -r, 0.02, r, r, h), 0.05) - Pos(k[0] * (r - 0.6), k[1] * (r - 0.6), h) * Cylinder(0.22, 0.12)
    pads = []
    for n, x, y, _, size in P:
        if n != 'EP':
            X = size[1] > size[2]  # a lead points along its longer side
            s = 1 if (x if X else y) > 0 else -1
            a, b = sorted((s * (r - d), s * (r + 0.01)))
            pads.append(bx(a, y - w, 0, b, y + w, 0.2) if X else bx(x - w, a, 0, x + w, b, 0.2))
    return [('', 'blk', body - pads)] + [(' lead', 'tin', s) for s in pads]


SMALL = {  # length, width, height, end, colour, colour of the top
    'R_0603': (1.6, 0.8, 0.45, 0.3, None, 'blk'),
    'C_0603': (1.6, 0.8, 0.8, 0.35, 'cer'),
    'R_1206': (3.2, 1.6, 0.6, 0.5, None, 'blk'),
    'LED_0805': (2.0, 1.25, 0.85, 0.4, 'white'),
    'PTC_1812': (4.55, 3.24, 1.0, 0.65, 'ptc'),
}


def model(fp):  # [(name behind the reference, colour, solid)]
    P = canon(fp)
    if fp in SMALL:
        return two(P, *SMALL[fp])
    if fp == 'SOIC8_485':
        return chip(P, 3.9, 4.9, 1.6, 0.42, 6.0)
    if fp == 'TSSOP20':
        return chip(P, 4.4, 6.5, 1.1, 0.25, 6.4)
    if fp in ('QFN16_3x3', 'QFN64_9x9', 'VSON10_3x3'):
        return flat(P, 4.5 if '9x9' in fp else 1.5, 0.75 if '9x9' in fp else 0.95, 0.125)
    if fp == 'SRN6045':  # wound on a core between two square plates, its ends below
        ends = [(' end', 'tin', bx(min(k * 1.1, k * 3.0), -2.4, 0, max(k * 1.1, k * 3.0), 2.4, 0.4)) for k in (-1, 1)]
        core = soft(bx(-3, -3, 0.1, 3, 3, 1.2), 0.3) + bx(-2.4, -2.4, 1.0, 2.4, 2.4, 3.2) + soft(bx(-3, -3, 3.0, 3, 3, 4.2), 0.3)
        return [('', 'coil', core - [s for *_, s in ends])] + ends
    if fp == 'SOT223':  # three legs on one long side, the tab on the other
        k = 1 if P[1][2] > 0 else -1
        body = soft(bx(-3.25, -1.75, 0.08, 3.25, 1.75, 1.65), 0.15)
        turn90 = lambda y, x, w: Rot(0, 0, 90) * leg(1.75 * y, 3.5 * y, -x, w, 0.9, 0.28)
        leads = [(' lead', 'tin', turn90(k, p[1], 0.74)) for p in P[:3]] + [(' tab', 'tin', turn90(-k, 0, 3.05))]
        return [('', 'blk', body - [s for _, _, s in leads])] + leads
    if fp == 'CP_63x77':  # aluminium can on a square foot with two corners cut, the black half marks the minus
        k = 1 if P[0][1] > 0 else -1  # side of the plus
        foot = chamfer(bx(-3.3, -3.3, 0.1, 3.3, 3.3, 1.2).edges().filter_by(Axis.Z).filter_by(lambda e: e.center().X * k > 0), 1.2)
        can = Pos(0, 0, 4.45) * Cylinder(3.15, 6.5)
        mark = (Pos(0, 0, 7.7) * Cylinder(2.9, 0.06)) & bx(min(-k * 1.2, -k * 3.2), -3.2, 7.6, max(-k * 1.2, -k * 3.2), 3.2, 7.8)
        ends = [(' end', 'tin', bx(min(q * 1.6, q * 3.9), -0.4, 0, max(q * 1.6, q * 3.9), 0.4, 0.1)) for q in (-1, 1)]
        return [('', 'blk', foot), (' can', 'tin', can - mark), (' mark', 'blk', mark)] + ends
    if fp == 'R_0805':
        return two(P, 2.0, 1.25, 0.55, 0.4, None, 'blk')
    if fp == 'C_0805':
        return two(P, 2.0, 1.25, 1.0, 0.4, 'cer')
    if fp == 'C_1210':
        return two(P, 3.2, 2.5, 2.5, 0.5, 'cer')
    if fp == 'PTC_2920':
        return two(P, 7.4, 5.1, 1.2, 0.6, 'ptc')
    if fp == 'TANT_A':
        return diode(P, 3.2, 1.6, 1.6, 1.2, '+')
    if fp == 'SMB':
        return diode(P, 4.4, 3.6, 2.3, 2.0, 'K')
    if fp == 'SMA':
        return diode(P, 4.3, 2.6, 2.2, 1.5, 'K')
    if fp == 'SOD123':
        return diode(P, 2.7, 1.6, 1.15, 0.6, 'K')
    if fp == 'XTAL_3225':  # metal lid on a ceramic base
        lid = soft(bx(-1.4, -1.05, 0.4, 1.4, 1.05, 0.75), 0.2)
        return turned([('', 'blk', bx(-1.6, -1.25, 0.02, 1.6, 1.25, 0.4)), (' can', 'tin', lid)], 0 if abs(P[0][1]) > abs(P[0][2]) else 90)
    if fp == 'R_2512':
        return two(P, 6.35, 3.2, 0.6, 0.6, None, 'blk')
    if fp == 'SRP1265A':
        caps = [(' end', 'tin', bx(min(k * 6.78, k * 4.4), -2.35, 0, max(k * 6.78, k * 4.4), 2.35, 2.4)) for k in (-1, 1)]
        return turned([('', 'coil', soft(bx(-6.75, -6.25, 0.1, 6.75, 6.25, 6.2), 0.5) - [s for _, _, s in caps])] + caps, 90 if abs(P[0][2]) > abs(P[0][1]) else 0)
    if fp == 'TPSM33615':  # moulded block, its pads flat below
        body = soft(bx(-1.75, -2.25, 0.02, 1.75, 2.25, 2.0), 0.1) - Pos(-1.35, 1.85, 2.0) * Cylinder(0.2, 0.12)
        pads = [bx(max(x - w / 2, -1.76), max(y - h / 2, -2.26), 0, min(x + w / 2, 1.76), min(y + h / 2, 2.26), 0.2) for _, x, y, _, (_, w, h) in P]
        return [('', 'blk', body - pads)] + [(' lead', 'tin', s) for s in pads]
    if fp == 'R_ARRAY_0603X4':
        ends = [(' end', 'tin', bx(x - 0.2, min(y * 0.95, y * 0.55), 0, x + 0.2, max(y * 0.95, y * 0.55), 0.5)) for _, x, y, *_ in P]
        return [('', 'blk', bx(-1.6, -0.8, 0.02, 1.6, 0.8, 0.48) - [s for *_, s in ends])] + ends
    if fp == 'MICROSD_DM3AT':  # steel shell, the card goes in at y +
        can = bx(-6.92, -7.97, 0.05, 6.92, 7.97, 1.68)
        slot = bx(-5.175, -6.5, 0.45, 6.025, 8.1, 1.45)  # the middle of the card lies 0.425 mm beside the middle of the shell
        return [(' shell', 'tin', can - slot)] + [(' lead', 'gold', bx(x - 0.2, -8.3, 0, x + 0.2, -7.97, 0.15)) for n, x, y, *_ in P if n not in ('SHELL', 'DET_A')]
    if fp == 'SOIC8':
        return chip(P, 3.9, 4.9, 1.6, 0.4, 6.0)
    if fp in ('SOIC28', 'SOIC18'):
        return dual(P, 7.5, 17.9 if fp == 'SOIC28' else 11.6, 2.5, 0.42, 10.3, 0.25, 0.5)
    if fp == 'HSOP8':
        return dual(P, 3.9, 4.9, 1.6, 0.4, 6.0)
    if fp == 'TSSOP16':
        return chip(P, 4.4, 5.0, 1.1, 0.25, 6.4)
    if fp == 'D2PAK3':  # tab at the wide pad, legs at the other side, the one in the middle cut off
        k = 1 if next(p for p in P if p[0] == 'TAB')[1] > 0 else -1
        X = lambda a, b: (min(k * a, k * b), max(k * a, k * b))
        (a, b), (c, d), (e, g) = X(-3.6, 5.5), X(5.5, 6.9), X(-3.6, -4.8)
        out = [('', 'blk', soft(bx(a, -5.1, 0.15, b, 5.1, 4.45), 0.3)), (' tab', 'tin', bx(c, -5.1, 0, d, 5.1, 1.27) + bx(min(k * 0.0, k * 5.6), -4.2, 0, max(k * 0.0, k * 5.6), 4.2, 0.14))]
        out += [(' lead', 'tin', leg(-k * 3.6, -k * 8.8, p[2], 0.8, 2.6, 0.45)) for p in P if p[0] != 'TAB']
        return [*out, (' stub', 'tin', bx(e, -0.6, 2.4, g, 0.6, 2.85))]
    if fp == 'HVSSOP8':
        return chip(P, 3.0, 3.0, 1.05, 0.3, 4.9, dot=0.2)
    if fp == 'SOT23-6':
        return dual(P, 1.6, 2.9, 1.05, 0.4, 2.8, dot=0.15)
    if fp == 'SOT23':  # legs up and down: turned as well
        Q = [(p[0], -p[2], p[1]) for p in P]
        return turned([x if x[0] else ('', 'blk', soft(bx(-0.65, -1.45, 0.08, 0.65, 1.45, 1.0), 0.1)) for x in chip(Q, 1.3, 2.9, 1.0, 0.42, 2.4, dot=0.1)], -90)
    if fp == 'QFN24_4x4':
        body = soft(bx(-2, -2, 0.02, 2, 2, 0.9), 0.05) - Pos(-1.5, 1.5, 0.9) * Cylinder(0.2, 0.12)
        pads = [bx(max(x - 0.2, -2.01) if abs(x) > abs(y) else x - 0.125, y - 0.125 if abs(x) > abs(y) else max(y - 0.2, -2.01), 0, min(x + 0.2, 2.01) if abs(x) > abs(y) else x + 0.125, y + 0.125 if abs(x) > abs(y) else min(y + 0.2, 2.01), 0.2) for n, x, y, *_ in P if n != 'EP']
        return [('', 'blk', body - pads)] + [(' lead', 'tin', s) for s in pads]
    if fp == 'GCT_USB4105':  # its mouth stands 3.675 mm in front of its middle
        U = Plane(origin=(0, 3.675, 1.73), x_dir=(-1, 0, 0), z_dir=(0, 1, 0))
        can = extrude(U * SlotOverall(8.94, 3.16), -7.35) - extrude(U * SlotOverall(8.34, 2.56), -6.4)
        out = [(' shell', 'tin', can), (' tongue', 'blk', extrude(U.offset(-1.2) * Rectangle(6.7, 0.7), -5.2))]
        out += [(' shell leg', 'tin', bx(x - 0.15, y - 0.5, -0.95, x + 0.15, y + 0.5, 1.2) - can) for n, x, y, *_ in P if n == 'SHELL']
        return out + [(' pin', 'gold', bx(x - 0.11, -4.05, 0, x + 0.11, -3.3, 0.18) - can) for n, x, y, *_ in P if n != 'SHELL']
    if fp == 'MOLEX_43650_0200':  # lying Micro-Fit 3.0 header, seen with its mouth where the holes are not
        k = -1 if P[0][1] > 0 else 1
        X = lambda a, b: (min(k * a, k * b), max(k * a, k * b))
        (a, b), (c, d) = X(-5.06, 5.06), X(-3.6, 5.1)
        box = bx(a, -4.9, 0.05, b, 4.9, 5.6) - bx(c, -3.5, 1.0, d, 3.5, 4.8)
        pins = [(' pin', 'gold', bx(min(x - 0.32 * k, 2.5 * k), y - 0.32, 2.6, max(x - 0.32 * k, 2.5 * k), y + 0.32, 3.24) + bx(x - 0.32, y - 0.32, -2.6, x + 0.32, y + 0.32, 2.7)) for _, x, y, *_ in P]
        peg = Pos(k * 0.35, 0, -0.9) * Cylinder(1.4, 2.0)
        for *_, s in pins:
            box -= s
        return [('', 'blk', box + peg)] + pins
    if fp.startswith('JST_'):
        return jst(fp, P)
    if fp in ('IDC_2x05', 'IDC_2x08'):
        k = 1 if P[0][1] > 0 else -1
        n = max(p[2] for p in P)
        box = bx(-4.5, -n - 5.12, 0, 4.5, n + 5.12, 9) - bx(-3.3, -n - 3.92, 2.4, 3.3, n + 3.92, 9) - bx(min(k * 3, k * 5), -2.2, 2.4, max(k * 3, k * 5), 2.2, 9)
        pins = [(' pin', 'gold', bx(x - 0.32, y - 0.32, -3.0, x + 0.32, y + 0.32, 7.6)) for _, x, y, *_ in P]
        for *_, q in pins:
            box -= q
        return [('', 'blk', box)] + pins
    if fp == 'OMRON_A6T_2':  # 6.02 long, 6.2 wide, 3.6 high, legs on a 7.62 x 2.54 grid
        out = [('', 'blk', bx(-3.1, -3.01, 0.1, 3.1, 3.01, 3.6))]
        out += [(' lever', 'white', bx(-1.5, y - 0.5, 3.6, -0.5, y + 0.5, 4.3)) for y in (1.27, -1.27)]
        for _, x, y, *_ in P:
            s = 1 if x > 0 else -1
            out += [(' pin', 'tin', bx(x - 0.15, y - 0.3, -2.6, x + 0.15, y + 0.3, 2.6)), (' arm', 'tin', bx(min(s * 3.1, s * 3.66), y - 0.3, 2.3, max(s * 3.1, s * 3.66), y + 0.3, 2.6))]
        return out
    if fp == 'POGO_11':  # spring contact pressed to its working height of 11 mm, from the drawing YZP0662-20138-01
        z = lambda r, a, b: Pos(0, 0, (a + b) / 2) * Cylinder(r, b - a)
        return [('', 'gold', z(1.0, 0, 0.5) + z(0.75, 0.5, 10.5) + z(0.45, 10.5, 11.0) + z(0.35, -1.8, 0))]
    if fp == 'PICO_SOCKET':  # Pico 2 W on two rows of sockets, USB at the end of pin 1
        lying = abs(P[0][1]) > abs(P[0][2])  # rows along x: drawn upright and turned
        P = [(p[0], p[2], -p[1]) for p in P] if lying else P
        out = []
        for x in (-8.89, 8.89):
            out += [(' socket', 'blk', bx(x - 1.27, -25.4, 0, x + 1.27, 25.4, 8.5)), (' header', 'blk', bx(x - 1.27, -25.4, 8.5, x + 1.27, 25.4, 11.0))]
        out += [(' pin', 'gold', bx(x - 0.32, y - 0.32, -2.8, x + 0.32, y + 0.32, 0)) for _, x, y, *_ in P]
        e = 1 if P[0][2] > 0 else -1
        out += [
            (' board', 'green', bx(-10.5, -25.5, 11.0, 10.5, 25.5, 12.0)),
            (' radio', 'tin', bx(-6, min(-e * 17.4, -e * 7.4), 12.0, 6, max(-e * 17.4, -e * 7.4), 13.7)),
            (' chip', 'blk', bx(-3.5, min(-e * 2, e * 5), 12.0, 3.5, max(-e * 2, e * 5), 12.9)),
            (' USB', 'tin', bx(-4, min(e * 20.7, e * 26.8), 12.0, 4, max(e * 20.7, e * 26.8), 14.6)),
        ]
        return turned(out, 90) if lying else out
    if fp == 'ONPOW_GQ16F':  # the board hangs on the legs of the button
        top = 18.9
        body = Pos(0, 0, 10) * Cylinder(7.9, 16) + Pos(0, 0, top - 0.75) * Cylinder(9, 1.5)
        ring = Pos(0, 0, top) * (Cylinder(5.9, 0.4) - Cylinder(4.7, 0.4))
        nut = Pos(0, 0, 11.4) * extrude(RegularPolygon(11, 6), 2.8) - Pos(0, 0, 10) * Cylinder(7.9, 16)
        out = [('', 'blk', body - ring), (' ring', 'white', ring), (' nut', 'tin', nut)]
        return out + [(' pin', 'gold', bx(x - 1, y - 0.25, -2.4, x + 1, y + 0.25, 2.0)) for _, x, y, *_ in P]
    if fp == 'BOURNS_PEC11R_4':
        # PEC11R-4220K-S0024, Bourns rev. 04/26 pp. 2–3. Mounted tabs and
        # the 6 mm outside envelope of the 18-tooth shaft, L=20, LB=7.
        out = [('', 'coil', bx(-6.25, -6.7, 0, 6.25, 6.7, 6.5)),
               (' bush', 'tin', Pos(0, 0, 10) * Cylinder(3.5, 7)),
               (' shaft', 'tin', Pos(0, 0, 20) * Cylinder(3, 13))]
        for n, x, y, *_ in P:
            if n.startswith('M'):
                out.append((' lug', 'tin', bx(x - 0.2, y - 1.25, -3.6, x + 0.2, y + 1.25, 0)))
            else:
                out.append((' pin', 'tin', bx(x - 0.4, y - 0.15, -3.7, x + 0.4, y + 0.15, 0.8)))
        return out
    if fp == 'MLT_8530':  # magnetic buzzer, Huaneng 2017 p. 2 and 4: 8.5 x 8.5 x 3 mm on four corner plates, the sound leaves through the side away from pins 1 and 2
        port = bx(-1.5, 3.4, 1.4, 1.5, 4.3, 2.3)
        ends = [bx(min(k * 3.1, k * 4.25), min(j * 3.1, j * 4.25), 0, max(k * 3.1, k * 4.25), max(j * 3.1, j * 4.25), 0.3) for k in (-1, 1) for j in (-1, 1)]
        return [('', 'blk', soft(bx(-4.25, -4.25, 0.05, 4.25, 4.25, 3.0), 0.3) - port - ends)] + [(' end', 'tin', e) for e in ends]
    sys.exit('no model for ' + fp)


if __name__ == '__main__':
    os.makedirs('../pcb/kicad/3dmodels', exist_ok=True)
    for fp in canon():
        out = []
        for n, c, s in model(fp):
            S = s.solids()
            assert len(S) == 1 and S[0].is_valid, (fp, n, len(S))
            S[0].label, S[0].color = (fp + n).strip(), Color(*COLOURS[c])
            out.append(S[0])
        b = Compound(children=out, label=fp)
        export_step(b, f'../pcb/kicad/3dmodels/{fp}.step', timestamp='2026-01-01T00:00:00')
        b = b.bounding_box()
        print(fp, len(out), [round(v, 2) for v in (*b.min, *b.max)], os.path.getsize(f'../pcb/kicad/3dmodels/{fp}.step') // 1000, 'kB')
