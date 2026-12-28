# joins ground islands of the two pours with vias; writes route_<n>_<sd+100>.json again
import json, sys, itertools
from boards import B
from shapely.geometry import LineString, Point, box
from shapely.ops import unary_union
from shapely.prepared import prep

n, sd = sys.argv[1], sys.argv[2]
b = B[n]
f = f'route_{n}_{sd}.json'
d = json.load(open(f))
x0, y0, x1, y1 = b.box
C = b.pour + 0.02  # the gap of the pour, also round the bare holes
F = [[], []]
I = []
P = []


def put(l, net, g):
    (I.append((l, g)) if net == 'GND' else F[l].append(g.buffer(C)))


for q in b.parts:
    for p in q['pads']:
        t = p[5][0] == 't'
        g = Point(p[3], p[4]).buffer(p[5][2] / 2) if t else box(p[3] - p[5][1] / 2, p[4] - p[5][2] / 2, p[3] + p[5][1] / 2, p[4] + p[5][2] / 2)
        P.append(g.buffer(0.15 + b.via / 2))
        for l in (0, 1) if t else ((0,) if q['side'] == 'F' else (1,)):
            put(l, p[2], g)
        if t and p[2] == 'GND':
            I[-1] = I[-1] + ('j',)
            I[-2] = I[-2] + ('j',)
for net, sg in d['routes'].items():
    for a in sg:
        if a[0] == 's':
            put(int(a[1]), net, LineString([a[2:4], a[4:6]]).buffer(a[6] / 2))
        else:
            for l in (0, 1):
                put(l, net, Point(a[1], a[2]).buffer(b.via / 2))
            if net == 'GND':
                I[-1] = I[-1] + ('j',)
                I[-2] = I[-2] + ('j',)
for zn, zl, *zb in b.zones:
    put('FB'.index(zl), zn, box(*zb))
V = [Point(a[1], a[2]) for sg in d['routes'].values() for a in sg if a[0] == 'v']
P += [v.buffer(b.drill + 0.26) for v in V]  # drills of two vias stay apart
H = [Point(x, y).buffer(free + 0.3) for x, y, _, free in b.bores()]
isl = []
for l in (0, 1):
    g = box(x0 + 0.5, y0 + 0.5, x1 - 0.5, y1 - 0.5).difference(unary_union(F[l] + H + [box(*a[:4]) for a in b.keep if a[4:] in ((), ('FB'[l],))])).buffer(-0.02 - b.clr / 2 if b.clr > 0.2 else -0.13).buffer(0.02 + b.clr / 2 if b.clr > 0.2 else 0.13)
    isl += [(l, q) for q in (g.geoms if g.geom_type != 'Polygon' else [g]) if q.area > 0.3]
N = [(l, g) for l, g, *_ in I] + isl
par = list(range(len(N)))


def fd(x):
    while par[x] != x:
        x = par[x]
    return x


for i in range(len(I) - 1):
    if len(I[i]) == 3 and len(I[i + 1]) == 3 and I[i][1].equals(I[i + 1][1]):
        par[fd(i)] = fd(i + 1)
if b.inner:  # every hole of the ground meets the areas inside the board
    j_ = [i for i in range(len(I)) if len(I[i]) == 3]
    for i in j_[1:]:
        par[fd(i)] = fd(j_[0])
for i, j in itertools.combinations(range(len(N)), 2):  # two 0.2 mm tracks that meet end to end share 0.031 mm2
    if N[i][0] == N[j][0] and (N[i][1].intersection(N[j][1]).area > min(0.03, 0.25 * N[i][1].area, 0.25 * N[j][1].area)):
        par[fd(i)] = fd(j)
pads = unary_union(P)
new = []
while True:
    live = {fd(i) for i in range(len(I))}
    if len(live) == 1:
        break
    best = None
    for i in range(len(I), len(N)):
        for j in range(len(I), len(N)):
            if N[i][0] == 0 and N[j][0] == 1 and fd(i) != fd(j) and (fd(i) in live or fd(j) in live):
                z = N[i][1].intersection(N[j][1]).buffer(-0.02 - b.via / 2).difference(pads)
                if not z.is_empty:
                    q = z.representative_point()
                    best = (q.x, q.y, i, j) if best is None or z.area > best[4] else best[:4]
                    best = (*best[:4], max(z.area, 0))
    if not best:
        break
    x, y, i, j, _ = best
    new.append(['v', round(x, 2), round(y, 2)])
    par[fd(i)] = fd(j)
    pads = pads.union(Point(x, y).buffer(b.drill + 0.26))
ok = {fd(i) for i in range(len(I)) if any(I[i][1].covers(Point(p[3], p[4])) for q in b.parts for p in q['pads'] if p[2] == 'GND')}
new = [
    v for v in new if any(l == 0 and g.covers(Point(v[1], v[2])) and fd(len(I) + k) in ok for k, (l, g) in enumerate(isl))
]  # no via on an island without a pad
d['routes'].setdefault('GND', []).extend(new)
json.dump(d, open(f, 'w'))
live = {}
for i in range(len(I)):
    live.setdefault(fd(i), []).append([round(v, 1) for v in I[i][1].centroid.coords[0]])
print(n, 'ground vias added', len(new), 'separate ground groups', len(live), sorted(live.values(), key=len)[:-1][:4])
