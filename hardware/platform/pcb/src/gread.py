# independent read-back of the Gerbers: copper islands per layer + plated holes -> every net one piece, no two nets joined
import sys, zipfile, tempfile, os, math, re
from gerbonara import GerberFile, ExcellonFile
from gerbonara.utils import MM
from shapely.geometry import Polygon, Point, LineString
from shapely.ops import unary_union
from shapely.strtree import STRtree

sys.path.insert(0, '.')
from boards import B
from board_checks import check_connections

n = sys.argv[1]
b = B[n]
x0, y0, x1, y1 = b.box
t = tempfile.mkdtemp()
zipfile.ZipFile(sys.argv[2] if len(sys.argv) > 2 else f'p/gerber-{n}.zip').extractall(t)
L = []


def poly(p):
    q = p.to_arc_poly() if hasattr(p, 'to_arc_poly') else p
    pts = []
    o = q.outline
    arcs = q.arc_centers or [None] * len(o)
    for i, (a, c) in enumerate(zip(o, list(arcs) + [None] * (len(o) - len(arcs)))):
        z = o[(i + 1) % len(o)]
        pts.append(a)
        if c and c[1] is not None and c[1][0] is not None:
            cw, (cx, cy) = c
            r = math.dist(a, (cx, cy))
            s, e = math.atan2(a[1] - cy, a[0] - cx), math.atan2(z[1] - cy, z[0] - cx)
            d = e - s
            if cw and d >= -1e-9:
                d -= 2 * math.pi
            if not cw and d <= 1e-9:
                d += 2 * math.pi
            k = max(2, int(abs(d) / 0.2))
            pts += [(cx + r * math.cos(s + d * u / k), cy + r * math.sin(s + d * u / k)) for u in range(1, k)]
    return Polygon(pts).buffer(0)


def artwork(f):
    g = GerberFile.open(f'{t}/desk-{n}{f}')
    cur = []
    res = None
    for o in g.objects:
        for p in o.to_primitives(unit=MM):
            try:
                q = poly(p)
            except Exception as e:
                q = Point(p.x, p.y).buffer(p.r) if hasattr(p, 'r') else None
                if q is None:
                    raise
            if p.polarity_dark:
                cur.append(q)
            else:
                res = unary_union(([res] if res else []) + cur).difference(q)
                cur = []
    return unary_union(([res] if res else []) + cur)


# Check the actual stencil, not just nominal KiCad pads. Include the full
# diameter of round holes and the complete tool path of milled slots.
def drill_path(drill):
    def point(x, y):
        return MM(x, drill.unit), MM(y, drill.unit)

    if hasattr(drill, 'x'):
        return Point(point(drill.x, drill.y))
    return LineString([point(drill.x1, drill.y1), point(drill.x2, drill.y2)])


for side in ('T', 'B'):
    paste = artwork('.G' + side + 'P')
    mask = artwork('.G' + side + 'S')
    if not paste.is_empty and not mask.buffer(0.001).covers(paste):
        raise ValueError(f'{n} {side} paste outside solder mask opening')
    for plating in ('PTH', 'NPTH'):
        for drill in ExcellonFile.open(f'{t}/desk-{n}-{plating}.drl').objects:
            r = MM(drill.tool.diameter, drill.tool.unit) / 2
            path = drill_path(drill)
            if not paste.is_empty and paste.distance(path) <= r:
                raise ValueError(f'{n} {side} paste intersects {plating} drill at {path}')


for f in ('.GTL', '.GBL', *(f'.{e}' for e in b.inner.values())):
    u = artwork(f)
    L.append(list(u.geoms) if u.geom_type != 'Polygon' else [u])
N = [(l, g) for l, G_ in enumerate(L) for g in G_]
par = list(range(len(N)))
T = STRtree([g for _, g in N])


def fd(x):
    while par[x] != x:
        x = par[x]
    return x


def at(x, y, l, r):
    return [int(i) for i in T.query(Point(x, y).buffer(r)) if N[i][0] == l and N[i][1].intersects(Point(x, y).buffer(r))]


H = [
    ((o.x, o.y) if hasattr(o, 'x') else ((o.x1 + o.x2) / 2, (o.y1 + o.y2) / 2)) + (o.tool.diameter,) for o in ExcellonFile.open(f'{t}/desk-{n}-PTH.drl').objects
]
for x, y, d in H:
    q = [i for l in range(len(L)) for i in at(x, y, l, d / 2 + 0.05)]
    [par.__setitem__(fd(i), fd(q[0])) for i in q[1:]]
# offset between the KiCad board and the files from the drill pattern: holes and pads share their centre of extent
P = [(p[2], q['ref'] + '.' + p[0], 100 + p[3] - x0, p[4], q['side'], p[5][:2] + (p[5][3][2],) if len(p[5]) > 3 else p[5]) for q in b.parts for p in q['pads']]
tp = [p for p in P if p[5][0] == 't']
big = max([p[5][1] for p in tp], default=0)
a = [(p[2], p[3]) for p in tp if p[5][1] == big]
if not tp:  # only the screw holes to go by
    a = [(100 + x - x0, y) for x, y, _ in b.holes]
h = [(x, y) for x, y, d in H if abs(d - big) < 0.02] or [(o.x, o.y) for o in ExcellonFile.open(f'{t}/desk-{n}-NPTH.drl').objects]
dx, dy = min(x for x, _ in h) - min(x for x, _ in a), min(y for _, y in h) - min(y for _, y in a)
G = {}
miss = []
for net, name, x, y, side, k in P:
    l = 0 if side == 'F' else 1
    q = at(x + dx, y + dy, l, k[2] / 2 - 0.05 if k[0] == 't' else 0.1)
    if not q:
        miss.append(name)
    elif net:
        G.setdefault(net, set()).add(fd(q[0]))
    if k[0] == 't' and not any(abs(x + dx - u) < 0.02 and abs(y + dy - v) < 0.02 for u, v, _ in H):
        miss.append(name + ' hole')
own = {}
short = []
for net, s in G.items():
    for i in s:
        if i in own:
            short.append((net, own[i]))
        own[i] = net
# Align the keepout to the Gerber coordinate precision before intersecting it.
# Rounding the resulting area instead would hide a track cutting across a corner.
ant = []
for points, side in b.keep:
    zone = Polygon([(round(100 + x - x0 + dx, 6), round(y + dy, 6)) for x, y in points])
    ant.append(sum(g.intersection(zone).area for z, g in N if z == 'FB'.index(side)))
print(n, 'copper in the keepouts:', ant) if ant else None
print(
    n,
    'pads',
    len(P),
    'holes',
    len(H),
    'offset',
    round(dx, 3),
    round(dy, 3),
    '| missing',
    miss[:6],
    '| open',
    {k: len(v) for k, v in G.items() if len(v) > 1},
    '| shorts',
    short,
)
check_connections(miss, G, short, ant)
