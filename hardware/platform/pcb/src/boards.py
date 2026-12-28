"""The boards as the scripts see them, read from the KiCad projects in ../kicad. KiCad is the source, nothing here writes to it.

Millimetres, y up, seen from the front of each board.
B[name].parts: dict(ref, val, fp, side, x, y, angle, pads, mpn), angle: from the direction in which the model of the part is drawn, looking at its own side
pads: (number, pin name, net or None, x, y, kind), kind: ('t', drill, diameter), ('t', drill, diameter, (slot w, h, pad w, h)) or ('s', w, h)
"""
import json
import math
from pathlib import Path
import re

KICAD = Path(__file__).resolve().parent.parent / 'kicad'
# Where the upper left corner of each board lies in the coordinates of its module, which the housing and the desk model use
CORNER = {'panel': (-65, 31), 'knobs': (40.2, 28.6), 'lid': (-38.5, 8.0), 'main': (-45, 107.5), 'lever': (-40, 6)}
# Inner layers: the Gerber endings JLCPCB names for them
INNER = {'In1': 'G2L', 'In2': 'G3L'}
TOKEN = re.compile(r'"((?:[^"\\]|\\.)*)"|([()])|([^\s()"]+)')


def sexpr(text):
    top = here = []
    stack = []
    for quoted, bracket, word in TOKEN.findall(text):
        if bracket == '(':
            stack.append(here)
            here.append([])
            here = here[-1]
        elif bracket:
            here = stack.pop()
        else:
            here.append(word or quoted)
    return top[0]


def every(node, key):
    return [x for x in node if isinstance(x, list) and x and x[0] == key]


def first(node, key):
    return next(iter(every(node, key)), None)


def numbers(node, key):
    return [float(v) for v in first(node, key)[1:]]


def field(node, name):
    return next((p[2] for p in every(node, 'property') if p[1] == name), '')


def pin_names(sheet):  # reference: {number: name}
    symbols = {s[1]: {first(p, 'number')[1]: first(p, 'name')[1] for unit in every(s, 'symbol') for p in every(unit, 'pin')} for s in every(first(sheet, 'lib_symbols'), 'symbol')}
    return {field(s, 'Reference'): symbols[first(s, 'lib_id')[1]] for s in every(sheet, 'symbol')}


