"""The ridge of S1 from the parameters of segment-s1.sc: which values make it round enough, and what the lever feels then.

python ridge.py          table: other widths of the ridge
python ridge.py --check  only the check against the STEP file of today
"""
import sys
import numpy as np
import cam
from calc import hertz, XY

NOTCH, DISC, OFF, EB, EB_A, RIDGE_A = 5.5, 30.0, 34.5, 35.1, 40.0, 34.0  # notch_r, disc_r, n_deep, s1_eb_d, s1_eb_a, s1_ridge_a
DENT, WIDTH = 4 / 3**0.5 * XY, 3.7  # as in calc.py: pressure the ridge stands for ever, width of the roller


def at(r, a):  # y, z of a point of the cam, from the axle, as in the sketch "S1 cam"
    return np.array([-r * np.sin(np.radians(a)), -r * np.cos(np.radians(a))])


def arc(p, q, m, n=1500):  # from p to q through m, and its radius: + when the middle lies towards the axle
    A = 2 * np.array([m - p, q - p])
    c = np.linalg.solve(A, [m @ m - p @ p, q @ q - p @ p])
    t = [np.arctan2(*(v - c)[::-1]) for v in (p, m, q)]
    t = np.unwrap(t)
    r = np.hypot(*(p - c))
    u = np.linspace(t[0], t[2], n)
    return np.c_[c[0] + r * np.cos(u), c[1] + r * np.sin(u), np.full(n, r * np.sign(np.hypot(*m) - np.hypot(*c)))]


def arcs(w, h, foot):  # the five arcs of the sketch
    f, d = (lambda k, s: at(DISC + k * h, RIDGE_A + s * w)), DISC
    return [
        arc(at(d, -78), f(0, -1), at(d, (-78 + RIDGE_A - w) / 2), 12000),
        arc(f(0, -1), f(0.5, -0.5), f(0.125, -0.75)),
        arc(f(0.5, -0.5), f(0.5, 0.5), f(1, 0)),
        arc(f(0.5, 0.5), at(d, RIDGE_A + foot), f(0.125, 0.75)),
        arc(at(d, RIDGE_A + foot), at(d, 78), at(d, (RIDGE_A + foot + 78) / 2), 6000),
    ]


def corner(w, h, foot):  # sharpest turn between the arcs of the ridge, degrees
    P = arcs(w, h, foot)[:4]
    way = [[np.arctan2(*(v[i + 1, :2] - v[i, :2])[::-1]) for i in (0, -2)] for v in P]
    return max(abs(np.degrees(np.angle(np.exp(1j * (b[0] - a[1]))))) for a, b in zip(way, way[1:]))


def shape(w, h, foot):  # the same less the two notches
    P = np.vstack(arcs(w, h, foot))
    for r, a in ((OFF, 0.0), (EB, EB_A)):
        c = at(r, a)
        P = P[np.hypot(*(P[:, :2] - c).T) >= NOTCH]
        back = np.arctan2(*(-c)[::-1]) + np.linspace(-0.8, 0.8, 3000)
        q = c + NOTCH * np.c_[np.cos(back), np.sin(back)]
        # the wall of the notch exists where it lies inside the cam
        o = np.argsort(np.arctan2(P[:, 0], -P[:, 1]))
        edge = np.interp(np.arctan2(q[:, 0], -q[:, 1]), np.arctan2(P[o, 0], -P[o, 1]), np.hypot(P[o, 0], P[o, 1]))
        q = q[np.hypot(*q.T) < edge]
        P = np.vstack([P, np.c_[q, np.full(len(q), -NOTCH)]])
    return P


def feel(c, adjust=cam.SET):
    step, cam.outline = cam.outline, (lambda name: c)
    try:
        s = cam.sweep('', 1, adjust)
    finally:
        cam.outline = step
    a, g = s['lever'], s['grip']
    up = a[(a > 20) & (g > 0.3)][0]  # the lever starts to climb here
    top = a[(a > up) & (g < 0)][0]  # past the crest: it falls into the emergency brake
    on = (a > 20) & (a < 37) & (s['touch'] > 0) & (s['touch'] < 4)
    F = s['roller'][on].max()
    return dict(into=g[(a > 24) & (a < 36)].max(), out=-g[a > top].min(), up=up, top=top, r=s['touch'][on].min(), p=hertz(F / WIDTH, s['touch'][on].min()), s=s)


def check():
    have, own = feel(cam_step()), feel(shape(3.0, 0.7, 3.0))
    for k, tol in dict(into=0.1, out=0.1, up=0.15, top=0.1, r=0.02).items():
        assert abs(have[k] - own[k]) < tol, (k, have[k], own[k])
    assert abs(have['s']['grip'] - own['s']['grip']).max() < 0.25
    hard = feel(shape(3, 0.7, 3), cam.STOP)
    assert hard['p'] < DENT and hard['into'] > 2 and corner(3, 0.7, 3) < corner(2, 0.7, 2.4)
    print('the parameters give the same cam as segment-s1.step')


def cam_step():
    return OUTLINE('segment-s1')


OUTLINE = cam.outline
if __name__ == '__main__':
    check()
    if '--check' in sys.argv:
        sys.exit()
    print('| ridge_w | s1_ridge_h | s1_foot | Radius mm | Pressure MPa, at most 69 | Sharpest corner | Into EB N | Out of EB N | Climb starts | Crest passed |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |')
    for w, h, foot in [(2, 0.7, 2.4), (3, 0.7, 2.4), (3, 0.7, 3)]:
        n, f = feel(shape(w, h, foot)), feel(shape(w, h, foot), cam.STOP)
        print(f"| {w} | {h} | {foot} | {n['r']:.2f} | {f['p']:.0f} | {corner(w, h, foot):.0f}° | {n['into']:.2f} | {n['out']:.2f} | {n['up']:.1f}° | {n['top']:.1f}° |")
