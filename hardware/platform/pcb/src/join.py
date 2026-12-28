# join.py BOARD SEED+100 : pieces of ground that the pours and stitch.py leave apart get a track of their own, the shortest way to the rest, round everything that is there. Writes route_<n>_<sd+100>.json again
import contextlib, heapq, io, json, runpy, sys
import numpy as np
from shapely import contains_xy
from shapely.geometry import Point, box
from shapely.ops import unary_union

n, sd = sys.argv[1], sys.argv[2]
G, W, NEAR = 0.1, 0.2, 25  # step, width of the track, room searched round the piece

for turn in range(30):
    with contextlib.redirect_stdout(io.StringIO()):
        s = runpy.run_path('stitch.py')
    b, N, I, fd = s['b'], s['N'], s['I'], s['fd']
    groups = {}
    for i in range(len(I)):
        groups.setdefault(fd(i), []).append(i)
    if len(groups) == 1:
        break
    order = sorted(groups, key=lambda g: len(groups[g]))
    own = unary_union([N[i][1] for i in groups[order[0]]])
    x0, y0, x1, y1 = own.bounds
    X, Y = (np.arange(max(a, lo + 0.7), min(c, hi - 0.7), G).round(3) for a, c, lo, hi in ((x0 - NEAR, x1 + NEAR, b.box[0], b.box[2]), (y0 - NEAR, y1 + NEAR, b.box[1], b.box[3])))
    xx, yy = np.meshgrid(X, Y)
    window = box(X[0], Y[0], X[-1], Y[-1]).buffer(2)
    inside = lambda geoms: contains_xy(unary_union([g for g in geoms if g.intersects(window)]), xx, yy)
    member = {i: fd(i) for i in range(len(N))}
    piece = lambda l, test: inside([g.buffer(-0.12) for i, (z, g) in enumerate(N) if z == l and test(member[i])])
    src, goal = [piece(l, lambda g: g == order[0]) for l in (0, 1)], [piece(l, lambda g: g in groups and g != order[0]) for l in (0, 1)]
    # F holds everything foreign, grown by the gap of the pour (s['C'])
    grow = b.clr + 0.01 - s['C']
    keep = [[box(*a[:4]) for a in b.keep if a[4:] in ((), ('FB'[l],))] for l in (0, 1)]
    wall = [inside([g.buffer(grow + W / 2) for g in s['F'][l]] + s['H'] + [k.buffer(W / 2) for k in keep[l]]) for l in (0, 1)]
    hole = inside([g.buffer(grow + b.via / 2) for l in (0, 1) for g in s['F'][l]] + [h.buffer(b.via / 2) for h in s['H']] + s['P'] + [k.buffer(b.via / 2) for l in (0, 1) for k in keep[l]])
    cost, back, heap = {}, {}, []
    for l in (0, 1):
        for j, i in zip(*np.nonzero(src[l] & ~wall[l])):
            cost[l, j, i] = 0
            heap.append((0, l, int(j), int(i)))
    heapq.heapify(heap)
    end = None
    while heap:
        c, l, j, i = heapq.heappop(heap)
        if c > cost[l, j, i]:
            continue
        if goal[l][j, i]:
            end = (l, j, i)
            break
        step = [(l, j + v, i + u, 1.4142 if u and v else 1) for u in (-1, 0, 1) for v in (-1, 0, 1) if u or v]
        if not hole[j, i]:
            step.append((1 - l, j, i, 15))
        for z, v, u, k in step:
            if 0 <= v < len(Y) and 0 <= u < len(X) and not wall[z][v, u] and c + k < cost.get((z, v, u), 1e9):
                cost[z, v, u] = c + k
                back[z, v, u] = (l, j, i)
                heapq.heappush(heap, (c + k, z, v, u))
    if not end:
        print(n, 'no way for the ground at', [round(v, 1) for v in own.centroid.coords[0]])
        sys.exit(1)
    path = [end]
    while path[-1] in back:
        path.append(back[path[-1]])
    new, a = [], path[0]
    for p, q, r in zip(path, path[1:], path[2:] + [None]):
        if p[0] != q[0]:
            new.append(['v', float(X[p[2]]), float(Y[p[1]])])
            a = q
        elif r is None or r[0] != q[0] or (q[1] - p[1], q[2] - p[2]) != (r[1] - q[1], r[2] - q[2]):
            new.append(['s', p[0], float(X[a[2]]), float(Y[a[1]]), float(X[q[2]]), float(Y[q[1]]), W])
            a = q
    f = f'route_{n}_{sd}.json'
    d = json.load(open(f))
    d['routes']['GND'] += new
    json.dump(d, open(f, 'w'))
    print(n, 'ground at', [round(v, 1) for v in own.centroid.coords[0]], 'joined over', round(cost[end] * G, 1), 'mm,', sum(a[0] == 'v' for a in new), 'vias')
else:
    sys.exit(f'{n}: ground still in pieces')
