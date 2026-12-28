"""Small contacts below overlaps.py's threshold. Run in cad/ with the private desk and build123d."""
from functools import lru_cache
from math import degrees
from itertools import combinations
from pathlib import Path
from tempfile import TemporaryDirectory

from build123d import Pos, Rot, import_step
from board_parts import A
from boards import B
from models import model
from solidcraft import MODEL, SC


def common(a, b):
    result = a.intersect(b)
    return list(result.solids()) if result else []


def separate(a, b, label):
    volume = sum(x.volume for x in common(a, b))
    if volume > 1e-6:
        raise ValueError(f'{label}: overlap {volume:.6f} mm³')


def packages():
    for fp in ('JST_B4B_XH', 'JST_B8B_XH', 'GCT_USB4105', 'SOT223', 'CP_63x77', 'BOURNS_PEC11R_4'):
        parts = model(fp)
        for (na, _, a), (nb, _, b) in combinations(parts, 2):
            separate(a, b, (fp, na, nb))
        print(fp, len(parts), 'solids checked')


def encoders(get):
    # Local XY parallel to the PCB. The free-state manufacturer's model includes
    # spring clips. Only the two outside bends may intersect the board.
    # The assembly moves both the display and the board up the slope.
    turn = Rot(-degrees(A), 0, 0)
    bounds = (turn * get('PCB knobs')).bounding_box()
    x0, y0, _, _ = B['knobs'].box
    local = Pos(x0 - bounds.min.X, y0 - bounds.min.Y, -bounds.max.Z) * turn
    board = local * get('PCB knobs')
    plate = local * get('Display plate')
    for ref, name in [('SW1', 'lights'), ('SW2', 'menu')]:
        part = next(p for p in B['knobs'].parts if p['ref'] == ref)
        x, y = part['x'], part['y']
        encoder = local * get('Encoder ' + name)
        separate(encoder, plate, name)
        hits = sorted(common(encoder, board), key=lambda s: s.center().X)
        if len(hits) != 2:
            raise ValueError(f'{ref}: expected two spring contacts, got {len(hits)}')
        for side, hit in zip((-1, 1), hits):
            box = hit.bounding_box()
            if not (6.4 < side * (box.center().X - x) < 7 and abs(box.center().Y - y) < 0.01
                    and box.size.Y <= 2.51 and box.size.X <= 0.41 and hit.volume < 0.16):
                raise ValueError(f'{ref}: unexpected contact {box}, {hit.volume} mm³')
        knob = local * get('Knob ' + name)
        fixed = [plate, local * get('Encoder ' + name + ' nut'), local * get('Encoder ' + name + ' washer')]
        separate(knob, encoder, name)
        for travel in (0, 0.25, 0.5):
            moved = Pos(0, 0, -travel) * knob
            gaps = [moved.distance_to(item) for item in fixed]
            if min(gaps) <= 0:
                raise ValueError(f'{ref}: knob touches plate or hardware at {travel} mm')
            print(ref, travel, 'mm, gaps to plate, nut and washer', [round(g, 3) for g in gaps])


def desk():
    session = SC(MODEL)
    with TemporaryDirectory(dir='build') as folder:
        @lru_cache(None)
        def get(name):
            path = Path(folder, name + '.step').resolve()
            reply = session.cmd('file.export', path=str(path), bodies=[name])
            if '"bytes"' not in reply:
                raise RuntimeError(reply[:300])
            solid, = import_step(path).solids()
            return solid

        encoders(get)
        for side in ('left', 'right'):
            for height in ('low', 'high'):
                holder = f'Display holder {side} {height}'
                separate(get(holder), get('Display plate'), holder)
        separate(get('Direction plate'), get('Housing'), 'Direction')
        separate(get('Start plate'), get('Housing (Lever module:2/Lever housing:1)'), 'Start')


if __name__ == '__main__':
    packages()
    desk()
