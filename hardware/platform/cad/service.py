# Can every part be taken out without pulling at a cable? Each part moves to the place where its plugs can be reached; the straight way from the last fixed point of the cable
# to the moved plug must leave SPARE mm of the free length. Fixed points: the plug at the other end, or the tie bridge the cable is tied to. Run: uv run --no-project --python 3.12 --with build123d python service.py
import math, sys
import cables
from cables import V, line

SPARE = 20


class Route(Exception):  # stops cables.make() before it draws: only the way and the two plugs are needed here
    pass


def cable(name, pts, radii, d, A, B, *rest):
    raise Route(line(pts, radii), *(V(sum((V(p) for p in end[0]), V((0, 0, 0))) / len(end[0])) for end in (A, B)))


def ribbon(name, n, first, r1, second, r2, wide, side, ends):
    raise Route(line([*first, second[0], *second[1:]], [*r1, 0.01, *r2]), V(ends[0][0]), V(ends[1][0]))


def route(g):
    try:
        cables.make(g)
    except Route as r:
        return r.args


cables.cable, cables.ribbon = cable, ribbon
TIED = {'lid': (38.5, 68, -27)}  # the bridge the cable is tied to


def turned(p, y0, z0, deg, dy=0, dz=0):  # + lifts the front edge
    a = math.radians(deg)
    y, z = p.Y - y0, p.Z - z0
    return V((p.X, y0 + dy + y * math.cos(a) + z * math.sin(a), z0 + dz - y * math.sin(a) + z * math.cos(a)))


up = lambda k, n=(0, 0, 1): lambda p: p + V(n) * k
out = lambda p: turned(p, 0, -10, 48, -78, 126)  # the lever unit above its opening, as it comes out in docs/2-build.mdx
JOBS = [  # what is done, cable, which plug moves (0 or 1), movement, an edge the cable has to go round
    ('button panel, front edge up 70 degrees', 'panel', 1, lambda p: turned(p, 44, 34, 70), None),
    ('display unit 60 mm up', 'knobs', 1, up(60), None),
    ('plate with three buttons 50 mm off its slope', 'lid', 1, up(50, (0, -0.658, 0.753)), None),
    ('lever unit above the opening', 'motor', 0, out, 44),
    ('lever unit above the opening', 'encoder', 0, out, 44),
    ('lever unit above the opening', 'sensor', 0, out, 44),
]
bad = 0
for what, g, e, mv, edge in JOBS:
    w, a, b = route(g)
    ends = [a, b]
    p, f, free = mv(ends[e]), ends[1 - e], w.length
    if g in TIED:
        q = V(TIED[g])
        u = min(range(400), key=lambda i: ((w @ (i / 399)) - q).length) / 399
        f, free = w @ u, w.length * (1 - u if e else u)
    via = [V((x, edge, 30)) for x in (p.X + (f.X - p.X) * k / 10 for k in range(11))] if edge else []  # the rear edge of the opening for the panel
    need = (min((p - v).length + (v - f).length for v in via) if via else (p - f).length) + SPARE
    bad += need > free
    print(f'{"ok      " if need <= free else "TOO SHORT"} {what}: {g}, free {free:.0f} mm, needs {need:.0f} mm')
print(bad, 'too short')
sys.exit(bool(bad))
