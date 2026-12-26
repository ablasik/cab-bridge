# router output -> exact ends: a stub from the grid point to the pad centre, tracks split at branches
import json, math, sys
from boards import B, LIMIT

n, sd = sys.argv[1], sys.argv[2]
b = B[n]
f = f'route_{n}_{sd}.json'
d = json.load(open(f))
k = lambda x, y: (round(x, 3), round(y, 3))
st = 0
for net, sg in d['routes'].items():
    for q in b.parts:  # a via closer than LIMIT to a through pad of its own net moves away until the gap can be made
        for p in q['pads']:
            for v in [a for a in sg if a[0] == 'v' and p[2] == net and p[5][0] == 't']:
                at, L, need = v[1:3], math.dist(v[1:3], p[3:5]), b.via / 2 + p[5][2] / 2
                if 0 < L - need < LIMIT:
                    to = [round(p[i + 3] + (at[i] - p[i + 3]) * (need + LIMIT + 0.015) / L, 3) for i in (0, 1)]
                    for a in sg:
                        for i in (1,) if a[0] == 'v' else (2, 4):
                            if a[i : i + 2] == at:
                                a[i : i + 2] = to
    S = {(int(a[1]), *sorted((k(a[2], a[3]), k(a[4], a[5])))): a[6] for a in sg if a[0] == 's' and k(a[2], a[3]) != k(a[4], a[5])}
    V = [k(a[1], a[2]) for a in sg if a[0] == 'v']
    for q in b.parts:
        for p in q['pads']:
            if p[2] != net:
                continue
            c = k(p[3], p[4])
            L = (0, 1) if p[5][0] == 't' else ((0,) if q['side'] == 'F' else (1,))
            for l in L:
                for e in {e for (m, *es) in S for e in es if m == l} | set(V):
                    if e != c and math.dist(e, c) < 0.12:
                        S[(l, *sorted((e, c)))] = b.ws if n != 'power' else 0.25
                        st += 1
    N = {e for (_, *es) in S for e in es} | set(V)
    out = []
    done = set()
    for (l, a, c), w in S.items():
        L = math.dist(a, c)
        on = (
            [a]
            + sorted(
                [
                    e
                    for e in N
                    if e not in (a, c)
                    and abs((c[0] - a[0]) * (e[1] - a[1]) - (c[1] - a[1]) * (e[0] - a[0])) / L < 0.002
                    and 0 < ((e[0] - a[0]) * (c[0] - a[0]) + (e[1] - a[1]) * (c[1] - a[1])) / L**2 < 1
                ],
                key=lambda e: math.dist(a, e),
            )
            + [c]
        )
        for u, v in zip(on, on[1:]):
            if (l, *sorted((u, v))) not in done:
                done.add((l, *sorted((u, v))))
                out.append(['s', l, *u, *v, w])
    d['routes'][net] = out + [['v', *v] for v in dict.fromkeys(V)]
json.dump(d, open(f'route_{n}_{int(sd) + 100}.json', 'w'))
print(n, 'stubs', st)
