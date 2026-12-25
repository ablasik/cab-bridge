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
        for i, (p, c) in enumerate(zip(P, cols)):  # the wires lie in the sleeve in the order of the contacts, so none crosses another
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



# the rest of the module bus: from the node board along the right wall to the haptic board in front. On edge like the ribbon, one 45 degree fold downwards, then flat over the BUS plug.
# left module: it leaves the socket J2 backwards over its strain relief; right module: straight on out of J1
def tail(name, dx, right):
    T = [1.27 * i - 5.715 for i in range(10)]
    ZC, XF, TH, YM, ZT = -25.3, 42.3, 1.2, HB[1] - 1.5, HB[2] + 12.5
    XB = 40.3  # past the tie bridge; further on it lies closer to the wall, clear of the board of the angle sensor
    dn = XF + TH + 0.05

    def shape(ix, pl):
        s = [Pos(T[i], 0) * Circle(0.58) for i in ix] + [Pos((T[i] + T[i + 1]) / 2, 0) * Rectangle(1.27, 0.45) for i in ix[:-1]] + ([Pos(T[1] - 0.88, 0) * Rectangle(0.76, 0.45)] if 0 not in ix else [])
        q = s[0]
        for k in s[1:]:
            q = q + k
        return pl * q

    a = line([(9.2, 88.2, ZC), (XB, 88.2, ZC), (XB, 50, ZC), (XF, 40, ZC), (XF, YM - 9, ZC)] if right else [(23.4, 88.4, ZC), (15.0, 88.4, ZC), (15.0, 84.9, ZC), (XB, 84.9, ZC), (XB, 50, ZC), (XF, 40, ZC), (XF, YM - 9, ZC)], [4, 20, 20] if right else [1.6, 1.6, 4, 20, 20])
    lead = Wire([Line((dn, YM, ZC - 9), (dn, YM, ZC + 7)).edge()])
    xi, top = dn - 3.0, ZC + 10.5
    b = line([(dn, YM, ZC + 7), (dn, YM, top), (xi, YM, top), (xi, YM, ZT), (22.6, YM, ZT)], [1.49, 1.49, 3.4])
    cutp = Plane((0, YM, ZC), x_dir=(1, 0, 0), z_dir=(0, 1, 1))
    out = {}
    for lab, ix in (('red', [0]), ('grey', list(range(1, 10)))):
        s = split(sweep(shape(ix, Plane(a @ 0, x_dir=(0, 0, 1), z_dir=a % 0)), path=a, transition=Transition.ROUND), bisect_by=cutp, keep=Keep.TOP).solids()[0]
        s2 = sweep(shape(ix, Plane(lead @ 0, x_dir=(0, -1, 0), z_dir=lead % 0)), path=lead)
        s += split(s2, bisect_by=cutp, keep=Keep.TOP).solids()[0] + sweep(shape(ix, Plane(b @ 0, x_dir=(0, -1, 0), z_dir=b % 0)), path=b)
        t0, t1 = (T[0] - 0.58, T[0] + 0.58) if ix == [0] else (T[1] - 1.25, T[-1] + 0.58)
        k = Plane(V(((XF + dn) / 2, YM - t0, ZC + t0)), x_dir=(1, 0, 0), z_dir=(0, -1, 1))
        ro = (dn - XF) / 2 + 0.45
        ring = extrude(k * (Circle(ro) - Circle(ro - 0.9)), amount=(t1 - t0) * math.sqrt(2)).solids()[0]
        for e in split(ring, bisect_by=cutp, keep=Keep.BOTTOM).solids():
            s += e
        S = sorted(s.solids(), key=lambda q: -q.volume)
        assert len(S) == 1 or S[1].volume < 0.5, (name, lab, [round(q.volume, 2) for q in S])
        out[f'{name} {lab}'] = S[0].moved(Location((dx, 0, 0)))
    return out, round(a.length + lead.length + b.length - 16)


