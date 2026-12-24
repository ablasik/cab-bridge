#!/usr/bin/env python3
"""Detent geometry and force at the grip for the DragonBridge lever mechanism (hardware/platform).

Model, as in DESIGN.md ("a cam of a few named points (angle, radius)", roller of 10 mm, one or two
RS PRO 821-368 springs under the detent arm):
  * the segment is a cam, given as named points (lever angle in degrees, surface radius in mm from the
    lever axis) joined by a chain of arcs, plus circular notches cut into the rim like S1;
  * the 623 roller (radius 5 mm) rides on the cam; its centre is at distance d from the lever axis;
  * the arm turns about a pivot 24 mm from the roller, the springs push at 38 mm: spring travel is
    38/24 of the roller travel;
  * torque on the lever T(angle) = dE/dangle, E = n/2 * k * x^2 (virtual work, no friction); friction of
    a jammed roller (sliding, mu) is added on top, always against the motion;
  * force at the grip = torque / grip distance from the axis.
Measured from the repository: geometry (part-files/*.sc parameters, cad/bodies.json), spring rate (RS
datasheet, 1.67 N/mm), masses (cad/slice.json). Assumed and marked: spring preload (calibrated, see
calibrate()), mu, print error. Run `python3 detent.py` to print the tables and run the self-test.
"""
import math, sys

ROLLER_R = 5.0  # 623 bearing, 10 mm outside
ARM_RATIO = 38 / 24  # spring travel per roller travel: springs 14 mm beyond the axis, roller 24 mm from the pivot
K_SPRING = 1.67  # N/mm, RS PRO 821-368 (https://uk.rs-online.com/web/p/compression-springs/0821368)
SPRING_FREE = 20.0  # mm, same datasheet
SPRING_MIN_WORK = SPRING_FREE - 14.3 / K_SPRING  # 11.4 mm: the load at minimum working length is 14.3 N
D_DEEP = 34.0  # roller centre in a 1.0 mm deep notch of S1 (notch bottom 29.0 + 5)
GRIP_L = {'G2 ball': 106.8, 'G3 T': 103.6}  # mm from the lever axis to the middle of the grip, cad/bodies.json
GRIP_CAP_L = 107.0  # default
# weight: sum of mass * height above the axis of everything that moves with the lever, g*mm. Ball 24 g at 107,
# stem 6.6 g at 50, M8x100 steel screw 44.7 g at 51, cap 1.1 g at 127; slice.json and bodies.json
WEIGHT_GMM = 24 * 107 + 6.6 * 50 + 44.7 * 51 + 1.1 * 127
MU_JAM = 0.3  # assumed: PLA or PETG sliding on PLA or PETG with a roller that does not turn
PRINT_ERR = 0.15  # mm, DESIGN.md: the cam prints this much too high


def arcs(points):
    """The part files join the named points by arcs: each arc runs through two neighbouring points and through the point with
    the mean angle and the mean radius (segment-s10.sc, points p2 p3 p1 and so on). Returns r(angle) for that chain."""
    xy = lambda a, r: (-r * math.sin(math.radians(a)), -r * math.cos(math.radians(a)))
    segs = []
    for (a0, r0), (a1, r1) in zip(points, points[1:]):
        p, m, q = xy(a0, r0), xy((a0 + a1) / 2, (r0 + r1) / 2), xy(a1, r1)
        # centre of the circle through three points
        d = 2 * (p[0] * (m[1] - q[1]) + m[0] * (q[1] - p[1]) + q[0] * (p[1] - m[1]))
        if abs(d) < 1e-9:
            segs.append((a0, a1, r0, r1, None))
            continue
        ux = ((p[0]**2 + p[1]**2) * (m[1] - q[1]) + (m[0]**2 + m[1]**2) * (q[1] - p[1]) + (q[0]**2 + q[1]**2) * (p[1] - m[1])) / d
        uy = ((p[0]**2 + p[1]**2) * (q[0] - m[0]) + (m[0]**2 + m[1]**2) * (p[0] - q[0]) + (q[0]**2 + q[1]**2) * (m[0] - p[0])) / d
        segs.append((a0, a1, r0, r1, (ux, uy, math.hypot(p[0] - ux, p[1] - uy))))

    def f(a):
        a = min(max(a, points[0][0]), points[-1][0])
        a0, a1, r0, r1, c = next(sg for sg in segs if sg[0] <= a <= sg[1])
        lin = r0 + (r1 - r0) * (a - a0) / (a1 - a0) if a1 > a0 else r0
        if c is None:
            return lin
        ux, uy, R = c
        t = math.radians(a)
        dx, dz = -math.sin(t), -math.cos(t)
        b = dx * ux + dz * uy
        disc = b * b - (ux * ux + uy * uy) + R * R
        roots = [b + math.sqrt(max(disc, 0)), b - math.sqrt(max(disc, 0))]
        return min(roots, key=lambda x: abs(x - lin))

    return f


