# Saved sections, saved views, exploded views and the drawing of the desk, made anew in the model that is open in SolidCraft, and ../drawings/dragonbridge-desk.pdf (plain python3).
# drawings.py            everything; run it after the model changed. Pictures of the sheets go to build/sheetN.png
import json, os, sys, time
from solidcraft import SC, MODEL

F = MODEL
s = SC()
t0 = time.time()
here = os.path.dirname(os.path.abspath(__file__))
PX = 125.6
RX = 251.2  # middle of the control module and of the right lever
J = lambda t: json.loads(t[: t.rfind('}') + 1])


def c(i, **p):
    r = s.cmd(i, **p)
    if r.lstrip()[:1] != '{':
        sys.exit(f'{i} {json.dumps(p)[:300]}: {r[:500]}')
    return J(r)


def soft(i, **p):  # a label that finds no edge is reported, the rest goes on
    r = s.cmd(i, **p)
    r.lstrip()[:1] != '{' and print('  !', i, json.dumps(p)[:140], r[:200])
    return r


log = lambda *a: print(f'{time.time() - t0:4.0f} s', *a, flush=True)
# ---- sections: name, plane, place, which half stays, camera
SEC = [
    ('1 Left lever, from the right', 'YZ', 0, False, [0, -10, 5], -1.571, 0.02, 420),
    ('2 Control module, from the right', 'YZ', PX, False, [PX, -10, 0], -1.571, 0.02, 400),
    ('3 Right lever, from the right', 'YZ', RX, False, [RX, -10, 5], -1.571, 0.02, 420),
    ('4 Through the axles, from the front', 'XZ', -16, True, [PX, -16, 5], 0, 0.02, 560),
    ('5 Boards at the rear, from the front', 'XZ', 88, True, [PX, 88, 0], 0, 0.02, 560),
    ('6 Floor plan, from above', 'XY', -20, False, [PX, -10, -20], 0, 1.55, 620),
    ('8 Through the belt, from the right', 'YZ', 14, False, [14, -8, 5], -1.571, 0.02, 420),
    ('7 Under the panels, from above', 'XY', 24, False, [PX, -10, 20], 0, 1.55, 620),
]
for x in c('inspect.section.list')['sections']:
    c('inspect.section.delete', section=x['name'])
for x in c('view.list')['views']:
    c('view.delete', view=x['name'] if isinstance(x, dict) else x)
for n, pl, at, fl, t, y, p, d in SEC:
    c('inspect.section', clear=True)
    c('inspect.section', plane=pl, at=at, flip=fl, save=n)
    c('view.save', name=n, camera=dict(target=t, yaw=y, pitch=p, distance=d))
c('inspect.section', clear=True)
c('view.save', name='0 Whole desk', camera=dict(target=[PX, -10, 10], yaw=0.5, pitch=0.45, distance=640))
log('sections')
# ---- exploded views
C = c('component.list', bodies=True)['components']
O = {}
NM = {k['id']: k for k in C}
for k in C:
    for o in k['occurrences']:
        O.setdefault(k['name'], []).append(o)


def path(n, i=0):
    o = O[n][i]
    r = [o['id']]
    p = o['parent']
    while p:
        q = NM[p]['occurrences'][0]
        r.insert(0, q['id'])
        p = q['parent']
    return r


OWN = {(b if isinstance(b, str) else b['name']): k for k in C for b in k['bodies']}
_path = path


def path(n, i=0):  # by the body when one has this name (every single part is a component of its own), else by the component
    k = OWN.get(n)
    if not k or i or not k['occurrences']:
        return _path(n, i)
    o = k['occurrences'][0]
    r = [o['id']]
    p = o['parent']
    while p:
        q = NM[p]['occurrences'][0]
        r.insert(0, q['id'])
        p = q['parent']
    return r


GROUP = ('Direction plate', 'Start plate')  # the plate with its buttons and board, not the bare plate
one = lambda n, i=0: (_path if n in GROUP else path)(n, i)[-1]
for x in c('explode.list')['views']:
    c('explode.delete', view=x['name'])


def explode(name, M):
    c('explode.create', name=name, moves=[dict(occurrence=one(*(n if isinstance(n, tuple) else (n,))), translate=t) for n, t in M])


