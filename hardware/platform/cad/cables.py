# All cables are 1:1, pin 1 to pin 1. Draws every cable as single wires in their colours with a sleeve, and the flat ribbons with their sockets and their one 45 degree fold.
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
    'brown': '#7b4a2b',
    'socket': '#26282c',
    'sleeve': '#26282c',
    'plug': '#26282c',
}
V = lambda p: Vector(*p)
BACK = (91.2135 + 1.6 * 0.8387, 64.001 - 1.6 * 0.5446)  # y and z of the middle of the knob board, on its back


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


UP, OVER = 9.5, 13.2  # the wires in a ribbon socket above the board: between its body and its cover, and folded back over the cover under the strain relief


def socket(n, relief):  # Amphenol T812 on its header, from the drawing of the maker: long axis y, z 0 on the board
    a = n / 2 * 2.54 + 4.6
    box = lambda y0, y1, z0, z1: Pos(0, (y0 + y1) / 2, (z0 + z1) / 2) * Box(6, y1 - y0, z1 - z0)
    top = 15.55 if relief else 12.6
    s = box(-a / 2, a / 2, 2, 9) + box(-a / 2, a / 2, 10, 12.6) + box(-a / 2, -a / 2 + 1.2, 2, top) + box(a / 2 - 1.2, a / 2, 2, top)
    return s + box(-a / 2, a / 2, 13.8, top) if relief else s


def ribbon(name, n, first, r1, second, r2, wide, side, ends):
    """n wires 1.27 mm apart with thin webs, wire 1 red. first: way to the fold, second: way from there. wide: from wire 1 to the last one at the start.
    side: where the second layer lies. ends: (middle of the plug on the board, away from the board, along the ribbon as it leaves, strain relief)"""
    T = [1.27 * (i - (n - 1) / 2) for i in range(n)]
    W, GAP = n * 1.27 / 2 + 1, 1.25
    c, side, wide = V(second[0]), V(side), V(wide)
    t1, t2 = (c - V(first[-1])).normalized(), (V(second[1]) - c).normalized()
    sign = 1 if wide.dot(t2) > 0 else -1
    a = line([*first, tuple(c + t1 * W)], r1)
    b = line([tuple(c + side * GAP - t2 * W), *(tuple(V(p) + side * GAP) if i == 0 else p for i, p in enumerate(second[1:]))], r2)
    cut = Plane(c, x_dir=side, z_dir=t1 - t2)

    def sweeping(w, x, ix):  # wires as circles, webs as thin bars
        q = [Pos(T[i], 0) * Circle(0.45) for i in ix] + [Pos((T[i] + T[i + 1]) / 2, 0) * Rectangle(1.27, 0.35) for i in ix[:-1]]
        q += [Pos(T[1] - 0.6, 0) * Rectangle(0.42, 0.35)] if 0 not in ix else []
        f = q[0]
        for g in q[1:]:
            f = f + g
        return sweep(Plane(w @ 0, x_dir=x, z_dir=w % 0) * f, path=w)

    out = {}
    for lab, ix in (('red', [0]), ('grey', list(range(1, n)))):
        s = [split(sweeping(a, wide, ix), bisect_by=cut, keep=Keep.BOTTOM), split(sweeping(b, t1 * sign, ix), bisect_by=cut, keep=Keep.BOTTOM)]
        u0, u1 = (T[0] - 0.45, T[0] + 0.45) if ix == [0] else (T[1] - 0.81, T[-1] + 0.45)
        k = Plane(c + side * GAP / 2 + (t1 + t2) * sign * u0, x_dir=side, z_dir=(t1 + t2) * sign)
        ring = extrude(k * (Circle(GAP / 2 + 0.3) - Circle(GAP / 2 - 0.3)), amount=(u1 - u0) * math.sqrt(2))
        s += [split(ring, bisect_by=cut, keep=Keep.TOP)]
        t = s[0] + s[1] + s[2]
        S = sorted(t.solids(), key=lambda q: -q.volume)
        assert len(S) == 1 or S[1].volume < 0.5, (name, lab, [(round(q.volume, 2), [round(v, 1) for v in (*q.bounding_box().min, *q.bounding_box().max)]) for q in S])
        out[f'{name} {lab}'] = S[0]
    for e, (p, up, go_, relief) in zip('ab', ends):
        out[f'{name} {e} socket'] = (Plane(V(p), x_dir=V(go_), z_dir=V(up)) * socket(n, relief)).solids()[0]
    return out, round(a.length + b.length - 2 * W)


