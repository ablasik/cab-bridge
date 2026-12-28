import numpy as np, math, json, os, sys, time
from numba import njit
from boards import B

G = 0.1
_b = B[sys.argv[1]] if len(sys.argv) > 1 else B['main']
CLR, WS, WP, VIA = _b.clr + 0.01, _b.ws, _b.wp, (_b.via, _b.drill)
POWER = {'+12V', '+5V_PICO', 'VBUS_IN', 'VBUS', 'VMAIN', 'SW12', 'BOOST12', 'SW5'} | _b.power
SHY = 8.0
VIAC, TIDY, BACK, LINE = (float(os.environ.get(k, v)) for k, v in (('VIAC', _b.viac), ('TIDY', _b.tidy), ('BACK', _b.back), ('LINE', 0.15)))  # prices in steps of 0.1 mm: a via, a step across the direction of the layer, a step on the back (below 0: on the front), a step beside the common lines


@njit(cache=True)
def dij(hard, soft, hist, hard2, soft2, src, tgt, NX, NY, P, viac, off, tidy, back, tx, ty, D, F, done, hk, hv, seen):
    # cheapest way from the cells src to a cell of tgt, as a list of cells. hard, soft: blocked cells and the price of foreign copper for this track width, hard2, soft2: the same for a via.
    # off: how far a cell lies beside the common lines of its layer. tidy: price of a step against the direction of the layer. back: price of a step on the back, or below 0 of a step on the front. tx, ty: the targets, to search towards them first.
    # D, F, done, hk, hv, seen are work arrays; only the cells a search touched are cleared after it
    N = NX * NY
    m = 0
    ns = 0
    few = len(tx) <= 6
    bx0, bx1, by0, by1 = tx.min(), tx.max(), ty.min(), ty.max()

    def far(X, Y):  # steps still needed at the least: to the nearest of a few targets, or to the box round many
        if not few:
            return max(0, bx0 - X, X - bx1) + max(0, by0 - Y, Y - by1)
        h = 1 << 30
        for j in range(len(tx)):
            h = min(h, abs(X - tx[j]) + abs(Y - ty[j]))
        return h

    for s in src:
        if D[s] > 0:
            seen[ns] = s
            ns += 1
        D[s] = 0
        r = s % N
        hk[m] = far(r % NX, r // NX)
        hv[m] = s
        i = m
        m += 1
        while i > 0:
            p = (i - 1) // 2
            if hk[p] <= hk[i]:
                break
            hk[i], hk[p] = hk[p], hk[i]
            hv[i], hv[p] = hv[p], hv[i]
            i = p
    end = -1
    while m > 0:
        u = hv[0]
        k = D[u]
        m -= 1
        hk0 = hk[m]
        hv0 = hv[m]
        i = 0
        while True:
            c = 2 * i + 1
            if c >= m:
                break
            if c + 1 < m and hk[c + 1] < hk[c]:
                c += 1
            if hk[c] >= hk0:
                break
            hk[i] = hk[c]
            hv[i] = hv[c]
            i = c
        hk[i] = hk0
        hv[i] = hv0
        if done[u]:
            continue
        done[u] = 1
        if tgt[u]:
            end = u
            break
        l = u // N
        r = u - l * N
        y = r // NX
        x = r - y * NX
        for a in range(9):
            if a < 8:
                dx = (1, -1, 0, 0, 1, 1, -1, -1)[a]
                dy = (0, 0, 1, -1, 1, -1, 1, -1)[a]
                X = x + dx
                Y = y + dy
                if X < 0 or Y < 0 or X >= NX or Y >= NY:
                    continue
                v = l * N + Y * NX + X
                if hard[v] > 0 and not tgt[v]:
                    continue
                along = a < 2 if l == 0 else a in (2, 3)  # front side: left and right, back side: up and down
                c = (1.0 if along else 1.0 + tidy if a < 4 else 1.4142 + 2.0 * tidy + 2.0) + (l * back if back > 0 else (l - 1) * back) + off[v] + P * (soft[v] + hist[v])
                f = F[u]
                if f >= 0 and f // N == l:
                    q = f - l * N
                    py = q // NX
                    px = q - py * NX
                    if x - px != dx or y - py != dy:
                        c += 10.0  # few corners
            else:
                X = x
                Y = y
                v = (1 - l) * N + r
                if hard2[r] > 0 or hard2[r + N] > 0 or (hard[v] > 0 and not tgt[v]):
                    continue
                c = viac + P * (soft2[r] + soft2[r + N] + hist[r] + hist[r + N])
            d = k + c
            if d < D[v]:
                if D[v] > 1e17:
                    seen[ns] = v
                    ns += 1
                D[v] = d
                F[v] = u
                d += far(X, Y)
                i = m
                m += 1
                if m >= len(hk):
                    end = -1
                    m = 0
                    break
                while i > 0:
                    p = (i - 1) // 2
                    if hk[p] <= d:
                        break
                    hk[i] = hk[p]
                    hv[i] = hv[p]
                    i = p
                hk[i] = d
                hv[i] = v
    n = 0
    u = end
    while u >= 0:
        n += 1
        u = F[u]
    path = np.empty(n, np.int64)
    u = end
    while u >= 0:
        n -= 1
        path[n] = u
        u = F[u]
    for i in range(ns):
        v = seen[i]
        D[v] = 1e18
        F[v] = -1
        done[v] = 0
    return path


class R:
    def __init__(s, b):
        s.b, s.viac = b, VIAC
        x0, y0, x1, y1 = b.box
        s.x0, s.y0 = x0, y0
        s.NX = int(round((x1 - x0) / G)) + 1
        s.NY = int(round((y1 - y0) / G)) + 1
        s.N = s.NX * s.NY
        s.gx = x0 + G * np.arange(s.NX)
        s.gy = y0 + G * np.arange(s.NY)
        s.pads = []
        for p in b.parts:
            for q in p['pads']:
                s.pads.append(
                    dict(net=q[2], x=q[3], y=q[4], k=q[5], l=(0, 1) if q[5][0] == 't' else ((0,) if p['side'] == 'F' else (1,)), name=p['ref'] + '.' + q[0])
                )
        k = round((WS + CLR + 0.09) / G)  # the common lines stand one track and one gap apart
        s.off = np.concatenate([np.repeat((np.arange(s.NY) % k > 0) * LINE, s.NX), np.tile((np.arange(s.NX) % k > 0) * LINE, s.NY)])
        for a in b.shy:
            c = np.flatnonzero(((s.gx[None, :] > a[0]) & (s.gx[None, :] < a[2]) & (s.gy[:, None] > a[1]) & (s.gy[:, None] < a[3])).ravel())
            s.off[c + (0 if b.name == 'knobs' else s.N)] += SHY  # the parts of knobs stand on the back, its ground is the front
        s.H = [WS / 2, WP / 2, VIA[0] / 2, 0.15]
        s.hard = [np.zeros(2 * s.N, np.int32) for _ in s.H]
        s.netpad = {}
        for i, h in enumerate(s.H):
            e = np.zeros((s.NY, s.NX), bool)
            m = 0.4 + h
            e |= (s.gx[None, :] < x0 + m) | (s.gx[None, :] > x1 - m) | (s.gy[:, None] < y0 + m) | (s.gy[:, None] > y1 - m)
            for hx, hy, _, free in b.bores():
                e |= (s.gx[None, :] - hx) ** 2 + (s.gy[:, None] - hy) ** 2 < (free + h) ** 2
            for a in b.keep:
                e_ = (s.gx[None, :] > a[0] - h) & (s.gx[None, :] < a[2] + h) & (s.gy[:, None] > a[1] - h) & (s.gy[:, None] < a[3] + h)
                if a[4:]:  # on one side only
                    s.hard[i][np.flatnonzero(e_.ravel()) + (0 if a[4] == 'F' else s.N)] += 1000
                else:
                    e |= e_
            f = np.flatnonzero(e.ravel())
            s.hard[i][f] += 1000
            s.hard[i][f + s.N] += 1000
            for p in s.pads:
                w = (p['k'][2], p['k'][2]) if p['k'][0] == 't' else p['k'][1:]
                c = s.cells(p['x'], p['y'], p['x'], p['y'], CLR + h, w if p['k'][0] == 's' else None, p['k'][2] / 2 if p['k'][0] == 't' else 0)
                for l in p['l']:
                    s.hard[i][c + l * s.N] += 1
                    s.netpad.setdefault((p['net'], i), []).append(c + l * s.N)
            for zn, zl, zx0, zy0, zx1, zy1 in b.zones:  # copper areas of a power net count as one big pad of that net
                c = s.cells((zx0 + zx1) / 2, (zy0 + zy1) / 2, (zx0 + zx1) / 2, (zy0 + zy1) / 2, CLR + h, (zx1 - zx0, zy1 - zy0)) + 'FB'.index(zl) * s.N
                s.hard[i][c] += 1
                s.netpad.setdefault((zn, i), []).append(c)
            for vn, vx, vy in b.vias:
                c = s.cells(vx, vy, vx, vy, CLR + h, None, VIA[0] / 2)
                for l in (0, 1):
                    s.hard[i][c + l * s.N] += 1
                    s.netpad.setdefault((vn, i), []).append(c + l * s.N)
            for wn, wl, a, z, ww in s.wired():
                c = s.cells(*a, *z, CLR + h, None, ww / 2) + wl * s.N
                s.hard[i][c] += 1
                s.netpad.setdefault((wn, i), []).append(c)
        for p in s.pads:  # no via in or against any pad, also of its own net: solder would run into it
            c = s.cells(p['x'], p['y'], p['x'], p['y'], 0.15 + VIA[0] / 2, p['k'][1:] if p['k'][0] == 's' else None, p['k'][2] / 2 if p['k'][0] == 't' else 0)
            for l in p['l']:
                s.hard[2][c + l * s.N] += 1
        for _, t, x, y, k in b.names:  # no via under a printed name
            c = s.cells(x, y, x, y, VIA[0] / 2 + 0.2, (len(t) * 0.95 * k, 1.3))
            s.hard[2][c] += 1
            s.hard[2][c + s.N] += 1
        s.soft = [np.zeros(2 * s.N, np.float64) for _ in s.H]
        s.hist = np.zeros(2 * s.N)
        s.tgt = np.zeros(2 * s.N, np.uint8)
        s.work = (np.full(2 * s.N, 1e18), np.full(2 * s.N, -1, np.int64), np.zeros(2 * s.N, np.uint8), np.empty(6 * s.N), np.empty(6 * s.N, np.int64), np.empty(2 * s.N, np.int64))
        s.routes = {}
        s.idx = {}
        s.nets = {}
        for p in s.pads:
            if p['net']:
                s.nets.setdefault(p['net'], []).append(p)
        s.nets = {k: v for k, v in s.nets.items() if len(v) > 1}

    def wired(s, net=None):  # the tracks drawn by hand, piece by piece: net, layer, start, end, width. Ground ones are laid by fan()
        return [(n, 'FB'.index(l), a, z, w) for n, l, pts, w in s.b.wires if n != 'GND' and net in (None, n) for a, z in zip(pts, pts[1:])]

    def groups(s, net, ps):  # what already hangs together in a net: every pad alone, or joined by copper areas, hand-drawn tracks and fixed vias. Each group: its cells, and whether a wide track may end there
        E = [((p['x'], p['y']) * 2, set(p['l']), not (p['k'][0] == 's' and min(p['k'][1:3]) < 0.45)) for p in ps]
        E += [((*a, *z), {l}, True) for _, l, a, z, _ in s.wired(net)] + [((x, y, x, y), {0, 1}, True) for n, x, y in s.b.vias if n == net]
        Z = [('FB'.index(l), *q) for n, l, *q in s.b.zones if n == net]
        par = list(range(len(E) + len(Z)))

        def fd(i):
            while par[i] != i:
                i = par[i]
            return i

        for i, a in enumerate(E):
            for j in range(i + 1, len(E)):
                if a[1] & E[j][1] and (i >= len(ps) or j >= len(ps)) and segd(a[0], E[j][0]) < 0.05:
                    par[fd(i)] = fd(j)
            for j, (l, x0, y0, x1, y1) in enumerate(Z):
                if l in a[1] and any(x0 < x < x1 and y0 < y < y1 for x, y in (a[0][:2], a[0][2:])):
                    par[fd(i)] = fd(len(E) + j)
        for i, a in enumerate(Z):
            for j, c in enumerate(Z[:i]):
                if a[0] == c[0] and a[1] < c[3] and c[1] < a[3] and a[2] < c[4] and c[2] < a[4]:
                    par[fd(len(E) + i)] = fd(len(E) + j)
        out = {}
        for i, (q, L, wide) in enumerate(E):
            n = max(1, round(math.dist(q[:2], q[2:]) / G))
            pts = [(q[0] + (q[2] - q[0]) * k / n, q[1] + (q[3] - q[1]) * k / n) for k in range(n + 1)]
            on = [s.cell(x, y) for x, y in pts if i < len(ps) or abs(x - s.x0 - round((x - s.x0) / G) * G) + abs(y - s.y0 - round((y - s.y0) / G) * G) < 1e-6]  # another track joins a hand-drawn one only in a grid point
            g = out.setdefault(fd(i), [[], False])
            g[0] += [c + l * s.N for c in on for l in L]
            g[1] |= wide
        for i, (l, x0, y0, x1, y1) in enumerate(Z):  # a track may end anywhere in a copper area, 0.3 mm inside its edge
            J, I = np.nonzero((s.gx[None, :] > x0 + 0.3) & (s.gx[None, :] < x1 - 0.3) & (s.gy[:, None] > y0 + 0.3) & (s.gy[:, None] < y1 - 0.3))
            g = out.setdefault(fd(len(E) + i), [[], False])
            g[0] += [int(c) for c in J * s.NX + I + l * s.N]
            g[1] = True
        return [out[fd(0)]] + [g for k, g in out.items() if k != fd(0)]

    def cells(s, ax, ay, bx, by, inf, rect=None, r=0):  # grid cells closer than inf to the shape
        m = inf + max((max(rect) / 2 if rect else r), 0) + G
        i0 = max(0, int((min(ax, bx) - m - s.x0) / G))
        i1 = min(s.NX, int((max(ax, bx) + m - s.x0) / G) + 2)
        j0 = max(0, int((min(ay, by) - m - s.y0) / G))
        j1 = min(s.NY, int((max(ay, by) + m - s.y0) / G) + 2)
        X, Y = np.meshgrid(s.gx[i0:i1], s.gy[j0:j1])
        if rect:
            d = np.hypot(np.maximum(abs(X - ax) - rect[0] / 2, 0), np.maximum(abs(Y - ay) - rect[1] / 2, 0))
        else:
            L = (bx - ax) ** 2 + (by - ay) ** 2
            t = np.clip(((X - ax) * (bx - ax) + (Y - ay) * (by - ay)) / L, 0, 1) if L else 0 * X
            d = np.hypot(X - ax - t * (bx - ax), Y - ay - t * (by - ay)) - r
        J, I = np.nonzero(d < inf - 1e-6)
        return (J + j0) * s.NX + I + i0

    def add(s, net, sg):
        o = s.idx.setdefault(net, [[] for _ in s.H])
        for i, h in enumerate(s.H):
            for a in sg:
                if a[0] == 's':
                    c = s.cells(*a[2:6], CLR + h, None, a[6] / 2) + a[1] * s.N
                    o[i].append(c)
                else:
                    c = s.cells(a[1], a[2], a[1], a[2], CLR + h, None, VIA[0] / 2)
                    o[i] += [c, c + s.N]

    def commit(s, net, sign):
        for i in range(len(s.H)):
            if s.idx.get(net) and s.idx[net][i]:
                s.soft[i][np.unique(np.concatenate(s.idx[net][i]))] += sign

    def cell(s, x, y):
        return int(round((y - s.y0) / G)) * s.NX + int(round((x - s.x0) / G))

    def lift(s, net, sign):  # sign -1: the net's own pads and fixed copper no longer block it, and the boxes it must keep out of do. sign 1 puts all back
        for i in range(3):
            c = s.netpad.get((net, i))
            if c:
                np.add.at(s.hard[i], np.concatenate(c), sign)
        for a in s.b.away.get(net, []):
            c = np.flatnonzero(((s.gx[None, :] > a[0]) & (s.gx[None, :] < a[2]) & (s.gy[:, None] > a[1]) & (s.gy[:, None] < a[3])).ravel())
            for i in range(3):
                s.hard[i][c] -= sign
                s.hard[i][c + s.N] -= sign
        for a in s.b.quiet:  # the ground side stays whole there: no track on the back
            c = np.flatnonzero(((s.gx[None, :] > a[0]) & (s.gx[None, :] < a[2]) & (s.gy[:, None] > a[1]) & (s.gy[:, None] < a[3])).ravel())
            for i in range(2):
                s.hard[i][c + s.N] -= sign

    def route(s, net, P):
        s.lift(net, -1)
        try:
            return s.route1(net, P)
        finally:
            s.lift(net, 1)

    def route1(s, net, P):
        ci = 1 if net in POWER else 0
        gr = s.groups(net, sorted(s.nets[net], key=lambda q: q['k'][0] == 's' and min(q['k'][1:3]) < 0.45) if ci else s.nets[net])
        left = list(range(1, len(gr)))
        tree = list(gr[0][0])
        sg = [('s', l, *a, *z, w) for _, l, a, z, w in s.wired(net)]
        while left:
            own_t = {c: j for j in left for c in gr[j][0]}
            for i in [ci, 0] if ci else [0]:  # wide tracks go to wide pads first, a fine leg gets a thin track
                if i:
                    wide = [j for j in left if gr[j][1]]
                    if not wide:
                        continue
                    own_t = {c: j for j in wide for c in gr[j][0]}
                tc = np.array(list(own_t), np.int64)
                s.tgt[tc] = 1
                path = dij(s.hard[i], s.soft[i], s.hist, s.hard[2], s.soft[2], np.array(tree, np.int64), s.tgt, s.NX, s.NY, P, s.viac, s.off, TIDY, BACK, tc % s.N % s.NX, tc % s.N // s.NX, *s.work)
                s.tgt[tc] = 0
                if len(path):
                    break
            if not len(path):
                return None, net
            u = int(path[-1])
            ww = 2 * s.H[i]
            path = [int(c) for c in path]
            tree += path + gr[own_t[u]][0]
            left.remove(own_t[u])
            q = [(c // s.N, s.x0 + G * (c % s.N % s.NX), s.y0 + G * (c % s.N // s.NX)) for c in path]
            a = 0
            for k in range(1, len(q)):
                if q[k][0] != q[k - 1][0]:
                    if a < k - 1:
                        sg.append(('s', q[a][0], *q[a][1:], *q[k - 1][1:], ww))
                    sg.append(('v', *q[k][1:]))
                    a = k
                elif k - a > 1 and abs((q[k][1] - q[k - 1][1]) - (q[a + 1][1] - q[a][1])) + abs((q[k][2] - q[k - 1][2]) - (q[a + 1][2] - q[a][2])) > 1e-6:
                    sg.append(('s', q[a][0], *q[a][1:], *q[k - 1][1:], ww))
                    a = k - 1
            if a < len(q) - 1:
                sg.append(('s', q[a][0], *q[a][1:], *q[-1][1:], ww))
        return sg, None

    def apart(s, x, y):  # drills of two vias stay 0.25 mm apart, also on one net; the same via may be used again
        c = s.cells(x, y, x, y, VIA[1] + 0.25)
        c = c[c != s.cell(x, y)]
        s.hard[2][c] += 1
        s.hard[2][c + s.N] += 1

    def fan(s):  # every SMD ground pad gets its own short track and via first, fixed for all other nets
        s.fans = []
        hand = [('s', 'FB'.index(l), *a, *z, w) for n, l, pts, w in s.b.wires if n == 'GND' for a, z in zip(pts, pts[1:])]
        for sg in [[('s', 0, *q[:4], q[4] if len(q) > 4 else WS)] for q in s.b.ties] + [[q] for q in hand]:  # ground pins next to a pad under the chip go straight to it, as do the ground tracks drawn by hand
            s.idx.pop('_f', None)
            s.add('_f', sg)
            s.fans += sg
            for i in range(len(s.H)):
                e = np.unique(np.concatenate(s.idx['_f'][i]))
                s.hard[i][e] += 1
                s.netpad.setdefault(('GND', i), []).append(e)
        for p in s.nets.get('GND', []):
            if p['name'] in s.b.tied:
                p['done'] = 1
        for p in [p for p in s.nets.get('GND', []) if p['k'][0] == 's' and p['name'] not in s.b.tied]:
            l = p['l'][0]
            s.lift('GND', -1)
            hv = (s.hard[2][: s.N] > 0) | (s.hard[2][s.N :] > 0)
            h0 = s.hard[0] > 0
            s.lift('GND', 1)
            best = None
            # a small pad shares the hole of a ground leg or via close by, joined by one straight track or one with a corner: fewer holes
            G_ = [(q['x'], q['y'], 5.0) for q in s.nets['GND'] if q['k'][0] == 't'] + [(*v[1:], 2.6) for v in s.fans if v[0] == 'v'] + [(x, y, 2.6) for n, x, y in s.b.vias if n == 'GND']
            for d, gx, gy in sorted((math.dist((p['x'], p['y']), g[:2]), *g[:2]) for g in G_ if math.dist((p['x'], p['y']), g[:2]) < g[2]) if p['k'][1] * p['k'][2] < 2 and not s.b.inner else []:  # with ground inside the board the own hole is the shortest way
                for mid in ((gx, p['y']), (p['x'], gy)):
                    legs = [(a, z) for a, z in (((p['x'], p['y']), mid), (mid, (gx, gy))) if math.dist(a, z) > 0.01]
                    if not any(h0[s.cells(*a, *z, 0.06) + l * s.N].any() for a, z in legs):
                        best = [('s', l, *a, *z, WS) for a, z in legs]
                        break
                if best:
                    break
            if best:
                s.idx.pop('_f', None)
                s.add('_f', best)
                s.fans += best
                p['done'] = 1
                for i in range(len(s.H)):
                    e = np.unique(np.concatenate(s.idx['_f'][i]))
                    s.hard[i][e] += 1
                    s.netpad.setdefault(('GND', i), []).append(e)
                continue
            c = s.cells(p['x'], p['y'], p['x'], p['y'], 3.5)
            c = c[~hv[c]]
            X, Y = s.gx[c % s.NX], s.gy[c // s.NX]
            skew = np.minimum(abs(X - p['x']), abs(Y - p['y'])) > 0.01  # straight out of the pad before askew
            for d, x, y in sorted(zip(np.hypot(X - p['x'], Y - p['y']) + 1.5 * skew, X, Y)):
                t = s.cells(p['x'], p['y'], x, y, 0.06)
                if not h0[t + l * s.N].any():
                    best = (x, y)
                    break
            if not best:
                print('no ground via for', p['name'])
                continue
            s.apart(*best)
            sg = [('s', l, p['x'], p['y'], *best, WS), ('v', *best)]
            s.idx.pop('_f', None)
            s.add('_f', sg)
            s.fans += sg
            p['done'] = 1
            for i in range(len(s.H)):
                e = np.unique(np.concatenate(s.idx['_f'][i]))
                s.hard[i][e] += 1
                s.netpad.setdefault(('GND', i), []).append(e)
        P = {p['name']: p for p in s.pads}
        full = s.nets.get('GND')
        for b_ in [x.split('-') for x in os.environ.get('BRIDGE', '').split(',') if x]:  # ground tracks laid before all signals, REF.PAD-REF.PAD
            s.nets['GND'] = [P[b_[0]], P[b_[1]]]
            r_, _ = s.route('GND', 5.0)
            if not r_:
                print('no way for bridge', b_)
                continue
            s.idx.pop('_f', None)
            s.add('_f', r_)
            s.fans += r_
            for i in range(len(s.H)):
                e = np.unique(np.concatenate(s.idx['_f'][i]))
                s.hard[i][e] += 1
                s.netpad.setdefault(('GND', i), []).append(e)
        if full:
            s.nets['GND'] = full
        s.idx.pop('_f', None)
        s.fans += [('v', x, y) for n, x, y in s.b.vias if n == 'GND']
        [s.apart(x, y) for _, x, y in s.b.vias]

    def kept(s, order):  # KEEP=1: the saved tracks of every net that still meets all its pads and no foreign one, so a small change leaves the rest of the board as it was
        if not os.environ.get('KEEP'):
            return []
        old = json.load(open(f'route_{s.b.name}.json'))['routes']
        for n in order:
            ends = [e for a in old.get(n, []) for e in ((a[2:4], a[4:6]) if a[0] == 's' else (a[1:3],))]
            if not all(any(math.dist((p['x'], p['y']), e) < 0.02 for e in ends) for p in s.nets[n]):
                continue
            free = lambda i, c: not (s.hard[i][c] > 0).any()
            s.lift(n, -1)
            if all(
                free(int(a[6] >= WP), s.cells(*a[2:6], 0.06) + int(a[1]) * s.N) if a[0] == 's' else free(2, s.cell(*a[1:3]) + np.array([0, s.N])) for a in old[n]
            ):
                s.routes[n] = [(a[0], int(a[1]), *a[2:]) if a[0] == 's' else tuple(a) for a in old[n]]
                s.add(n, s.routes[n])
            s.lift(n, 1)
        print('kept', len(s.routes), 'of', len(order), 'new:', [n for n in order if n not in s.routes])
        return list(s.routes)

    def run(s, limit=55, seed=0):
        import random

        rnd = random.Random(seed)
        t = time.time()
        gnd = s.nets.get('GND')
        order = sorted(
            [n for n in s.nets if n != 'GND'],
            key=lambda n: (
                n == '+3V3',
                (1 + seed * 0.25 * rnd.random()) * max(math.hypot(a['x'] - b['x'], a['y'] - b['y']) for a in s.nets[n] for b in s.nets[n]),
            ),
        )
        s.fan()
        kept = s.kept(order)
        for n in kept:
            s.commit(n, 1)
        q = [n for n in order if n not in s.routes]
        it = 0
        P = 3.0
        cnt = {}
        while q and time.time() - t < limit:
            n = q.pop(0)
            it += 1
            cnt[n] = cnt.get(n, 0) + 1
            sg, bad = s.route(n, min(4.0 * 1.03**it, 120) if cnt[n] > 1 else 6.0)
            if sg is None:
                print(s.b.name, 'NO WAY', n, bad)
                return False
            s.routes[n] = sg
            s.idx.pop(n, None)
            s.add(n, sg)
            s.commit(n, 1)
            hit = []
            for o in list(s.routes):
                if o != n and s.conflict(n, o):
                    hit.append(o)
            for o in hit:
                for i in (0,):
                    s.hist[np.intersect1d(np.unique(np.concatenate(s.idx[o][i])), np.unique(np.concatenate(s.idx[n][i])))] += 0.4
                s.commit(o, -1)
                del s.routes[o]
                s.idx.pop(o)
                q.append(o)
        if not q:  # clean-up: every net once more, all others fixed, without the history
            s.hist[:] = 0
            s.viac = VIAC * 4  # now that every net has its way, a detour is cheaper than a hole
            again = os.environ.get('AGAIN')  # AGAIN=1 with KEEP=1: the kept nets are laid anew as well, one by one, as long as that saves vias or length
            for _ in range(12 if again else 3):
                for n in sorted((n for n in s.routes if again or n not in kept), key=lambda n: -sum(x[0] == 'v' for x in s.routes[n])):
                    if time.time() - t > limit + 12:
                        break
                    old = s.routes[n]
                    s.commit(n, -1)
                    s.idx.pop(n)
                    sg, _b = s.route(n, 2000.0)
                    L = lambda r: sum(s.viac if x[0] == 'v' else 4 + abs(x[4] - x[2]) / G * (1 + TIDY * x[1]) + abs(x[5] - x[3]) / G * (1 + TIDY * (1 - x[1])) + (4 * min(abs(x[4] - x[2]), abs(x[5] - x[3])) / G) for x in r)
                    s.routes[n] = sg if sg and L(sg) < L(old) and not any(s.conflict2(sg, s.routes[o]) for o in s.routes if o != n) else old
                    s.add(n, s.routes[n])
                    s.commit(n, 1)
        if not q and gnd:  # ground last: pads joined one by one where a way exists, the pours do the rest
            miss = []
            sg = list(s.fans)
            for p in [p for p in gnd if p['k'][0] == 's' and not p.get('done')]:  # only pads without a via of their own; the pours join all others, stitch.py and the rule check prove it
                for near in sorted((g for g in gnd if g is not p and (g['k'][0] != 's' or g.get('done'))), key=lambda g: math.hypot(g['x'] - p['x'], g['y'] - p['y']))[:6]:  # only to a pad that has a hole or a via: two pads without one would only hold each other
                    s.nets['GND'] = [p, near]
                    r_, _b = s.route('GND', 5000.0)
                    if r_ and not any(s.conflict2(r_, s.routes[o]) for o in s.routes if o != 'GND'):
                        sg += r_
                        p['done'] = True
                        [s.apart(*v[1:]) for v in r_ if v[0] == 'v']
                        break
                else:
                    miss += [p['name']]
            s.nets['GND'] = gnd
            s.routes['GND'] = sg
            s.corners()
            print('ground only by pour:', miss)
        print(
            s.b.name, 'nets', len(s.nets), 'left', q, 'steps', it, round(time.time() - t, 1), 's vias', sum(a[0] == 'v' for r in s.routes.values() for a in r)
        )
        return not q

    def corners(s, cut=0.8):  # square corners get a 45 degree cut where the copper around leaves room
        for net, sg in s.routes.items():
            if net == 'GND':
                continue
            s.lift(net, -1)
            ends = {}
            key = lambda l, x, y: (int(l), round(x, 2), round(y, 2))
            for i, a in enumerate(sg):
                for k in [key(a[1], *a[2:4]), key(a[1], *a[4:6])] if a[0] == 's' else [key(0, *a[1:]), key(1, *a[1:])]:
                    ends.setdefault(k, []).append(i)
            pads = {key(l, round((p['x'] - s.x0) / G) * G + s.x0, round((p['y'] - s.y0) / G) * G + s.y0) for p in s.nets[net] for l in p['l']}
            for k, it in ends.items():
                if len(it) != 2 or k in pads or any(sg[i][0] == 'v' for i in it):
                    continue
                a, b = (sg[i] for i in it)
                if a[6] != b[6]:
                    continue
                turn_ = lambda q: q[2:4] if key(q[1], *q[4:6]) == k else q[4:6]  # the far end
                c = a[4:6] if turn_(a) == a[2:4] else a[2:4]
                (ax, ay), (bx, by) = ((q[0] - c[0], q[1] - c[1]) for q in (turn_(a), turn_(b)))
                la, lb = math.hypot(ax, ay), math.hypot(bx, by)
                if min(la, lb) < 0.25 or abs(ax * bx + ay * by) > 1e-6 or min(abs(ax), abs(ay)) > 1e-6:
                    continue
                for d in (cut, cut / 2, cut / 4):
                    d = round(d / G) * G
                    if d > min(la, lb) / 2 + 1e-9:
                        continue
                    p, q = (c[0] + ax / la * d, c[1] + ay / la * d), (c[0] + bx / lb * d, c[1] + by / lb * d)
                    new = ('s', a[1], *p, *q, a[6])
                    i = int(a[6] >= WP)
                    if any(segd((*e, *e), (*c, *z)) < 0.05 for j, o in enumerate(sg) if j not in it for e in ([o[2:4], o[4:6]] if o[0] == 's' else [o[1:3]]) for z in (p, q)):
                        continue  # a branch or a via of the net hangs on the piece that the cut would take away
                    if (s.hard[i][s.cells(*p, *q, 0.06) + int(a[1]) * s.N] > 0).any() or any(s.conflict2([new], s.routes[o]) for o in s.routes if o != net):
                        continue
                    sg[it[0]] = ('s', a[1], *turn_(a), *p, a[6])
                    sg[it[1]] = ('s', a[1], *q, *turn_(b), b[6])
                    sg.append(new)
                    break
            s.lift(net, 1)

    def conflict(s, a, b):
        return s.conflict2(s.routes[a], s.routes[b])

    def conflict2(s, A, Bq):
        for p in A:
            for q in Bq:
                if p[0] == 's' and q[0] == 's' and p[1] != q[1]:
                    continue
                pa = p[2:6] if p[0] == 's' else (p[1], p[2], p[1], p[2])
                qa = q[2:6] if q[0] == 's' else (q[1], q[2], q[1], q[2])
                d = (p[6] if p[0] == 's' else VIA[0]) / 2 + (q[6] if q[0] == 's' else VIA[0]) / 2 + CLR - 0.0105  # hand-drawn tracks may lie exactly at the gap
                if (
                    max(pa[0], pa[2]) + d < min(qa[0], qa[2])
                    or max(qa[0], qa[2]) + d < min(pa[0], pa[2])
                    or max(pa[1], pa[3]) + d < min(qa[1], qa[3])
                    or max(qa[1], qa[3]) + d < min(pa[1], pa[3])
                ):
                    continue
                if segd(pa, qa) < d:
                    return True
        return False


def segd(a, b):
    def pd(px, py, s):
        L = (s[2] - s[0]) ** 2 + (s[3] - s[1]) ** 2
        t = max(0, min(1, ((px - s[0]) * (s[2] - s[0]) + (py - s[1]) * (s[3] - s[1])) / L)) if L else 0
        return math.hypot(px - s[0] - t * (s[2] - s[0]), py - s[1] - t * (s[3] - s[1]))

    o = lambda p, q, r: (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    A, Z, C, D = a[:2], a[2:], b[:2], b[2:]
    if o(A, Z, C) * o(A, Z, D) < 0 and o(C, D, A) * o(C, D, Z) < 0:
        return 0
    return min(pd(*A, b), pd(*Z, b), pd(*C, a), pd(*D, a))


if __name__ == '__main__':
    n = sys.argv[1]
    r = R(B[n])
    sd = int(sys.argv[3]) if len(sys.argv) > 3 else 0
    ok = r.run(float(sys.argv[2]) if len(sys.argv) > 2 else 55, sd)
    for vn, vx, vy in r.b.vias:
        if vn != 'GND' and vn in r.routes:
            r.routes[vn].append(('v', vx, vy))
    json.dump({'ok': ok, 'routes': r.routes}, open(f'route_{n}_{sd}.json', 'w'), default=float)
