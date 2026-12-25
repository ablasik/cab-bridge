#!/usr/bin/env python3
"""The project is the document: fills the generated parts of the *.md files from the boards, the cables and the model.
docs.py writes them, docs.py --check fails when a file no longer matches the project or when a cable is not 1:1."""

import csv, json, os, re, sys
from collections import Counter

H = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, H + '/pcb/src')
sys.dont_write_bytecode = True
from boards import B, CABLES, FLAT, plug

load = lambda f: json.load(open(f'{H}/{f}'))
PARTS, BODIES, LEN = load('parts.json'), load('cad/bodies.json'), load('cad/lengths.json')
MODULE = {'main': 'control', 'knobs': 'control', 'power': 'control', 'node': 'lever', 'lid': 'lever', 'sensor': 'lever', 'haptic': 'lever', 'haptic-sensor': 'lever'}
EACH = {'haptic-sensor': 2}  # boards of one kind in a module
faults = []
for c in CABLES:
    if str(len(c[5].split())) not in load('parts.json')['housings']:
        sys.exit(f'cable {c[0]}: no housing with {len(c[5].split())} contacts in parts.json')
    for b, j in ((c[1], c[2]), (c[3], c[4])):
        if j and len(pads_ := plug(b, j)['pads']) != len(c[5].split()):
            faults.append(f'cable {c[0]}: {b} {j} has {len(pads_)} contacts')


def table(head, rows):
    return '\n'.join('| ' + ' | '.join(map(str, r)) + ' |' for r in [head, ['---'] * len(head), *rows])


def pads(b, ref):
    return plug(b, ref)['pads']


def net(p):
    return (p[2] or f'({p[1]}, open)').replace('+5V_PICO', '+5 V').replace('+3V3', '+3.3 V').replace('+12V', '+12 V')


def same(a, b):  # the two ends of a cable carry the same signal, whatever the net is called on each board
    key = lambda p: re.sub(r'(_S|0|1)$', '', p[2] or p[1]).replace('+5V_PICO', '5V').replace('+', '')
    return a[2] is None or b[2] is None or key(a) == key(b) or (a[1], b[1]) in LID


LID = {(f'{k}{i}', f'{k}{i}') for k in ('IN', 'LED') for i in (1, 2, 3)}


def pins():
    P = {p[1]: p[2] for p in pads('main', 'A1') if re.match(r'GP\d', p[1])}
    g = sorted(P, key=lambda k: int(k[2:]))
    h = (len(g) + 1) // 2
    return table(
        ['Pin', 'Net', 'Pin', 'Net'], [[a, P[a] or 'free', b, P.get(b) or 'free'] if b else [a, P[a] or 'free', '', ''] for a, b in zip(g[:h], g[h:] + [None])]
    )


def ribbon():
    l, r = pads('main', 'J1'), pads('main', 'J2')
    n = pads('node', 'J1')
    for a, b, c, d in zip(l, r, n, pads('node', 'J2')):
        if not (a[1] == b[1] == c[1] == d[1]):
            faults.append(f'ribbon pin {a[0]} differs')
    return table(['Pin', 'Signal', 'Left, main J1', 'Right, main J2'], [[a[0], a[1], net(a), net(b)] for a, b in zip(l, r)])


def powerplug():
    return table(['Pin', 'Signal', 'Wire'], [[p[0], net(p), c] for p, c in zip(pads('power', 'J2'), CABLES[0][5].split())])


