# All cables are 1:1, pin 1 to pin 1. Draws every cable as single wires in their colours, a sleeve and, for the bus, a real 10-wire ribbon with one 45 degree fold.
# cables.py [NAME...]: writes build/cable_NAME.step in desk coordinates and the lengths to lengths.json. The left lever module stands at x 0, the right one at x 251.2
from build123d import *
import json, sys, math, os, fcntl

sys.path.insert(0, '../pcb/src')
sys.dont_write_bytecode = True
from boards import B, CABLES

pads = lambda b, r: [(p[3], p[4]) for p in next(q for q in B[b].parts if q['ref'] == r)['pads']]  # contacts of a plug, from pin 1 on
X, D = 125.6, 251.2
COL = {
    'red': '#c0262b',
    'black': '#202124',
    'white': '#e8e8e4',
    'yellow': '#e0b400',
    'green': '#2f9e44',
    'blue': '#2b6cb0',
    'orange': '#dd6b20',
    'violet': '#805ad5',
    'grey': '#8a8f98',
    'sleeve': '#26282c',
    'plug': '#26282c',
}
V = lambda p: Vector(*p)


def line(pts, radii):  # straight pieces joined by arcs, one radius for each inner corner
    E = []
    a = V(pts[0])
    for i in range(1, len(pts) - 1):
        p = V(pts[i])
        u = (V(pts[i - 1]) - p).normalized()
        w = (V(pts[i + 1]) - p).normalized()
        t = math.radians(u.get_angle(w)) / 2
        k = radii[i - 1] / math.tan(t)
        m = p + (u + w).normalized() * (radii[i - 1] / math.sin(t) - radii[i - 1])
        E += [Line(a, p + u * k), ThreePointArc(p + u * k, m, p + w * k)]
        a = p + w * k
    return Wire([e if isinstance(e, Edge) else e.edge() for e in E + [Line(a, V(pts[-1]))]])


def tube(w, d):
    s = sweep(Plane(w @ 0, z_dir=w % 0) * Circle(d / 2), path=w)
    return s.solids()[0]


def cable(
    name, pts, radii, d, A, B_, cols, cut=(9, 9), dw=1.25, tight=False
):  # tight: little room behind plug b, its wires turn at once. pts: middle of plug a to middle of plug b. A, B_: (contacts, direction out of the plug). cut: length of the open wires at both ends
    w = line(pts, radii)
    L = w.length
    n = len(cols)
    out = {}
    m = w.trim(cut[0] / L, 1 - cut[1] / L)
    q = [m @ 0, m @ 1]
    t0, t1 = m % 0, m % 1
    out['sleeve'] = tube(m, d)
    off = (d - dw) / 2 - 0.15
    ln = [0, 0]
    for k, (P, di), e, u in ((0, A, q[0], t0), (1, B_, q[-1], -t1)):
        ref = (V(P[-1]) - V(P[0])).normalized()
        v = (ref - u * ref.dot(u)).normalized()
        h = u.cross(v)
        for i, (p, c) in enumerate(zip(P, cols if len(P) == n else cols[:3] + cols[4:])):  # wire 4 of the display joins wire 2 there. The wires lie in the sleeve in the order of the contacts, so none crosses another
            f = (2 * i - (n - 1)) / (n - 1) if n > 1 else 0
            g = (1 if i % 2 else -1) * math.sqrt(max(0, 1 - f * f)) * 0.9
            z = e + v * (off * f) + h * (off * g) + u * 1.5
            o = V(p)
            y = V(di)

            if tight and k:
                a_ = o + y * 1.5
                out[f'b{i + 1} {c}'] = tube(line([tuple(o - y * 1.2), tuple(a_), tuple(z)], [1.0]), dw)
                ln[k] = max(ln[k], (z - a_).length + 2.7)
                continue
            for g_ in (1, 0.7, 1.4, 0.45):  # a softer or tighter curve where the first one folds over itself
                try:
                    s = Spline(o - y * 1.2, o + y * 1.4, z, tangents=[y, u], tangent_scalars=[g_, g_])
                    out[f'{"ab"[k]}{i + 1} {c}'] = tube(Wire([s]), dw if n < 10 else 1.2)
                    break
                except Exception as e:
                    last = e
            else:
                raise RuntimeError(f'{name} wire {"ab"[k]}{i + 1}: {last}')
            ln[k] = max(ln[k], s.length)
    return {f'{name} {k}': v_ for k, v_ in out.items()}, round(L - sum(cut) + sum(ln))


