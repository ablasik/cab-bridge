"""The boards for the CAD scripts. `cargo tool board data` reads them from the KiCad projects, which are the source.

Millimetres, y up, seen from the front of each board.
B[name].box: left, lower, right, upper edge. B[name].parts: dict(ref, val, fp, side, x, y, angle, pads, mpn), angle: from the direction in which the model of the part is drawn, looking at its own side
pads: (number, pin name, net or None, x, y, kind), kind: ('t', drill, diameter), ('t', drill, diameter, (slot w, h, pad w, h)) or ('s', w, h)
CABLES: (name, board, plug, board, plug, colours from pin 1 on). The far plug None: a bought part
"""
import json
from pathlib import Path
import subprocess
from types import SimpleNamespace

_data = json.loads(subprocess.run(['cargo', 'tool', 'board', 'data'], cwd=Path(__file__).parent, check=True, stdout=subprocess.PIPE).stdout)


def _fixed(v):
    return tuple(map(_fixed, v)) if isinstance(v, list) else v


B = {name: SimpleNamespace(**{**b, 'box': _fixed(b['box']), 'parts': [{**q, 'pads': _fixed(q['pads'])} for q in b['parts']]}) for name, b in _data['boards'].items()}
CABLES = _fixed(_data['cables'])


def canon(fp=None):  # pads of a footprint in the direction in which its model is drawn, from the middle: (name, x, y, number, kind). Without fp the names of all footprints
    return _fixed(_data['canon'][fp]) if fp else list(_data['canon'])


def plug(b, ref):
    return next(q for q in B[b].parts if q['ref'] == ref)
