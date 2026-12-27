# board description + routes -> KiCad project (schematic with global labels, board with tracks and ground pours)
import json, math, sys, uuid, os
from boards import B, body, down

U = lambda *k: str(uuid.uuid5(uuid.NAMESPACE_URL, 'dragon-desk/' + '/'.join(map(str, k))))
f = lambda v: f'{v:.4f}'.rstrip('0').rstrip('.') or '0'
import os

OFF = {
    tuple(x.split('.')) for x in os.environ.get('OFF', '').split(',') if x
}  # REF.PAD: ground pads joined by their own track, no room for two spokes to the pour


def TH(n, ref, a):
    return '' if a[2] != 'GND' else ' (zone_connect 0)' if (ref, a[0]) in OFF else ' (zone_connect 2)' if (ref, a[0]) in B[n].solid else ' (thermal_bridge_angle 45)'


def SM(b, ref, a):
    return ' (zone_connect 0)' if a[2] == 'GND' and (ref, a[0]) in OFF else ' (zone_connect 2)' if (ref, a[0]) in b.solid else ''


def export(n, sd, out):
    b = B[n]
    R = json.load(open(f'route_{n}_{sd}.json'))['routes']
    x0, y0, x1, y1 = b.box
    K = lambda x, y: (100 + x - x0, 100 + y1 - y)
    name = 'desk-' + n
    os.makedirs(out, exist_ok=True)
    root = U(n, 'root')
    nets = [''] + sorted({p[2] for q in b.parts for p in q['pads'] if p[2]})
    ni = {k: i for i, k in enumerate(nets)}
    p = [
        f'(kicad_pcb (version 20240108) (generator "pcbnew") (generator_version "8.0") (general (thickness 1.6) (legacy_teardrops no)) (paper "A4") (layers (0 "F.Cu" signal){"".join(f" ({i + 1} {chr(34)}{x}.Cu{chr(34)} signal)" for i, x in enumerate(b.inner))} (31 "B.Cu" signal) (34 "B.Paste" user) (35 "F.Paste" user) (36 "B.SilkS" user "B.Silkscreen") (37 "F.SilkS" user "F.Silkscreen") (38 "B.Mask" user) (39 "F.Mask" user) (44 "Edge.Cuts" user) (46 "B.CrtYd" user "B.Courtyard") (47 "F.CrtYd" user "F.Courtyard") (48 "B.Fab" user) (49 "F.Fab" user)) (setup (pad_to_mask_clearance {b.mask}))'
    ]
    p += [f'(net {i} "{k}")' for i, k in enumerate(nets)]
    ef = '(effects (font (size 1 1) (thickness 0.15))%s)'
    # silkscreen: references and pin-1 dots on free places, never on a solder pad
    from shapely.geometry import box, Point
    from shapely.strtree import STRtree
    from shapely.geometry import LineString

    OB = {'F': [], 'B': []}
    TX = {}
    DT = {}
    LN = []
    for q in b.parts:
        for a in q['pads']:
            g = Point(a[3], a[4]).buffer(a[5][2] / 2) if a[5][0] == 't' else box(a[3] - a[5][1] / 2, a[4] - a[5][2] / 2, a[3] + a[5][1] / 2, a[4] + a[5][2] / 2)
            for l in 'FB' if a[5][0] == 't' else q['side']:
                OB[l].append(g.buffer(0.37))
    for l in 'FB':
        OB[l] += [Point(x, y).buffer(d / 2 + 0.5) for x, y, d, _ in b.bores()]

    def line(l, *pts):  # printed line, interrupted where a pad is
        from shapely.ops import unary_union

        g = LineString(pts).difference(unary_union([o.buffer(0.02) for o in OB[l]])).intersection(box(x0 + 0.4, y0 + 0.4, x1 - 0.4, y1 - 0.4))
        LN.extend((q['ref'], l, h.coords) for h in (g.geoms if hasattr(g, 'geoms') else [g]) if h.length > 0.4)

    for q in b.parts:
        k, l = body(q), q['side']
        ends = {p[1]: p for p in q['pads']}
        if {'K', 'A'} == set(ends):  # double bar behind the cathode, where the fitted diode does not hide it, moved out or aside where a pad is in the way
            a, o = ends['K'], ends['A']
            i = 3 if abs(a[3] - o[3]) > 0.1 else 4  # axis of the diode
            way, big = 1 if a[i] > o[i] else -1, q['fp'][:2] == 'SM'
            half, at0 = (1.3, 0.55) if big else (0.65, 0.38)
            was = len(LN)
            for u in (0, 0.25):
                v = a[i] + way * (a[5][i - 2] / 2 + at0 - 0.25 * big + u)
                e = [(v, a[4] + s) if i == 3 else (a[3] + s, v) for s in (-half, half)]
                if big:
                    line(l, *e)
                elif not any(LineString(e).intersects(g.buffer(-0.045)) for g in OB[l]):  # 0.25 mm from line to pad; the second line only where it is whole
                    LN.append((q['ref'], l, LineString(e).coords))
            assert sum(LineString(c).length for *_, c in LN[was:]) > 0.8, f'{n}: no bar for {q["ref"]}'
            continue
        if not k or q['fp'][:3] in ('SOI', 'MSO', 'PTC') or q['fp'] in ('ONPOW_GQ16F', 'BOURNS_PEC11R_4'):
            continue
        c = [(k[0], k[1]), (k[2], k[1]), (k[2], k[3]), (k[0], k[3]), (k[0], k[1])]
        if q['fp'] == 'IDC_2x05':  # gap in the long side next to pin 1, where the slot of the box is
            a, z = q['pads'][0], q['pads'][1]
            ux, uy = a[3] - z[3], a[4] - z[4]
            for (ax, ay), (zx, zy) in zip(c, c[1:]):
                mx, my = (ax + zx) / 2, (ay + zy) / 2
                if (mx - q['x']) * ux + (my - q['y']) * uy > 5:
                    L = math.dist((ax, ay), (zx, zy))
                    e = ((zx - ax) / L * 2.25, (zy - ay) / L * 2.25)
                    line(l, (ax, ay), (mx - e[0], my - e[1]))
                    line(l, (mx + e[0], my + e[1]), (zx, zy))
                else:
                    line(l, (ax, ay), (zx, zy))
        elif 'JST' in q['fp']:  # double line at the deeper side
            line(l, *c)
            dx, dy = down(q)
            X, Y = (k[2] if dx > 0.5 else k[0], None) if abs(dx) > 0.5 else (None, k[3] if dy > 0.5 else k[1])
            line(l, *(((X - 0.35 * dx, k[1]), (X - 0.35 * dx, k[3])) if Y is None else ((k[0], Y - 0.35 * dy), (k[2], Y - 0.35 * dy))))
        else:
            line(l, *c)
    for _, l, c in LN:
        OB[l].append(LineString(c).buffer(0.16))
    BX = {
        q['ref']: (
            q['side'],
            min(a[3] - (a[5][1] if a[5][0] == 's' else a[5][2]) / 2 for a in q['pads']),
            min(a[4] - a[5][2] / 2 for a in q['pads']),
            max(a[3] + (a[5][1] if a[5][0] == 's' else a[5][2]) / 2 for a in q['pads']),
            max(a[4] + a[5][2] / 2 for a in q['pads']),
        )
        for q in b.parts
    }

    def dist(k, u, v):
        return math.hypot(max(BX[k][1] - u, 0, u - BX[k][3]), max(BX[k][2] - v, 0, v - BX[k][4]))

    SZ, left = {}, []

    def label(ref, l, t, c0, home):
        for last in (False,) if t == ref else (False, True):  # letters of 1 mm, the least JLCPCB prints readably. A part number without a clear place beside its own part is left out
            g = label1(ref, l, t, c0, home, 1.0, last)
            if g:
                SZ[ref, l, t] = 1.0
                return g
        if t == ref:
            left.append(ref)

    def label1(ref, l, t, c0, home, z, last):  # as close to its own part as possible and never closer to another one
        w = (len(t) * 0.95 + 0.1) * z
        at0 = BX[ref]  # the Pico stands on sockets above its neighbours: what lies between its legs may be named there
        near = [k for k in BX if k != ref and BX[k][0] == l and not (BX[k][1] < at0[1] and BX[k][2] < at0[2] and BX[k][3] > at0[3] and BX[k][4] > at0[4])]
        C = []
        for i in range(-60, 61):
            for j in range(-60, 61):
                u, v = c0[0] + i * 0.25, c0[1] + j * 0.25
                d = home(u, v)
                if d < 7:
                    C.append((d + 0.02 * math.hypot(i, j), u, v, d))
        C.sort()
        seen = {}  # places tried before: the same answer for a weaker limit
        O = [o for o in OB[l] if o.bounds[0] < c0[0] + 15 + w and o.bounds[2] > c0[0] - 15 - w and o.bounds[1] < c0[1] + 16 and o.bounds[3] > c0[1] - 16]
        for lim in (0.4, 0.1) + ((-0.4,) if last else ()) :
            for _, u, v, d in C:
                if min([dist(k, u, v) for k in near] or [99]) < d + lim:
                    continue
                g = box(u - w / 2, v - 0.65 * z, u + w / 2, v + 0.65 * z)
                if (u, v) not in seen:
                    seen[u, v] = g.within(inside) and not any(g.intersects(o) for o in O)
                if seen[u, v]:
                    OB[l].append(g.buffer(0.15))
                    return u, v
        if last:
            print(n, 'no clear place for', t, ref)

    ST = [tuple(t) for t in b.names]  # names of plugs and lamps, plus poles
    for l, t, u, v, z in ST:
        w = (len(t) * 0.95 + 0.1) * z
        g = box(u - w / 2, v - 0.65, u + w / 2, v + 0.65)
        if any(g.intersects(o) for o in OB[l]):
            print(n, 'no clear place for', t)
        OB[l].append(g.buffer(0.15))
    inside = box(x0 + 0.4, y0 + 0.4, x1 - 0.4, y1 - 0.4)
    ok = lambda l, g: g.within(box(x0 + 0.4, y0 + 0.4, x1 - 0.4, y1 - 0.4)) and not any(g.intersects(o) for o in OB[l])

    def mine(q, u, v):  # beside pad 1 and no other pad of the part (round the corner of a square chip its last legs are as close), and not under it
        k = body(q)
        d = [math.hypot(max(abs(u - p[3]) - (p[5][1] if p[5][0] == 's' else p[5][2]) / 2, 0), max(abs(v - p[4]) - p[5][2] / 2, 0)) for p in q['pads']]
        return (q['fp'][:3] == 'QFN' or d[0] <= min(d) + 1e-6) and not (k and q['pads'][0][5][0] == 's' and k[0] - 0.15 < u < k[2] + 0.15 and k[1] - 0.15 < v < k[3] + 0.15)

    for q in sorted(b.parts, key=lambda q: len(q['pads'])):
        l = q['side']
        a = q['pads'][0]
        if len(q['pads']) > 2 or q['fp'] == 'L_0806':
            c = sorted(
                (
                    (r, (a[3] - q['x']) * math.cos(t) + (a[4] - q['y']) * math.sin(t), a[3] + r * math.cos(t), a[4] + r * math.sin(t))
                    for r in [max(a[5][1:] if a[5][0] == 's' else a[5][2:3]) / 2 + v for v in (0.7, 0.9, 1.1, 1.4, 1.8, 2.3, 2.8, 3.4)]
                    for t in [math.pi * i / 12 for i in range(24)]
                ),
                key=lambda v: (v[0], -v[1]),
            )
            for _, _, u, v in c:
                if ok(l, Point(u, v).buffer(0.31)) and mine(q, u, v):
                    DT[q['ref']] = (u, v)
                    OB[l].append(Point(u, v).buffer(0.45))
                    break
            else:
                print(n, 'no place for the pin 1 dot', q['ref'])
        xs = [p_[3] for p_ in q['pads']]
        ys = [p_[4] for p_ in q['pads']]
        TX[q['ref']] = None if q['ref'] in [t[1] for t in b.names] else label(q['ref'], l, q['ref'], ((min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2), lambda u, v: dist(q['ref'], u, v))

    def beside(ref, l, t, c0, home):  # a name next to the plug, where the fitted plug does not hide it; only without such a place under it
        add = [box(*body(c)) for c in b.parts if c['side'] == l and body(c) and c['fp'] not in ('ONPOW_GQ16F', 'PICO_SOCKET')]
        OB[l] += add
        g = label1(ref, l, t, c0, home, 1.0, False)
        if g:
            SZ[ref, l, t] = 1.0
        OB[l][:] = [o for o in OB[l] if not any(o is a for a in add)]
        if g:
            return g
        return label(ref, l, t, c0, home)

    for q in b.parts:
        if q['val'] in [t[1] for t in b.names]:
            pass
        elif q['ref'][0] == 'J' or q['val'] == 'MODULE NO':
            c = beside(q['ref'], q['side'], q['val'], (q['x'], q['y']), lambda u, v: dist(q['ref'], u, v))
            c and ST.append((q['side'], q['val'], *c, SZ[q['ref'], q['side'], q['val']]))
        for a in q['pads']:
            if a[1] == 'LED+':
                for l in 'FB':
                    c = label(q['ref'], l, '+', (a[3], a[4]), lambda u, v: max(math.hypot(u - a[3], v - a[4]) - 1.6, 0))
                    c and ST.append((l, '+', *c, SZ[q['ref'], l, '+']))
    A1 = next((q for q in b.parts if q['ref'] == 'A1'), None)
    for l, t, u, v in b.texts + ([('B', 'USB', A1['x'], body(A1)[3] - 1.6)] if A1 else []):
        w = len(t) * 0.95 + 0.2
        C = sorted(((math.hypot(i, j), u + i * 0.5, v + j * 0.5) for i in range(-90, 91) for j in range(-90, 91)))
        for _, a, c in C:
            g = box(a - w / 2, c - 0.65, a + w / 2, c + 0.65)
            if ok(l, g):
                OB[l].append(g.buffer(0.15))
                ST.append((l, t, a, c, 1.0))
                break
        else:
            print(n, 'no room for the text', t)
    left and print(n, 'without a printed number:', *sorted(left))
    for q in b.parts:
        s = q['side']
        X, Y = K(q['x'], q['y'])
        mir = ef % (' (justify mirror)' if s == 'B' else '')
        hid = ef % ' hide' if s == 'F' else '(effects (font (size 1 1) (thickness 0.15)) (justify mirror) hide)'
        xs = [a[3] - q['x'] for a in q['pads']]
        ys = [q['y'] - a[4] for a in q['pads']]
        smd = all(a[5][0] == 's' for a in q['pads'])
        o = q['outline']
        w, h = (o[1], o[2]) if o and o[0] == 'r' else (2 * o[1], 2 * o[1]) if o else (max(xs) - min(xs) + 2.4, max(ys) - min(ys) + 2.4)
        w, h = max(w, max(xs) - min(xs) + 1.6), max(h, max(ys) - min(ys) + 1.6)
        p.append(
            f'(footprint "dragon:{q["fp"]}" (layer "{s}.Cu") (uuid "{U(n, q["ref"], "fp")}") (at {f(X)} {f(Y)}) (property "Reference" "{q["ref"]}" (at {f((TX.get(q["ref"]) or (q["x"], 0))[0] - q["x"])} {f(q["y"] - (TX.get(q["ref"]) or (0, q["y"]))[1])} 0) (layer "{s}.{"SilkS" if TX.get(q["ref"]) else "Fab"}") (uuid "{U(n, q["ref"], "r")}") {mir.replace("(size 1 1)", "(size %s %s)" % ((SZ.get((q["ref"], s, q["ref"]), 0.8),) * 2))}) (property "Value" "{q["val"]}" (at 0 {f(h / 2 + 1.1)} 0) (layer "{s}.Fab") (uuid "{U(n, q["ref"], "v")}") {mir}) (property "Footprint" "dragon:{q["fp"]}" (at 0 0 0) (layer "{s}.Fab") (uuid "{U(n, q["ref"], "f")}") {hid}) (path "/{U(n, q["ref"], "sym")}") (attr {"smd" if smd else "through_hole"})'
        )
        p.append(
            f'(fp_rect (start {f(-w / 2)} {f(-h / 2)}) (end {f(w / 2)} {f(h / 2)}) (stroke (width 0.1) (type default)) (fill none) (layer "{s}.Fab") (uuid "{U(n, q["ref"], "o")}"))'
        )
        for ip, a in enumerate(q['pads']):
            net = f' (net {ni[a[2]]} "{a[2]}")' if a[2] else ''
            at = f'(at {f(a[3] - q["x"])} {f(q["y"] - a[4])})'
            u = f' (uuid "{U(n, q["ref"], a[0], "pad", *([ip] if a[0] in [z[0] for z in q["pads"][:ip]] else []))}")'
            if a[5][0] == 't' and len(a[5]) > 3:
                o_ = a[5][3]
                p.append(
                    f'(pad "{a[0]}" thru_hole oval {at} (size {o_[2]} {o_[3]}) (drill oval {o_[0]} {o_[1]}) (layers "*.Cu" "*.Mask") (remove_unused_layers no){net}{TH(n, q["ref"], a)}{u})'
                )
            elif a[5][0] == 't':
                p.append(
                    f'(pad "{a[0]}" thru_hole circle {at} (size {a[5][2]} {a[5][2]}) (drill {a[5][1]}) (layers "*.Cu" "*.Mask") (remove_unused_layers no){net}{TH(n, q["ref"], a)}{u})'
                )
            else:
                p.append(f'(pad "{a[0]}" smd rect {at} (size {a[5][1]} {a[5][2]}) (layers "{s}.Cu" "{s}.Paste" "{s}.Mask"){net}{SM(b, q["ref"], a)}{f" (solder_paste_margin {-0.2 if q['fp'] == 'HVSSOP8' else -0.25})" if a[1] == "EP" else ""}{u})')
        for i, (rf, l, c) in enumerate(LN):
            if rf == q['ref']:
                p += [
                    f'(fp_line (start {f(a[0] - q["x"])} {f(q["y"] - a[1])}) (end {f(z[0] - q["x"])} {f(q["y"] - z[1])}) (stroke (width 0.15) (type default)) (layer "{l}.SilkS") (uuid "{U(n, "ln", i, j)}"))'
                    for j, (a, z) in enumerate(zip(c, c[1:]))
                ]
        if q['ref'] in DT:  # dot at pin 1, on the outer side of the pad
            X1, Y1 = DT[q['ref']][0] - q['x'], q['y'] - DT[q['ref']][1]
            p.append(
                f'(fp_circle (center {f(X1)} {f(Y1)}) (end {f(X1 + 0.15)} {f(Y1)}) (stroke (width 0.3) (type default)) (fill none) (layer "{s}.SilkS") (uuid "{U(n, q["ref"], "dot")}"))'
            )
        p.append(')')
    for i, (hx, hy, d, _) in enumerate(b.bores()):
        X, Y = K(hx, hy)
        p.append(
            f'(footprint "dragon:{"HOLE_M2" if i < len(b.holes) else "PEG"}" (layer "F.Cu") (uuid "{U(n, "H", i)}") (at {f(X)} {f(Y)}) (property "Reference" "H{i + 1}" (at 0 -2.4 0) (layer "F.Fab") (uuid "{U(n, "Hr", i)}") {ef % ""}) (property "Value" "M2" (at 0 2.4 0) (layer "F.Fab") (uuid "{U(n, "Hv", i)}") {ef % ""}) (attr exclude_from_pos_files exclude_from_bom board_only) (pad "" np_thru_hole circle (at 0 0) (size {d} {d}) (drill {d}) (layers "*.Cu" "*.Mask") (clearance 0.35) (uuid "{U(n, "Hp", i)}")))'
        )
    c = [K(x0, y0), K(x1, y0)] + ([K(x1, y1 - b.cut), K(x1 - b.cut, y1), K(x0 + b.cut, y1), K(x0, y1 - b.cut)] if b.cut else [K(x1, y1), K(x0, y1)])
    for i in range(len(c)):
        p.append(
            f'(gr_line (start {f(c[i][0])} {f(c[i][1])}) (end {f(c[(i + 1) % len(c)][0])} {f(c[(i + 1) % len(c)][1])}) (stroke (width 0.1) (type default)) (layer "Edge.Cuts") (uuid "{U(n, "edge", i)}"))'
        )
    for i, (l, t, u, v, z) in enumerate(ST):
        X, Y = K(u, v)
        p.append(
            f'(gr_text "{t}" (at {f(X)} {f(Y)} 0) (layer "{l}.SilkS") (uuid "{U(n, "text", i)}") (effects (font (size 1.0 {z}) (thickness 0.15)){" (justify mirror)" if l == "B" else ""}))'
        )
    k = 0
    for net, sg in R.items():
        for a in sg:
            k += 1
            if a[0] == 's':
                A, Z = K(a[2], a[3]), K(a[4], a[5])
                p.append(
                    f'(segment (start {f(A[0])} {f(A[1])}) (end {f(Z[0])} {f(Z[1])}) (width {f(a[6])}) (layer "{"FB"[int(a[1])]}.Cu") (net {ni[net]}) (uuid "{U(n, "t", k)}"))'
                )
            else:
                A = K(a[1], a[2])
                p.append(f'(via (at {f(A[0])} {f(A[1])}) (size {b.via}) (drill {b.drill}) (layers "F.Cu" "B.Cu") (net {ni[net]}) (uuid "{U(n, "t", k)}"))')
    m = 0.5
    c = b.cut - m * (2 - 2**0.5) if b.cut else 0  # the pour keeps the same distance to the cut corners
    z = [K(x0 + m, y0 + m), K(x1 - m, y0 + m), K(x1 - m, y1 - m - c), K(x1 - m - c, y1 - m), K(x0 + m + c, y1 - m), K(x0 + m, y1 - m - c)]
    z = z if c else z[:3] + z[4:5]
    pts = ' '.join(f'(xy {f(a)} {f(d)})' for a, d in z)
    for l in ['F', *b.inner, 'B']:
        p.append(
            f'(zone (net {ni["GND"]}) (net_name "GND") (layer "{l}.Cu") (uuid "{U(n, "z", l)}") (name "GND_{l}") (hatch edge 0.5) (connect_pads (clearance {b.pour})) (min_thickness {b.pour}) (filled_areas_thickness no) (fill yes (thermal_gap {b.pour}) (thermal_bridge_width 0.4) (smoothing fillet) (radius 0.3)) (polygon (pts {pts})))'
        )
    from shapely.ops import unary_union

    areas = []  # the boxes of one net that touch are one area: PCBCraft 0.3.0 never ends when it fills round overlapping ones
    for zn, zl in dict.fromkeys(z[:2] for z in b.zones):
        u = unary_union([box(*z[2:]) for z in b.zones if z[:2] == (zn, zl)]).simplify(0)
        areas += [(zn, zl, list(g.exterior.coords)[:-1]) for g in getattr(u, 'geoms', [u])]
    for i, (zn, zl, q) in enumerate(areas):  # 0.25 mm and not the 0.3 mm of the ground pour: with the same gap PCBCraft 0.3.0 cannot fill the pour round these areas
        pts = ' '.join(f'(xy {f(u)} {f(v)})' for u, v in (K(*c) for c in q))
        p.append(
            f'(zone (net {ni[zn]}) (net_name "{zn}") (layer "{zl}.Cu") (uuid "{U(n, "pw", i)}") (name "{zn}") (hatch edge 0.5) (priority 1) (connect_pads yes (clearance {0.25})) (min_thickness {0.3}) (filled_areas_thickness no) (fill yes (thermal_gap 0.3) (thermal_bridge_width 0.5)) (polygon (pts {pts})))'
        )
    for i, a in enumerate(b.keep):
        q = [K(a[0], a[1]), K(a[2], a[1]), K(a[2], a[3]), K(a[0], a[3])]
        pts = ' '.join(f'(xy {f(u)} {f(v)})' for u, v in q)
        [
            p.append(
                f'(zone (net 0) (net_name "") (layer "{l}.Cu") (uuid "{U(n, "k", i, l)}") (name "ANTENNA") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.25) (filled_areas_thickness no) (keepout (tracks not_allowed) (vias not_allowed) (pads allowed) (copperpour not_allowed) (footprints allowed)) (fill (thermal_gap 0.5) (thermal_bridge_width 0.5)) (polygon (pts {pts})))'
            )
            for l in 'FB'
        ]
    for i, (x, y, _, r) in enumerate(b.bores() if b.pour < 0.3 else [(*h, b.head) for h in b.holes]):  # a narrow gap of the pour would also stand round the pegs
        q = [K(x + r * math.cos(math.pi * j / 18), y + r * math.sin(math.pi * j / 18)) for j in range(36)]
        pts = ' '.join(f'(xy {f(u)} {f(v)})' for u, v in q)
        for l in ['F', *b.inner, 'B']:
            p.append(
                f'(zone (net 0) (net_name "") (layer "{l}.Cu") (uuid "{U(n, "screw", i, l)}") (name "SCREW") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.25) (filled_areas_thickness no) (keepout (tracks not_allowed) (vias not_allowed) (pads allowed) (copperpour not_allowed) (footprints allowed)) (fill (thermal_gap 0.5) (thermal_bridge_width 0.5)) (polygon (pts {pts})))'
            )
    for i, (l, x, y) in enumerate(b.cuts):
        q = [K(x + u * 0.3, y + v * 0.3) for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        pts = ' '.join(f'(xy {f(u)} {f(v)})' for u, v in q)
        p.append(
            f'(zone (net 0) (net_name "") (layer "{l}.Cu") (uuid "{U(n, "cut", i)}") (name "CUT") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.25) (filled_areas_thickness no) (keepout (tracks allowed) (vias allowed) (pads allowed) (copperpour not_allowed) (footprints allowed)) (fill (thermal_gap 0.5) (thermal_bridge_width 0.5)) (polygon (pts {pts})))'
        )
    p.append(')')
    open(f'{out}/{name}.kicad_pcb', 'w').write('\n'.join(p))
    # schematic: one box per part, a global label on every pin; neighbours with the same net share a wire and one label, because PCBCraft imports at most 256 labels
    e = '(effects (font (size 1.27 1.27))%s)'
    lib = []
    sym = []
    G = 2.54
    cx, cy, colw, rowh = 0, 0, 0, 0
    X, Y = 25.4, 30.48
    last = {}
    order = sorted((q for q in b.parts if len(q['pads']) != 2), key=lambda q: -len(q['pads']))
    rest = [q for q in b.parts if len(q['pads']) == 2]
    while rest:  # after each part of two poles the one that shares most of its nets, on the same sides
        order.append(max(rest, key=lambda q: sum(u[2] == v[2] for u, v in zip(order[-1]['pads'], q['pads'])) if len(order[-1]['pads']) == 2 else 0))
        rest.remove(order[-1])
    for q in order:
        PD = list({a[0]: a for a in q['pads']}.values())
        PD.sort(key=lambda a: [z[2] for z in q['pads']].index(a[2]) if a[2] and len(q['pads']) > 2 else 0 if len(q['pads']) == 2 else 999)  # legs with one net side by side, open ones last: they share a label
        N = len(PD)
        L = (N + 1) // 2
        h = (L + 1) * G
        wd = max(7.62, 2 * G * math.ceil((max(len(a[1]) for a in PD) * 1.1 + 2) / G))
        left = PD[:L]
        right = PD[L:]
        ln = 'dragon:' + q['ref']
        P = [(a, -(wd / 2 + G), h / 2 - G * (i + 1), 0) for i, a in enumerate(left)] + [(a, wd / 2 + G, h / 2 - G * (i + 1), 180) for i, a in enumerate(right)]
        lib.append(
            f'(symbol "{ln}" (pin_names (offset 1.016)) (exclude_from_sim no) (in_bom yes) (on_board yes) (property "Reference" "{q["ref"][0]}" (at 0 {f(h / 2 + 1.27)} 0) {e % ""}) (property "Value" "{q["val"]}" (at 0 {f(-h / 2 - 1.27)} 0) {e % ""}) (property "Footprint" "dragon:{q["fp"]}" (at 0 0 0) {e % " hide"}) (property "Datasheet" "" (at 0 0 0) {e % " hide"}) (property "Description" "{q["mpn"]}" (at 0 0 0) {e % " hide"}) (symbol "{q["ref"]}_0_1" (rectangle (start {f(-wd / 2)} {f(h / 2)}) (end {f(wd / 2)} {f(-h / 2)}) (stroke (width 0.254) (type default)) (fill (type background)))) (symbol "{q["ref"]}_1_1" '
            + ' '.join(f'(pin passive line (at {f(x)} {f(y)} {r}) (length {G}) (name "{a[1]}" {e % ""}) (number "{a[0]}" {e % ""}))' for a, x, y, r in P)
            + '))'
        )
        if Y + h + 10 > 400:
            X += 100 * G / 2.54 * 0.8
            X = round(X / G) * G
            Y = 30.48
        ox, oy = round((X + 30) / G) * G, round((Y + h / 2) / G) * G + (0 if round(h / G) % 2 == 0 else G / 2)
        Y += h + 15.24
        sym.append(
            f'(symbol (lib_id "{ln}") (at {f(ox)} {f(oy)} 0) (unit 1) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) (uuid "{U(n, q["ref"], "sym")}") (property "Reference" "{q["ref"]}" (at {f(ox)} {f(oy - h / 2 - 1.27)} 0) {e % ""}) (property "Value" "{q["val"]}" (at {f(ox)} {f(oy + h / 2 + 1.27)} 0) {e % ""}) (property "Footprint" "dragon:{q["fp"]}" (at {f(ox)} {f(oy)} 0) {e % " hide"}) (property "Datasheet" "" (at {f(ox)} {f(oy)} 0) {e % " hide"}) (property "Description" "{q["mpn"]}" (at {f(ox)} {f(oy)} 0) {e % " hide"}) '
            + ' '.join(f'(pin "{a[0]}" (uuid "{U(n, q["ref"], a[0], "pin")}"))' for a, *_ in P)
            + f' (instances (project "{name}" (path "/{root}" (reference "{q["ref"]}") (unit 1)))))'
        )
        for a, x, y, r in P:
            u, v = f(ox + x), f(oy - y)
            w = last.get(u)
            last[u] = (v, a[2], q['ref'], N)
            if a[2] and w and w[1] == a[2] and (w[2] == q['ref'] or w[3] == N == 2):
                sym.append(f'(wire (pts (xy {u} {w[0]}) (xy {u} {v})) (stroke (width 0) (type default)) (uuid "{U(n, q["ref"], a[0], "wire")}"))')
            elif a[2]:
                sym.append(
                    f'(global_label "{a[2]}" (shape passive) (at {f(ox + x)} {f(oy - y)} {180 if r == 0 else 0}) (fields_autoplaced yes) {e % (" (justify right)" if r == 0 else " (justify left)")} (uuid "{U(n, q["ref"], a[0], "lab")}"))'
                )
            else:
                sym.append(f'(no_connect (at {f(ox + x)} {f(oy - y)}) (uuid "{U(n, q["ref"], a[0], "nc")}"))')
    open(f'{out}/{name}.kicad_sch', 'w').write(
        f'(kicad_sch (version 20231120) (generator "eeschema") (generator_version "8.0") (uuid "{root}") (paper "A2") (title_block (title "{b.title}")) (lib_symbols '
        + '\n'.join(lib)
        + ')\n'
        + '\n'.join(sym)
        + '\n(sheet_instances (path "/" (page "1"))))'
    )
    open(f'{out}/{name}.kicad_pro', 'w').write(
        json.dumps(
            {
                "meta": {"filename": name + ".kicad_pro", "version": 1},
                "board": {
                    "design_settings": {
                        "rules": {
                            "min_clearance": b.limit,
                            "min_track_width": b.limit,
                            "min_copper_edge_clearance": 0.3,
                            "min_via_diameter": 0.6,
                            "min_through_hole_diameter": 0.3,
                        }
                    }
                },
                "net_settings": {
                    "classes": [{"name": "Default", "clearance": b.clr, "track_width": b.ws, "via_diameter": b.via, "via_drill": b.drill}],
                    "meta": {"version": 3},
                },
                "sheets": [[root, ""]],
            }
        )
    )


if __name__ == '__main__':
    export(sys.argv[1], int(sys.argv[2]), sys.argv[3])
