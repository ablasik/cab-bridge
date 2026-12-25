# Weight of the desk and the push at the grip that tips or slides it: the table "Stability" in ../DESIGN.md. Printed parts count with their sliced weight (slice.json), all others with volume x density, the motor with 280 g.
# overlaps.py all, then: uv run --no-project --with trimesh --with manifold3d --with scipy --with networkx --with numpy --with rtree python stability.py
import json, re, sys

sys.argv = ['collisions.py', 'x']
sys.path.insert(0, '.')
import collisions as Q
import glob

D = 'build/colobj/'
HEIGHT = 175  # mm, middle of the grip above the table
MOTOR = 280  # g, data sheet
BALLS = (1300, (125, -35, -45))  # g and place of the ballast box with 1.2 kg of steel balls
find = glob.glob
Q.glob.glob = lambda p: find(D + '*.obj')
M = Q.load()
IN = json.load(open(D + 'in.json'))
plain = lambda n: re.sub(r' \([^()]*:[^()]*\)$', '', n)  # name of a body without the place of its copy
where = lambda n: (IN.get(n) or IN.get(plain(n), '')) + '/' + n
SLICED = json.load(open('slice.json'))
PRINTED = {v['part']: v['g'] for k, v in SLICED.items() if not k.startswith('test')}
PRINTED.update({'Housing': SLICED['housing-x2']['g'], 'Control housing': SLICED['control-housing']['g']})
PRINTED.update({'Side cover': SLICED['side-cover-x2']['g'], 'Control side cover': SLICED['control-side-cover']['g']})
PRINTED.update({'End cheek L': SLICED['end-cheek-l']['g'], 'End cheek R': SLICED['end-cheek-r']['g']})
DENSITY = (  # g/cm3, the first that fits
    ('Rubber|Belt|Foot', 1.2),
    ('^W ', 3.0),
    ('PCB', 1.9),
    ('Screw|Washer|[Nn]ut |Insert|608|Shoulder|Magnet 6|Pulley|DIN|plunger', 7.8),
    ('LCD|Encoder|Pico|H[BS] |CON|Main|Node|Power|Button', 1.6),
    ('', 1.2),
)


def grams(n):
    a = re.sub(r' \(\d+\)$', '', plain(n))
    if a in PRINTED:
        return PRINTED[a]
    s = where(n).split('/')
    return abs(M[n].volume) / 1000 * next(d for p, d in DENSITY if re.search(p, n if p in ('^W ', 'PCB', 'Rubber|Belt|Foot') else s[-2] + n))


def masses():
    out, motors = [], {}
    for n, m in M.items():
        if 'allast' in where(n):
            continue
        c = m.center_mass if m.is_watertight else m.centroid
        if re.search('Motor (end|stack|shaft)', n):
            motors.setdefault(m.bounds[0][0] > 60, []).append((abs(m.volume), c))
        else:
            out.append((grams(n), c, n))
    for parts in motors.values():
        v = sum(a for a, _ in parts)
        out += [(MOTOR * a / v, c, 'motor') for a, c in parts]
    return out


def show(name, parts):
    kg = sum(p[0] for p in parts) / 1000
    y = sum(p[0] * p[1][1] for p in parts) / 1000 / kg
    feet = [M[n].bounds.mean(0)[1] for n in M if n.startswith('Rubber foot')]
    push = lambda arm: kg * 9.81 * arm / HEIGHT
    print(f'{name}: {kg:.2f} kg, tips rearwards at {push(max(feet) - y):.1f} N, forwards at {push(y - min(feet)):.1f} N, slides at {kg * 4.905:.1f} N (friction 0.5), {kg * 2.649:.1f} N (0.27)')


ALL = masses()
SMALL = [p for p in ALL if p[1][0] < 201.3 or 'cheek' in p[2].lower()]  # without the right lever module
show('three modules', ALL)
show('one lever and the control module', SMALL)
show('the same with the ballast box', SMALL + [(*BALLS, 'ballast')])