class Cam:
    """points: [(lever angle deg, surface radius mm)], notches: [(angle deg, centre distance mm, radius mm)]."""

    def __init__(self, points, notches=(), step=0.05, err=0.0):
        a0, a1 = points[0][0], points[-1][0]
        r = arcs(points)
        self.points, self.notches, self.step = list(points), list(notches), step
        self.poly = []
        a = a0
        while a <= a1 + 1e-9:
            self.poly.append((a, self._rim(a, r(a) + err, err)))
            a += step
        self.xy = [(-rr * math.sin(math.radians(aa)), -rr * math.cos(math.radians(aa))) for aa, rr in self.poly]

    def _rim(self, a, r, err):
        for na, nd, nr in self.notches:  # a ray from the axis meets the notch circle; the rim is the near side
            phi = math.radians(a - na)
            disc = nr * nr - (nd * math.sin(phi)) ** 2
            if disc > 0 and nd * math.cos(phi) > 0:
                r = min(r, nd * math.cos(phi) - math.sqrt(disc) + err)
        return r

    def d(self, th):
        """Roller centre distance when the lever stands at th degrees: it lies on the ray at th, and is the largest
        distance at which the roller circle just touches the cam."""
        t = math.radians(th)
        ux, uz = -math.sin(t), -math.cos(t)
        best = 0.0
        i0 = max(0, int((th - 15 - self.poly[0][0]) / self.step))
        i1 = int((th + 15 - self.poly[0][0]) / self.step) + 1
        for px, pz in self.xy[i0:i1]:
            pu = px * ux + pz * uz
            disc = pu * pu - (px * px + pz * pz) + ROLLER_R**2
            if disc >= 0:
                best = max(best, pu + math.sqrt(disc))
        return best


class Lever:
    """cam, springs (1 or 2), preload x0 in mm at d = D_DEEP, grip distance L in mm, friction at the grip in N."""

    def __init__(self, cam, springs=1, x0=5.0, L=GRIP_CAP_L, rest_n=0.0, mu=0.0):
        self.cam, self.n, self.x0, self.L, self.rest, self.mu = cam, springs, x0, L, rest_n, mu

    def x(self, th):
        return self.x0 + ARM_RATIO * (self.cam.d(th) - D_DEEP)

    def torque(self, th, h=0.05):
        """N*mm of the spring and cam on the lever, positive towards higher angles; no friction."""
        dd = (self.cam.d(th + h) - self.cam.d(th - h)) / math.radians(2 * h)
        return -self.n * K_SPRING * self.x(th) * ARM_RATIO * dd

    def friction(self, th, direction):
        """torque against `direction`: a jammed roller slides with mu, plus the friction at the grip."""
        N = self.n * K_SPRING * self.x(th) * ARM_RATIO
        return direction * -(self.mu * N * (self.cam.d(th) - ROLLER_R) + self.rest * self.L)

    def push(self, th, direction):
        """Force at the grip in N the hand has to give to move on in `direction` (+1 or -1); negative: the cam
        pulls on its own."""
        w = 9.81e-3 * WEIGHT_GMM * math.sin(math.radians(th))
        t = self.torque(th) + w + self.friction(th, direction)  # friction is -direction * F: it adds to what the hand gives
        return -direction * t / self.L

    def rests(self, lo, hi, step=0.1):
        """Stable positions: minima of the spring energy, as angles."""
        xs, e = [], []
        a = lo
        while a <= hi:
            xs.append(a)
            e.append(0.5 * self.n * K_SPRING * self.x(a) ** 2)
            a += step
        return [xs[i] for i in range(1, len(xs) - 1) if e[i] <= e[i - 1] and e[i] < e[i + 1]]

    def barrier(self, a, b, step=0.1):
        """Largest force at the grip on the way from a to b (hand pushes): the strength of the click."""
        d = 1 if b > a else -1
        n = int(abs(b - a) / step)
        return max(self.push(a + d * i * step, d) for i in range(n + 1))

    def return_margin(self, start, rest, step=0.1):
        """Smallest force at the grip left to pull the lever back from `start` to `rest` (spring-back): must stay > 0."""
        d = 1 if rest > start else -1
        n = int(abs(rest - start) / step)
        return min(-self.push(start + d * i * step, d) for i in range(n + 1) if abs(start + d * i * step - rest) > 0.5)


