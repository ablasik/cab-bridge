# board description + routes -> KiCad project (schematic with global labels, board with tracks and ground pours)
import json, math, sys, uuid, os, re
from pathlib import Path
from boards import B, body, down, turn

U = lambda *k: str(uuid.uuid5(uuid.NAMESPACE_URL, 'dragon-desk/' + '/'.join(map(str, k))))
f = lambda v: f'{v:.4f}'.rstrip('0').rstrip('.') or '0'
OFF = {
    tuple(x.split('.')) for x in os.environ.get('OFF', '').split(',') if x
}  # REF.PAD: ground pads joined by their own track, no room for two spokes to the pour


# Pads where KiCad cannot form two thermal spokes on both faces.
SOLID = {'panel': {('J1', '4')}, 'knobs': {('SW2', '2'), ('SW1', '5'), ('J1', '16'), ('J1', '4')},
         'lever': {('J2', '8'), ('J2', '4')}}

# One supply entry per rail, including external power and the outputs of the protection stages.
SOURCES = {
    'main': {'J1.A1', 'F1.1', 'Q2.5', 'U2.4', 'U3.4', 'U4.7', 'D1.1', 'A1.36', 'U9.2'},
    'lever': {'J1.1', 'J1.2', 'J1.3', 'U6.10', 'U5.2', 'U1.23', 'U1.25'},
    'knobs': {'J1.1', 'J1.2'}, 'panel': {'J1.1', 'J1.2', 'J1.3'}, 'lid': {'J1.7', 'J1.8'},
}


def pin_type(n, ref, pad):
    return 'power_out' if f'{ref}.{pad[0]}' in SOURCES[n] else 'passive'


def tables(out):
    for kind, suffix in [('fp', 'pretty'), ('sym', 'kicad_sym')]:
        entries = [f'  (lib (name "dragon-{board}")(type "KiCad")(uri "${{KIPRJMOD}}/dragon-{board}.{suffix}")(options "")(descr "DragonBridge {board}"))' for board in sorted(B)]
        Path(out, kind + '-lib-table').write_text(f'({kind}_lib_table\n  (version 7)\n' + '\n'.join(entries) + '\n)\n')


def write_footprint(library, ref, text, side):
    # The print is clipped to its neighbours, so keep a library master per placement.
    text = re.sub(r'^\(footprint "[^"]+"', f'(footprint "{ref}" (version 20240108) (generator "dragon")', text)
    text = re.sub(r' \(at [^)]*\)', '', text, count=1)
    text = re.sub(r' \((?:path|net|uuid) (?:[^()"]|"[^"]*")*\)', '', text)
    text = text.replace('dragon:', library.stem + ':')
    text = text.replace(f'"Reference" "{ref}"', '"Reference" "REF**"')
    if side == 'B':
        text = text.replace('"B.', '"F.').replace(' (justify mirror)', '')
        text = re.sub(r'\((at|start|end|center) ([-.0-9]+) ([-.0-9]+)', lambda m: f'({m[1]} {m[2]} {f(-float(m[3]))}', text)
    (library / (ref + '.kicad_mod')).write_text(text + '\n')


def TH(n, ref, a):
    if (ref, a[0]) in SOLID.get(n, set()):
        return ' (zone_connect 2)'
    return '' if a[2] != 'GND' else ' (zone_connect 0)' if (ref, a[0]) in OFF else ' (zone_connect 2)' if (ref, a[0]) in B[n].solid else ' (thermal_bridge_angle 45)'


def SM(b, ref, a):
    return ' (zone_connect 0)' if a[2] == 'GND' and (ref, a[0]) in OFF else ' (zone_connect 2)' if (ref, a[0]) in b.solid else ''