# ribbon: ten round wires with webs, pitch 1.27, wire 1 red. It leaves the node board on edge (wire 1 at the bottom), bends to the front, is folded once at 45 degrees, hangs in a loop beside the wall
# and comes up into the main board. The loop is the spare length that lets the button panel open
def ribbon(name, x_in, m):  # m: x mirrored about the middle of the control module
    T = [1.27 * i - 5.715 for i in range(10)]
    YB, ZC, XF, R1, TH, ZT, YM, XU, ZB = 88.2, -25.3, 60.2, 7, 1.2, 0.9, 5.8, 56.0, -49
    dn = XF + TH + 0.05
    out = {}

    def shape(ix, pl):  # section of some of the wires: circles and thin webs
        c = (
            [Pos(T[i], 0) * Circle(0.58) for i in ix]
            + [Pos((T[i] + T[i + 1]) / 2, 0) * Rectangle(1.27, 0.45) for i in ix[:-1]]
            + ([Pos(T[1] - 0.88, 0) * Rectangle(0.76, 0.45)] if 0 not in ix else [])
        )
        s = c[0]
        for q in c[1:]:
            s = s + q
        return pl * s

    r = (dn - XU) / 2
    a = line([(x_in, YB, ZC), (XF, YB, ZC), (XF, YM - 9, ZC)], [R1])
    lead = Wire([Line((dn, YM, ZC + 9), (dn, YM, ZC - 10)).edge()])  # cut at the fold; the rest of the loop follows
    b = Wire(
        [
            Line((dn, YM, ZC - 10), (dn, YM, ZB)).edge(),
            ThreePointArc((dn, YM, ZB), (dn - r, YM, ZB - r), (XU, YM, ZB)).edge(),
            Line((XU, YM, ZB), (XU, YM, ZT - 3.4)).edge(),
            ThreePointArc((XU, YM, ZT - 3.4), (XU + 3.4 * (1 - math.sqrt(0.5)), YM, ZT - 3.4 * (1 - math.sqrt(0.5))), (XU + 3.4, YM, ZT)).edge(),
            Line((XU + 3.4, YM, ZT), (63.25, YM, ZT)).edge(),
        ]
    )
    cutp = Plane((0, YM, ZC), x_dir=(1, 0, 0), z_dir=(0, 1, -1))  # both layers end on this 45 degree line
    for lab, ix in (('red', [0]), ('grey', list(range(1, 10)))):
        s1 = split(sweep(shape(ix, Plane(a @ 0, x_dir=(0, 0, 1), z_dir=a % 0)), path=a), bisect_by=cutp, keep=Keep.TOP).solids()[0]
        s2 = sweep(shape(ix, Plane(lead @ 0, x_dir=(0, 1, 0), z_dir=lead % 0)), path=lead)
        s2 = split(s2, bisect_by=cutp, keep=Keep.TOP).solids()[0] + sweep(shape(ix, Plane(b @ 0, x_dir=(0, 1, 0), z_dir=b % 0)), path=b)
        t0, t1 = (T[0] - 0.58, T[0] + 0.58) if ix == [0] else (T[1] - 1.25, T[-1] + 0.58)
        mid = (XF + dn) / 2
        k = Plane(V((mid, YM + t0, ZC + t0)), x_dir=(1, 0, 0), z_dir=(0, 1, 1))
        ro = (dn - XF) / 2 + 0.45
        ri = ro - 0.9
        ring = extrude(k * (Circle(ro) - Circle(ri)), amount=(t1 - t0) * math.sqrt(2)).solids()[0]
        s = s1 + s2
        for e in split(ring, bisect_by=cutp, keep=Keep.BOTTOM).solids():
            s = s + e
        S = sorted(s.solids(), key=lambda q: -q.volume)
        assert len(S) == 1 or S[1].volume < 0.5, (
            name,
            lab,
            [(round(q.volume, 2), [round(v, 1) for v in (*q.bounding_box().min, *q.bounding_box().max)]) for q in S],
        )
        out[f'{name} {lab}'] = mirror(S[0], Plane.YZ.offset(X)).solids()[0] if m else S[0]
    return out, round(a.length + lead.length + b.length - 18 + 20)


e57 = (0, 0.839, -0.545)
s41 = (0, -0.753, -0.658)
go = lambda p, d, k: tuple(p[i] + d[i] * k for i in range(3))


