# Writes ../dragonbridge-desk-public.sc, the model that may be passed on (plain python3): simple shapes of our own instead of the makers' Pico and encoders, no log with names and addresses.
import json, math, os, re, sys, zipfile
from solidcraft import SC, MODEL

OUT = MODEL.replace('.sc', '-public.sc')
s = SC(MODEL)
J = lambda t: json.loads(t[: t.rfind('}') + 1])


def c(i, **p):
    r = s.cmd(i, **p)
    if r.lstrip()[:1] != '{':
        sys.exit(f'{i} {json.dumps(p)[:200]}: {r[:400]}')
    return J(r)


B = s.bodies()
bb = lambda n: B[n]['bbox']
mid = lambda n: [(bb(n)['min'][i] + bb(n)['max'][i]) / 2 for i in range(3)]
size = lambda n: [bb(n)['max'][i] - bb(n)['min'][i] for i in range(3)]
C = c('component.list', bodies=True)['components']
NAME = {k['id']: k['name'] for k in C}
home = lambda n: next(k['name'] for k in C if n in k['bodies'])
new = []


def box(name, comp, at, d, material, tilt=0):  # at: middle
    c(
        'solid.box',
        corner=[-d[0] / 2, -d[1] / 2, -d[2] / 2],
        length=str(round(d[0], 3)),
        width=str(round(d[1], 3)),
        height=str(round(d[2], 3)),
        operation='new_body',
        body_name=name,
        name=name,
    )
    c('solid.move', bodies=[name], translate=at, **({'axis': [1, 0, 0], 'angle': f'{tilt} rad'} if tilt else {}), name=name + ' place')
    c('material.assign', bodies=[name], material=material)  # the names of the desk itself
    new.append((name, comp))


def cyl(name, base, axis, r, h):
    c('solid.cylinder', base=base, axis=axis, radius=str(r), height=str(round(h, 3)), operation='join', participants=[name], name=name + ' round')


# Pico 2 W: board, radio can, chip, USB socket
pw = home('Shapes: Dielectric')
P = [n for k in C if k['name'] == pw for n in k['bodies']]
usb = next(n for n in P if 'SHELL' in n)
for n, name, material in (
    ('Shapes: Dielectric', 'Pico 2 W board', 'FR-4 green'),
    ('Symbols: Cube', 'Pico 2 W radio', 'Plated metal'),
    ('Symbols: Boss-Extrude1', 'Pico 2 W chip', 'Moulded plastic black'),
    (usb, 'Pico 2 W USB socket', 'Plated metal'),
):
    box(name, pw, mid(n), size(n), material)
# encoders: body 12.2 x 13.2 x 6.6 mm, bushing 7 mm, shaft 6 mm, on the axis of the nut, which leans with the display
LEAN = math.radians(57)
U = [0, -math.sin(LEAN), math.cos(LEAN)]
for n in ('Encoder lights', 'Encoder menu'):
    on = lambda d: [m + d * u for m, u in zip(mid(n + ' nut'), U)]  # d: from the middle of the nut along the axis
    name = n + ' simple'
    box(name, home(n), on(-8.7), [12.2, 13.2, 6.6], 'Moulded plastic black', LEAN)
    cyl(name, on(-5.5), U, 3.5, 7.1)
    cyl(name, on(-5.5), U, 3, 20.1)
old = P + ['Encoder lights', 'Encoder menu']
T = lambda: J(s.tool('inspect_design', measure=False, sketches=False))['timeline']
use = [(x['body'] in old, {f['id'] for f in x['features']}) for x in c('model.body_features')['bodies']]
F = lambda gone: set().union(*(f for o, f in use if o == gone))
c('timeline.delete', features=sorted(F(True) - F(False)))  # a step that also moves a part that stays, such as the slope of the display, stays too
for _ in range(9):  # such a step now names deleted bodies: drop them from its list, or the step when nothing is left
    bad = [f['id'] for f in T() if f['error']]
    if not bad:
        break
    have = s.bodies()
    for f in bad:
        d = J(s.cmd('timeline.inspect', feature=f))['definition'].get('bodies') or []
        stay = [x for x in d if x in have]
        if stay and stay != d:
            c('timeline.edit', feature=f, set=dict(bodies=stay))
        else:
            c('timeline.delete', features=[f])
for n in ('Encoder lights', 'Encoder menu'):
    c('body.rename', body=n + ' simple', name=n)
for name, comp in new:  # last: the steps above delete moves they share with the makers' parts
    if comp not in [k['name'] for k in c('component.list')['components']]:  # it went with the maker's part
        c('component.create', name=comp, parent=NAME[next(k['parent'] for k in C if k['name'] == comp)], activate=False)
    c('component.move_bodies', bodies=[name.removesuffix(' simple')], component=comp)
for k in c('component.links')['links']:  # the cables come from build/, which is not in git: their bodies stay, the link goes
    if '/build/' in k['path']:
        c('component.break_link', component=k['component'])
N = s.bodies()
left = [n for n in old if n in N and not n.startswith('Encoder')]
print(len(B), '->', len(N), 'bodies; left:', left, 'open:', [n for n in N if not N[n]['closed']], 'errors:', [f['name'] for f in T() if f['error']])
lost = [n for n in B if n not in N and n not in old]
print('lost:', lost[:20])
moved = [n for n in N if n in B and n not in old and any(abs(x - y) > 0.05 for e in ('min', 'max') for x, y in zip(B[n]['bbox'][e], N[n]['bbox'][e]))]
if left or lost or moved:
    sys.exit(f'nothing written: left {left[:9]}, lost {lost[:9]}, moved {moved[:20]}')
if os.path.exists(OUT):
    os.remove(OUT)
c('file.save', path=OUT)  # beside the model: SolidCraft writes the links to the part files from the folder it saves in
with zipfile.ZipFile(OUT) as z:
    K = {i.filename: z.read(i) for i in z.infolist() if not i.filename.startswith('provenance/')}
with zipfile.ZipFile(OUT, 'w', zipfile.ZIP_DEFLATED) as z:
    for k, v in K.items():
        z.writestr(k, v)
bad = re.compile(rb'pico-w|lcd-2inch|pec11r-4x25f|/Users/|\.\./[\w./-]+\.sc|[\w.]{3,}@(?!icloud\.com)[\w-]{3,}\.[a-z]{2,}', re.I)  # makers' files, local paths, links out of this folder, mail addresses (three letters and more: shorter ones turn up by chance in packed pictures)
with zipfile.ZipFile(OUT) as z:
    H = {i.filename: set(bad.findall(z.read(i))) for i in z.infolist()}
    print('found in the file:', {k: v for k, v in H.items() if v}, os.path.getsize(OUT) // 10**6, 'MB')
L = json.loads((r := SC(OUT).cmd('component.links'))[: r.rfind('}') + 1])['links']
wrong = [x['path'] for x in L if not x['found'] or x['path'].startswith(('/', '..', 'cad/build/'))]
print(len(L), 'links, not found from this folder:', wrong)
if wrong or any(H.values()):
    sys.exit('do not pass this file on')
