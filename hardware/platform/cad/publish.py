# Writes ../dragonbridge-desk-public.sc, the model that may be passed on (plain python3): simple shapes of our own instead of the makers' Pico and encoders, no log with names and addresses.
import json, math, os, re, sys, zipfile
from solidcraft import SC, MODEL

OUT = MODEL.replace('.sc', '-public.sc')
TMP = os.path.abspath('build/public/dragonbridge-desk.sc')
os.makedirs('build/public', exist_ok=True)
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
home = lambda n: next(k['name'] for k in C if n in k['bodies'])
new = []


def box(name, comp, at, d, color, tilt=0):  # at: middle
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
    c('appearance.assign', bodies=[name], color=color)
    new.append((name, comp))


def cyl(name, base, r, h):
    c('solid.cylinder', base=base, radius=str(r), height=str(round(h, 3)), operation='join', participants=[name], name=name + ' round')


# Pico 2 W: board, radio can, chip, USB socket
pw = home('Shapes: Dielectric')
P = [n for k in C if k['name'] == pw for n in k['bodies']]
usb = next(n for n in P if 'SHELL' in n)
for n, name, col in (
    ('Shapes: Dielectric', 'Pico 2 W board', '#1f6b3a'),
    ('Symbols: Cube', 'Pico 2 W radio', '#b9bec4'),
    ('Symbols: Boss-Extrude1', 'Pico 2 W chip', '#101214'),
    (usb, 'Pico 2 W USB socket', '#b9bec4'),
):
    box(name, pw, mid(n), size(n), col)
# encoders: body, bushing 7 mm, shaft 6 mm on the axis of the nut
for n in ('Encoder lights', 'Encoder menu'):
    m = mid(n + ' nut')
    lo, hi = bb(n)['min'], bb(n)['max']
    top = bb(n + ' washer')['min'][2] - 4
    name = n + ' simple'
    box(name, home(n), [mid(n)[0], mid(n)[1], (top + lo[2] + 3) / 2], [size(n)[0], size(n)[1], top - lo[2] - 3], '#8d949c')
    cyl(name, [m[0], m[1], top - 0.1], 3.5, bb(n + ' nut')['max'][2] - top + 0.6)
    cyl(name, [m[0], m[1], top], 3, hi[2] - top)
for name, comp in new:
    c('component.move_bodies', bodies=[name], component=comp)
old = P + ['Encoder lights', 'Encoder menu']
T = lambda: J(s.tool('inspect_design', measure=False, sketches=False))['timeline']
F = [f['id'] for x in c('model.body_features')['bodies'] if x['body'] in old for f in x['features']]
c('timeline.delete', features=sorted(set(F)))
for _ in range(4):  # what only moved the deleted bodies
    b = [f['id'] for f in T() if f['error'] and not f['name'].startswith('Originals')]
    if not b:
        break
    c('timeline.delete', features=b)
for f in [f for f in T() if f['error']]:  # one step hides the originals of all copied parts: drop the deleted ones from its list
    d = J(s.cmd('timeline.inspect', feature=f['id']))['definition']
    have = s.bodies()
    c('timeline.edit', feature=f['id'], set=dict(bodies=[x for x in d['bodies'] if x in have]))
for n in ('Encoder lights', 'Encoder menu'):
    c('body.rename', body=n + ' simple', name=n)
N = s.bodies()
left = [n for n in old if n in N and not n.startswith('Encoder')]
print(len(B), '->', len(N), 'bodies; left:', left, 'open:', [n for n in N if not N[n]['closed']], 'errors:', [f['name'] for f in T() if f['error']])
lost = [n for n in B if n not in N and n not in old]
print('lost:', lost[:20])
c('file.save', path=TMP)
with zipfile.ZipFile(TMP) as a, zipfile.ZipFile(OUT, 'w', zipfile.ZIP_DEFLATED) as z:
    for i in a.infolist():
        if not i.filename.startswith('provenance/'):
            z.writestr(i.filename, a.read(i))
bad = re.compile(rb'pico-w|lcd-2inch|pec11r-4x25f|/Users/|[\w.]+@(?!icloud\.com)[\w-]+\.[a-z]{2,}', re.I)  # makers' files, local paths, mail addresses
with zipfile.ZipFile(OUT) as z:
    H = {i.filename: set(bad.findall(z.read(i))) for i in z.infolist()}
    print('found in the file:', {k: v for k, v in H.items() if v}, os.path.getsize(OUT) // 10**6, 'MB')
