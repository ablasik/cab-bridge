"""Detent force from the exact cam in the STEP file of a segment: roller, arm, springs, weight. No friction unless asked for."""
import numpy as np, gmsh

PRINT = '../../hardware/platform/print/'
R = 5.0  # mm, roller (bearing 623)
PIVOT = np.array([-24.0, -33.4])  # y, z of the arm pivot from the axle
ARM = 24.0  # pivot to roller
SPRING_ARM = 38.0  # pivot to springs
RATE, FREE, MIN_LEN, MIN_LOAD = 1.67, 20.0, 11.3, 14.3  # N/mm, mm, mm, N: RS PRO 821-368, RS product page
SEAT, CUP = -32.4, -49.3  # height of the spring seats in the arm at rest, and of the cup on its ledge
SET, STOP = 0.8, 1.45  # mm, spring adjuster past the touch: as S1 is set, and with its head at the stop
GRIP = 111.0  # mm, axle to the middle of the grip
WEIGHT = 9.81e-3 * (38.5 * 111 + 13.2 * 67 + 44.7 * 66 + 111.5 * 16 + 5 * 17 + 4 * 110)  # N mm at 90 degrees: grip, stem, M8x100, rotor, nut, washers with disc springs (sliced weights)


def outline(name):
    gmsh.initialize()
    gmsh.option.setNumber('General.Terminal', 0)
    gmsh.model.occ.importShapes(PRINT + name + '.step')
    gmsh.model.occ.synchronize()
    pts, holes, bend = [], [], []
    for d, t in gmsh.model.getEntities(2):
        if gmsh.model.getType(d, t) != 'Cylinder':
            continue
        b = np.array(gmsh.model.getBoundingBox(d, t))
        if abs(b[3] - b[0] - 3.4) < 0.05 and abs(b[4] - b[1] - 3.4) < 0.05:
            holes.append((b[:2] + b[3:5]) / 2)
        if b[5] - b[2] > 7:  # the cam itself, between the rounded rims
            for _, e in gmsh.model.getBoundary([(d, t)], oriented=False):
                lo, hi = gmsh.model.getParametrizationBounds(1, e)
                q = np.array(gmsh.model.getValue(1, e, np.linspace(lo[0], hi[0], 400))).reshape(-1, 3)
                if np.ptp(q[:, 2]) < 0.01 and q[0, 2] < 4:
                    pts.append(q[:, :2])
                    u = np.linspace(lo[0], hi[0], 400)
                    k = np.array(gmsh.model.getCurvature(1, e, u))
                    # the normal of an arc points to its middle: hollow when the middle lies further out than the arc
                    v = np.array(gmsh.model.getDerivative(1, e, u)).reshape(-1, 3)[:, :2]
                    w = np.array(gmsh.model.getSecondDerivative(1, e, u)).reshape(-1, 3)[:, :2]
                    w = w - v * ((w * v).sum(1) / (v * v).sum(1))[:, None]
                    bend.append((w, 1 / np.maximum(k, 1e-6)))
    gmsh.finalize()
    h = np.array(holes)
    assert len(h) == 2 and abs(abs(h[0, 1] - h[1, 1]) - 24) < 0.01  # the two screws are 24 mm apart
    p = np.vstack(pts) - h.mean(0)
    y, z = p[:, 1], -p[:, 0] - 16.5
    w = np.vstack([b[0] for b in bend])
    out = w[:, 1] * y - w[:, 0] * z > 0  # the middle of the arc lies further out: hollow
    return np.c_[y, z, np.concatenate([b[1] for b in bend]) * np.where(out, -1, 1)]  # y, z from the axle with the lever upright


def roller_path(cam, a, bump=0.0):  # distance axle to roller centre when the roller stands in direction a (from straight down, towards +y)
    return contact(cam, a, bump)[0]


def contact(cam, a, bump=0.0):  # the same, and the radius of the cam where they touch (+ convex, - hollow)
    r = np.hypot(cam[:, 0], cam[:, 1]) + bump
    d = np.arctan2(cam[:, 0], -cam[:, 1])[None] - np.atleast_1d(a)[:, None]
    s = r * np.sin(d)
    with np.errstate(invalid='ignore'):
        h = np.where(abs(s) < R, r * np.cos(d) + np.sqrt(np.maximum(R**2 - s**2, 0)), -np.inf)
    i = h.argmax(1)
    return h[np.arange(len(i)), i], cam[i, 2]


def sweep(name, springs, adjust=0.0, bump=0.0, step=0.05):
    """Lever angles in degrees, + towards the driver, as in the part files."""
    cam = outline(name)
    aa = np.radians(np.arange(-62, 62, 0.02))
    path = roller_path(cam, aa, bump)
    lever = np.arange(-40, 40 + step / 2, step)
    # +angle turns the grip to -y, so the part of the cam at angle +a passes over the roller at lever angle +a: see the cam cuts of S1
    phi = np.linspace(-12, 9, 2101) * np.pi / 180  # arm angle, + up
    C = PIVOT + ARM * np.c_[np.cos(phi), np.sin(phi)]
    rc, ac = np.hypot(*C.T), np.arctan2(C[:, 0], -C[:, 1])
    out = []
    for t in np.radians(lever):
        clear = rc - np.interp(ac - t, aa, path)  # the arm swings up until the roller touches
        i = np.where(clear >= 0)[0].max()
        f = clear[i] / (clear[i] - clear[i + 1])
        out.append(phi[i] + f * (phi[i + 1] - phi[i]))
    ph = np.array(out)
    length = SEAT + SPRING_ARM * np.sin(ph) - CUP - adjust
    force = springs * RATE * (FREE - length)
    energy = springs * RATE * (FREE - length) ** 2 / 2 + WEIGHT * np.cos(np.radians(lever))
    grip = np.gradient(energy, np.radians(lever)) / GRIP  # push needed to move on, + for more angle
    touch = contact(cam, np.interp(ph, phi, ac) - np.radians(lever), bump)[1]
    return dict(touch=touch, lever=lever, length=length, spring=force, roller=force * SPRING_ARM / ARM, grip=grip, cam=cam)
