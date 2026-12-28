# Overlaps that are meant, and reading and cutting of the exported meshes. Used by overlaps.py.
import glob, json, re

b = json.load(open('bodies.json'))
import numpy as np, trimesh
from collections import defaultdict

# overlaps that are meant: (one body, the other one)
MEANT = [
    ('Insert ', '.*'),
    ('Print strip', '.*'),  # pressed in hot; strips of the print, cut off before use
    ('W ', '.*plug|HP2_0'),  # wires inside their sleeve and plug
    ('.*(pins?|pin \\d+)( \\(2\\))?$', '.*(header|plug|socket|[JP][HJ]?\\d?|PH)( \\(2\\))?$'),
    ('(Main|Node) J\\d header', '(Main|Node) J\\d socket'),
    ('Foot ', 'Housing|Side cover|Control|Bar'),  # rubber feet carry the frame with 0.3 mm of preload
    ('Belt 252', 'Rotor|Pulley'),  # teeth in their grooves
    ('Set screw M3x4|Motor shaft', 'Pulley'),
    ('Spring plunger M5', 'Frame'),
    ('Screw M3x12 DIN912 motor', 'Motor '),  # threads in the end bell
    ('Set screw M3x10', 'Rotor'),  # cuts its thread into the plastic
    ('Screw M5x25', 'Motor '),  # its head rests on the motor
    ('(Screw|Set screw) M2', 'Housing|Control housing|Control top|Display plate|Direction plate|Start plate|Panel'),
    ('Lock nut|Nut |Shoulder|608', 'Lock nut|Nut |Shoulder|Screw|Set screw|608'),  # threads and seats of metal parts
    ('CON IDC .*socket', '(Main|Lever board|Knobs) J\\d( pin)?( \\(.*)?$|W (ribbon|knobs) '),  # ribbon sockets on their headers, wires pressed into them
    ('W ', 'W |(Main|Lever board|Knobs|Panel|Direction) J\\d'),
    ('W (motor|encoder) a', 'Motor '),  # leads that come out of the motor
    ('CON ', 'CON '),  # pins in their plastic, sockets on their pins
    ('Shapes|Symbols', 'Shapes|Symbols'),
    ('Encoder', 'PCB knobs'),
]  # the maker's Pico; lugs in their holes
PLASTIC = 'Control|Display plate|Direction plate|Start plate|Panel|Housing|Side cover'


def meant(p, q):
    for a, z in ((p, q), (q, p)):  # the fastener module names its bodies by number, the part says what they are
        if re.search('Screw M2x', str(b.get(a, {}).get('in', ''))) and re.match(PLASTIC, z):
            return True
    p, q = [re.sub(r' \([^()]*:[^()]*\)$', '', x) for x in (p, q)]
    if p.startswith('W ') and q.startswith('W ') and re.match(r'W (ribbon right|ribbon|\S+)', p)[0] == re.match(r'W (ribbon right|ribbon|\S+)', q)[0]:
        return True  # wires of one cable
    return any((re.match(x, a) and re.match(y, b)) for x, y in MEANT for a, b in ((p, q), (q, p))) or p.split(' lead')[0] == q.split(' lead')[0]


def load():
    M = {}
    for f in glob.glob('build/obj/*.obj'):
        V = []
        F = defaultdict(list)
        n = None
        for l in open(f):
            if l[:2] == 'v ':
                V.append([float(x) for x in l.split()[1:4]])
            elif l[:2] in ('o ', 'g '):
                n = l[2:].strip()
            elif l[:2] == 'f ':
                F[n].append([int(x.split('/')[0]) - 1 for x in l.split()[1:4]])
        V = np.array(V)
        for n, q in F.items():
            m = trimesh.Trimesh(V[np.array(q)].reshape(-1, 3), np.arange(len(q) * 3).reshape(-1, 3), process=True)
            m.merge_vertices()
            M[n] = m
    return M


def pair(a):
    n, p, q = a
    try:
        v = trimesh.boolean.intersection([p, q], engine='manifold', check_volume=False)
        return n, round(float(v.volume), 3), v.bounds.round(1).tolist() if v.volume > 0 else None
    except Exception as e:
        return n, -1, repr(e)[:80]