e57 = (0, 0.839, -0.545)
s41 = (0, -0.753, -0.658)
go = lambda p, d, k: tuple(p[i] + d[i] * k for i in range(3))


SHAFT, HB = (61.51, -35.0), (0.0, -93.0, -52.0)  # motor shaft (y, z); middle of the haptic board on its upper face
SPI = 'red black yellow green blue white'.split()  # 3.3 V, ground, CS, SCK, MISO, MOSI


def make(G):
    cols = next((k[5].split() for k in CABLES if k[0] == G), None)
    if G == 'power':
        return [
            cable(
                'power',
                [
                    (125.6, 43.35, -43.5),
                    (125.6, 43.35, -31),
                    (112, 80, -29.8),
                    (64.4, 80, -29.8),
                    (64.4, 30, -29.8),
                    (66, -40, -22),
                    (83.1, -40, -14),
                    (83.1, 5, -14),
                    (83.1, 5, 6.8),
                ],
                [8, 10, 9, 20, 8, 8, 9],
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
                (143.2, 43.35, -43.5),
                (143.2, 43.35, -25),
                (112, 78, -24),
                (62.6, 78, -24),
                (62.6, 22, -19),
                (98, 22, -15),
                (107.6, 58, -15),
                (107.6, 58, 1.2),
                (107.6, 39, 1.2),
            ],
            [7, 8, 8, 8, 12, 7, 7],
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
                [(161.6, 32.0, 11.8), (161.6, 51, 11.8), (160, 55, -22), (153, 86, -22), (150.5, 96.5, 20), (150.5, 101, 46), go(c_, e57, 8.8), c_],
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
                [(127.6, 32.0, 11.8), (127.6, 46, 11.8), (130, 53, -15), (164, 84, -15), (170, 95.4, 41), go(c_, e57, 2.2), c_],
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
            (-15.5, 84.6, -11.3),
            (-41.5, 84.6, -8),
            (-41.5, 84.6, 20),
            (-3, 84.0, 20),
            go((0, 92.9, 29), s41, 9),
            (0, 93.3, 29.4),
        ]  # loop above the motor, close to the rear wall: the lever unit swings past it
        a = [(x, 94.1, z + 1.65) for x, z in pads('node', 'J3')]
        b = [(x, 93.3, 29.4) for x, _ in pads('lid', 'J1')]
        return [cable('lid', P, [5, 6, 6, 6, 4], 4.4, (a, (0, -1, 0)), (b, s41), cols, (8, 8))]
    if G == 'sensor':
        return [
            cable(
                'sensor',
                [
                    (5, 94.1, -11.3),
                    (5, 81, -11.3),
                    (18, 80, -12),
                    (36.5, 77, -27),
                    (36.5, 32, -27),
                    (36.5, 34, -55),
                    (36.5, -31, -55),
                    (36.5, -31, -41),
                    (36.7, -16, -36),
                    (36.7, -16, -23.5),
                ],
                [6, 8, 8, 7, 7, 6, 5, 4],
                3.4,
                ([(x, 94.1, z + 1.65) for x, z in pads('node', 'J5')], (0, -1, 0)),
                ([(36.7, -16 - u, -23.5) for u, _ in pads('sensor', 'J1')], (0, 0, -1)),
                cols,
                (8, 7),
            )
        ]
    if G == 'motor':  # lead of the motor; its loop in front of the frame lets the lever unit come up
        y, z = SHAFT
        return [
            cable(
                'motor',
                [(-38.3, y, z + 28.5), (-38.3, y, 4), (-33, 31, 4), (-33, 31, -27), (-33, -50, -27), (-36, -112, -27), (-20.5, -112, -21), (-20.5, HB[1] - 5.71, -21), (-20.5, HB[1] - 5.71, HB[2] + 12)],
                [6, 6, 6, 14, 7, 6, 6],
                4.0,
                ([(-38.3, y - 5 + 2 * i, z + 28.5) for i in (0, 2, 3, 5)], (0, 0, 1)),
                ([(-20.5, HB[1] - 5.71 - 3 * i, HB[2] + 12) for i in (-1.5, -0.5, 0.5, 1.5)], (0, 0, 1)),
                'black green red blue'.split(),
                (8, 8),
            )
        ]
    if G == 'motor-sensor':
        y, z = SHAFT
        return [
            cable(
                'motor-sensor',
                [(25.9, y, z + 14), (25.9, y, -5), (-27, 65, -5), (-27, 31, -3), (-27, 31, -22), (-27, -62, -22), (17.8, HB[1] - 14, -26), (17.8, HB[1] - 18.2, -31), (17.8, HB[1] - 18.2, HB[2] + 5)],
                [5, 6, 6, 6, 14, 6, 3],
                3.2,
                ([(25.9, y + 1.25 * (i - 2.5), z + 14) for i in range(6)], (0, 0, 1)),
                ([(17.8 + 1.25 * (i - 2.5), HB[1] - 18.2, HB[2] + 5) for i in range(6)], (0, 0, 1)),
                SPI,
                (6, 6),
                dw=0.9,
            )
        ]
    if G == 'lever-sensor':
        return [
            cable(
                'lever-sensor',
                [(-38.8, -16, -14), (-38.8, -16, -47), (-38.8, -62, -47), (-38.8, HB[1] - 18.2, -33), (3.3, HB[1] - 18.2, -33), (3.3, HB[1] - 18.2, HB[2] + 5)],
                [6, 10, 8, 5],
                3.2,
                ([(-38.8, -16 + 1.25 * (i - 2.5), -14) for i in range(6)], (0, 0, -1)),
                ([(3.3 + 1.25 * (i - 2.5), HB[1] - 18.2, HB[2] + 5) for i in range(6)], (0, 0, 1)),
                SPI,
                (6, 6),
                dw=0.9,
            )
        ]
    if G in ('lever-20v-left', 'lever-20v-right'):  # low along the floor, up beside the wall and through the large opening of both side walls
        k, s = (0, 1) if G.endswith('left') else (D, -1)
        m = lambda x: x if s > 0 else 2 * X - x  # the control module is passed as its own mirror image
        lane = 31 if s > 0 else D - 42
        y = HB[1] + 6.5
        return [
            cable(
                G,
                [(m(88.6), 59.3, -48), (m(70), 59.3, -48), (m(57), 45, -48), (m(57), 18.5, -46), (m(57), 18.5, -12), (lane, 18.5, -12), (lane, 18.5, -34), (lane, -62, -34), (k - 27.5, -62, -30), (k - 27.5, y, -19), (k - 27.5, y, HB[2] + 12)],
                [8, 8, 7, 7, 6, 7, 8, 5, 6],
                3.5,
                ([(m(88.6), v, -48) for v in ((57.8, 60.8) if s > 0 else (60.8, 57.8))], (-s, 0, 0)),
                ([(k - 27.5, y + v, HB[2] + 12) for v in (1.5, -1.5)], (0, 0, 1)),
                ['red', 'black'],
                (8, 8),
                dw=1.5,
            )
        ]
    if G == 'tail-left':
        return [tail('tail left', 0, False)]
    if G == 'tail-right':
        return [tail('tail right', D, True)]
    if G == 'ribbon':
        return [ribbon('ribbon', 23.2, False)]
    if G == 'ribbon-right':
        return [ribbon('ribbon right', 2 * X - 252.85, True)]


if __name__ == '__main__':
    for G in sys.argv[1:] or ['power', 'usb', 'display', 'knobs', 'lid', 'sensor', 'motor', 'motor-sensor', 'lever-sensor', 'lever-20v-left', 'lever-20v-right', 'ribbon', 'ribbon-right', 'tail-left', 'tail-right']:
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
