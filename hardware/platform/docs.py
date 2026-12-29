#!/usr/bin/env python3
"""The numbers of the documents: writes docs/tables.json from the boards, the cables, the model and the firmware. The chapters in
docs/ show them with <Table name="..." />, nothing is copied into a text.
docs.py writes the file, docs.py --check fails when it no longer matches the project or when a cable is not 1:1."""

import csv, json, math, os, re, sys
from collections import Counter

H = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, H + '/pcb/src')
sys.dont_write_bytecode = True
from boards import B, CABLES, FLAT, plug

os.chdir(H + '/pcb/src')

load = lambda f: json.load(open(f'{H}/{f}'))
PARTS, BODIES, LEN = load('parts.json'), load('cad/bodies.json'), load('cad/lengths.json')
MODULE = {'main': 'control', 'panel': 'control', 'knobs': 'control', 'lever': 'lever', 'lid': 'lever'}
faults = []
for c in CABLES:
    if str(len(c[5].split())) not in PARTS['housings']:
        sys.exit(f'cable {c[0]}: no housing with {len(c[5].split())} contacts in parts.json')
    for b, j in ((c[1], c[2]), (c[3], c[4])):
        if j and len(pads_ := plug(b, j)['pads']) != len(c[5].split()):
            faults.append(f'cable {c[0]}: {b} {j} has {len(pads_)} contacts')


def table(head, rows):
    return {'head': [str(x) for x in head], 'rows': [[str(x) for x in r] for r in rows]}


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
    l, r, a, b = pads('main', 'J2'), pads('main', 'J7'), pads('lever', 'J1'), pads('lever', 'J2')
    for x in zip(l, r, a, b):
        if len({p[1] for p in x}) > 1:
            faults.append(f'ribbon pin {x[0][0]} differs')
    return table(['Pin', 'Signal', 'Left, main J2', 'Right, main J7'], [[a[0], a[1], net(a), net(b)] for a, b in zip(l, r)])


def wide():
    m, k = pads('main', 'J6'), pads('knobs', 'J1')
    for a, b in zip(m, k):
        if a[1:3] != b[1:3]:
            faults.append(f'ribbon to the knobs, pin {a[0]} differs')
    return table(['Pin', 'Signal', 'Pin', 'Signal'], [[a[0], a[2], b[0], b[2]] for a, b in zip(m[:8], m[8:])])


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
        o += [
            f"**{name}**, {b1} {j1} → {b2} {j2 or 'socket'}, {LEN[name]} mm along the wires",
            table(
                ['Pin', *range(1, len(A) + 1)],
                [['Wire of the flat cable', *FLAT[name].split()] if name in FLAT else ['Wire', *c], ['Signal', *[net(a) for a in A]]],
            ),
        ]
    return o


def lever():
    u = {p[2]: p[1] for p in pads('lever', 'U1') if p[2]}
    rows = [['BUTTONS (J3)', p[0], 'contact' if p[1][:2] == 'IN' else 'lamp', u[('N' if p[1][:2] == 'IN' else 'L') + p[2][-1]]] for p in pads('lever', 'J3')[:6]]
    rows += [['ENCODER (J5)', a, n, u[x]] for a, n, x in (('3, 4', 'channel A', 'ENC_A'), ('5, 6', 'channel B', 'ENC_B'), ('7, 8', 'zero mark', 'ENC_N'))]
    return table(['Plug', 'Pin', 'Function', 'TMC9660'], rows)


def panel():
    k = {p[2][4:]: p[1] for p in pads('panel', 'U1') if (p[2] or '').startswith('BTN_')}
    l = {p[2][4:]: f'{u} {p[1]}' for u in ('U2', 'U3') for p in pads('panel', u) if (p[2] or '').startswith('LED_')}
    if set(k) != set(l):
        faults.append(f'panel: contacts and lamps differ: {set(k) ^ set(l)}')
    return table(['Button', 'Contact, MCP23017', 'Lamp, TLC59108F'], [[n, k[n], l.get(n)] for n in k])