def export(n, sd, out):
    b = B[n]
    suffix = f'_{sd}' if sd else ''
    R = json.load(open(f'route_{n}{suffix}.json'))['routes']
    library = Path(out, f'dragon-{n}.pretty')
    library.mkdir(parents=True, exist_ok=True)
    tables(out)
    x0, y0, x1, y1 = b.box
    K = lambda x, y: (100 + x - x0, 100 + y1 - y)
    name = 'desk-' + n
    os.makedirs(out, exist_ok=True)
    root = U(n, 'root')
    nets = [''] + sorted({p[2] for q in b.parts for p in q['pads'] if p[2]})
    open_ = lambda q, a: f'unconnected-({q["ref"]}-{a[1]}-Pad{a[0]})'  # KiCad's own name for a leg that is joined to nothing
    nets += [open_(q, a) for q in b.parts for a in q['pads'] if not a[2]]
    ni = {k: i for i, k in enumerate(nets)}
    wired = sheet(n).inline
    called = lambda k: '/' + k if k in wired else k  # KiCad puts the path of the sheet before a name that is only written on a wire
    p = [
        f'(kicad_pcb (version 20240108) (generator "pcbnew") (generator_version "8.0") (general (thickness 1.6) (legacy_teardrops no)) (paper "A4") (layers (0 "F.Cu" signal){"".join(f" ({i + 1} {chr(34)}{x}.Cu{chr(34)} signal)" for i, x in enumerate(b.inner))} (31 "B.Cu" signal) (34 "B.Paste" user) (35 "F.Paste" user) (36 "B.SilkS" user "B.Silkscreen") (37 "F.SilkS" user "F.Silkscreen") (38 "B.Mask" user) (39 "F.Mask" user) (44 "Edge.Cuts" user) (46 "B.CrtYd" user "B.Courtyard") (47 "F.CrtYd" user "F.Courtyard") (48 "B.Fab" user) (49 "F.Fab" user)) (setup (pad_to_mask_clearance {b.mask}))'
    ]
    p += [f'(net {i} "{called(k)}")' for i, k in enumerate(nets)]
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

    VIAS = [Point(a[1], a[2]).buffer(b.drill / 2 + 0.1) for sg in R.values() for a in sg if a[0] != 's']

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
        if not k or q['fp'][:3] in ('SOI', 'MSO', 'PTC') or q['fp'] in ('ONPOW_GQ16F', 'BOURNS_PEC11R_4', 'POGO_11'):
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
        for lim in (0.4, 0.1) + ((-0.4,) if last else ()):
            best = None  # the nearest place, or one at most 0.6 mm farther that is not over the hole of a via
            for e, u, v, d in C:
                if best and e > best[0] + 0.6:
                    break
                if min([dist(k, u, v) for k in near] or [99]) < d + lim:
                    continue
                g = box(u - w / 2, v - 0.65 * z, u + w / 2, v + 0.65 * z)
                if (u, v) not in seen:
                    seen[u, v] = g.within(inside) and not any(g.intersects(o) for o in O)
                if seen[u, v]:
                    clear = not any(g.intersects(o) for o in VIAS)
                    if clear or not best:
                        best = (e, u, v, g)
                    if clear:
                        break
            if best:
                OB[l].append(best[3].buffer(0.15))
                return best[1:3]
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
            if ok(l, g) and not any(g.intersects(o) for o in VIAS):
                OB[l].append(g.buffer(0.15))
                ST.append((l, t, a, c, 1.0))
                break
        else:
            print(n, 'no room for the text', t)
    left and print(n, 'without a printed number:', *sorted(left))
    for q in b.parts:
        start = len(p)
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
            f'(footprint "dragon:{q["ref"]}" (layer "{s}.Cu") (uuid "{U(n, q["ref"], "fp")}") (at {f(X)} {f(Y)}) (property "Reference" "{q["ref"]}" (at {f((TX.get(q["ref"]) or (q["x"], 0))[0] - q["x"])} {f(q["y"] - (TX.get(q["ref"]) or (0, q["y"]))[1])} 0) (layer "{s}.{"SilkS" if TX.get(q["ref"]) else "Fab"}") (uuid "{U(n, q["ref"], "r")}") {mir.replace("(size 1 1)", "(size %s %s)" % ((SZ.get((q["ref"], s, q["ref"]), 0.8),) * 2))}) (property "Value" "{q["val"]}" (at 0 {f(h / 2 + 1.1)} 0) (layer "{s}.Fab") (uuid "{U(n, q["ref"], "v")}") {mir}) (property "Footprint" "dragon:{q["ref"]}" (at 0 0 0) (layer "{s}.Fab") (uuid "{U(n, q["ref"], "f")}") {hid}) (property "Description" "{q["mpn"]}" (at 0 0 0) (layer "{s}.Fab") {hid}) (path "/{U(n, q["ref"], "sym")}") (attr {"smd" if smd else "through_hole"})'
        )
        p.append(
            f'(fp_rect (start {f(-w / 2)} {f(-h / 2)}) (end {f(w / 2)} {f(h / 2)}) (stroke (width 0.1) (type default)) (fill none) (layer "{s}.Fab") (uuid "{U(n, q["ref"], "o")}"))'
        )
        for ip, a in enumerate(q['pads']):
            net = a[2] or open_(q, a)
            net = f' (net {ni[net]} "{called(net)}")'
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
                p.append(f'(pad "{a[0]}" smd rect {at} (size {a[5][1]} {a[5][2]}) (layers "{s}.Cu" "{s}.Paste" "{s}.Mask"){net}{SM(b, q["ref"], a)}{f" (solder_paste_margin {-0.65 if q['fp'] == 'QFN64_9x9' else -0.2 if q['fp'] == 'HVSSOP8' else -0.25})" if a[1] == "EP" else ""}{u})')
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
        angle = -turn(q) if s == 'F' else 180 - turn(q)
        p.append(f'(model "${{KIPRJMOD}}/../models/{q["fp"]}.step" (offset (xyz 0 0 0)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 {angle}))))')
        write_footprint(library, q['ref'], '\n'.join(p[start:]), s)
    for i, (hx, hy, d, _) in enumerate(b.bores()):
        X, Y = K(hx, hy)
        p.append(
            f'(footprint "dragon:H{i + 1}" (layer "F.Cu") (uuid "{U(n, "H", i)}") (at {f(X)} {f(Y)}) (property "Reference" "H{i + 1}" (at 0 -2.4 0) (layer "F.Fab") (uuid "{U(n, "Hr", i)}") {ef % ""}) (property "Value" "M2" (at 0 2.4 0) (layer "F.Fab") (uuid "{U(n, "Hv", i)}") {ef % ""}) (attr exclude_from_pos_files exclude_from_bom board_only) (pad "" np_thru_hole circle (at 0 0) (size {d} {d}) (drill {d}) (layers "*.Cu" "*.Mask") (clearance {0.35 if i < len(b.holes) else 0.30}) (uuid "{U(n, "Hp", i)}")))'
        )
        write_footprint(library, f'H{i+1}', p[-1], 'F')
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
    for l in ('F', *b.inner, 'B'):
        p.append(
            f'(zone (net {ni["GND"]}) (net_name "GND") (layer "{l}.Cu") (uuid "{U(n, "z", l)}") (name "GND_{l}") (hatch edge 0.5) (connect_pads (clearance {b.pour})) (min_thickness {b.pour}) (filled_areas_thickness no) (fill yes (thermal_gap {b.pour}) (thermal_bridge_width 0.4) (smoothing fillet) (radius 0.3)) (polygon (pts {pts})))'
        )
    from shapely.ops import unary_union

    areas = []  # merge overlapping boxes of the same net
    for zn, zl in dict.fromkeys(z[:2] for z in b.zones):
        u = unary_union([box(*z[2:]) for z in b.zones if z[:2] == (zn, zl)]).simplify(0)
        areas += [(zn, zl, list(g.exterior.coords)[:-1]) for g in getattr(u, 'geoms', [u])]
    for i, (zn, zl, q) in enumerate(areas):
        pts = ' '.join(f'(xy {f(u)} {f(v)})' for u, v in (K(*c) for c in q))
        p.append(
            f'(zone (net {ni[zn]}) (net_name "{called(zn)}") (layer "{zl}.Cu") (uuid "{U(n, "pw", i)}") (name "{zn}") (hatch edge 0.5) (priority 1) (connect_pads yes (clearance {0.25})) (min_thickness {0.3}) (filled_areas_thickness no) (fill yes (thermal_gap 0.3) (thermal_bridge_width 0.5)) (polygon (pts {pts})))'
        )
    for i, a in enumerate(b.keep):
        q = [K(a[0], a[1]), K(a[2], a[1]), K(a[2], a[3]), K(a[0], a[3])]
        pts = ' '.join(f'(xy {f(u)} {f(v)})' for u, v in q)
        [
            p.append(
                f'(zone (net 0) (net_name "") (layer "{l}.Cu") (uuid "{U(n, "k", i, l)}") (name "KEEPOUT") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.25) (filled_areas_thickness no) (keepout (tracks not_allowed) (vias not_allowed) (pads allowed) (copperpour not_allowed) (footprints allowed)) (fill (thermal_gap 0.5) (thermal_bridge_width 0.5)) (polygon (pts {pts})))'
            )
            for l in (a[4] if a[4:] else 'FB')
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
    open(f'{out}/{name}.kicad_pcb', 'w').write('\n'.join(p).replace('dragon:', f'dragon-{n}:'))
    open(f'{out}/{name}.kicad_sch', 'w').write(schematic(n, name, root, out))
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
                            "min_via_diameter": b.via,
                            "min_via_annular_width": b.ring,
                            "min_hole_clearance": 0.28,
                            "min_hole_to_hole": 0.2,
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


# ---- schematic: blocks by function, drawn from the plans below. A plan only says where a part stands, what it is joined to comes from boards.py
G = 2.54
FONT = lambda z=1.27, x='': f'(effects (font (size {z} {z})){x})'
SUPPLY = {'+3V3', '+12V', 'VBUS_IN', 'VBUS', 'VMAIN', 'BOOST12', '+5V_PICO', 'VSYS', '+20V_L', '+20V_R', 'USB_5V', 'VIN20', 'VM', 'VBUCK', 'VENC', 'VDRV'}


def flat(kind, k):  # what is drawn between the two ends of a part that lies flat, k = -1 when its anode or plus is at the right; and the length of its legs
    turn = lambda *q: [(x * k, y) for x, y in q]
    if kind == 'C':
        return [[(-0.45, -1.9), (-0.45, 1.9)], [(0.45, -1.9), (0.45, 1.9)]], 3.36
    if kind == 'CP':
        return [[(-0.45, -1.9), (-0.45, 1.9)], [(0.45, -1.9), (0.45, 1.9)], turn((-2, 1.3), (-1, 1.3)), turn((-1.5, 0.8), (-1.5, 1.8))], 3.36
    if kind == 'L':
        return [[(-2.54 + 1.27 * i + 0.635 * (1 - math.cos(math.pi * j / 8)), 0.8 * math.sin(math.pi * j / 8)) for i in range(4) for j in range(9)]], 1.27
    box_ = [(-2.54, -0.9), (2.54, -0.9), (2.54, 0.9), (-2.54, 0.9), (-2.54, -0.9)]
    if kind in ('R', 'F'):
        return [box_] + ([[(-2.54, 0), (2.54, 0)]] if kind == 'F' else []), 1.27
    if kind == 'Y':
        return [[(-1.2, -1.6), (-1.2, 1.6)], [(1.2, -1.6), (1.2, 1.6)], [(-0.6, -1.4), (0.6, -1.4), (0.6, 1.4), (-0.6, 1.4), (-0.6, -1.4)]], 2.61
    bar = {'D': [(1.27, 1.27), (1.27, -1.27)], 'Z': [(1.9, 1.6), (1.27, 1.27), (1.27, -1.27), (0.64, -1.6)], 'S': [(0.7, 0.9), (0.7, 1.27), (1.27, 1.27), (1.27, -1.27), (1.84, -1.27), (1.84, -0.9)]}
    o = [turn((-1.27, 1.27), (-1.27, -1.27), (1.27, 0), (-1.27, 1.27)), turn(*bar.get(kind, bar['D'])), [(-1.27, 0), (1.27, 0)]]
    if kind == 'LED':
        for d in (0, 1):
            o += [turn((-0.3 + d, 1.5), (0.7 + d, 2.5)), turn((0.25 + d, 2.45), (0.7 + d, 2.5), (0.65 + d, 2.05))]
    return o, 2.54


def kind(q):
    r = q['ref'][0]
    if r == 'D':
        return 'LED' if q['fp'].startswith('LED') else 'Z' if 'SMBJ' in q['val'] else 'S'
    return 'CP' if r == 'C' and q['pads'][0][1] == '+' else r


FET = lambda x, y, p=False: [  # its gate at x, y - 2, drain up, source down
    [(x, y), (x + 1, y)], [(x + 1, y + 1.6), (x + 1, y - 1.6)], *[[(x + 1.6, y + v + 0.45), (x + 1.6, y + v - 0.45)] for v in (-1.3, 0, 1.3)],
    [(x + 1.6, y + 1.3), (x + 3.2, y + 1.3), (x + 3.2, y + 2.54)], [(x + 1.6, y - 1.3), (x + 3.2, y - 1.3), (x + 3.2, y - 2.54)], [(x + 1.6, y), (x + 3.2, y), (x + 3.2, y - 1.3)],
    [(x + 2.4, y + 0.4), (x + 3, y), (x + 2.4, y - 0.4)] if p else [(x + 2.4, y + 0.4), (x + 1.8, y), (x + 2.4, y - 0.4)],
]


class Sheet:
    def __init__(s, n):
        s.n, s.b = n, B[n]
        s.P = {q['ref']: q for q in s.b.parts}
        s.size = {}
        for q in s.b.parts:
            for a in q['pads']:
                s.size.setdefault(a[2], set()).add((q['ref'], a[0]))
        s.inline = set()  # nets that no terminal names: their name is written on a wire
        s.lib, s.done, s.out = [], set(), []
        s.ends = 0

    # -- what is drawn goes into s.op with the coordinates of its block, y down
    def line(s, *pts):
        for p, q in zip(pts, pts[1:]):
            if p != q:
                s.op.append(('wire', p, q))

    def see(s, *pts):
        s.ext += pts

    def terminal(s, x, y, net, way):  # way: l, r, u, d = where its text goes
        s.named.add(net)
        if net == 'GND' or net in SUPPLY:
            s.op.append(('power', x, y, net))
            s.see((x - 2, y - (0 if net == 'GND' else 5)), (x + max(2, 0.6 * len(net)), y + (3 if net == 'GND' else 0)))
        else:
            s.op.append(('label', x, y, net, way))
            w = 1.15 * len(net) + 3
            s.see((x, y), {'l': (x - w, y - 1), 'r': (x + w, y + 1), 'u': (x + 1, y - w), 'd': (x + 1, y + w)}[way])

    def two(s, ref, x, y, net, way):  # way r or l: flat, from x, y on; u or d: upright. Gives back the net of the other end
        q = s.P[ref]
        if ref in s.done:
            sys.exit(f'{s.n} {ref} twice in the plan')
        s.done.add(ref)
        a, c = q['pads'][0], q['pads'][-1]
        if kind(q) == 'Y':
            a, c = [z for z in q['pads'] if z[2] != 'GND']
        if a[2] != net:
            a, c = c, a
        if a[2] != net:
            sys.exit(f'{s.n} {ref} has no end at {net}')
        first, last = (a, c) if way in 'rd' else (c, a)  # at the left or at the top
        k = -1 if first[1] in 'K-' and first[1] else 1
        art, leg = flat(kind(q), k)
        up = way in 'ud'
        m = lambda p: (p[1], -p[0]) if up else p
        pins = [(first, *m((-3.81, 0)), 270 if up else 0, leg), (last, *m((3.81, 0)), 90 if up else 180, leg)]
        cx, cy = {'r': (x + 3.81, y), 'l': (x - 3.81, y), 'd': (x, y + 3.81), 'u': (x, y - 3.81)}[way]
        extra = [z for z in q['pads'] if kind(q) == 'Y' and z[2] == 'GND']
        for i, z in enumerate(extra):
            pins.append((z, -1.27 + 2.54 * i, -5.08, 90, 2.5))
        s.part(q, cx, cy, [[m(p) for p in l] for l in art], pins, False)
        t = 0.62 * 1.27 * max(len(ref), len(q['val']))
        if up:
            s.op += [('ref', ref, cx + 2.4, cy - 1.1, 'left'), ('val', ref, cx + 2.4, cy + 1.1, 'left')]
            s.see((cx - 2, cy - 3.81), (cx + 3 + 2 * t, cy + 3.81))
        else:
            v = 3.3 if kind(q) == 'LED' else 2.6
            s.op += [('ref', ref, cx, cy - v, ''), ('val', ref, cx, cy + 2.6, '')]
            s.see((cx - t, cy - v - 1), (cx + t, cy + 3.5))
        if extra:
            s.line((cx - 1.27, cy + 5.08), (cx + 1.27, cy + 5.08))
            s.terminal(cx - 1.27, cy + 5.08, 'GND', 'd')
        return c[2]

    def part(s, q, cx, cy, art, pins, names, size=None):
        poly = f'(rectangle (start 0 0) (end {f(size[0])} {f(-size[1])}) (stroke (width 0.2) (type default)) (fill (type none))) ' if size else ''
        poly += ' '.join(f'(polyline (pts {" ".join(f"(xy {f(u)} {f(v)})" for u, v in l)}) (stroke (width 0.2) (type default)) (fill (type none)))' for l in art if l)
        ln = 'dragon:' + q['ref']
        s.lib.append(
            f'(symbol "{ln}" {"" if names else "(pin_numbers hide) "}(pin_names (offset {"0.8" if names else "0"}){"" if names else " hide"}) (exclude_from_sim no) (in_bom yes) (on_board yes) (property "Reference" "{q["ref"].rstrip("0123456789")}" (at 0 0 0) {FONT()}) (property "Value" "{q["val"]}" (at 0 0 0) {FONT()}) (property "Footprint" "dragon:{q["ref"]}" (at 0 0 0) {FONT(x=" hide")}) (property "Datasheet" "" (at 0 0 0) {FONT(x=" hide")}) (property "Description" "{q["mpn"]}" (at 0 0 0) {FONT(x=" hide")}) (symbol "{q["ref"]}_0_1" {poly}) (symbol "{q["ref"]}_1_1" '
            + ' '.join(f'(pin {pin_type(s.n, q["ref"], a)} line (at {f(x)} {f(y)} {r}) (length {f(l)}) (name "{a[1]}" {FONT()}) (number "{a[0]}" {FONT(1)}))' for a, x, y, r, l in pins)
            + '))'
        )
        s.op.append(('part', q, cx, cy, [a[0] for a, *_ in pins]))
        for a, x, y, *_ in pins:
            s.hit.append((round(cx + x, 2), round(cy - y, 2)))
            s.drawn.setdefault(a[2], set()).add((q['ref'], a[0]))

    # -- a row: from x, y on to the right (k = 1) or to the left; "R1" lies in it, "vC1" hangs from it, "^R2" stands on it
    def need(s, net, row, named):  # lines free above and below
        up, dn = (0, 0)
        for t in row.split():
            up, dn = max(up, 5 if t[0] == '^' else 1 if t[0] != 'v' else 0), max(dn, 5 if t[0] == 'v' else 1 if t[0] != '^' else 0)
            if t[0] == '^' and s.other(t[1:], net) not in SUPPLY:
                up = max(up, 4 + math.ceil((1.15 * len(s.other(t[1:], net)) + 3) / G))
            if t[0] not in '^v':
                net = s.other(t, net)
        return up, dn

    def other(s, ref, net):
        a = [z[2] for z in s.P[ref]['pads']]
        return a[-1] if a[0] == net else a[0]

    def row(s, x, y, k, net, row, named=False, own=()):
        T = row.split()
        node = set(own)
        begin = x
        i = 0

        def close(last):  # the name of a net, when parts elsewhere hang on it as well
            nonlocal named, x
            if s.size[net] - node and not named:
                if last:
                    if net == 'GND' or net in SUPPLY:
                        s.line((x, y), (x + k * G, y))
                        x += k * G
                    s.terminal(x, y, net, 'r' if k > 0 else 'l')
                else:
                    s.terminal(x, y, net, 'u')
            elif not named and net in s.inline and net not in s.named:
                w = math.ceil((1.15 * len(net) + 1) / G) * G
                end = k > 0 and last  # the name holds the open end of the wire
                s.op.append(('name', x + w if end else x if k > 0 else x - w, y, net, end))
                s.named.add(net)
                s.see((x, y - 2))
                s.line((x, y), (x + k * w, y))
                x += k * w

        for t in T:
            rest = T[T.index(t) + 1 :]
            if t[0] in '^v':
                w = math.ceil((2.4 + 1.1 * max(len(t) - 1, len(s.P[t[1:]]['val']))) / G) * G  # its text stands at its right
                d = G if k > 0 else w + G
                s.line((x, y), (x + k * d, y))
                x += k * d
                far = s.two(t[1:], x, y, net, 'u' if t[0] == '^' else 'd')
                node |= {(t[1:], z[0]) for z in s.P[t[1:]]['pads'] if z[2] == net}
                s.terminal(x, y + (-7.62 if t[0] == '^' else 7.62), far, 'u' if t[0] == '^' else 'd')
                if k > 0 and (rest or s.size[net] - node and not named):
                    s.line((x, y), (x + w, y))
                    x += w
            else:
                node |= {(t, z[0]) for z in s.P[t]['pads'] if z[2] == net}
                close(False)
                s.line((x, y), (x + k * G, y))
                x += k * G
                net = s.two(t, x, y, net, 'r' if k > 0 else 'l')
                x += k * 7.62
                named, node = False, {(t, z[0]) for z in s.P[t]['pads'] if z[2] == net}
                if rest or net in s.inline:
                    s.line((x, y), (x + k * G, y))
                    x += k * G
        if s.size[net] - node and not named or net in s.inline:
            if x == begin and (net == 'GND' or net in SUPPLY):
                pass
            close(True)

    # -- a box with its legs in the order of the plan, "SW: L1 vC2" gives a leg a row of its own
    def chip(s, ref, left, right, art=None, wide=0, level=False):
        q = s.P[ref]
        s.done.add(ref)
        by = {}
        for a in {z[0]: z for z in q['pads']}.values():
            by.setdefault(a[1], []).append(a)
        sides = []
        for side in (left, right):
            groups = []  # legs of one net next to each other share a wire
            for e in side:
                nm, _, row = e.partition(':')
                gap = nm.startswith('_')
                pads = by.pop(nm.strip(' ').lstrip('_'), None)
                if pads is None:
                    sys.exit(f'{s.n} {ref} has no leg {nm}, left: {list(by)}')
                for a in pads:
                    if groups and groups[-1][0] == a[2] is not None and not gap and not (row and groups[-1][2]):
                        groups[-1][1].append(a)
                        groups[-1][2] = groups[-1][2] or row.strip()
                    else:
                        groups.append([a[2], [a], row.strip(), gap])
                    row, gap = '', False
            y, low, at = 0, 0, []
            for net, pads, row, gap in groups:
                up, dn = s.need(net, row, False) if row else (0, 0)
                if not row and net:
                    up, dn = (2, 0) if net in SUPPLY else (0, 2) if net == 'GND' else (0, 0)
                top = low + 1 + up + (1 if gap else 0)
                end = top + len(pads) - 1
                at.append((net, pads, row, top, end))
                low = end + dn
            sides.append((at, low))
        if by:
            sys.exit(f'{s.n} {ref}: legs not in the plan: {list(by)}')
        if level:
            sides = [([(*u[:3], max(u[3], v[3]), max(u[4], v[4])) for u, v in zip(sides[i][0], sides[1 - i][0])], 0) for i in (0, 1)]
        rows = max(max((a[4] for a in at), default=0) for at, _ in sides)
        w = [max((len(z[1]) for a in at for z in a[1]), default=0) for at, _ in sides]
        W = max(4 * G, G * math.ceil((1.05 * (w[0] + w[1]) + 3 + wide) / G), G * math.ceil(1.0 * len(q['val']) / G))
        W = W if round(W / G) % 2 == 0 else W + G
        H = (rows + 1) * G
        s.op += [('ref', ref, 0, -2.6 if q['val'] else -1, 'left'), ('val', ref, 0, -0.9, 'left')]
        s.see((0, -4), (W, H))
        pins = []
        for j, (at, _) in enumerate(sides):
            for net, pads, row, top, end in at:
                for i, a in enumerate(pads):
                    pins.append((a, -G if j == 0 else W + G, -(top + i) * G, 0 if j == 0 else 180, G))
        s.part(q, 0, 0, art(W, H, {a[1]: -y for a, x, y, *_ in pins}) if art else [], pins, True, (W, H))
        for j, (at, _) in enumerate(sides):
            k = 1 if j else -1
            x = W + G if j else -G
            for net, pads, row, top, end in at:
                own = {(ref, a[0]) for a in pads}
                for i in range(top, end):
                    s.line((x, i * G), (x, (i + 1) * G))
                if net is None:
                    s.op.append(('open', x, top * G))
                    s.see((x + k, top * G))
                    continue
                if row:
                    s.row(x, (end if 'v' in row and '^' not in row else top) * G, k, net, row, own=own)
                elif s.size[net] - own or net in SUPPLY or net == 'GND':
                    yy = (end if net == 'GND' else top) * G
                    if net == 'GND' or net in SUPPLY:
                        s.line((x, yy), (x + k * G, yy))
                        s.terminal(x + k * G, yy, net, 'd')
                    else:
                        s.terminal(x, yy, net, 'r' if j else 'l')
                elif len(own) > 1:  # legs of one chip joined only to each other
                    s.terminal(x, top * G, net, 'r' if j else 'l')
                else:
                    s.line((x, top * G), (x + k * G, top * G))

    def fet(s, ref, gate='', drain='', source=''):
        q = s.P[ref]
        s.done.add(ref)
        a = {z[1]: z for z in q['pads']}
        s.part(q, 0, 0, FET(-1.93, 0), [(a['G'], -5.08, 0, 0, 2.88), (a['D'], 1.27, 5.08, 270, 2.54), (a['S'], 1.27, -5.08, 90, 2.54)], False)
        s.op += [('ref', ref, 3.2, -1, 'left'), ('val', ref, 3.2, 1.2, 'left')]
        s.see((-5, -5), (3.5 + 1.1 * len(q['val']), 5))
        s.row(-5.08, 0, -1, a['G'][2], gate, own={(ref, 'G'), (ref, a['G'][0])})
        for nm, y, row in (('D', -5.08, drain), ('S', 5.08, source)):
            net, own = a[nm][2], {(ref, a[nm][0])}
            if row:
                s.row(1.27, y, 1, net, row, own=own)
            else:
                s.terminal(1.27, y, net, 'u' if nm == 'D' and net not in SUPPLY else 'd')

    # -- one item of a plan in coordinates of its own
    def item(s, it):
        s.op, s.ext, s.hit = [], [], []
        if isinstance(it, str):
            net, _, row = it.partition(':')
            up, dn = s.need(net, row, True)
            s.terminal(0, 0, net, 'l')
            s.row(0, 0, 1, net, row.strip(), named=True, own=())
        elif it[0] == 'fet':
            s.fet(*it[1:])
        else:
            s.chip(*it)
        xs, ys = [p[0] for p in s.ext], [p[1] for p in s.ext]
        for o in s.op:
            if o[0] == 'wire':
                xs += [o[1][0], o[2][0]]
                ys += [o[1][1], o[2][1]]
        r = lambda v, g=G: math.floor(v / g) * g
        return s.op, s.hit, (r(min(xs)), r(min(ys)), -r(-max(xs)), -r(-max(ys)))

    def plan(s, blocks):
        s.lib, s.done, s.named, s.drawn, s.sheet = [], set(), set(), {}, []
        made = []
        for title, *columns in blocks:
            cx, deep, ops = 2 * G, 0, []
            for col in columns:
                cy, w = 4 * G, 0
                for it in col:
                    op, hit, (a, b_, c, d) = s.item(it)
                    ops.append((op, hit, cx - a, cy - b_))
                    cy += d - b_ + G
                    w = max(w, c - a)
                cx += w + 2 * G
                deep = max(deep, cy)
            made.append((title, ops, math.ceil(max(cx, 1.75 * len(title) + 8) / G) * G, deep))
        for s.paper, w, h in (('A4', 297, 210), ('A3', 420, 297), ('A2', 594, 420), ('A1', 841, 594)):
            x, y, broad, s.sheet = 8 * G, 8 * G, 0, []
            for title, ops, bw, bh in made:
                if y > 8 * G and y + bh > h - 18 - (32 if x + bw > w - 130 else 0):
                    x, y, broad = x + broad + 2 * G, 8 * G, 0
                s.sheet += [(op, hit, x + a, y + b_) for op, hit, a, b_ in ops] + [([('frame', x, y, x + bw, y + bh, title)], [], 0, 0)]
                y += bh + 2 * G
                broad = max(broad, bw)
            if x + broad < w - 14 and max(b[3] for b in made) < h - 40:
                break


def sheet(n):
    s = Sheet(n)
    s.plan(PLAN[n])
    s.inline = {k for k in s.size if k and k not in s.named and len(s.size[k]) > 1}
    s.plan(PLAN[n])
    return s


def schematic(n, name, root, out):
    s = sheet(n)
    left = [q['ref'] for q in s.b.parts if q['ref'] not in s.done]
    if left:
        sys.exit(f'{n}: not in the plan: {left}')
    nameless = {k for k in s.size if k and k not in s.named and len(s.size[k]) > 1}
    if nameless:
        sys.exit(f'{n}: nets without a name: {nameless}')
    o, labels, pw = [], 0, {}
    for op, hit, dx, dy in s.sheet:
        t = lambda p: (round(p[0] + dx, 2), round(p[1] + dy, 2))
        many = {}
        for p in hit:
            many[p] = many.get(p, 0) + 1
        for a in op:
            if a[0] == 'wire':
                for p in a[1:]:
                    p = (round(p[0], 2), round(p[1], 2))
                    many[p] = many.get(p, 0) + 1
        for p, c in many.items():
            if c > 2:
                x, y = t(p)
                o.append(f'(junction (at {f(x)} {f(y)}) (diameter 0) (color 0 0 0 0) (uuid "{U(n, "j", x, y)}"))')
        txt = {(a[0], a[1]): a for a in op if a[0] in ('ref', 'val')}
        for a in op:
            i = len(o)
            if a[0] == 'wire':
                (x, y), (u, v) = t(a[1]), t(a[2])
                o.append(f'(wire (pts (xy {f(x)} {f(y)}) (xy {f(u)} {f(v)})) (stroke (width 0) (type default)) (uuid "{U(n, "w", i)}"))')
            elif a[0] == 'open':
                x, y = t(a[1:])
                o.append(f'(no_connect (at {f(x)} {f(y)}) (uuid "{U(n, "nc", i)}"))')
            elif a[0] == 'label':
                x, y = t(a[1:3])
                labels += 1
                r, j = {'r': (0, 'left'), 'l': (180, 'right'), 'u': (90, 'left'), 'd': (270, 'right')}[a[4]]
                o.append(f'(global_label "{a[3]}" (shape passive) (at {f(x)} {f(y)} {r}) (fields_autoplaced yes) {FONT(x=f" (justify {j})")} (uuid "{U(n, "lab", i)}"))')
            elif a[0] == 'name':
                x, y = t(a[1:3])
                labels += 1
                o.append(f'(label "{a[3]}" (at {f(x)} {f(y)} {180 if a[4] else 0}) (fields_autoplaced yes) {FONT(x=f" (justify {'right' if a[4] else 'left'} bottom)")} (uuid "{U(n, "name", i)}"))')
            elif a[0] == 'power':
                x, y = t(a[1:3])
                net = a[3]
                pw[net] = 1
                k = len(o)
                o.append(
                    f'(symbol (lib_id "power:{net}") (at {f(x)} {f(y)} 0) (unit 1) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) (uuid "{U(n, "p", k)}") (property "Reference" "#PWR{k}" (at {f(x)} {f(y)} 0) {FONT(x=" hide")}) (property "Value" "{net}" (at {f(x)} {f(y + (3.8 if net == "GND" else -3.4))} 0) {FONT(x=" hide" if net == "GND" else "")}) (property "Footprint" "" (at {f(x)} {f(y)} 0) {FONT(x=" hide")}) (property "Datasheet" "" (at {f(x)} {f(y)} 0) {FONT(x=" hide")}) (pin "1" (uuid "{U(n, "pp", k)}")) (instances (project "{name}" (path "/{root}" (reference "#PWR{k}") (unit 1)))))'
                )
            elif a[0] == 'part':
                q, (x, y) = a[1], t(a[2:4])
                r = q['ref']
                place = lambda z: (lambda e, p: f'(at {f(p[0])} {f(p[1])} 0) {FONT(x=f" (justify {e[4]})" if e[4] else "")}')(txt[z, r], t(txt[z, r][2:4]))
                o.append(
                    f'(symbol (lib_id "dragon:{r}") (at {f(x)} {f(y)} 0) (unit 1) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) (uuid "{U(n, r, "sym")}") (property "Reference" "{r}" {place("ref")}) (property "Value" "{q["val"]}" {place("val")}) (property "Footprint" "dragon:{q["ref"]}" (at {f(x)} {f(y)} 0) {FONT(x=" hide")}) (property "Datasheet" "" (at {f(x)} {f(y)} 0) {FONT(x=" hide")}) (property "Description" "{q["mpn"]}" (at {f(x)} {f(y)} 0) {FONT(x=" hide")}) '
                    + ' '.join(f'(pin "{z}" (uuid "{U(n, r, z, "pin")}"))' for z in a[4])
                    + f' (instances (project "{name}" (path "/{root}" (reference "{r}") (unit 1)))))'
                )
            elif a[0] == 'frame':
                x, y, u, v, ti = a[1:]
                o.append(f'(rectangle (start {f(x)} {f(y)}) (end {f(u)} {f(v)}) (stroke (width 0.15) (type dash)) (fill (type none)) (uuid "{U(n, "fr", i)}"))')
                o.append(f'(text "{ti}" (exclude_from_sim no) (at {f(x + G)} {f(y + G * 1.2)} 0) (effects (font (size 2.2 2.2) (thickness 0.35) bold) (justify left)) (uuid "{U(n, "ti", i)}"))')
    lib = list(s.lib)
    for net in pw:
        art = '(polyline (pts (xy 0 0) (xy 0 -1.27) (xy 1.27 -1.27) (xy 0 -2.54) (xy -1.27 -1.27) (xy 0 -1.27)) (stroke (width 0.2) (type default)) (fill (type none)))' if net == 'GND' else '(polyline (pts (xy -0.762 1.27) (xy 0 2.54) (xy 0.762 1.27)) (stroke (width 0.2) (type default)) (fill (type none))) (polyline (pts (xy 0 0) (xy 0 2.54)) (stroke (width 0.2) (type default)) (fill (type none)))'
        lib.append(
            f'(symbol "power:{net}" (power) (pin_numbers hide) (pin_names (offset 0) hide) (exclude_from_sim no) (in_bom yes) (on_board yes) (property "Reference" "#PWR" (at 0 0 0) {FONT(x=" hide")}) (property "Value" "{net}" (at 0 3.4 0) {FONT()}) (property "Footprint" "" (at 0 0 0) {FONT(x=" hide")}) (property "Datasheet" "" (at 0 0 0) {FONT(x=" hide")}) (symbol "{net}_0_1" {art}) (symbol "{net}_1_1" (pin power_in line (at 0 0 {270 if net == "GND" else 90}) (length 0) (name "{net}" {FONT()}) (number "1" {FONT()}))))'
        )
    lib = [item.replace('power:', 'dragon:') for item in lib]
    symbols = '\n'.join(item.replace('(symbol "dragon:', '(symbol "') for item in lib).replace('dragon:', f'dragon-{n}:')
    Path(out, f'dragon-{n}.kicad_sym').write_text(f'(kicad_symbol_lib (version 20231120) (generator "dragon")\n{symbols}\n)\n')
    print(f'{n} schematic on {s.paper}, {labels} labels')
    sch = f'(kicad_sch (version 20231120) (generator "eeschema") (generator_version "8.0") (uuid "{root}") (paper "{s.paper}") (title_block (title "{s.b.title}")) (lib_symbols ' + '\n'.join(lib) + ')\n' + '\n'.join(o) + '\n(sheet_instances (path "/" (page "1"))))'

    return sch.replace('power:', 'dragon:').replace('dragon:', f'dragon-{n}:')


def button(W, H, y):  # a lit button: its contact above, its lamp below
    a, b, m = -y['NO1'], -y['LED+'], W / 2
    return [[(5.4, a), (m - 1.5, a), (m + 1.6, a + 1.6)], [(m + 1.5, a), (W - 5.4, a)], [(5.8, b), (m - 1.2, b)], [(m - 1.2, b + 1.2), (m - 1.2, b - 1.2), (m + 1.2, b), (m - 1.2, b + 1.2)], [(m + 1.2, b + 1.2), (m + 1.2, b - 1.2)], [(m + 1.2, b), (W - 5.6, b)]]


def lit(b, ref, row, lamp=''):
    gnd = next(a[1] for a in next(q for q in B[b].parts if q['ref'] == ref)['pads'] if a[2] == 'GND')
    return (ref, [gnd, 'LED+'], [f'{"NO1" if gnd == "NO2" else "NO2"}: {row}', f'LED-: {lamp}'], button, 8, True)


BUTTONS = lambda ks: [lit('panel', f'SW{k}', f'^R{k} vC{k + 10} R{k + 20}') for k in ks]
KNOB = lambda k: (f'SW{k}', ['C', 'S2', 'M1', 'M2'], [f'A: R{k}1 vC{k}1', f'B: R{k}2 vC{k}2', f'S1: R{k}3 vC{k}3'])
IDC16 = ['3V3', 'GND', 'CLK', 'DIN', 'DC', 'CS', 'RST', 'BL', '_LIGHT_A', 'LIGHT_B', 'LIGHT_SW', '_MENU_A', 'MENU_B', 'MENU_SW']
BUS_ = ['20V', '12V', 'RUN1', 'RUN2', '_A', 'B', 'GND']


def half(q, shunt, first):  # a half bridge: transistor 1 or 2 of the pair is the lower one
    lo, hi = ('1', '2') if first else ('2', '1')
    return (q, [f'G{hi}', f'_G{lo}'], [f'D{hi}', f'_S{hi}', f'D{lo}', f'S{lo}: v{shunt}'], lambda W, H, y: FET(W / 2 - 2, -y[f'G{hi}']) + FET(W / 2 - 2, -y[f'G{lo}']))


PLAN = {
    'lid': [('Plug to the lever board', [('J1', [], ['12V', 'IN1', 'IN2', 'IN3', '_LED1', 'LED2', 'LED3', 'GND'])]), ('Three lit buttons', [lit('lid', f'SW{k}', '') for k in (1, 2, 3)])],
    'panel': [
        ('Plug to the main board', [('J1', [], ['12V', '3V3', 'SDA', 'SCL', 'INT', 'GND'])]),
         ('Reads the buttons', [('U1', ['VDD: vC1 vC4', 'RESET', '_SCL', 'SDA', 'INTA', 'INTB', '_A0', 'A1', 'A2', 'VSS', '_NC1', 'NC2'], ['GPA0', 'GPA1', 'GPA2', 'GPA3', 'GPA4', 'GPA5', 'GPA6', 'GPA7', '_GPB0', 'GPB1', 'GPB2', 'GPB3', 'GPB4', 'GPB5', 'GPB6', 'GPB7'])]),
         ('Lamps, left half', [('U2', ['VCC: vC2', 'RESET', 'A2', '_SCL', 'SDA', '_A0', 'A1', 'A3', 'GND', '_NC'], ['OUT0', 'OUT2', 'OUT3', 'OUT4', 'OUT5', 'OUT7', '_OUT1', 'OUT6'])]),
         ('Lamps, right half', [('U3', ['VCC: vC3', 'RESET', 'A0', 'A2', '_SCL', 'SDA', '_A1', 'A3', 'GND', '_NC'], ['OUT0', 'OUT2', 'OUT3', 'OUT4', 'OUT5', 'OUT7', '_OUT1', 'OUT6']), '+3V3: R71 D11']),
        ('Twelve lit buttons, in the rows of the panel', BUTTONS((9, 5, 1)), BUTTONS((10, 6, 2)), BUTTONS((11, 7, 3)), BUTTONS((12, 8, 4)))
    ],
    'main': [
        ('Charger: USB-C, 20 V', [('J1', [], ['VBUS: vD3 F1 vC15', '_CC1', 'CC2', '_D+', 'D-', 'SBU1', 'SBU2', '_GND', 'SHELL']), ('D4', ['K1', 'K2'], ['A'])]),
         ('Asks the charger for 20 V', [('U1', ['CC1', 'CC1DB', '_CC2', 'CC2DB', '_SCL', 'SDA', '_RESET', 'ADDR0', 'ADDR1', 'GND', 'EP', '_NC'], ['VDD', 'VSYS: vC14', 'VBUS_VS_DISCH: R2 vC20 R1', 'VREG_2V7: vC1', 'VREG_1V2: vC2', 'VBUS_EN_SNK', '_DISCH', 'ATTACH', 'A_B_SIDE', 'ALERT', 'GPIO', 'POWER_OK2', 'POWER_OK3'])]),
         ('Main switch', [('Q2', ['S', 'G: ^R5 ^C18 ^C19 R6'], ['D'], lambda W, H, y: FET(W / 2 - 2, -H / 2, True)), 'VBUS: R3 vR4 vC16']),
        ('12 V for the lamps', [('U3', ['VIN: vC4 vC5', 'EN: ^R7 vR8 vC36', 'VCC: vC6', 'RT', 'GND'], ['VOUT: vC7 vC8', 'FB: ^R9 vR10', 'PGOOD: ^R17 vR35', '_SW', 'BOOT']), 'BOOST12: D6']),
         ('5 V for the Pico', [('U2', ['VIN: vC3 vC24', 'EN', 'VCC: vC21', 'RT', 'GND'], ['VOUT: vC10 vC11', 'FB: ^R12 vR13', '_SW', 'BOOT', 'PGOOD']), '+5V_PICO: vD5 D1 vC60']),
        ('Switch and fuse of the lamps', [('U4', ['VS: vC17', 'DIAG_EN', 'IN: R36 vR18', 'CL: vR14 vR16', 'DELAY: ^R15', 'GND', 'EP'], ['OUT', 'FAULT: ^R20'])]),
         ('Pico', [('A1', ['GP0', 'GP1', 'GP2', 'GP6', 'GP8', 'GP9', '_GP16', 'GP17', 'GP18', '_GP4', 'GP5', 'GP3', '_GP14', 'GP15', '_GP20', 'GP21', 'GP22', '_GP7', 'GP28', '_GP19', 'RUN', 'VREF', '3V3_EN', 'VBUS'], ['VSYS', '3V3: vC61', 'GP26: R37', 'GP27: R38', 'GP10', 'GP11', 'GP12', 'GP13', '_GND', 'AGND'])]),
         ('Resistors that hold the lines', ['+3V3: R21', '+3V3: R22', '+3V3: R27', '+3V3: R30', 'RUN1: R23', 'RUN2: R24'], [('RN2', ['1', '2', '3', '4'], ['8', '7', '6', '5'])]),
        ('Computer: USB-C, data only', [('J4', [], ['VBUS: vC28 R33 vR34', 'CC1: vR31', 'CC2: vR32', '_D+', 'D-', 'SBU1', 'SBU2', '_GND', 'SHELL'])], [('U5', ['IO2', 'IO3', '_IO1', 'IO4'], ['VBUS: vC31', 'GND']), ('X1', [], ['D+']), ('X2', [], ['D-'])]),
         ('microSD card', [('J8', [], ['VDD: vC32 vC33', 'CS', 'CLK', 'DI', 'DO', 'DAT1', 'DAT2', '_DET_A', 'DET_B', '_VSS', 'SHELL'])], [('U10', ['IO1', 'IO2', '_IO3', 'IO4'], ['VBUS', 'GND']), ('RN1', ['1', '2', '3', '4'], ['8', '7', '6', '5'])], ['PICO_CLK: R47', 'PICO_DIN: R48']),
         ('3.3 V for the card', [('U9', ['IN: vC34', 'GND'], ['OUT: vC35', 'TAB'])]),
         ('Reports of the supply', [('U8', ['VCC: vC30', '_SCL', 'SDA', 'INT', '_A0', 'A1', 'A2', 'GND'], ['P1', 'P3', 'P4', '_P0', 'P2', 'P5', 'P6', 'P7'])]),
         ('Control lamps', ['VMAIN: R71 D11', 'BOOST12: R72 D12', '+5V_PICO: R73 D13', '+3V3: R74 D14']),
        ('Lever modules, left side', [('J2', ['20V: F2', '12V', 'RUN1: R50', 'RUN2: R60', '_A', 'B', 'GND'], [])], [('U6', ['VCC: vC40', '_R', 'RE', 'DE', 'D', 'GND'], ['A', 'B']), 'RS_A0: R40']),
         ('Lever modules, right side', [('U7', ['VCC: vC41', '_R', 'RE', 'DE', 'D', 'GND'], ['A', 'B']), 'RS_A1: R41'], [('J7', [], ['20V: F3', '12V', 'RUN1: R51', 'RUN2: R61', '_A', 'B', 'GND'])]),
         ('Display and knobs', [('J6', [], IDC16)]), ('Button panel', [('J5', [], ['12V', '3V3', 'SDA', 'SCL', 'INT', 'GND'])])
    ],
    'lever': [
        ('Ribbons: 20 V, 12 V and RS-485', [('J1', [], BUS_)], [('J2', [], BUS_)]),
         ('Fuse of the module, 0.5 A', [('U6', ['IN: vC24', 'UVLO: ^R6 vR7', 'SHDN', '_OVP', 'RTN', 'GND', 'EP'], ['OUT: vC27 vD1', 'ILIM: vR8', 'dVdT: vC25', 'FLT'])]),
         ('3.3 V', [('U5', ['IN: vC23', 'GND'], ['OUT: vC22', 'TAB'])]),
         ('RS-485', [('U4', ['VCC: vC26', '_R', 'RE: vR9', 'DE', 'D', 'GND'], ['A', 'B'])]),
        ('Motor chip', [('U1', ['VSA: vC14 vC15', 'WAKE', 'VS: vC16', 'VCC_IO: vC19', 'DRV_EN', '1V8: vC18', 'A1V8: vC17', '_GPIO7', 'GPIO6', 'GPIO8', 'RSTN', 'FAULTN', 'GPIO0', 'GPIO1', '_GPIO17', 'GPIO13', 'GPIO14', 'AIN3', '_GPIO11', 'GPIO12', '_GPIO10', 'GPIO15', 'GPIO16', 'GPIO2', 'GPIO3', 'GPIO4', 'GPIO9', 'GPIO18', '_GND', 'GNDP', 'GNDA', 'EP', '_DNC1', 'DNC2'],
             ['SW: L1 vC9 vC10', 'VBUCK: vC13', 'VEXT1: vC20', 'VEXT2: vC21', 'VDRV: vC12', 'CPO: C11', 'CPI', 'BS_UX1: C3', 'HS_UX1', 'BM_UX1', 'LS_UX1', 'CSP0', 'CSN0', 'BS_VX2: C4', 'HS_VX2', 'BM_VX2', 'LS_VX2', 'CSP1', 'CSN1', 'BS_WY1: C5', 'HS_WY1', 'BM_WY1', 'LS_WY1', 'CSP2', 'CSN2', 'BS_Y2: C6', 'HS_Y2', 'BM_Y2', 'LS_Y2', 'CSP3', 'CSN3'])]),
         ('Coil A', [half('Q1', 'R1', True), half('Q2', 'R2', False)], ), ('Coil B', [half('Q3', 'R3', True), half('Q4', 'R4', False), ('fet', 'Q8'), 'Y2: D2']),
         ('Motor and brake resistor', [('J4', [], ['A+', 'A-', '_B+', 'B-']), 'VM: vC7 vC8', ('U7', ['VCC: vC36', '1A: vR41', '2A', 'GND'], ['1Y', '2Y']), ('fet', 'Q10', 'vR44', 'R43 R42 R45')]),
        ('Encoder of the motor', [('J5', [], ['5V: vC2', 'A+', 'A-', '_B+', 'B-', '_Z+', 'Z-', '_GND'])], [('U3', ['VCC: vC1', 'G', '4A', '_3A', '3B', '_1A', '1B', '_2A', '2B', '_4B', '/G', 'GND'], ['3Y', '1Y', '2Y', '4Y'])]),
         ('Crystal, reset, memory', ['XIN: vC29 Y1 vC33', ('SW1', ['1', '2'], ['ON1: R33 vC28', 'ON2']), ('U8', ['VCC: vC35', '_SDA: ^R26', 'SCL: ^R27', '_E0', 'E1', 'E2', 'WC', 'VSS'], [])]),
         ('Motor temperature', [('J6', [], ['3V3', 'NTC: R30 vR31 vC34'])]),
         ('Control lamps', ['VIN20: R71 D11', '+3V3: R72 D12', '+3V3: R73 D13', 'DE: R74 D14']),
        ('Three lit buttons', [('J3', ['12V', 'IN1', 'IN2', 'IN3', '_LED1', 'LED2', 'LED3', 'GND'], [])], ['+3V3: R20 vC30 R23', '+3V3: R21 vC31 R24', '+3V3: R22 vC32 R25']),
         ('Lamps of the buttons and their glow', [('fet', 'Q5', 'vR34'), ('fet', 'Q6', 'vR35')], [('fet', 'Q7', 'vR36'), ('fet', 'Q9', 'vR40')], ['OUT1: R37', 'OUT2: R38', 'OUT3: R39'])
    ],
    'knobs': [
        ('Plug to the main board', [('J1', [], IDC16)]), ('Buffer of the display lines', [('U1', ['1A', '2A', 'GND'], ['VCC: vC1 vC2', '1Y: R1', '2Y: R2']), '+3V3: R71 D11']), ('Display', [('J2', [], ['VCC', 'CLK', 'DIN', 'DC', 'CS', 'RST', 'BL', 'GND'])]),
        ('Upper knob: LIGHTS', [KNOB(1)]), ('Lower knob: MENU', [KNOB(2)])
    ],
}


if __name__ == '__main__':
    export(sys.argv[1], int(sys.argv[2]), sys.argv[3])
