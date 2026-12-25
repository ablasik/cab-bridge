# Belt drive of the haptic levers, from the makers' drawings: motor MOONS' MS17HD2P4100, pulley LDO-2GT-20T-ID5-H16, belt Gates 252-2MGT3-6, in the axes of a lever module.
# The teeth of belt, pulley and wheel lie in one another. Writes build/haptic-NAME.step and checks the length of the belt
import math, os, sys
from build123d import *

AXLE, SHAFT, BELT_X = (-16.0, 0.0), (61.51, -35.0), 13.65
PITCH, PLD, TOOTH, HEIGHT = 2.0, 0.254, 0.71, 1.52
N, n, TEETH = 60, 20, 126
R, r = N * PITCH / math.tau, n * PITCH / math.tau
C = math.dist(AXLE, SHAFT)
tilt, lean = math.atan2(SHAFT[1] - AXLE[1], SHAFT[0] - AXLE[0]), math.asin((R - r) / C)
span = C * math.cos(lean)
up, low = tilt + math.pi / 2 - lean, tilt - math.pi / 2 + lean  # where the strands leave both wheels
wrapR, wrapr = math.tau - (up - low), up - low
L = 2 * span + R * wrapR + r * wrapr
at = lambda c, rad, a: (c[0] + rad * math.cos(a), c[1] + rad * math.sin(a))


def place(s):  # point and outward direction on the pitch line, s from the top of the wheel towards the front
    a0 = math.pi / 2
    s += R * (a0 - up)
    s %= L
    if s < R * wrapR:
        a = up + s / R
        return at(AXLE, R, a), a
    s -= R * wrapR
    p, q = at(AXLE, R, low), at(SHAFT, r, low)
    if s < span:
        return tuple(p[i] + (q[i] - p[i]) * s / span for i in (0, 1)), low
    s -= span
    if s < r * wrapr:
        a = low + s / r
        return at(SHAFT, r, a), a
    s -= r * wrapr
    p, q = at(SHAFT, r, up), at(AXLE, R, up)
    return tuple(p[i] + (q[i] - p[i]) * s / span for i in (0, 1)), up


yz = lambda x: Plane((x, 0, 0), x_dir=(0, 1, 0), z_dir=(1, 0, 0))


def loop(o):  # the way of the belt, o outside of the pitch line
    a, b = AXLE, SHAFT
    E = [
        ThreePointArc(at(a, R + o, up), at(a, R + o, up + wrapR / 2), at(a, R + o, low)),
        Line(at(a, R + o, low), at(b, r + o, low)),
        ThreePointArc(at(b, r + o, low), at(b, r + o, (low + up) / 2), at(b, r + o, up)),
        Line(at(b, r + o, up), at(a, R + o, up)),
    ]
    return make_face(Wire([e.edge() for e in E]))


GROOVE = [(-0.7472, 0), (-0.5983, 0.1305), (-0.5472, 0.3431), (0, 0.7645), (0.5472, 0.3431), (0.5983, 0.1305), (0.7472, 0)]


def belt():
    f = loop(HEIGHT - TOOTH - PLD) - loop(-PLD)
    tooth = make_face(
        Wire([e.edge() for e in (Line((-0.55, 0.05), (-0.55, -0.1)), Line((-0.55, -0.1), (-0.5, -0.33)), ThreePointArc((-0.5, -0.33), (0, -TOOTH), (0.5, -0.33)), Line((0.5, -0.33), (0.55, -0.1)), Line((0.55, -0.1), (0.55, 0.05)), Line((0.55, 0.05), (-0.55, 0.05)))])
    )
    T = []
    for i in range(TEETH):
        p, a = place(i * PITCH)
        q = (p[0] - PLD * math.cos(a), p[1] - PLD * math.sin(a))
        T.append(Location((*q, 0), (0, 0, math.degrees(a) - 90)) * tooth)
    f = f.fuse(*T)
    s = extrude(yz(BELT_X - 3) * f, 6).solids()
    assert len(s) == 1, len(s)
    return s[0]


