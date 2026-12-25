# Overlaps that are meant, and reading and cutting of the exported meshes. Used by overlaps.py.
import glob, json, os, re, sys

b = json.load(open('bodies.json'))
import numpy as np, trimesh
from collections import defaultdict
from concurrent.futures import ProcessPoolExecutor

# overlaps that are meant: (one body, the other one)
MEANT = [
    ('Insert ', '.*'),
    ('Print strip', '.*'),  # pressed in hot; strips of the print, cut off before use
    ('W ribbon', 'W tail'),  # one ribbon, both ends in the same socket
    ('W ', '.*plug|HP2_0'),  # wires inside their sleeve and plug
    ('W tail', 'CON IDC socket'),  # clamped in its strain relief
    ('.*(pins?|pin \\d+)( \\(2\\))?$', '.*(header|plug|socket|[JP][HJ]?\\d?|PH)( \\(2\\))?$'),
    ('(Main|Node) J\\d header', '(Main|Node) J\\d socket'),
    ('Foot ', 'Housing|Side cover|Control|Bar'),  # rubber feet carry the frame with 0.3 mm of preload
    ('623-2RS', 'Segment S'),  # the arm is drawn in its middle position, at rest it lies 1.6 degrees lower
    ('Set screw M[34]', 'Frame|Magnet cap'),
    ('(Screw|Set screw) M2', 'Frame|Detent arm|Control top|Display plate|Direction plate|Start plate|Panel|Sensor bracket'),
    ('(Screw|Set screw) M2', 'Lever sensor bracket|Motor sensor holder|Housing'),  # threads cut into plastic
    ('Screw M3x1[04] DIN912 motor', 'Motor '),  # threads in the end bell
    ('Set screw M4', 'Pulley'),
    ('Set screw M3', 'Motor magnet cap'),
    ('Belt', 'Rotor|Pulley'),  # teeth in their grooves
    ('Shoulder screw', '608|Lock nut|Washer|Magnet cap'),
    ('H[BS] |PCB haptic', 'H[BS] '),
    ('Lock nut|Nut |Bolt|608|623', 'Lock nut|Nut |Bolt|Screw|Set screw|608|623'),  # threads and seats of metal parts
    ('CON ', 'CON '),  # pins in their plastic, sockets on their pins
    ('Shapes|Symbols', 'Shapes|Symbols'),
    ('Encoder', 'PCB knobs'),
]  # the maker's Pico; lugs in their holes
PLASTIC = 'Frame|Detent arm|Control|Display plate|Direction plate|Start plate|Panel|Sensor bracket|Lever sensor bracket|Motor sensor holder|Housing|Side cover'


def meant(p, q):
    for a, z in ((p, q), (q, p)):  # the fastener module names its bodies by number, the part says what they are
        if re.search('Screw M2x', str(b.get(a, {}).get('in', ''))) and re.match(PLASTIC, z):
            return True
    p, q = [re.sub(r' \([^()]*:[^()]*\)$', '', x) for x in (p, q)]
    if p.startswith('W ') and q.startswith('W ') and re.match(r'W (ribbon right|ribbon|tail right|tail left|\S+)', p)[0] == re.match(r'W (ribbon right|ribbon|tail right|tail left|\S+)', q)[0]:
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