def cables():
    o = []
    for name, b1, j1, b2, j2, col in CABLES:
        A, D, c = pads(b1, j1), pads(b2, j2) if j2 else None, col.split()
        if len(A) != len(c) or D and len(D) != len(A):
            faults.append(f'cable {name}: number of wires')
        if name in FLAT and len(FLAT[name].split()) != len(A):
            faults.append(f'cable {name}: flat cable and plug differ')
        for i, a in enumerate(A):
            if D and not same(a, D[i]):
                faults.append(f'cable {name} pin {i + 1}: {a[2]} meets {D[i][2]}')
        o.append(
            f"**{name}**, {b1} {j1} → {b2} {j2 or 'socket'}, {LEN[name]} mm along the wires\n\n"
            + table(
                ['Pin', *range(1, len(A) + 1)],
                [['Wire of the flat cable', *FLAT[name].split()] if name in FLAT else ['Wire', *c], ['Signal', *[net(a) for a in A]]],
            )
        )
    return '\n\n'.join(o)


# cables of a haptic lever: name, board and plug at both ends, or the contacts of the motor
HAPTIC = [
    ('lever-20v-left', 'power', 'J5', 'haptic', 'J2'),
    ('lever-20v-right', 'power', 'J6', 'haptic', 'J2'),
    ('motor-sensor', 'haptic', 'J4', 'haptic-sensor', 'J1'),
    ('lever-sensor', 'haptic', 'J3', 'haptic-sensor', 'J1'),
    ('motor', 'haptic', 'J8', 'motor socket', [1, 3, 4, 6]),
]
READY = {'motor-sensor': 305, 'lever-sensor': 203, 'motor': 300}  # bought at this length


