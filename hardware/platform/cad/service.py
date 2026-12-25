# Can every part be taken out without pulling at a cable? Each part moves to the place where its plugs can be reached; the straight way from the last fixed point of the cable
# to the moved plug must leave SPARE mm of the free length. Fixed points: the plug at the other end, or the tie bridge the cable is tied to. Run: uv run --no-project --python 3.12 --with build123d python service.py
import math, sys
import cables
from cables import V, line

SPARE = 20


class Route(Exception):  # stops cables.make() before it draws the wires: only the way and the two plugs are needed here
    pass


def cable(name, pts, radii, d, A, B, *rest, **more):
    raise Route(line(pts, radii), *(V(sum((V(p) for p in end[0]), V((0, 0, 0))) / len(end[0])) for end in (A, B)))


def route(g):
    try:
        cables.make(g)
    except Route as r:
        return r.args


cables.cable = cable
BR = {'power': (63.3, 68, -29.8), 'usb': (62.6, 68, -24), 'sensor': (36.5, 68, -27)}  # tie bridges


def hinge(p, deg, y0=44, z0=34):
    a = math.radians(deg)
    y, z = p.Y - y0, p.Z - z0
    return V((p.X, y0 + y * math.cos(a) + z * math.sin(a), z0 - y * math.sin(a) + z * math.cos(a)))  # the front edge goes up


def unit(y0, z0, deg):  # a pose of the lever unit on its way out, the front end turned up about the middle of the module
    a = math.radians(-deg)
    return lambda p: V((p.X, p.Y * math.cos(a) - p.Z * math.sin(a) + y0, p.Y * math.sin(a) + p.Z * math.cos(a) + z0))


HALF, OUT = unit(-2, 53, 40), unit(-54, 101, 42)  # both sensor plugs of the axle, then those of the motor stand above the opening
up = lambda k, n=(0, 0, 1): lambda p: p + V(n) * k
n41 = (0, -0.658, 0.753)
JOBS = [  # what is done, cable, which plug moves (0 or 1), movement
    ('button panel, front edge up 70 degrees', 'power', 1, lambda p: hinge(p, 70)),
    ('button panel, front edge up 70 degrees', 'usb', 1, lambda p: hinge(p, 70)),
    ('button panel, front edge up 70 degrees', 'display', 0, lambda p: hinge(p, 70)),
    ('button panel, front edge up 70 degrees', 'knobs', 0, lambda p: hinge(p, 70)),
    ('display unit 60 mm up, panel closed', 'display', 1, up(60)),
    ('display unit 60 mm up, panel closed', 'knobs', 1, up(60)),
    ('plate with three buttons 50 mm off its slope', 'lid', 1, up(50, n41)),
    ('lever unit half out: unplug the axle', 'sensor', 1, HALF),
    ('lever unit half out: unplug the axle', 'lever-sensor', 0, HALF),
    ('lever unit out: unplug the motor', 'motor', 0, OUT),
    ('lever unit out: unplug the motor', 'motor-sensor', 0, OUT),
]
bad = 0
for what, g, e, mv in JOBS:
    w, a, b = route(g)
    L = w.length
    if g in ('motor', 'motor-sensor', 'sensor', 'lever-sensor'):
        print('    ', g, 'plug on the unit then at', [round(v) for v in mv([a, b][e])])
    ends = [a, b]
    p = mv(ends[e])
    f = ends[1 - e]
    free = L
    if g in BR:
        q = V(BR[g])
        u = min(range(400), key=lambda i: ((w @ (i / 399)) - q).length) / 399
        f = w @ u
        free = L * (1 - u) if e else L * u
    need = (p - f).length + SPARE
    bad += need > free
    print(
        f'{"ok      " if need <= free else "TOO SHORT"} {what}: {g}, free {free:.0f} mm, needs {need:.0f} mm'
        + ('' if need <= free else f', {need - free:.0f} mm more')
    )
for m in (0, 1):  # ribbon: free from the tie bridge to the main board
    p = V((66.6, 5.8, 0.9))
    q = hinge(p, 70)
    free = (68 - 5.8) + (49 - 25.3) + 8.6 + (49 + 0.9) + 7
    need = (q - V((60.2, 68, -25.3))).length + SPARE
    bad += need > free
    print(
        f'{"ok      " if need <= free else "TOO SHORT"} button panel, front edge up 70 degrees: ribbon {"right" if m else "left"}, free {free:.0f} mm, needs {need:.0f} mm'
        + ('' if need <= free else f', {need - free:.0f} mm more')
    )
print(bad, 'too short')
sys.exit(bool(bad))