def leave(p, up, d, far):  # the way of a ribbon out of a socket with strain relief: back under the cover, round it, over it and away
    q = lambda x, h: tuple(p[i] + d[i] * x + up[i] * h for i in range(3))
    return [q(2.5, UP), q(-5.2, UP), q(-5.2, OVER), q(far, OVER)], [1.8, 1.8]


e57 = (0, 0.8387, -0.5446)  # out of the back of the display and the knob board
u57 = (0, 0.5446, 0.8387)  # up their slope
s41 = (0, -0.753, -0.658)
go = lambda p, d, k: tuple(p[i] + d[i] * k for i in range(3))
centre = lambda b, r: [sum(v) / len(v) for v in zip(*pads(b, r))]
MOTOR = {'motor': 'red black yellow blue', 'encoder': 'red black brown orange blue green yellow white', 'sensor': 'white white'}  # leads of the StepperOnline motor and of the temperature sensor on it, in the order of the plugs


def bus(name, m):  # from the lever board through both side walls, along the wall of the control module, folded down, into the main board. m: the right one, the same cable seen in a mirror
    x, z = centre('lever', 'J2')
    u, v = centre('main', 'J2')
    A, B2 = (x, 101.5, z), (X + u, 2.3 + v, -50.9)
    XF = 60.2
    p, r = leave(A, (0, -1, 0), (1, 0, 0), 20)
    y, h = p[-1][1], B2[2] + OVER
    q, r2 = leave(B2, (0, 0, 1), (-1, 0, 0), 5)
    out, l = ribbon(
        name, 10, [*p[:-1], (XF, y, z)], [*r, 5.5], [(XF, B2[1], z), (XF + 1.25, B2[1], h), *q[::-1][1:]], [3.9, *r2],
        (0, 0, 1), (1, 0, 0), [(A, (0, -1, 0), (1, 0, 0), True), (B2, (0, 0, 1), (-1, 0, 0), True)],
    )
    return ({k: mirror(s, Plane.YZ.offset(X)).solids()[0] for k, s in out.items()} if m else out), l