A = 65
explode(
    'Modules apart',
    [
        (('Lever module', 0), [-A, 0, 0]),
        ('Drive kit', [-A, 0, 0]),
        ('Direction plate', [-A, 0, 0]),
        ('End cheek left', [-A - 40, 0, 0]),
        (('Lever module', 1), [A, 0, 0]),
        ('Brake kit', [A, 0, 0]),
        ('Start plate', [A, 0, 0]),
        ('End cheek right', [A + 40, 0, 0]),
    ],
)
explode(
    'Lever apart',
    [
        ('Panel N1', [0, 0, 120]),
        ('Guide', [0, 0, 70]),
        (('Lever arm', 0), [0, 0, 200]),
        ('Stem H60', [0, 0, 45]),
        ('Grip G3', [0, 0, 300]),
        ('Washer M8 DIN125 grip', [0, 0, 150]),
        ('Disc springs', [0, 0, 160]),
        ('Screw M8x100 DIN912 core', [0, 0, 215]),
        ('Shoulder screw 8x50 M6 ISO7379 axle', [65, 0, -200]),
        ('Washer M6 DIN125 axle', [-50, 0, -200]),
        ('Lock nut M6 DIN985 axle', [-62, 0, -200]),
        ('Magnet cap nut', [-80, 0, -200]),
        ('Set screw M3x5 DIN913 left cap', [-80, 0, -200]),
        ('Magnet lever sensor', [-95, 0, -200]),
        ('Lever sensor bracket', [-125, 0, 0]),
        ('Haptic sensor lever', [-155, 0, 0]),
        ('Spacer nut', [-40, 0, -200]),
        ('Magnet cap', [95, 0, -200]),
        ('Set screw M3x5 DIN913 cap', [95, 0, -200]),
        ('Magnet 6x2.5 diametric', [95, 0, -200]),
        ('Sensor bracket', [130, 0, 0]),
        ('Angle sensor', [170, 0, 0]),
        ('Bearing 608 right', [45, 0, 0]),
        ('Bearing 608 left', [-45, 0, 0]),
        ('Friction pad', [-55, 0, 20]),
        ('Motor MS17HD2P4100', [-70, 60, 0]),
        ('Belt 252-2MGT3-6', [60, 60, 90]),
        ('Pulley 2GT 20', [60, 60, 0]),
        ('Motor magnet cap', [85, 60, 0]),
        ('Magnet motor sensor', [95, 60, 0]),
        ('Motor sensor holder', [125, 60, 0]),
        ('Haptic sensor motor', [160, 60, 0]),
    ],
)
explode(
    'Lever module apart',
    [
        ('End cheek left', [-110, 0, 0]),
        ('Direction plate', [0, 70, 70]),
        ('Drive kit', [0, 0, 170]),
        ('Lever mechanism', [0, 0, 170]),
        ('Angle sensor', [0, 0, 170]),
        ('Node electronics', [0, 130, 0]),
        ('Haptic board', [0, -170, 0]),
        ('Driver collar', [0, -170, 40]),
        *((('Screw M2x6 DIN912 haptic board', i), [0, -170, 25]) for i in range(4)),
    ],
)
explode(
    'Control module apart',
    [
        ('Control panel', [0, 0, 170]),
        ('Main electronics', [0, 0, 110]),
        ('Display unit', [0, 60, 130]),
        ('Display plate and holders', [0, 60, 130]),
        ('Knob electronics', [0, 60, 130]),
        ('Power electronics', [0, 150, 0]),
        ('Ballast box, only if needed', [0, -230, 0]),
    ],
)
log('exploded views')
if '--sections' in sys.argv:
    c('file.save')
    sys.exit()
# ---- drawing
AUTHOR = 'Andrzej Błasik'
MASS = '4.0 kg'
c(
    'document.metadata.set',
    values=dict(
        author=AUTHOR + ' <andrzej.blasik@icloud.com>',
        license='CC BY-NC-SA 4.0',
        project='DragonBridge',
        part_number='DragonBridge',
        description='Modular control desk for train simulators',
    ),
)
N = 'DragonBridge control desk'
CAP = 5  # A3 sheets, letters 5 mm high, every view as large as the sheet allows. On A4 paper the letters are still 3.5 mm
for x in c('drawing.list')['drawings']:
    c('drawing.delete', drawing=x['id'])
c('drawing.create', name=N, template='iso-a3-assembly', first_sheet_name='1 Overview', projection='first', language='en', units='mm', reply='short')
OTH = [path('Other levers (not in this desk)')]
SH = ['1 Overview']


def sheet(n, o='landscape'):
    c('drawing.sheet.add', name=n, size=dict(standard='a3'), orientation=o)
    SH.append(n)
    return n