def _stall(self, start, rest, step=0.1):
    """Spring-back: let go at `start`, the lever runs towards `rest` until the pull of the cam is no longer larger than
    the friction. Returns how far from `rest` it stops, in degrees (0 = gets there)."""
    d = 1 if rest > start else -1
    a = start
    while abs(rest - a) > 0.05:
        if -self.push(a, d) <= 0:
            return abs(rest - a)
        a += d * step
    return 0.0


Lever.stall = _stall


def s1_cam(err=0.0):
    """S1 from part-files/segment-s1.sc: smooth disc r 30, notch at 0 and at 40, ridge at 34."""
    disc, ridge, w, foot, h = 30.0, 34.0, 2.0, 2.4, 0.7
    pts = [(-78, disc), (ridge - w, disc), (ridge - .75 * w, disc + .125 * h), (ridge - .5 * w, disc + .5 * h), (ridge, disc + h),
           (ridge + .5 * w, disc + .5 * h), (ridge + .75 * w, disc + .125 * h), (ridge + foot, disc), (78, disc)]
    return Cam(pts, [(0.0, 34.5, 5.5), (40.0, 35.1, 5.5)], err=err)


def s10_cam(err=0.0):
    """S10 from part-files/segment-s10.sc: named points as parameters of the part."""
    pts = [(-78, 29.2), (-41, 29.2), (-32, 30.4), (-24, 29.0), (-16.5, 30.4), (-5, 28.8), (5, 27.1), (25, 29.95), (29, 30.8), (38, 29.0), (45, 30.6), (78, 30.6)]
    return Cam(pts, err=err)


def s2_cam(err=0.0):
    """S2 (local brake, spring return) from other-levers.sc: release, decrease, maintain, increase, full brake."""
    pts = [(-46, 30), (-40, 28.8), (-33, 30.5), (-12, 28), (0, 26.2), (12, 28), (33, 30.5), (40, 28.8), (46, 30)]
    return Cam(pts, err=err)


def s3_cam(err=0.0, n=9, first=40.0, step=10.0):
    """S3 (nine-step valve): disc r 30, 0.6 mm notches (centre 34.9) every 10 degrees."""
    return Cam([(-80, 30), (80, 30)], [(first - i * step, 34.9, 5.5) for i in range(n)], err=err)


def s4_cam(err=0.0):
    """S4 (smooth from zero): disc r 30 and one notch, centre 33.9, at 40 degrees."""
    return Cam([(-80, 30), (80, 30)], [(40.0, 33.9, 5.5)], err=err)


def s5_cam(err=0.0):
    """S5 (Traxx drive) from other-levers.sc, s5_* parameters."""
    return Cam([(-46, 30), (-40, 27.9), (-33, 30), (-19, 27.8), (-5, 30), (4, 27.8), (14, 30), (29, 27.8), (41, 30.2)], err=err)


def s9_cam(err=0.0):
    """S9 (Traxx cruise control) from other-levers.sc, s9_* parameters."""
    return Cam([(-46, 29.2), (-38, 29.2), (-29, 30.6), (-13, 28.6), (0, 26.7), (13, 28.6), (29, 30.6), (38, 29.2), (46, 29.2)], err=err)


def s11_cam(err=0.0):
    """NEW S11, Dragon train brake: fill and decrease spring back, maintain rests, increase springs back, emergency holds."""
    pts = [(-46, 30.5), (-12, 28), (0, 26.2), (12, 28), (33, 30.5), (40, 28.8), (46, 30)]
    return Cam(pts, err=err)


def s12_cam(err=0.0):
    """NEW S12, EN57 brake valve: S3 with 8 notches 80/7 degrees apart, but no notch at release EP (-40): the disc rises there
    from r 30 (at -33, the edge of the first notch) to r 31.0 (at -46), so release EP springs back to drive EP. The game
    documents that spring-back (Steam guide 3157249257); the other seven positions hold."""
    return Cam([(-78, 31.0), (-46, 31.0), (-33, 30.0), (80, 30.0)], [(40 - i * 80 / 7, 34.9, 5.5) for i in range(7)], err=err)


