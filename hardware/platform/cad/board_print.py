# The printed look of the boards from the files the maker gets (../pcb/gerber/): copper under black solder mask, tinned pads, white print, all holes left open. Writes build/pcb/NAME-top.png and NAME-bottom.png, both as seen from above their side.
# uv run --no-project --python 3.12 --with gerbonara --with pillow --with numpy python board_print.py [NAME...]
import json, math, os, sys, tempfile, zipfile
import numpy as np
from gerbonara import ExcellonFile, GerberFile
from gerbonara.utils import MM
from PIL import Image, ImageDraw

# KiCad's name of a layer and the ending of its file for the maker
ENDING = {'Top': 'GTL', 'Bottom': 'GBL', 'Mask_Top': 'GTS', 'Mask_Bottom': 'GBS', 'Silkscreen_Top': 'GTO', 'Silkscreen_Bottom': 'GBO', 'Paste_Top': 'GTP', 'Paste_Bottom': 'GBP', 'Outline': 'GKO'}

FINE = 2  # drawn larger by this and then scaled down
MASK, COVERED, TIN, BARE, WHITE = (18, 19, 22), (33, 35, 40), (201, 204, 208), (112, 98, 62), (236, 236, 232)


def outline_points(edges):
    """Walk a single closed board outline. KiCad can reorder and reverse its segments."""
    neighbours = {}
    for a, b in edges:
        neighbours.setdefault(a, []).append(b)
        neighbours.setdefault(b, []).append(a)
    if len(neighbours) < 3 or any(len(group) != 2 for group in neighbours.values()):
        raise ValueError('Expected one closed board outline')
    start = min(neighbours)
    path = [start]
    previous, point = start, neighbours[start][0]
    while point != start:
        path.append(point)
        a, b = neighbours[point]
        previous, point = point, b if a == previous else a
    if len(path) != len(neighbours):
        raise ValueError('Multiple board outlines')
    return path


def points(p):
    if hasattr(p, 'r') and not hasattr(p, 'outline') and not hasattr(p, 'width'):
        return [(p.x + p.r * math.cos(a / 24 * math.pi), p.y + p.r * math.sin(a / 24 * math.pi)) for a in range(48)]
    q = p.to_arc_poly() if hasattr(p, 'to_arc_poly') else p
    o, out = q.outline, []
    arcs = list(q.arc_centers or [])
    arcs += [None] * (len(o) - len(arcs))
    for i, (a, c) in enumerate(zip(o, arcs)):
        out.append(a)
        z = o[(i + 1) % len(o)]
        if c and c[1] is not None and c[1][0] is not None:
            cw, (cx, cy) = c
            s, d = math.atan2(a[1] - cy, a[0] - cx), math.atan2(z[1] - cy, z[0] - cx)
            d -= s
            d += (-2 * math.pi if d >= -1e-9 else 0) if cw else (2 * math.pi if d <= 1e-9 else 0)
            k = max(2, int(abs(d) / 0.15))
            out += [(cx + math.dist(a, (cx, cy)) * math.cos(s + d * u / k), cy + math.dist(a, (cx, cy)) * math.sin(s + d * u / k)) for u in range(1, k)]
    return out


def board(name):
    with tempfile.TemporaryDirectory() as t:
        with zipfile.ZipFile(f'../pcb/gerber/desk-{name}.zip') as archive:
            checksums = {p.filename: p.CRC for p in archive.infolist()}
            archive.extractall(t)
        read = lambda f: GerberFile.open(f'{t}/desk-{name}.{ENDING[f]}')
        (x0, y0), (x1, y1) = [[v for v in p] for p in read('Outline').bounding_box(unit=MM)]
        w = read('Outline').objects[0].aperture.equivalent_width(MM)  # the line of the outline lies half outside
        x0, y0, x1, y1 = x0 + w / 2, y0 + w / 2, x1 - w / 2, y1 - w / 2
        n = min(30, 4000 / max(x1 - x0, y1 - y0)) * FINE  # pixels per mm
        size = round((x1 - x0) * n), round((y1 - y0) * n)
        at = lambda P: [((x - x0) * n, (y1 - y) * n) for x, y in P]

        def layer(f):
            im = Image.new('1', size)
            d = ImageDraw.Draw(im)
            for o in read(f).objects:
                for p in o.to_primitives(unit=MM):
                    d.polygon(at(points(p)), fill=int(bool(p.polarity_dark)))
            return np.array(im)

        # SolidCraft imports small drills as a separate sketch. Keep their centres
        # in Gerber coordinates so board_files can cut them through the laminate.
        holes = Image.new('1', size)
        small, removed = [], 0
        for f in sorted(os.listdir(t)):
            if f.endswith('.drl'):
                for o in ExcellonFile.open(f'{t}/{f}').objects:
                    diameter = MM(o.tool.diameter, o.tool.unit)
                    length = 0 if hasattr(o, 'x') else MM(math.hypot(o.x2 - o.x1, o.y2 - o.y1), o.unit)
                    removed += math.pi * diameter**2 / 4 + length * diameter
                    if diameter < 0.5 and not length:
                        small.append([MM(o.x, o.unit), MM(o.y, o.unit), diameter])
                    for p in o.to_primitives(unit=MM):
                        ImageDraw.Draw(holes).polygon(at(points(p)), fill=1)
        inside = Image.new('1', size)
        line = outline_points(
            ((MM(o.x1, o.unit), MM(o.y1, o.unit)), (MM(o.x2, o.unit), MM(o.y2, o.unit)))
            for o in read('Outline').objects
        )
        area = abs(sum(x * v - y * u for (x, y), (u, v) in zip(line, line[1:] + line[:1]))) / 2
        with open(f'build/pcb/{name}-drills.json', 'w') as out:
            json.dump(dict(small=small, area=area - removed, checksums=checksums), out)
        ImageDraw.Draw(inside).polygon(at(line), fill=1)
        solid = np.array(inside) & ~np.array(holes)
        for side in ('Top', 'Bottom'):
            copper, opening, white = layer(side), layer(f'Mask_{side}'), layer(f'Silkscreen_{side}')
            im = np.zeros((*copper.shape, 4), np.uint8)
            im[..., :3] = MASK
            for where, colour in ((copper, COVERED), (white & ~opening, WHITE), (opening & ~copper, BARE), (opening & copper, TIN)):
                im[where, :3] = colour
            im[..., 3] = solid * 255
            q = Image.fromarray(im).resize((size[0] // FINE, size[1] // FINE), Image.LANCZOS)
            if side == 'Bottom':
                q = q.transpose(Image.FLIP_LEFT_RIGHT)
            q.save(f'build/pcb/{name}-{side.lower()}.png', optimize=True)
        print(name, q.size, f'{x1 - x0:.2f} x {y1 - y0:.2f} mm, open: {1 - solid.mean():.3f}')


os.makedirs('build/pcb', exist_ok=True)
for name in sys.argv[1:] or ('main', 'lever', 'panel', 'knobs', 'lid'):
    board(name)