def make(G):
    cols = next((k[5].split() for k in CABLES if k[0] == G), None)
    if G == 'power':
        return [
            cable(
                'power',
                [
                    (123.2, 60.75, -43.5),
                    (123.2, 60.75, -30.5),  # in front of the coil of the 12 V, not across it
                    (94, 59.5, -29.8),
                    (78, 80, -29.8),
                    (64.4, 80, -29.8),
                    (64.4, 30, -29.8),
                    (66, -40, -22),
                    (83.1, -40, -14),
                    (83.1, 5, -14),
                    (83.1, 5, 6.8),
                ],
                [8, 10, 9, 9, 20, 8, 8, 9],
                4.8,
                ([(X + x, 2.3 + y - 0.55, -43.6) for x, y in pads('power', 'J2')], (0, 0, 1)),
                ([(X + x + 0.5, y, 6.6) for x, y in pads('main', 'J4')], (0, 0, -1)),
                cols,
                (8, 10),
            )
        ]
    if G == 'usb':
        r, l = cable(
            'usb',
            [
                (140.2, 59.65, -43.5),
                (140.2, 59.65, -24.5),
                (95, 58, -24),
                (79, 78, -24),
                (62.6, 78, -24),
                (62.6, 22, -19),
                (98, 22, -15),
                (107.6, 58, -15),
                (107.6, 58, 1.2),
                (107.6, 39, 1.2),
            ],
            [7, 8, 8, 8, 8, 12, 7, 7],
            3.5,
            ([(X + x, 2.3 + y - 0.55, -43.6) for x, y in pads('power', 'J3')], (0, 0, 1)),
            ([(107.6 + i, 40.5, 1.2) for i in (-1.5, -0.5, 0.5, 1.5)], (0, 1, 0)),
            cols,
            (8, 1.5),
        )
        r = {k: v for k, v in r.items() if not k.startswith('usb b')}
        b = fillet(Box(10.8, 18.8, 7.4).edges(), 1.5)
        r['usb plug'] = b.moved(Location((107.6, 31.2, 1.25))).solids()[0]
        return [(r, l + 18)]
    if G == 'display':
        q = next(q for q in B['main'].parts if q['ref'] == 'J3')
        c_ = (150.5, 92.62, 63.21)
        return [
            cable(
                'display',
                [(125.6, 32.0, 11.8), (125.6, 51, 11.8), (127, 55, -16), (148, 86, -16), (150.5, 96.5, 20), (150.5, 101, 46), go(c_, e57, 8.8), c_],
                [8, 9, 9, 12, 6, 4],
                4.4,
                ([(X + x, 31.2, 11.8) for x, _ in pads('main', 'J3')], (0, 1, 0)),
                ([(150.5, 92.62 + 0.545 * u, 63.21 + 0.839 * u) for u in (-7, -5, -3, -1, 1, 3, 5, 7)], e57),
                cols,
                (9, 8),
            )
        ]
    if G == 'knobs':
        c_ = (181.15, 96.17, 55.71)
        return [
            cable(
                'knobs',
                [(161.6, 32.0, 11.8), (161.6, 46, 11.8), (162, 53, -22), (168, 84, -22), (170, 95.4, 41), go(c_, e57, 2.2), c_],
                [7, 9, 9, 8, 1.55],
                4.0,
                ([(X + x, 31.2, 11.8) for x, _ in pads('main', 'J5')], (0, 1, 0)),
                ([(181.15, 96.17 + 0.545 * u, 55.71 + 0.839 * u) for u in (6, 4, 2, 0, -2, -4, -6)], e57),
                cols,
                (9, 17),
                tight=True,
            )
        ]
    if G == 'lid':
        P = [
            (-15.5, 94.1, -11.3),
            (-15.5, 82.5, -11.3),
            (-38.3, 79, -27),
            (-38.3, 40, -27),
            (-38.3, 40, 8),
            (-16, 78, 10),
            go((0, 91.4, 27.7), s41, 9),
            (0, 91.8, 28.1),
        ]
        a = [(x, 94.1, z + 1.65) for x, z in pads('node', 'J3')]
        b = [(x, 91.8, 28.1) for x, _ in pads('lid', 'J1')]
        return [cable('lid', P, [5.5, 8, 8, 8, 9, 7, 4], 4.4, (a, (0, -1, 0)), (b, s41), cols, (8, 8))]
    if G == 'sensor':
        return [
            cable(
                'sensor',
                [
                    (5, 94.1, -11.3),
                    (5, 81, -11.3),
                    (18, 80, -12),
                    (38.5, 77, -27),
                    (38.5, 32, -27),
                    (38.5, 34, -55),
                    (38.5, -16, -55),
                    (38.5, -16, -34),
                    (31.4, -16, -31),
                    (31.4, -16, -23.5),
                ],
                [6, 8, 8, 7, 7, 6, 3.5, 3],
                3.4,
                ([(x, 94.1, z + 1.65) for x, z in pads('node', 'J5')], (0, -1, 0)),
                ([(31.4, -16 - u, -23.5) for u, _ in pads('sensor', 'J1')], (0, 0, -1)),
                cols,
                (8, 7),
            )
        ]
    if G == 'ribbon':
        return [ribbon('ribbon', 23.2, False)]
    if G == 'ribbon-right':
        return [ribbon('ribbon right', 2 * X - 252.85, True)]


if __name__ == '__main__':
    for G in sys.argv[1:] or ['power', 'usb', 'display', 'knobs', 'lid', 'sensor', 'ribbon', 'ribbon-right']:
        ((out, L),) = make(G)
        ch = []
        for k, v in out.items():
            h = COL[k.split()[-1]]
            v.label = 'W ' + k
            v.color = Color(*[int(h[i : i + 2], 16) / 255 for i in (1, 3, 5)])
            ch.append(v)
            assert v.is_valid, k
        os.makedirs('build', exist_ok=True)
        export_step(Compound(label='Cables', children=ch), f'build/cable_{G}.step')
        lock = open('build/lengths.lock', 'w')
        fcntl.flock(lock, fcntl.LOCK_EX)
        F = 'lengths.json'
        j = json.load(open(F)) if os.path.exists(F) else {}
        j[G] = L
        json.dump(j, open(F, 'w'), indent=4, sort_keys=True)
        lock.close()
        print(G, L, 'mm', len(ch), 'bodies', [round(x, 1) for x in (*Compound(children=ch).bounding_box().min, *Compound(children=ch).bounding_box().max)])