def note(sh, x, y, t, h=5):
    c('drawing.note.add', anchor=dict(sheet=sh), at=[x, y], content=t, cap_mm=h)


import math

BB = s.bodies()
HOME = {k['name']: [b if isinstance(b, str) else b['name'] for b in k['bodies']] for k in C}
real = lambda n: n if n in BB else HOME[n][0]  # a part of the fastener module may have a body named Body168
box = lambda n: (BB[real(n)]['bbox']['min'], BB[real(n)]['bbox']['max'])


def proj(p):
    x, y, z = p
    return ((x + y) / 2**0.5, (-x + y + 2 * z) / 6**0.5)  # iso, seen from the front right


def labels(
    v, L, off=[0, 0], gap=13, lead=14, right=()
):  # L: text, body, path; right: texts that go to the right side in any case; every label gets a leader to one edge of the body, left or right of the view
    b = v['boundary_mm']
    w = (b['max'][0] - b['min'][0]) / 2
    k = v['scale']['factor']
    Q = []
    for t, body, p, mv in L:
        p = path(body) if body in OWN and ':' not in body else p
        lo, hi = box(body)
        m = [(lo[i] + hi[i]) / 2 + mv[i] for i in range(3)]
        Q.append((*proj(m), t, body, p))
    mx = (min(q[0] for q in Q) + max(q[0] for q in Q)) / 2
    my = (min(q[1] for q in Q) + max(q[1] for q in Q)) / 2
    for side in (-1, 1):
        S = sorted([q for q in Q if (q[0] >= mx or q[2] in right) == (side > 0)], key=lambda q: -q[1])
        n = len(S)
        y = [(q[1] - my) * k for q in S]
        for i in range(1, n):
            y[i] = min(y[i], y[i - 1] - gap)
        d = (y[0] + y[-1]) / 2 - sum((q[1] - my) * k for q in S) / n if n else 0
        for q, yy in zip(S, y):
            E = J(s.tool('body_topology', body=real(q[3])))['edges']
            E = [e for e in E if e['length'] > 1.5] or E
            E.sort(
                key=lambda e: -(proj(e['mid'])[0] * side * 0.8 + (e['mid'][0] - e['mid'][1] + e['mid'][2]) * 0.12)
            )  # an edge on the near side, towards the label; two edges in one place cannot be told apart, then the next one is taken
            for e in E[:25]:
                r = s.cmd(
                    'drawing.note.add',
                    anchor=dict(edge=dict(view=v['view'], edge=dict(point=e['mid'], path=q[4]))),
                    at=[side * (w + lead) + off[0], yy - d + off[1]],
                    align='left' if side > 0 else 'right',
                    content=q[2],
                    cap_mm=CAP,
                )
                if r.lstrip()[:1] == '{':
                    break
            else:
                print('  ! no label', q[2], r[:200])


view = lambda sh, **k: c('drawing.view.base', sheet=sh, **k)
only = lambda *P: dict(occurrences=list(P))
CAB = [path(k['name'], i) for k in C for n in [k['name']] for i in range(len(k['occurrences'])) if n.startswith(('Cable ', 'Ribbon '))]
LOOSE = [
    [o['id']]
    for k in C
    if k['parent'] == 0 or k['parent'] is None or NM[k['parent']]['parent'] in (0, None)
    for o in k['occurrences']
    if not o['parent'] and k['name'].startswith(('Screw', 'Washer', 'Lock nut'))
]


def corner(body, hi):  # a corner of the part on its outer side, as near to the front edge as there is one
    V = [p for e in J(s.tool('body_topology', body=body))['edges'] for p in (e.get('start'), e.get('end')) if p]
    x = (max if hi else min)(p[0] for p in V)
    return min((p for p in V if abs(p[0] - x) < 0.01), key=lambda p: (p[1], p[2]))


# 1 overview, first angle: the view from the left stands right of the front view, the view from above stands below it
f = view(SH[0], view='front', scale='1:2', position_mm=[125, 218], hide=OTH)
r = c('drawing.view.projected', parent=f['view'], side='right', place=dict(aligned=325))
t = c('drawing.view.projected', parent=f['view'], side='below', place=dict(aligned=85))
i = view(SH[0], view='iso_front_right', scale='1:5', position_mm=[325, 110], hide=OTH)
log('1')
L_, R_ = path('End cheek left'), path('End cheek right')
FA = lambda a, pa, b, pb, d: dict(faces=dict(a=dict(point=a, path=pa), b=dict(point=b, path=pb), direction=d))
for v_, k_, o_ in (
    (t, dict(linear=dict(a=dict(point=corner('End cheek L', 0), path=L_), b=dict(point=corner('End cheek R', 1), path=R_), direction='horizontal')), 12),
    (r, dict(overall=dict(body='End cheek L', path=L_, direction='horizontal')), -12),
    (r, dict(overall=dict(body='End cheek L', path=L_, direction='vertical')), 16),
):
    soft('drawing.dimension.add', view=v_['view'], kind=k_, offset_mm=o_, decimals=1, text_height=CAP)