# name: (cam, springs, grip, [(position, angle, holds)])
LEVERS = {
    'S1 Impuls drive+brake': (s1_cam, 1, GRIP_L['G3 T'], [('0', 0, 1), ('EB', 40, 1)]),
    'S10 train brake (check)': (s10_cam, 2, GRIP_L['G2 ball'], [('FS', -41, 1), ('RP', -24, 1), ('0', 5, 1), ('EB', 38, 1)]),
    'S2 local brake (Traxx, Dragon, Elf)': (s2_cam, 2, GRIP_L['G2 ball'],
                                            [('release', -40, 1), ('decrease', -20, 0.0), ('maintain', 0, 1), ('increase', 20, 0.0), ('full', 40, 1)]),
    'S11 Dragon train brake (new)': (s11_cam, 2, GRIP_L['G2 ball'],
                                     [('fill', -40, 0.0), ('decrease', -20, 0.0), ('maintain', 0, 1), ('increase', 20, 0.0), ('emergency', 40, 1)]),
    'S12 EN57 brake (new, S3 with 8 notches and a ramp)': (s12_cam, 1, GRIP_L['G2 ball'],
                                                           [(n, 40 - i * 80 / 7, 1 if n != 'REL EP' else 40 - 80 / 7 * 6) for i, n in enumerate(
                                                               ['EB', 'BRAKE PN', 'HOLD PN', 'DRIVE PN', 'BRAKE EP', 'DRIVE', 'DRIVE EP', 'REL EP'])]),
    'S3 as built, EU07 valve (9 notches)': (s3_cam, 1, GRIP_L['G2 ball'], [(str(i), 40 - 10 * i, 1) for i in range(9)]),
    'S13 EN57 drive (new, S3 with 7 notches)': (lambda e=0.0: s3_cam(e, 7, 30.0, 70 / 6), 1, GRIP_L['G3 T'], [(str(i), 30 - 70 / 6 * i, 1) for i in range(7)]),
    'S4 Dragon cruise control': (s4_cam, 1, GRIP_L['G2 ball'], [('OFF', 40, 1), ('0 km/h', 30, 1), ('Vmax', -40, 1)]),
}


def analyse(name, x0, err=0.15, mu=MU_JAM, rest_n=0.6):
    """Rows (position, holds?, result) for one lever in the worst case: print error and a jammed roller."""
    make, n, L, positions = LEVERS[name]
    ideal, worst = Lever(make(0.0), n, x0, L, rest_n), Lever(make(err), n, x0, L, rest_n, mu)
    rows = []
    for pos, a, hold in positions:
        if isinstance(hold, int):
            out = [worst.barrier(a, a + d * 8, 0.2) for d in (-1, 1)]
            rows.append((pos, a, 'holds', min(out), None))
        else:
            # spring-back: from here to the nearest resting place on the maintain side must stay pulled by the cam
            tgt = min((p for p in positions if p[2]), key=lambda p: abs(p[1] - a))[1]
            rows.append((pos, a, 'springs', None, worst.return_margin(a, tgt, 0.2)))
    return rows, ideal



def calibrate(target=2.5):
    """DESIGN.md: 2.5 N at the grip to leave zero on S1. Find the preload x0 that gives it."""
    lo, hi = 0.5, 9.0
    for _ in range(40):
        mid = (lo + hi) / 2
        f = Lever(s1_cam(), 1, mid, GRIP_CAP_L).barrier(0, 12)
        lo, hi = (mid, hi) if f < target else (lo, mid)
    return (lo + hi) / 2


def travel_ok(make, n, x0):
    """Spring compression at the highest point of the cam against the most the spring allows."""
    top = max(r for _, r in make().poly) + ROLLER_R
    return x0 + ARM_RATIO * (top - D_DEEP), SPRING_FREE - SPRING_MIN_WORK