class Board:
    def __init__(self, name, directory=None):
        stem = (directory or KICAD) / f'desk-{name}'
        pcb, sheet = (sexpr(stem.with_suffix('.kicad_' + kind).read_text()) for kind in ('pcb', 'sch'))
        rules = json.loads(stem.with_suffix('.kicad_pro').read_text())['board']['design_settings']['rules']
        self.name, self.title = name, first(first(sheet, 'title_block'), 'title')[1]
        self.limit = rules['min_clearance']
        self.near = 3.0  # no copper closer to the middle of a screw: an M2 washer is 5 mm wide, and a screw wears the solder mask off
        self.inner = {layer: INNER[layer] for _, copper, *_ in first(pcb, 'layers')[1:] if (layer := copper.removesuffix('.Cu')).startswith('In') and copper.endswith('.Cu')}

        edge = [p[1:] for shape in pcb if isinstance(shape, list) and shape[0].startswith('gr_') and first(shape, 'layer')[1] == 'Edge.Cuts' for p in shape if p[0] in ('start', 'end', 'mid')]
        X, Y = ([float(p[i]) for p in edge] for i in (0, 1))
        x0, y1 = CORNER[name]
        self.box = (x0, round(y1 - max(Y) + min(Y), 4), round(x0 + max(X) - min(X), 4), y1)
        self.place = lambda x, y: (round(x0 + x - min(X), 4), round(y1 - y + min(Y), 4))

        self.vias = [(*self.place(*numbers(v, 'at')), *numbers(v, 'drill')) for v in every(pcb, 'via')]
        self.keep = [([self.place(*map(float, p[1:3])) for p in every(first(first(z, 'polygon'), 'pts'), 'xy')], first(z, 'layer')[1][0])
                     for z in every(pcb, 'zone') if first(z, 'keepout') and first(z, 'name')[1:] == ['KEEPOUT']]
        self.parts, self.holes = [], []  # holes: screws only, the pegs of the plugs are smaller
        names = pin_names(sheet)
        for f in every(pcb, 'footprint'):
            self.add(f, names)
        self.parts.sort(key=lambda q: [int(v) if v.isdigit() else v for v in re.split(r'(\d+)', q['ref'])])  # KiCad saves them in no useful order

    def add(self, f, names):
        ref, at = field(f, 'Reference'), first(f, 'transform')
        if numbers(at, 'scale') != [1, 1]:
            raise ValueError(f'{self.name} {ref}: a scaled or mirrored footprint is not supported')
        (x, y), angle = numbers(at, 'translate'), numbers(at, 'rotate')[0]
        c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
        spot = lambda u, v: self.place(x + u * c + v * s, y - u * s + v * c)
        if 'board_only' in (first(f, 'attr') or []):
            self.holes += [(*spot(*numbers(p, 'at')[:2]), d) for p in every(f, 'pad') if (d := numbers(p, 'drill')[0]) > 2]
            return
        pads = []
        for p in every(f, 'pad'):
            u, v, *turned = numbers(p, 'at')
            if (turned := (turned or [0])[0] % 180) not in (0, 90):
                raise ValueError(f'{self.name} {ref}.{p[1]}: only pads at right angles are supported')
            across = lambda a, b: (b, a) if turned else (a, b)
            w, h = across(*numbers(p, 'size'))
            drill = first(p, 'drill')
            if not drill:
                kind = ('s', w, h)
            elif drill[1] == 'oval':
                a, b = across(*map(float, drill[2:4]))
                kind = ('t', a, h, (a, b, w, h))
            else:
                kind = ('t', float(drill[1]), h)
            net = first(p, 'net')
            net = net[-1].removeprefix('/') if net else ''  # KiCad puts the path of the sheet before a name that is only written on a wire
            pads.append((p[1], names[ref][p[1]], None if not net or net.startswith('unconnected-(') else net, *spot(u, v), kind))
        model = first(f, 'model')
        side = first(f, 'layer')[1][0]
        # The model is drawn at 0 degrees. Seen from the back everything turns the other way
        z = numbers(first(model, 'rotate'), 'xyz')[2]
        self.parts.append(dict(ref=ref, val=field(f, 'Value'), fp=Path(model[1]).stem, side=side, x=self.place(x, y)[0], y=self.place(x, y)[1],
                               angle=round(angle - z if side == 'F' else 180 - z - angle) % 360, pads=pads, mpn=field(f, 'Description'),
                               fields={p[1]: p[2] for p in every(f, 'property')}, footprint=f[1], rotation=angle))


B = {name: Board(name) for name in CORNER}


def canon(fp=None):  # pads of a footprint in the direction in which its model is drawn, from the middle: (name, x, y, number, kind). Without fp the names of all footprints
    first_of = {}
    for b in B.values():
        for q in b.parts:
            first_of.setdefault(q['fp'], q)
    if not fp:
        return list(first_of)
    q, k = first_of[fp], 1 if first_of[fp]['side'] == 'F' else -1
    c, s = {0: (1, 0), 90: (0, 1), 180: (-1, 0), 270: (0, -1)}[q['angle']]
    out = []
    for number, name, _, x, y, kind in q['pads']:
        u, v = k * (x - q['x']), y - q['y']
        if s:
            kind = ('s', kind[2], kind[1]) if kind[0] == 's' else kind if len(kind) == 3 else ('t', kind[3][1], kind[3][2], tuple(kind[3][i] for i in (1, 0, 3, 2)))
        out.append((name, round(c * u + s * v, 4), round(c * v - s * u, 4), number, kind))
    return out


# ------------------------------------------------------------------ cables: (name, board, plug, board, plug, colours from pin 1 on). The far board None: a bought part
CABLES = [
    ('panel', 'main', 'J5', 'panel', 'J1', 'red black orange black white black green black yellow'),
    ('display', 'knobs', 'J2', 'display', None, 'red black yellow blue green orange white violet'),
    ('lid', 'lever', 'J3', 'lid', 'J1', 'white yellow green blue orange violet black red'),
]
FLAT = {}


def plug(b, ref):
    return next(q for q in B[b].parts if q['ref'] == ref)
