import math
from boards import B, body

for b in B.values():
    P = [(q['ref'], p[0], p[3], p[4], p[5]) for q in b.parts for p in q['pads']]
    o = []
    for i, a in enumerate(P):
        for c in P[i + 1 :]:
            if a[0] == c[0]:
                continue
            d = math.hypot(a[2] - c[2], a[3] - c[3])
            r = lambda k: k[2] / 2 if k[0] == 't' else min(k[1:]) / 2
            if a[4][0] == 't' and c[4][0] == 't' and (d < 3 or d - r(a[4]) - r(c[4]) < 0.8):
                o.append((round(d, 2), round(d - r(a[4]) - r(c[4]), 2), f'{a[0]}.{a[1]}', f'{c[0]}.{c[1]}'))
    print(b.name, 'through-hole joints of different parts closer than 3 mm or with under 0.8 mm between pads:', sorted(o)[:12])
    # nothing under or inside another part. The Pico stands on sockets, 8 mm of air under it; buttons and encoders hang above the board only where their legs are
    f = []
    for q in b.parts:
        k = body(q)
        if not k or q['fp'] in ('PICO_SOCKET', 'ONPOW_GQ16F'):
            continue
        for c in b.parts:
            if c is q:
                continue
            for p in c['pads']:
                th = p[5][0] == 't'
                w, h = (p[5][2] / 2,) * 2 if th else (p[5][1] / 2, p[5][2] / 2)
                if (th or c['side'] == q['side']) and p[3] + w > k[0] + 0.01 and p[3] - w < k[2] - 0.01 and p[4] + h > k[1] + 0.01 and p[4] - h < k[3] - 0.01:
                    f.append(f"{c['ref']}.{p[0]} under {q['ref']}")
            j = body(c)
            if (
                j
                and c['fp'] not in ('PICO_SOCKET', 'ONPOW_GQ16F')
                and c['side'] == q['side']
                and q['ref'] < c['ref']
                and j[2] > k[0]
                and j[0] < k[2]
                and j[3] > k[1]
                and j[1] < k[3]
            ):
                f.append(f"{q['ref']} and {c['ref']} overlap")
        for x, y, d in b.holes:
            if math.hypot(max(k[0] - x, 0, x - k[2]), max(k[1] - y, 0, y - k[3])) < 1.95:
                f.append(f"{q['ref']} against the screw at {x},{y}")
    print(b.name, 'parts under or in other parts:', f)
    # rows and columns: small parts that miss the line of a neighbour by a little look crooked
    S = [(q['ref'], q['x'], q['y']) for q in b.parts if q['fp'] in ('R_0805', 'C_0805')]
    k = [f'{u[0]} and {v[0]} by {abs(u[i] - v[i]):.2f}' for j, u in enumerate(S) for v in S[j + 1 :] for i in (1, 2) if 0.02 < abs(u[i] - v[i]) < 0.6 and abs(u[3 - i] - v[3 - i]) < 9]
    print(b.name, 'nearly in line:', k)
    # parts closer than 1 mm, bodies and pads together: only where the legs of a chip force it. Nothing counts that stands under the Pico
    box = {}
    for q in b.parts:
        o = [(p[3], p[4], *(p[5][1:3] if p[5][0] == 's' else p[5][3][2:] if len(p[5]) > 3 else (p[5][2],) * 2)) for p in q['pads']]
        o = [(x - v / 2, x + v / 2, y - h / 2, y + h / 2) for x, y, v, h in o] + [(k[0], k[2], k[1], k[3]) for k in [body(q)] if k]
        box[q['ref'], q['side']] = [f(k) for f, k in zip((min, max, min, max), zip(*o))]
    pico = [k for (r, _), k in box.items() if r == 'A1']
    under = lambda k: any(p[0] < (k[0] + k[1]) / 2 < p[1] and p[2] < (k[2] + k[3]) / 2 < p[3] for p in pico)
    g = [(round(math.hypot(max(u[0] - v[1], v[0] - u[1], 0), max(u[2] - v[3], v[2] - u[3], 0)), 2), c[0], d[0]) for c, u in box.items() for d, v in box.items() if c < d and c[1] == d[1] and not (pico and (under(u) or under(v)) and 'A1' in (c[0], d[0]))]
    print(b.name, 'parts closer than 1 mm:', sorted(k for k in g if k[0] < 0.995))
    print(b.name, 'pads within 3 mm of a screw:', [f'{q["ref"]}.{p[0]}' for q in b.parts for p in q['pads'] for x, y, _ in b.holes if p[5][0] == 's' and math.hypot(max(abs(p[3] - x) - p[5][1] / 2, 0), max(abs(p[4] - y) - p[5][2] / 2, 0)) < 3])