# 2 to 4 sections, one on each sheet; the small front view shows where it is cut
TOP = [(k['name'], i, o['id']) for k in C for i, o in enumerate(k['occurrences']) if not o['parent'] and o['id'] != OTH[0][0]]
MINE = ({('Lever module', 0), ('Drive kit', 0), ('Direction plate', 0)}, {('Control module', 0)}, {('Lever module', 1), ('Brake kit', 0), ('Start plate', 0)})
for n, (x, t_) in enumerate(((0, 'drive lever'), (PX, 'control module'), (RX, 'brake lever'))):  # only the module itself, the others would stand behind it
    S = sheet(f'{n + 2} Section, {t_}')
    f = view(S, view='front', scale='1:4', position_mm=[330, 225], hide=OTH)
    q = c('drawing.view.section', parent=f['view'], line=dict(kind='full', points=[[x, -95], [x, 150]], arrows='left'), place=dict(at=[126, 145]))
    c('drawing.view.edit', view=q['view'], set=dict(scale='1:1.25', hide=OTH + [[o] for m, i, o in TOP if (m, i) not in MINE[n]]))
    log(S)
# 3 modules
S = sheet('5 Modules')
v = view(S, view='iso_front_right', scale='1:2.5', position_mm=[203, 182], hide=OTH + CAB + LOOSE, exploded='Modules apart')
labels(
    v,
    [
        ('Left end cheek', 'End cheek L', path('End cheek left'), [-A - 40, 0, 0]),
        ('Drive lever module', 'Housing', path('Lever housing'), [-A, 0, 0]),
        ('Direction plate', 'Direction plate', path('Direction plate'), [-A, 0, 0]),
        ('Control module', 'Control housing', path('Control housing'), [0, 0, 0]),
        ('Display and knobs', 'Display plate', path('Display plate and holders'), [0, 0, 0]),
        ('Button panel', 'Panel N8 control', path('Control panel'), [0, 0, 0]),
        ('Start plate', 'Start plate', path('Start plate'), [A, 0, 0]),
        ('Right end cheek', 'End cheek R', path('End cheek right'), [A + 40, 0, 0]),
    ],
    lead=8,
    right=('Direction plate',),
)
log('3')
# 4 lever
S = sheet('6 Lever', 'portrait')
LM = path('Lever mechanism')
v = view(S, view='iso_front_right', scale='1:2.5', position_mm=[148, 252], source=only(LM, path('Angle sensor'), path('Drive kit')), exploded='Lever apart')
P = path
labels(
    v,
    [
        ('Grip', 'Grip G3 T', P('Grip G3'), [0, 0, 300]),
        ('Screw M8 x 100', 'Screw M8x100 DIN912 core', P('Screw M8x100 DIN912 core'), [0, 0, 415]),
        ('Disc springs', 'Disc spring 16x8.2x0.9 1', P('Disc springs'), [0, 0, 360]),
        ('Stem', 'Stem H60', P('Stem H60'), [0, 0, 245]),
        ('Rotor', 'Rotor', P('Rotor'), [0, 0, 200]),
        ('Axle 8 x 50', real('Shoulder screw 8x50 M6 ISO7379 axle'), P('Shoulder screw 8x50 M6 ISO7379 axle'), [65, 0, 0]),
        ('Lever panel', 'Panel N1 Impuls drive', P('Panel N1'), [0, 0, 120]),
        ('Guide', 'Guide', P('Guide'), [0, 0, 70]),
        ('Sensor board', 'PCB sensor', P('Angle sensor'), [170, 0, 0]),
        ('Sensor bracket', 'Sensor bracket', P('Sensor bracket'), [130, 0, 0]),
        ('Magnet cap', 'Magnet cap', P('Magnet cap'), [95, 0, 0]),
        ('Frame', 'Frame', P('Frame'), [0, 0, 0]),
        ('Friction pad', 'Friction pad', P('Friction pad'), [-55, 0, 20]),
        ('Left magnet cap', 'Magnet cap nut', P('Magnet cap nut'), [-80, 0, 0]),
        ('Left bracket', 'Lever sensor bracket', P('Lever sensor bracket'), [-125, 0, 0]),
        ('Lever sensor', 'PCB haptic sensor', P('Haptic sensor lever'), [-155, 0, 0]),
        ('Motor', 'Motor stack', P('Motor MS17HD2P4100'), [-70, 60, 0]),
        ('Belt', 'Belt 252-2MGT3-6', P('Belt 252-2MGT3-6'), [60, 60, 90]),
        ('Pulley', 'Pulley 2GT 20', P('Pulley 2GT 20'), [60, 60, 0]),
        ('Motor cap', 'Motor magnet cap', P('Motor magnet cap'), [85, 60, 0]),
        ('Sensor holder', 'Motor sensor holder', P('Motor sensor holder'), [125, 60, 0]),
        ('Motor sensor', 'PCB haptic sensor (2)', P('Haptic sensor motor'), [160, 60, 0]),
    ],
    lead=6,
    right=('Motor', 'Axle 8 x 50'),
)
log('4')
# 5 lever module
S = sheet('7 Lever module')
v = view(
    S,
    view='iso_front_right',
    scale='1:2',
    position_mm=[205, 178],
    source=only(path('Lever module'), path('Drive kit'), _path('Direction plate'), path('End cheek left')),
    hide=[p for p in CAB if p[0] == path('Lever module')[0]],
    exploded='Lever module apart',
)
labels(
    v,
    [
        ('End cheek', 'End cheek L', path('End cheek left'), [-110, 0, 0]),
        ('Housing', 'Housing', path('Lever housing'), [0, 0, 0]),
        ('Side cover', 'Side cover', path('Lever housing'), [0, 0, 0]),
        ('Lever with its panel', 'Panel N1 Impuls drive', path('Panel N1'), [0, 0, 170]),
        ('Direction plate', 'Direction plate', path('Direction plate'), [0, 70, 70]),
        ('Node board', 'PCB node', path('Node board'), [0, 130, 0]),
        ('Haptic board', 'PCB haptic', path('Haptic board'), [0, -170, 0]),
    ],
)
log('5')
# 6 control module
S = sheet('8 Control module')
v = view(
    S,
    view='iso_front_right',
    scale='1:2.5',
    position_mm=[205, 180],
    source=only(path('Control module')),
    hide=[p for p in CAB if p[0] == path('Control module')[0]],
    exploded='Control module apart',
)
labels(
    v,
    [
        ('Housing', 'Control housing', path('Control housing'), [-160, -60, 0]),
        ('Side cover', 'Control side cover', path('Control housing'), [0, 0, 0]),
        ('Button panel', 'Panel N8 control', path('Control panel'), [0, 0, 170]),
        ('Main board with Pico', 'PCB main', path('Main board'), [0, 0, 110]),
        ('Display and knobs', 'Display plate', path('Display plate and holders'), [0, 60, 130]),
        ('Power board', 'PCB power', path('Power board'), [0, 150, 0]),
        ('Ballast box,\nonly if the desk slides', 'Ballast lid', path('Ballast box, only if needed'), [0, -230, 0]),
    ],
)
log('6')
for n in SH:
    soft(
        'drawing.sheet.set',
        sheet=n,
        title_block_overrides=dict(
            title='Control desk, ' + n[2:].lower(),
            legal_owner=AUTHOR + ', CC BY-NC-SA 4.0',
            created_by=AUTHOR,
            material='PETG, steel',
            mass=MASS if n[0] == '1' else '',
            **({'scale': '1:1.25'} if 'Section' in n else {'scale': '1:2'} if n[0] == '1' else {}),
        ),
    )
k = c('drawing.check')
print('check:', k['counts'], [(x['kind'], x['sheet'][:6], x['object']['kind'], x['why'][:90]) for x in k['findings']][:12])
for n in SH:
    c('drawing.export', sheet=n, format='png', dpi=100, path=os.path.abspath(f'build/sheet{n[0]}.png'))
if not [x for x in k['findings'] if x['kind'] not in ('overridden', 'empty_field')]:
    c('drawing.export', sheets=SH, format='pdf', stamp=False, path=os.path.abspath('../drawings/dragonbridge-desk.pdf'))
print(str(c('file.save'))[:60])
log('done')
