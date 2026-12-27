# independent check of tracks: clearance to foreign pads/tracks/vias, and that every net is one piece (GND may rely on the pour)
import json, math, sys
from boards import B
from shapely.geometry import LineString, Point, box
from shapely.strtree import STRtree

n, sd = sys.argv[1], sys.argv[2]
b = B[n]
R = json.load(open(f'route_{n}_{sd}.json'))['routes']
I = []
for q in b.parts:
    for p in q['pads']:
        g = Point(p[3], p[4]).buffer(p[5][2] / 2) if p[5][0] == 't' else box(p[3] - p[5][1] / 2, p[4] - p[5][2] / 2, p[3] + p[5][1] / 2, p[4] + p[5][2] / 2)
        for l in (0, 1) if p[5][0] == 't' else ((0,) if q['side'] == 'F' else (1,)):
            I.append((l, p[2], g, q['ref'] + '.' + p[0]))
for net, sg in R.items():
    for a in sg:
        if a[0] == 's':
            I.append((int(a[1]), net, LineString([a[2:4], a[4:6]]).buffer(a[6] / 2), f'track {net} {[round(v, 2) for v in a[2:6]]}'))
        else:
            for l in (0, 1):
                I.append((l, net, Point(a[1], a[2]).buffer(b.via / 2), f'via {net} {round(a[1], 2)},{round(a[2], 2)}'))
T = STRtree([i[2] for i in I])
bad = []
par = list(range(len(I)))


def find(x):
    while par[x] != x:
        par[x] = par[par[x]]
        x = par[x]
    return x


names = {}
for i, a in enumerate(I):
    k = (a[3], a[1])
    if a[3].startswith('via') or k in names:
        names.setdefault(k, i)
        par[find(i)] = find(names[k])
    else:
        names[k] = i
    for j in T.query(a[2].buffer(b.clr + 0.1)):
        c = I[j]
        if j <= i or c[0] != a[0]:
            continue
        d = a[2].distance(c[2])
        if c[1] == a[1] and a[1]:
            if d <= 0:
                par[find(i)] = find(j)
        elif d < max(b.clr - 0.005, b.limit - 0.0005):
            bad.append((round(d, 3), a[3], c[3]))
V = [a for sg in R.values() for a in sg if a[0] == 'v']
bad += [
    (round(math.dist(a[1:], c[1:]), 2), f'via {a[1:]}', f'via {c[1:]} drills too close')
    for i, a in enumerate(V)
    for c in V[i + 1 :]
    if 0.01 < math.dist(a[1:], c[1:]) < b.drill + 0.2
]
print(n, 'clearance faults', len(bad))
[print('  ', x) for x in sorted(bad)[:12]]
from collections import defaultdict

S = defaultdict(set)
for i, a in enumerate(I):
    if a[1] and '.' in a[3].split(' ')[0]:
        S[a[1]].add(find(i))
print('  nets in pieces:', {k: len(v) for k, v in S.items() if len(v) > 1})
