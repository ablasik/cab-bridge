# Room between solder joints, and no part under or inside another one: python3 spacing.py, after a change of the placement in KiCad
import math
from boards import B

# Bodies larger than their pads: left, lower, right, upper edge from the middle, in the direction in which the model is drawn, looking at the side of the part
BODY = {
    'BOURNS_PEC11R_4': (-6.25, -6.7, 6.25, 6.7),
    'CP_63x77': (-3.3, -3.3, 3.3, 3.3),
    'C_1210': (-1.6, -1.25, 1.6, 1.25),
    'GCT_USB4105': (-4.47, -3.675, 4.47, 3.675),
    'HVSSOP8': (-1.5, -1.5, 1.5, 1.5),
    'IDC_2x05': (-4.475, -10.15, 4.475, 10.15),
    'IDC_2x08': (-4.475, -13.96, 4.475, 13.96),
    'JST_B2B_PH': (-2.95, -2.8, 2.95, 1.7),
    'JST_B4B_XH': (-6.2, -3.4, 6.2, 2.35),
    'JST_B8B_PH': (-8.95, -2.8, 8.95, 1.7),
    'JST_B8B_XH': (-11.2, -3.4, 11.2, 2.35),
    'JST_B9B_PH': (-9.95, -2.8, 9.95, 1.7),
    'JST_S8B_PH': (-1.35, -8.95, 6.25, 8.95),
    'MICROSD_DM3AT': (-6.925, -7.975, 6.925, 7.975),
    'MLT_8530': (-4.25, -4.25, 4.25, 4.25),
    'OMRON_A6T_2': (-3.1, -3.01, 3.1, 3.01),
    'POGO_11': (-1, -1, 1, 1),
    'PTC_1812': (-1.7, -2.35, 1.7, 2.35),
    'PTC_2920': (-4, -2.7, 4, 2.7),
    'QFN24_4x4': (-2, -2, 2, 2),
    'QFN64_9x9': (-4.5, -4.5, 4.5, 4.5),
    'R_2512': (-3.2, -1.6, 3.2, 1.6),
    'SMB': (-2.25, -1.8, 2.25, 1.8),
    'SOD123': (-0.9, -1.4, 0.9, 1.4),
    'SOIC28': (-3.75, -9.1, 3.75, 9.1),
    'SOIC8': (-1.95, -2.5, 1.95, 2.5),
    'SOIC8_485': (-1.95, -2.45, 1.95, 2.45),
    'SOT223': (-3.25, -1.75, 3.25, 1.75),
    'SRN6045': (-3, -3, 3, 3),
    'TANT_A': (-1.6, -0.8, 1.6, 0.8),
    'TPSM33615': (-1.75, -2.25, 1.75, 2.25),
    'TSSOP16': (-2.2, -2.5, 2.2, 2.5),
    'TSSOP20': (-2.2, -3.25, 2.2, 3.25),
    'VSON10_3x3': (-1.5, -1.5, 1.5, 1.5),
    'XTAL_3225': (-1.6, -1.25, 1.6, 1.25),
}


def body(q):  # x0, y0, x1, y1 of the part as it lies on its board, None for small parts, the sockets of the Pico and the buttons
    if q['fp'] not in BODY:
        return None
    x0, y0, x1, y1 = BODY[q['fp']]
    c, s = {0: (1, 0), 90: (0, 1), 180: (-1, 0), 270: (0, -1)}[q['angle']]
    k = 1 if q['side'] == 'F' else -1
    X, Y = zip(*((q['x'] + k * (c * u - s * v), q['y'] + s * u + c * v) for u, v in ((x0, y0), (x1, y1))))
    return min(X), min(Y), max(X), max(Y)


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