def boards():
    return table(
        ['Board', 'Size mm', 'Module', 'Title'],
        [[f'`{n}`', f'{b.box[2] - b.box[0]:.1f} × {b.box[3] - b.box[1]:.1f}', MODULE[n], b.title] for n, b in B.items()],
    )


def order_no(p):
    if not p['mpn']:  # resistors and capacitors: the part that JLCPCB fits
        return p['fields']['MPN']
    m = re.split(r', ', p['mpn'])[0]
    return PARTS['values'].get(m, m).replace('/x/', f"/{PARTS['button colours'].get(p['val'], 'W')}/")


WAY = [
    ('XTAL', 'long side as printed, turned by 180° it is the same'),
    ('SOD123', 'bar at the printed bar'),
    ('QFN', 'pin 1 mark of the chip at the printed dot'),
    ('VSON', 'pin 1 mark of the chip at the printed dot'),
    ('TSSOP', 'pin 1 mark of the chip at the printed dot'),
    ('SOT223', 'fits one way only'),
    ('SRN', 'either way'),
    ('POGO', 'either way, the spring side up'),
    ('LED', 'bar of the diode at the printed bar'),
    ('CP_', 'black half of the can on the side away from the printed +'),
    ('TANT', 'bar of the part at the printed +'),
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
    ('TPSM33615', 'pin 1 mark of the module at the printed dot'),
    ('MLT_8530', 'the leg + at the printed dot, the opening for the sound on the side away from it'),
    ('MICROSD', 'the opening for the card at the edge of the board'),
    ('SMA', 'bar of the diode at the printed bar'),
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
        o += [f'**{n}**', table(['Ref', 'Value', 'Order number', 'Side', 'Which way round'], [[', '.join(r), *k] for k, r in rows.items()])]
    return o


def bom_boards():
    n, fit = {}, {}  # fit: how JLCPCB calls the part, or by hand
    for b in B.values():
        for p in b.parts:
            m = order_no(p)
            n.setdefault(m, Counter())[MODULE[b.name]] += 1 + (p['fp'] == 'PICO_SOCKET')
            fields = p['fields']
            fit[m] = ('by hand', '') if fields['Assembly'] == 'Manual' else (fields['LCSC'], fields['MPN'])
    passives = {order_no(p) for b in B.values() for p in b.parts if p['fp'].startswith(('R_', 'C_'))}
    crimped = set()  # only for cables made at home

    def add(part, module, k):
        crimped.add(part[0])
        n.setdefault(part[0], Counter())[module] += k

    for name, b1, j1, b2, j2, col in CABLES:
        k, ends = len(col.split()), 1 + bool(j2)
        add(PARTS['housings'][str(k)], MODULE[b1], ends)
        add(PARTS['contact'], MODULE[b1], k * ends)
    for k in ('4', '8'):  # motor and encoder
        add(PARTS['xh'][k], 'lever', 1)
        add(PARTS['xh']['contact'], 'lever', int(k))
    add(PARTS['housings']['2'], 'lever', 1)  # temperature sensor
    add(PARTS['contact'], 'lever', 2)
    for k, c, l in (('10', 2, 1), ('16', 2, 0)):
        add(PARTS['ribbon sockets'][k], 'control', c)
        add(PARTS['ribbon sockets'][k], 'lever', l)
    T = dict(PARTS['boards'])
    for v in (*PARTS['housings'].values(), PARTS['xh']['4'], PARTS['xh']['8']):
        T[v[0]] = [f"{'XH' if 'XHP' in v[0] else 'PH'} housing for a cable", *([v[2], v[1], v[3]] if v[2:] else ['TME', v[1], ''])]
    for v, w in ((PARTS['contact'], 'PH'), (PARTS['xh']['contact'], 'XH')):
        T[v[0]] = [f'Crimp contact for the {w} housings', 'TME', v[1], 'in the TME catalogue']
    for k, v in PARTS['ribbon sockets'].items():
        T[v[0]] = [f'Ribbon socket, {k} pins', 'TME', v[1], 'in the TME catalogue']
    rows = []
    tot = Counter()
    for m in sorted(n, key=lambda m: (m not in T, m)):
        if m not in T and m not in passives:
            faults.append(f'Missing BOM description in parts.json for {m}')
        d, shop, price, life = T.get(m, ['resistor or capacitor', 'TME', None, ''])
        c, l = (n[m][k] for k in ('control', 'lever'))
        desk = c + 2 * l
        f = fit.get(m, ('', ''))
        fitted = f[0].startswith('C')  # its price is in the offer of JLCPCB
        if fitted:
            shop, price, life = 'JLCPCB', None, ''
        elif price:
            tot[m in crimped] += desk * price
        plain = lambda x: re.sub(r'[^A-Z0-9]', '', x.upper())
        name = lambda k, c: k if not k.startswith('C') or plain(c)[:8] in plain(m) or plain(m.split()[-1])[:8] in plain(c) else f'{k}, {c}'
        rows.append([d, m, c or '', l or '', desk, 2 * desk, name(*f), shop, '' if fitted else 'open' if price is None else f'{price:.2f}', life])
    s = table(['Part', 'Order number', 'Control module', 'Lever module, each', 'Desk', 'Two desks', 'Fitted by JLCPCB as', 'Shop', 'PLN net', 'Life cycle'], rows)
    return [
        s,
        f'Together {tot[False]:.2f} PLN net for the parts of one desk that you buy and solder or plug in yourself, {2 * tot[False]:.2f} PLN for two. What JLCPCB fits is in its own offer. Making the cables yourself needs the housings, contacts and ribbon sockets as well, {tot[True]:.2f} PLN net. Rows marked open are not in the sums.',
    ]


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
                n.setdefault(part, Counter())[place(re.sub('^(Brake|Drive) kit', 'Lever module', v['in']).split(':')[0].split('/')[0])] += 1
                break
        else:
            if not re.match(PARTS['elsewhere'], b) and not any(re.fullmatch(k, b.split(' (')[0]) for k in PARTS['print']):
                left.append(b)  # neither bought, printed nor part of a board
    if left:
        faults.append(f'bodies that no list in parts.json knows: {left[:8]}')
    order = list(dict.fromkeys(p for _, p in PARTS['bodies']))
    where = lambda c: ', '.join(f'{k} {v}' for k, v in sorted(c.items()))
    M = PARTS['mech']
    cost = [0, 0]  # one desk, two desks
    rows = []
    for p in order:
        if p not in n:
            continue
        k = sum(n[p].values())
        a, shop, price, pack = M.get(p, ['', 'at hand' if 'owned' in p else 'open', None, 1])
        if price:
            cost = [c + max(i * k, pack) * price for i, c in enumerate(cost, 1)]
        rows.append(
            [p, k, 2 * k, a, shop, 'open' if price is None and shop != 'at hand' else '' if price is None else f'{price:.2f}', pack if pack > 1 else '', where(n[p])]
        )
    return [
        table(['Part', 'Desk of three modules', 'Two desks', 'Order number', 'Shop', 'PLN net each', 'Sold from', 'Where'], rows),
        f'Together {cost[0]:.2f} PLN net for one desk and {cost[1]:.2f} PLN for two, with whole packs, without shipping. Rows marked open are not in the sum.',
    ]


TWICE = ('lid', 'motor', 'encoder')  # one cable in each of the two lever modules


def small():
    n = lambda k: sum(len(c[5].split()) * (1 + (c[0] in TWICE)) for c in CABLES) if k == 'wires' else int(m[0]) if (m := re.match(r'\d+', str(k))) else 1
    cost = sum(n(k) * p for _, k, shop, p, _ in PARTS['small'] if p)
    return [table(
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
    ), f'Together {cost:.2f} PLN net. Rows marked open are not in the sum.']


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
    if LEN['ribbon'] != LEN['ribbon-right']:
        faults.append('the two ribbons to the levers differ')
    rows += [
        ['ribbon', 'main J2 or J7', 'lever J2 or J1', 10, 'T812110A101CEU × 2', 2, LEN['ribbon'], cut('ribbon')],
        ['knobs', 'main J6', 'knobs J1', 16, 'T812116A101CEU × 2', 1, LEN['knobs'], cut('knobs')],
        ['motor', 'motor', 'lever J4', 4, 'XHP-4 × 1', 2, LEN['motor'], cut('motor')],
        ['encoder', 'motor', 'lever J5', 8, 'XHP-8 × 1', 2, LEN['encoder'], cut('encoder')],
        ['sensor', 'motor', 'lever J6', 2, 'PHR-2 × 1', 2, LEN['sensor'], cut('sensor')],
    ]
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
    return [
        table(head, rows),
        f"Together {tot[0]:.0f} g and {hm(tot[1])} for the desk of three modules, without the time for changing plates.",
        'Test pieces and the optional ballast box:',
        table(head, opt),
    ]


def fault_texts():  # what the desk says about a lever, from the firmware
    s = open(f'{H}/../../src-firmware/firmware/motor_text.h', encoding='utf-8').read()
    s = s[s.index('MOTOR_TEXTS[] = {') :]
    s = s[: s.index('\n};')]
    word = r'"((?:[^"\\\\]|\\\\.)*)"'
    found = re.findall(r'\{' + r',\s*'.join([word] * 4) + r'\}', s)
    if not found or len(found) != s.count('\n    {'):
        faults.append('motor_text.h: not every message was read')
    return table(['On the display', 'What it means', 'What to do'], [[f'{pl} / {en}', text, fix] for pl, en, text, fix in found if fix])


def order():  # what goes to JLCPCB: placements from the order files, the rest from the projects
    def row(n, b):
        with open(f'{H}/pcb/assembly/desk-{n}-placement.csv', encoding='utf-8-sig') as f:
            placed = list(csv.DictReader(f))
        sides = {p['Layer'] for p in placed}
        need = {'main': 1, 'panel': 1, 'knobs': 1}.get(n, 2)
        size = f'{b.box[2] - b.box[0]:.1f} × {b.box[3] - b.box[1]:.1f}'
        return [f'`{n}`', len(placed), size, 4 if n == 'lever' else 2, ' and '.join({'Top': 'front', 'Bottom': 'back'}[x] for x in sorted(sides)), need]

    return table(['Board', 'Parts from JLCPCB', 'Size mm', 'Layers', 'Side of the parts', 'The desk needs'], [row(n, b) for n, b in B.items()])


def offer():
    o = PARTS['offer']
    usd = lambda x: f'{x:.2f} USD'
    rows = [[f'`{n}` {rev}', fit, usd(bare), usd(fitting), usd(bare + fitting)] for n, (rev, fit, bare, fitting) in o['boards'].items()]
    bare, fitting = (sum(v[i] for v in o['boards'].values()) for i in (2, 3))
    return [
        f"{o['shop']}, {o['date']}, boards for two desks, five bare boards of each. Without the motor chips, customs and VAT.",
        table(['Board', 'Fitted', 'Five boards', 'Fitting and parts', 'Together'], [*rows, ['all', '', usd(bare), usd(fitting), usd(bare + fitting)]]),
        f"DHL Express for all of them is {usd(o['dhl'])} more.",
    ]


GEN = dict(
    printed=printed, pins=pins, ribbon=ribbon, wide=wide, lever=lever, panel=panel, boards=boards, placement=placement, electronics=bom_boards,
    model=bom_model, small=small, cuts=cuts, cables=cables, faults=fault_texts, order=order, offer=offer,
)  # fmt: skip
FILE = f'{H}/../../docs/tables.json'
old = json.load(open(FILE)) if os.path.exists(FILE) else {}
new = {k: v if isinstance(v := g(), list) else [v] for k, g in GEN.items()}
stale = [k for k in {**old, **new} if old.get(k) != new.get(k)]
if '--check' not in sys.argv and stale:
    with open(FILE, 'w') as f:
        f.write(json.dumps(new, ensure_ascii=False, indent=1) + '\n')
for x in faults:
    print('FAULT', x)
print('stale:' if '--check' in sys.argv else 'updated:', stale or 'nothing')
sys.exit(bool(faults or ('--check' in sys.argv and stale)))