def selftest():
    x0 = calibrate()
    assert 2.0 < x0 < 8.0, x0  # a sane preload: spring 20 mm free, 8.6 mm to its minimum working length
    s1 = Lever(s1_cam(), 1, x0, GRIP_CAP_L)
    over = s1.barrier(30, 40)
    assert abs(over - 2.4) < 0.1, over  # DESIGN.md: 2.4 N over the ridge into the emergency brake
    # DESIGN.md: the strongest detent needs 4.5 N (no friction pad, no print error): S2, S5, S9, S10 as built, two springs
    top = max(Lever(mk(), 2, x0, GRIP_L['G2 ball']).barrier(a, a + d * 10, 0.1)
              for mk, pos in ((s2_cam, (-40, 0, 40)), (s5_cam, (-40, -19, 4, 29)), (s9_cam, (-38, 0, 38)), (s10_cam, (-41, -24, 5, 38)))
              for a in pos for d in (-1, 1))
    assert abs(top - 4.5) < 0.2, top
    for name, (make, n, L, positions) in LEVERS.items():
        used, most = travel_ok(make, n, x0)
        assert used < most, (name, used, most)
        ideal = Lever(make(), n, x0, L)
        found = ideal.rests(-46, 46, 0.1)
        for pos, a, hold in positions:
            if isinstance(hold, int) and not name.startswith('S4'):
                assert any(abs(a - r) < 1.5 for r in found), (name, pos, a, found)
    # spring-back: the lever must come back to within the neutral zone (1.5 % of 80 degrees = 1.2 degrees) with a free roller
    for make, starts in ((s2_cam, (-20, 20)), (s11_cam, (-40, -20, 20))):
        for start in starts:
            assert Lever(make(PRINT_ERR), 2, x0, 106.8, 0.0, 0.05).stall(start, 0.0) < 1.2, (make.__name__, start)
    # S12: release EP returns to drive EP with a free roller and print error (documented for the game)
    assert Lever(s12_cam(PRINT_ERR), 1, x0, 106.8, 0.0, 0.05).stall(-40, 40 - 80 / 7 * 6) < 1.2
    return x0, over, top


def mu_limit(make, n, x0, starts, rest=0.0, target=0.0):
    """Largest friction coefficient of the roller at which the lever still comes back from all `starts` (with print error)."""
    lo, hi = 0.0, 0.5
    for _ in range(12):
        mid = (lo + hi) / 2
        ok = all(Lever(make(PRINT_ERR), n, x0, 106.8, rest, mid).stall(a, target, 0.2) < 1.2 for a in starts)
        lo, hi = (mid, hi) if ok else (lo, mid)
    return lo


def report(x0):
    print(f'| lever | position | holds | force to leave, ideal | force to leave, worst | spring compression of {SPRING_FREE - SPRING_MIN_WORK:.1f} mm |')
    print('|---|---|---|---|---|---|')
    for name, (make, n, L, positions) in LEVERS.items():
        ideal, worst = Lever(make(), n, x0, L, 0.6), Lever(make(PRINT_ERR), n, x0, L, 0.6, MU_JAM)
        used, _ = travel_ok(make, n, x0)
        for pos, a, hold in positions:
            if isinstance(hold, int):
                f = lambda lv: min(lv.barrier(a, a + d * 8, 0.2) for d in (-1, 1))
                print(f'| {name} | {pos} {a:.1f} deg | yes | {f(ideal):.1f} N | {f(worst):.1f} N | {used:.1f} mm |')
            else:
                m0 = Lever(make(0.0), n, x0, L, 0.0, 0.0).stall(a, hold)
                m1 = Lever(make(PRINT_ERR), n, x0, L, 0.0, 0.05).stall(a, hold)
                print(f'| {name} | {pos} {a:.1f} deg | springs back to {hold:.0f} | stops {m0:.1f} deg short | {m1:.1f} deg short (mu 0.05, print error) | {used:.1f} mm |')


def footer(x0):
    print(f'\nSpring-back stalls when the roller friction passes: S2 {mu_limit(s2_cam, 2, x0, (-20, 20)):.2f}, '
          f'S11 {mu_limit(s11_cam, 2, x0, (-40, -20, 20)):.2f}, S12 release EP {mu_limit(s12_cam, 1, x0, (-40, -36), 0.0, 40 - 80 / 7 * 6):.2f} (a rolling 623 is about 0.01 to 0.02, a jammed one slides at 0.2 to 0.3).')


if __name__ == '__main__':
    x0, over, top = selftest()
    print(f'calibration: preload at d = {D_DEEP} mm: x0 = {x0:.2f} mm (spring {SPRING_FREE - x0:.1f} mm long); S1 zero 2.5 N (fitted), '
          f'S1 over the ridge {over:.2f} N (DESIGN.md 2.4), strongest detent {top:.2f} N (DESIGN.md 4.5)')
    report(x0)
    footer(x0)