def pulley():  # 16 long: hub 7.8 towards the motor, 7 for the belt, flange 1.2
    x0 = BELT_X - 7.8 - 3.5
    s0 = R * (low + math.tau - math.pi / 2) + span  # belt from the top of the wheel to the pulley
    k = math.ceil(s0 / PITCH)
    a0 = low + (k * PITCH - s0) / r
    body = Circle(12.22 / 2)
    g = Polyline(*[(u, 12.22 / 2 - v) for u, v in GROOVE], (0.7472, 6.6), (-0.7472, 6.6), close=True)
    cut = [Rot(0, 0, math.degrees(a0) - 90 + 18 * i) * make_face(g) for i in range(n)]
    P = Plane((x0, *SHAFT), x_dir=(0, 1, 0), z_dir=(1, 0, 0))
    s = extrude(P * Circle(7.5), 7.8) + extrude(P.offset(7.8) * (body - cut), 7) + extrude(P.offset(14.8) * Circle(7.5), 1.2)
    s -= extrude(P * Circle(2.5), 16)
    for z in ((0, 0, 1), (0, 1, 0)):
        s -= extrude(Plane((x0 + 3.9, *SHAFT), z_dir=z) * Circle(2), 8)
    return s.solids()[0]


def motor():  # drawing of the MS17HD family, 39.8 long; the socket (JST S6B-PH-K-S) looks up
    f, (y, z) = -4.0, SHAFT
    P = Plane((f, y, z), x_dir=(0, 1, 0), z_dir=(1, 0, 0))
    sq = lambda w, c, a, b: extrude(P.offset(a) * chamfer(Rectangle(w, w).vertices(), c), b - a).solids()[0]
    out = {'end bells': sq(42.3, 4.2, -9.8, 0) + extrude(P * Circle(11), 2) + sq(42.3, 4.2, -39.8, -31.1), 'stack': sq(42.3, 5.2, -31.1, -9.8)}
    for a in (-15.5, 15.5):
        for b in (-15.5, 15.5):
            out['end bells'] -= extrude(P * Pos(a, b) * Circle(1.5), -4.5)
    out['end bells'] = out['end bells'] - extrude(P * Circle(4), 2)
    sh = extrude(P * Circle(2.5), 24) - extrude(P.offset(9) * Pos(0, 4.5) * Rectangle(8, 5), 15)
    out['shaft'] = chamfer(sh.edges().sort_by(Axis.X)[-1:], 0.3)
    c = Pos(f - 39.8 + 5.5, y, z + 21.15 + 3.5)
    out['socket'] = c * Box(11, 16, 7) - c * Pos(0, 0, 1.5) * Box(4.6, 14, 6)
    out['contacts'] = Compound([Pos(f - 39.8 + 5.5, y - 5 + 2 * i, z + 21.15 + 3) * Box(0.5, 0.5, 5) for i in range(6)])
    return out


if __name__ == '__main__':
    print(f'centres {C:.2f} mm, belt {L:.2f} mm for {TEETH * PITCH:.0f}, on the pulley {wrapr * n / math.tau:.1f} teeth, strands leave at {math.degrees(up) - 90:.1f} and {math.degrees(low) + 90:.1f} degrees')
    assert abs(L - TEETH * PITCH) < 0.05
    m = motor()
    os.makedirs('build', exist_ok=True)
    for f, parts in {'belt': {'Belt 252-2MGT3-6': belt()}, 'pulley': {'Pulley 2GT 20': pulley()}, 'motor': {f'Motor {k}': v for k, v in m.items()}}.items():
        ch = []
        for k, v in parts.items():
            S = v.solids()
            for i, q in enumerate(S):
                assert q.is_valid, k
                q.label = k + (f' {i + 1}' if len(S) > 1 else '')
                ch.append(q)
        export_step(Compound(label=f, children=ch), f'build/haptic-{f}.step')
        b = Compound(children=ch).bounding_box()
        print(f, len(ch), 'bodies', [round(x, 2) for x in (*b.min, *b.max)])