def make(G):
    cols = next((k[5].split() for k in CABLES if k[0] == G), None)
    if G == 'panel':
        a = [(X + x, 2.3 + y, -42.9) for x, y in pads('main', 'J5')]
        b = [(X + x, y, 6.2) for x, y in pads('panel', 'J1')]
        P = [(106.6, 28.2, -42.9), (106.6, 28.2, -24), (108, 66, -20), (121, 66, -8), (125.6, 23.8, -12), (125.6, 23.8, 6.2)]
        return [cable('panel', P, [8, 7, 7, 7], 4.8, (a, (0, 0, 1)), (b, (0, 0, -1)), cols, (9, 9))]
    if G == 'display':
        c_ = (150.5, 92.62, 63.21)
        a = [(X + 48.6 - 8.25, *(q + e57[i] * 4 + u57[i] * y for i, q in enumerate(BACK, 1))) for _, y in pads('knobs', 'J2')]
        b = [go(c_, u57, 1.5 * (n - 8)) for n in (1, 3, 6, 5, 9, 8, 10, 11)]  # contacts of the display, 1.5 mm apart
        m = tuple(sum(v) / 8 for v in zip(*a))
        P = [m, go(m, (-1, 0, 0), 8), go(go(m, (-1, 0, 0), 8), u57, -12), go(go(c_, e57, 6), u57, -12), go(c_, e57, 6), c_]
        return [cable('display', P, [3.6, 3.6, 3.6, 3.6], 4.0, (a, (-1, 0, 0)), (b, e57), cols, (6, 7))]
    if G == 'lid':
        a = [(x, 93.5, z) for x, z in pads('lever', 'J3')]
        b = [(x, 91.8, 28.1) for x, _ in pads('lid', 'J1')]
        P = [(24, 93.5, 1.4), (24, 81, 1.4), (38.5, 79, -27), (38.5, 45, -27), (38.5, 45, 8), (16, 78, 10), go((0, 91.4, 27.7), s41, 9), (0, 91.8, 28.1)]
        return [cable('lid', P, [5.5, 8, 8, 8, 8, 5], 4.4, (a, (0, -1, 0)), (b, s41), cols, (8, 8))]
    if G == 'sensor':  # from the lug on the motor, one loop above the other leads
        b = [(x, 93.5, z) for x, z in pads('lever', 'J6')]
        e = tuple(sum(v) / 2 for v in zip(*b))
        a = [(-22 + k * 0.7, 61.5, -11.0) for k in (-1, 1)]
        P = [(-22, 61.5, -11.0), (-22, 61.5, 24), (-33, 46, 25), (4, 46, 26), (4, 71, 27), (e[0], 71, 28), (e[0], 83, 28), (e[0], 83, e[2]), e]
        out, l = cable(G, P, [7, 9, 12, 12, 9, 5, 5], 2.6, (a, (0, 0, 1)), (b, (0, -1, 0)), MOTOR[G].split(), (7, 7))
        lug = Pos(-22, 55, -13.34) * Box(7.2, 15.7, 1.0) - Pos(-22, 50.7, -13.34) * Cylinder(1.85, 2) + Pos(-22, 60, -12.4) * Box(5.6, 4.5, 2.4)  # NTCALUG02A103GA, flat on the motor
        return [({k if k.startswith('sensor') else 'sensor ' + k: v for k, v in out.items()} | {'sensor lug yellow': lug.solids()[0]}, l)]
    if G in MOTOR:  # the leads lie in one and a half loops above the motor: they let it come out of the housing with its plugs in
        plug, hi = {'motor': ('J4', 0), 'encoder': ('J5', 13)}[G]
        n = len(MOTOR[G].split())
        b = [(x, 91.7, z) for x, z in pads('lever', plug)]
        e = tuple(sum(v) / n for v in zip(*b))
        x0, z0 = (-32.7, -14) if G == 'motor' else (-41, -15.3)
        a = [(x0 + (i - (n - 1) / 2) * 1.3, 61.5, z0) if n == 4 else (x0, 61.5 + (i - 3.5) * 1.3, z0) for i in range(n)]
        w = -33 if n == 4 else -36
        P = [(x0, 61.5, z0), (x0, 61.5, hi + 1), (w, 46, hi + 2), (4, 46, hi + 3), (4, 71, hi + 4), (w, 71, hi + 5), (w, 46, hi + 7), (e[0], 46, hi + 8), *([(e[0], 80, e[2] + 3)] if n == 4 else [(e[0], 81, hi + 8), (e[0], 81, e[2])]), e]
        return [cable(G, P, [7, 9, 12, 12, 12, 12, 9, 8] if n == 4 else [7, 6, 12, 12, 12, 12, 9, 7, 6], 4.6, (a, (0, 0, 1)), (b, (0, -1, 0)), MOTOR[G].split(), (7, 9))]
    if G == 'knobs':
        u, v = centre('main', 'J6')
        A = (X + u, 2.3 + v, -50.9)
        u, v = centre('knobs', 'J1')
        B2 = (X + u, *(q + u57[i] * v for i, q in enumerate(BACK, 1)))
        c = go((A[0], *B2[1:]), e57, UP - 1.25)  # the layer after the fold lies 1.25 higher, at UP
        p, r = leave(A, (0, 0, 1), (0, -1, 0), 8)  # to the front and back high above the Pico, so that the Pico stays free
        y = 84
        low = go(c, u57, (y - c[1]) / u57[1])
        out = ribbon(
            'knobs', 16, [*p[:-1], (A[0], 19.5, p[-1][2]), (A[0], 19.5, -14), (A[0], y, -14), low], [*r, 5, 8, 8, 4], [c, (B2[0] + 2.5, *c[1:])], [],
            (1, 0, 0), e57, [(A, (0, 0, 1), (0, -1, 0), True), (B2, e57, (-1, 0, 0), False)],
        )
        return [out]
    if G in ('ribbon', 'ribbon-right'):
        return [bus(G.replace('-', ' '), G != 'ribbon')]


if __name__ == '__main__':
    for G in sys.argv[1:] or ['panel', 'display', 'knobs', 'lid', 'motor', 'encoder', 'sensor', 'ribbon', 'ribbon-right']:
        ((out, L),) = make(G)
        ch = []
        for k, v in out.items():
            h = COL[k.split()[-1]]
            v.label = 'CON IDC ' + k if k.endswith('socket') else 'W ' + k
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