def haptic():
    o, rows = [], []
    for name, b1, j1, b2, j2 in HAPTIC:
        A = pads(b1, j1)
        D = [(str(k), None, None) for k in j2] if isinstance(j2, list) else pads(b2, j2)
        A, D = ([p for p in q if p[1] != 'TAB' and p[1] != 'SHELL'] for q in (A, D))
        role = lambda p: 'ground' if 'GND' in (p[1], p[2]) else 'supply' if p[1] in ('20V', '3V3', 'LEVER') or 'LEVER' in (p[2] or '') else p[1]
        if len(A) != len(D) or not isinstance(j2, list) and any(role(a) != role(d) for a, d in zip(A, D)):
            faults.append(f'cable {name}: {[(a[1], d[1]) for a, d in zip(A, D)]}')
        if LEN[name] + 5 > READY.get(name, 9999):
            faults.append(f'cable {name}: route {LEN[name]} mm, the ready lead has {READY[name]} mm')
        cut = f'ready, {READY[name]}' if name in READY else -(-(LEN[name] + 15) // 10) * 10
        rows.append([name, f'{b1} {j1}', b2 if isinstance(j2, list) else f'{b2} {j2}', len(A), 1 if name.startswith('lever-20v') else 2, LEN[name], cut])
        o.append(f'**{name}**\n\n' + table([f'{b1} {j1}', *[a[0] for a in A]], [['Signal', *[a[1] for a in A]], [b2 if isinstance(j2, list) else f'{b2} {j2}', *[d[0] for d in D]]]))
    return table(['Cable', 'From', 'To', 'Wires', 'Cables', 'Route in the model mm', 'Length mm'], rows) + '\n\n' + '\n\n'.join(o)


def node():
    u = {p[2]: p[1] for p in pads('node', 'U1') if p[2]}
    d = {p[2]: p[1] for p in pads('node', 'U2') if p[2]}
    rows = []
    for j in ('J3', 'J4'):
        for p in pads('node', j)[:6]:
            sig = p[2] if p[1].startswith('IN') else 'L' + p[2][3:]
            rows.append([j, p[0], 'contact' if p[1].startswith('IN') else 'lamp', u.get(sig) or u['N' + sig[2:]]])
    rows.append(['J5', '', 'angle sensor on, high', u['SENS_EN']])
    return table(['Plug', 'Pin', 'Function', 'MCP23017'], rows)


def mainlamps():
    return table(['MCP23017', 'Lamp'], [[p[1], p[2][2:]] for p in pads('main', 'U1') if (p[2] or '').startswith('L_')])


def boards():
    return table(
        ['Board', 'Size mm', 'Module', 'Title'],
        [[f'`{n}`', f'{b.box[2] - b.box[0]:.1f} × {b.box[3] - b.box[1]:.1f}', MODULE[n], b.title] for n, b in B.items()],
    )


def order_no(p):
    m = re.split(r', ', p['mpn'])[0]
    m = PARTS['values'].get(m or p['val'].split()[0], m)  # resistors and capacitors go by their value
    return m.replace('/x/', f"/{PARTS['button colours'].get(p['val'], 'W')}/")


WAY = [
    ('MOLEX_43650_0215', 'fits one way only, upright, pin 1 at the printed dot'),
    ('MOLEX_43650_0415', 'fits one way only, upright, pin 1 at the printed dot'),
    ('L_', 'dot of the coil at the printed dot'),
    ('LED_', 'cathode mark at the printed bar'),
    ('SOD123F', 'bar of the diode at the printed bar'),
    ('XTAL', 'either way, turned by 180 degrees'),
    ('B3U', 'either way'),
    ('SSW', 'either way'),
    ('BM06B', 'fits one way only, pin 1 at the printed dot'),
    ('SM06B', 'fits one way only, the opening at the edge of the board'),
    ('QFN', 'pin 1 mark of the chip at the printed dot'),
    ('HTSSOP', 'pin 1 mark of the chip at the printed dot'),
    ('HVSSOP', 'pin 1 mark of the chip at the printed dot'),
    ('SRP', 'either way'),
    ('SMC', 'bar of the diode at the printed bar'),
    ('C_1210', 'either way'),
    ('R_', 'either way'),
    ('C_', 'either way'),
    ('PTC', 'either way'),
    ('SOIC', 'pin 1 mark of the chip (dot or notch) at the printed dot'),
    ('SOT23-6', 'pin 1 mark of the chip at the printed dot'),
    ('SOT23', 'fits one way only'),
    ('TSOP5', 'fits one way only'),
    ('SMB', 'bar of the diode at the printed bar'),
    ('JST_B', 'pin 1 at the printed dot, the deeper side of the plug at the double line'),
    ('JST_S', 'pin 1 at the printed dot, the opening at the double line'),
    ('IDC', 'slot of the box at the gap in the printed outline'),
    ('ONPOW', 'lamp pin + of the button at the printed +'),
    ('BOURNS', 'fits one way only'),
    ('GCT', 'fits one way only'),
    ('HSOP8', 'pin 1 mark of the chip at the printed dot'),
    ('TSSOP16', 'pin 1 mark of the chip at the printed dot'),
    ('D2PAK3', 'fits one way only'),
    ('SMA', 'bar of the diode at the printed bar'),
    ('MOLEX', 'fits one way only, the opening at the edge of the board'),
    ('XP_', 'fits one way only, pin 1 at the printed dot'),
    ('OMRON', 'the word ON on the switch on the side away from the dot'),
    ('PICO', 'two strips of 20; the USB socket of the Pico at the printed USB'),
]


def placement():
    o = []
    for n, b in B.items():
        rows = {}
        for p in b.parts:
            w = next((t for k, t in WAY if p['fp'].startswith(k)), None)
            if not w:
                faults.append(f"{n} {p['ref']}: footprint {p['fp']} has no mounting direction")
            rows.setdefault((p['val'].split(' / ')[0], order_no(p), {'F': 'front', 'B': 'back'}[p['side']], w), []).append(p['ref'])
        o.append(f'**{n}**\n\n' + table(['Ref', 'Value', 'Order number', 'Side', 'Which way round'], [[', '.join(r), *k] for k, r in rows.items()]))
    return '\n\n'.join(o)


def bom_boards():
    n, fit, jlc = {}, {}, {}  # jlc: (board, part) -> number at JLCPCB, from the files for its assembly
    for b in B:
        for r in csv.DictReader(open(f'{H}/pcb/assembly/desk-{b}-parts.csv')):
            jlc |= {(b, d): (r['JLCPCB Part #'], r['Comment']) for d in r['Designator'].split(',')}
    for b in B.values():
        for p in b.parts:
            m = order_no(p)
            if not m:
                faults.append(f"{b.name} {p['ref']}: {p['val']} has no order number")
                continue
            n.setdefault(m, Counter())[MODULE[b.name]] += EACH.get(b.name, 1) * (1 + (p['fp'] == 'PICO_SOCKET'))
            fit.setdefault(m, set()).add(jlc.get((b.name, p['ref'] + 'A' * (p['fp'] == 'PICO_SOCKET')), ('by hand', '')))
    H_ = PARTS['housings']
    for name, b1, j1, b2, j2, col in CABLES:
        w = MODULE[b1]
        k = H_[str(len(col.split()))][0]
        n.setdefault(k, Counter())[w] += 1 + bool(j2)
        c = n.setdefault(PARTS['contact'][0], Counter())
        c[w] += len(col.split()) * (1 + bool(j2))
    n[PARTS['ribbon socket'][0]] = Counter(lever=3)
    T = dict(PARTS['boards'])
    T[PARTS['contact'][0]] = ['Crimp contact for the PH housings', 'TME', *PARTS['contact'][1:], 'in the TME catalogue']
    for v in H_.values():
        T[v[0]] = ['PH housing for the cable', 'TME', v[1], '']
    T[PARTS['ribbon socket'][0]] = ['Ribbon socket, 10 pins', 'TME', *PARTS['ribbon socket'][1:], 'in the TME catalogue']
    rows = []
    tot = Counter()
    for m in sorted(n, key=lambda m: (m not in T, m)):
        d, shop, price, life = T.get(m, ['resistor or capacitor', 'TME', None, ''])
        c, l = (n[m][k] for k in ('control', 'lever'))
        desk = c + 2 * l
        f = sorted(fit.get(m, ''))
        fitted = f and all(k != 'by hand' for k, _ in f)  # its price is in the offer of JLCPCB
        if fitted:
            shop, price, life = 'JLCPCB', None, ''
        elif price and m != PARTS['contact'][0]:  # the contacts are only for way B
            tot['desk'] += desk * price
        plain = lambda x: re.sub(r'[^A-Z0-9]', '', x.upper())
        name = lambda k, c: k if k == 'by hand' or plain(c)[:8] in plain(m) or plain(m.split()[-1])[:8] in plain(c) else f'{k}, {c}'
        rows.append([d, m, c or '', l or '', desk, '; '.join(name(*x) for x in f), shop, '' if fitted else 'open' if price is None else f'{price:.2f}', life])
    s = table(['Part', 'Order number', 'Control module', 'Lever module, each', 'Desk', 'Fitted by JLCPCB as', 'Shop', 'PLN net', 'Life cycle'], rows)
    return (
        s
        + f"\n\nTogether {tot['desk']:.2f} PLN net for the parts you buy and solder or plug in yourself. What JLCPCB fits is in its own offer. Rows marked open are not in the sum, nor are the crimp contacts, which only way B of `CABLES.md` needs."
    )


def bom_model():
    def place(k):  # screws that lie in the desk itself carry their own name
        if not k.startswith(('Screw', 'Washer')):
            return k
        return 'Control module' if 'board' in k else 'joints between the modules'

    n, left = {}, []
    for b, v in BODIES.items():
        if v['in'].startswith('Other levers') or re.match(PARTS['helpers'], b):
            continue
        for key, part in PARTS['bodies']:
            if re.match(key, b):
                n.setdefault(part, Counter())[place(v['in'].split(':')[0].split('/')[0])] += 1
                break
        else:
            if not re.match(PARTS['elsewhere'], b) and not any(re.fullmatch(k, b.split(' (')[0]) for k in PARTS['print']):
                left.append(b)  # neither bought, printed nor part of a board
    if left:
        faults.append(f'bodies that no list in parts.json knows: {left[:8]}')
    order = list(dict.fromkeys(p for _, p in PARTS['bodies']))
    where = lambda c: ', '.join(f'{k} {v}' for k, v in sorted(c.items()))
    M = PARTS['mech']
    cost = 0
    rows = []
    for p in order:
        if p not in n:
            continue
        k = sum(n[p].values())
        a, shop, price, pack = M.get(p, ['', 'at hand' if 'owned' in p else 'open', None, 1])
        if price:
            cost += max(k, pack) * price
        rows.append(
            [p, k, a, shop, 'open' if price is None and shop != 'at hand' else '' if price is None else f'{price:.2f}', pack if pack > 1 else '', where(n[p])]
        )
    return (
        table(['Part', 'Desk of three modules', 'Order number', 'Shop', 'PLN net each', 'Sold from', 'Where'], rows)
        + f'\n\nTogether {cost:.2f} PLN net with whole packs, without shipping. Rows marked open are not in the sum.'
    )


TWICE = ('lid', 'sensor')  # one cable in each of the two lever modules


def small():
    n = lambda k: sum(len(c[5].split()) * (1 + (c[0] in TWICE)) for c in CABLES) if k == 'wires' else int(m[0]) if (m := re.match(r'\d+', str(k))) else 1
    cost = sum(n(k) * p for _, k, shop, p, _ in PARTS['small'] if p)
    return table(
        ['Part', 'Desk', 'Shop', 'PLN net', 'For'],
        [
            [
                a,
                sum(len(c[5].split()) * (1 + (c[0] in TWICE)) for c in CABLES) if k == 'wires' else k,
                shop,
                '' if shop == 'at hand' else 'open' if p is None else f'{p:.2f}',
                use,
            ]
            for a, k, shop, p, use in PARTS['small']
        ],
    ) + f'\n\nTogether {cost:.2f} PLN net. Rows marked open are not in the sum.'


def cuts():
    rows = []
    cut = lambda k: -(-(LEN[k] + PARTS['loop'].get(k, 15)) // 10) * 10  # the loop lets a panel or a mechanism come out with its plugs in
    for name, b1, j1, b2, j2, col in CABLES:
        k = len(col.split())
        rows.append(
            [
                name,
                f'{b1} {j1}',
                f"{b2} {j2 or ''}".strip(),
                k,
                PARTS['housings'][str(k)][0][4:] + (' × 2' if j2 else ' × 1'),
                1 + (name in TWICE),
                LEN[name],
                cut(name),
            ]
        )
    for side, j, k in (('left', 'J2', 'ribbon'), ('right', 'J1', 'ribbon-right')):  # one piece from the main board over the node board to the haptic board
        m, t = {'left': 'J1', 'right': 'J2'}[side], f'tail-{side}'
        rows.append([f'ribbon {side}', f'main {m}', f'node {j}, then haptic J1', 10, 'T812110A101CEU × 3', 1, f'{LEN[k]} + {LEN[t]}', f'{cut(k)} + {cut(t)}'])
    return table(['Cable', 'From', 'To', 'Wires', 'Housings', 'Cables', 'Route in the model mm', 'Cut to mm'], rows)


def printed():  # one row per print file, from the test slicing of cad/print_step.py
    S, rows, opt, tot = load('cad/slice.json'), [], [], [0, 0]
    hm = lambda m: f'{m // 60} h {m % 60:02d}'
    for n, v in S.items():
        test = n.startswith('test-')  # a test piece may show a warning, it stands in the table
        if v['g'] is None or v['warn'] and not test or not v['solid']:
            faults.append(f"slicing {n}: {v['warn'] or 'failed'}")
            continue
        k = int(m[1]) if (m := re.search(r'-x(\d+)$', n)) else 1
        row = [
            f'`{n}.step`',
            k,
            f"{v['g']:.0f}" if v['g'] >= 1 else v['g'],
            hm(v['min']),
            ', '.join(
                x
                for x in (
                    f"brim {v['brim']} mm" if v['brim'] else '',
                    'supports everywhere, 20°' if v['support'] else '',
                    f"infill {v['infill']} %" if 'infill' in v else '',
                    f"slicer warns: {v['warn'][0].split('.')[0]}" if v['warn'] else '',
                )
                if x
            )
            or '-',
        ]
        if n.startswith(('test-', 'optional-')):
            opt.append(row)
            continue
        rows.append(row)
        tot[0] += k * v['g']
        tot[1] += k * v['min']
        if (c := sum(b == v['part'] or b.startswith(v['part'] + ' (') for b in BODIES)) != k and not (
            v['part'] == 'Spacer left' or n in ('control-housing', 'control-side-cover') or n.startswith(('end-cheek', 'display-holder'))
        ):
            faults.append(f'{n}: {k} pieces in the file name, {c} in the model')
    head = ['File in `print/`', 'Pieces', 'g each', 'Time each', 'Settings']
    return (
        table(head, rows)
        + f"\n\nTogether {tot[0]:.0f} g and {hm(tot[1])} for the desk of three modules, without the time for changing plates.\n\nTest pieces and the optional ballast box:\n\n"
        + table(head, opt)
    )


GEN = {
    'ASSEMBLY.md': dict(printed=printed),
    'WIRING.md': dict(pins=pins, ribbon=ribbon, powerplug=powerplug, node=node, mainlamps=mainlamps, boards=boards, placement=placement),
    'BOM.md': dict(boards=bom_boards, model=bom_model, small=small),
    'CABLES.md': dict(cuts=cuts, cables=cables, haptic=haptic),
}
flat = lambda s: re.sub(r'-{3,}', '---', re.sub(r'[ \t]+', ' ', s)).strip()
stale = []
for f, G in GEN.items():
    s = old = open(f'{H}/{f}').read()
    for k, g in G.items():
        a, z = f'<!-- generated: {k} -->', f'<!-- end: {k} -->'
        assert s.count(a) == s.count(z) == 1, (f, k)
        i, j = s.index(a) + len(a), s.index(z)
        t = g()
        if flat(s[i:j]) != flat(t):
            stale.append(f'{f}: {k}')
            s = s[:i] + '\n\n' + t + '\n\n' + s[j:]
    if '--check' not in sys.argv and s != old:
        open(f'{H}/{f}', 'w').write(s)
for n, b in B.items():  # the saved boards, pad by pad, against boards.py
    F = {}
    for f in open(f'{H}/pcb/kicad/desk-{n}.kicad_pcb').read().split('(footprint "dragon:')[1:]:
        ref = re.search(r'"Reference" "([^"]+)"', f)[1]
        at = [float(x) for x in re.search(r'\(at ([-\d.]+) ([-\d.]+)\)', f).groups()]
        for m in re.finditer(r'\(pad "([^"]+)" \S+ \S+ \(at ([-\d.]+) ([-\d.]+)\)[^\n]*', f):
            q = re.search(r'\(net \d+ "([^"]*)"\)', m[0])
            F[ref, m[1]] = (q[1] if q else None, round(at[0] + float(m[2]) - 100 + b.box[0], 2), round(b.box[3] - at[1] - float(m[3]) + 100, 2))
    W = {(q['ref'], p[0]): (p[2], round(p[3], 2), round(p[4], 2)) for q in b.parts for p in q['pads']}
    off = [k for k in W if k not in F or F[k][0] != W[k][0] or abs(F[k][1] - W[k][1]) > 0.02 or abs(F[k][2] - W[k][2]) > 0.02]
    if off or len(F) != len(W):
        faults.append(f'pcb/kicad/desk-{n} is older than boards.py: {off[:4]}')
for x in faults:
    print('FAULT', x)
print('stale:' if '--check' in sys.argv else 'updated:', stale or 'nothing')
sys.exit(bool(faults or ('--check' in sys.argv and stale)))
