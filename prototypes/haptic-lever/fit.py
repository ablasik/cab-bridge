#!/usr/bin/env python3
"""Do motor, belt, sensors and boards fit behind the lever? Checks it against the model and draws plots/fit.svg.
Run: uv run --no-project --python 3.12 --with build123d python fit.py

Axes of a lever module as in the model of the desk: x to the right, y to the rear, z up, 0 0 0 in the middle at the height
of the axle, which lies at y = -16. Left module; the right one is its mirror image."""
import json, math, pathlib
from build123d import GeomType, Plane, Rot, import_step

HERE = pathlib.Path(__file__).resolve().parent
PLATFORM = HERE.parents[1] / 'hardware/platform'
AXLE, SWEEP = (-16.0, 0.0), 52.0  # y, z; the rotor of today reaches 52 mm from the axle
MOTOR, SIDE, BODY = (59.0, -35.0), 42.3, 39.8  # shaft; square and length of the MOONS' MS17HD2P4100, maker's page
WHEEL, PULLEY = 60 * 2 / math.tau, 20 * 2 / math.tau  # radius of GT2 with 60 and 20 teeth
FACE = -4.0  # front of the motor
half = SIDE / 2
BOARD_TOP = 3.6
# Driver module: socket (Samtec SSW, 8.51) + plastic of its pins (assumed) + the module, 5 mm by the shop's page; and its pins
MODULE, PINS = 8.5 + 2.5 + 5, 6.0
HEAT_SINK = 12


def box(x, y, z):
    return dict(x=x, y=y, z=z)


NEW = {
    'motor': box((FACE - BODY, FACE), (MOTOR[0] - half, MOTOR[0] + half), (MOTOR[1] - half, MOTOR[1] + half)),
    'motor plate': box((FACE, 0), (MOTOR[0] - half, MOTOR[0] + half), (-58.5, MOTOR[1] + half)),
    'pulley, 16 mm assumed': box((0.5, 16.5), (MOTOR[0] - 8, MOTOR[0] + 8), (MOTOR[1] - 8, MOTOR[1] + 8)),
    'motor sensor board': box((23.5, 27), (MOTOR[0] - 13, MOTOR[0] + 13), (MOTOR[1] - 13, MOTOR[1] + 13)),
    'haptic board with parts': box((-44, 20), (40, 84), (-8, 20)),
    'second lever sensor board': box((-42, -38.5), (AXLE[0] - 13, AXLE[0] + 13), (-13, 13)),
}


def section(solid, plane):
    """Outlines of a cut as lists of points."""
    lines = []
    for face in (solid & plane).faces():
        for wire in [face.outer_wire(), *face.inner_wires()]:
            points = []
            for edge in wire.order_edges():
                n = 1 if edge.geom_type == GeomType.LINE else max(4, int(edge.length / 1.5))
                points += [tuple(edge @ (i / n)) for i in range(n)]
            lines.append(points)
    return lines


# The print file of the housing lies on its left wall, turned by 36 degrees.
housing = Rot(0, 0, -36) * import_step(PLATFORM / 'print/housing-x2.step')
limits = housing.bounding_box()
rear, floor = limits.max.Y - 114.0, limits.max.X - 62.5  # the model has the rear wall at y = 114 and the floor at z = -62.5
assert abs(limits.size.Y - 246) < 0.5 and abs(limits.size.X - 128.4) < 0.5, 'the housing has changed'
side = [[(p[1] - rear, floor - p[0]) for p in line] for line in section(housing, Plane(origin=(0, 0, 50)))]
plan = [[(p[1] - rear, p[2] - 50) for p in line] for line in section(housing, Plane(origin=(floor - MOTOR[1], 0, 0), z_dir=(1, 0, 0)))]
frame = import_step(PLATFORM / 'print/frame-x2.step')
cheek = [[(p[1] - 144, p[2] - 58.5) for p in line] for line in section(frame, Plane(origin=(143, 0, 0), z_dir=(1, 0, 0)))]


def gap(a, b):
    """Largest free distance along one axis. Negative: they overlap."""
    return max(max(a[k][0] - b[k][1], b[k][0] - a[k][1]) for k in 'xyz')


bodies = {}
for name, body in json.loads((PLATFORM / 'cad/bodies.json').read_text()).items():
    where = body['in']
    if where.startswith(('Lever module/', 'Direction plate/')) or 'Ribbon left' in where:
        bodies[name] = box(*((c - s / 2, c + s / 2) for c, s in zip(body['at'], body['size'])))
SHELL = ('Housing', 'Side cover')  # hollow, so their boxes say nothing
print('New parts against the model (boxes), and against each other')
clashes = set()
for part, a in NEW.items():
    hits = sorted(n.split(' (')[0] for n, b in bodies.items() if n not in SHELL and gap(a, b) < 0)
    clashes |= set(hits)
    print(f'  {part}: {", ".join(dict.fromkeys(hits)) or "free"}')
names = list(NEW)
for i, a in enumerate(names):
    for b in names[i + 1 :]:
        assert gap(NEW[a], NEW[b]) >= 0, (a, b)

inner_floor, wall, ceiling = -58.5, -46.0, 28.0
socket = min(b['y'][0] for n, b in bodies.items() if n.startswith('CON IDC socket') and 'Lever' not in n and b['y'][0] > 50)
corner = math.hypot(MOTOR[0] - half - AXLE[0], MOTOR[1] + half - AXLE[1])
room = {
    'motor to the sweep of the rotor': corner - SWEEP,
    'motor to the socket of the ribbon': socket - (MOTOR[0] + half),
    'motor to the floor': MOTOR[1] - half - inner_floor,
    'motor to the left wall': FACE - BODY - wall,
    'second lever sensor to the left wall': NEW['second lever sensor board']['x'][0] - wall,
    'driver module in its socket to the ceiling': ceiling - BOARD_TOP - MODULE,
    'the same while it is pulled out': ceiling - BOARD_TOP - MODULE - PINS,
}
print(f'  with a heat sink of {HEAT_SINK} mm the module would have {ceiling - BOARD_TOP - MODULE - HEAT_SINK:.1f} mm')
for name, value in room.items():
    print(f'  {name}: {value:.1f} mm')
    assert value > 1
distance = math.dist(AXLE, MOTOR)
lean = math.asin((WHEEL - PULLEY) / distance)
print(f'  axle to motor shaft: {distance:.1f} mm, free belt on each side {distance * math.cos(lean):.1f} mm')
opening = [p[0] for line in side for p in line if 28 < p[1] < 35]
front, back = max(v for v in opening if v < 0), min(v for v in opening if v > 0)
unit = MOTOR[0] + half - min(p[0] for line in cheek for p in line)
print(f'  opening for the lever {back - front:.0f} mm long, frame and motor as one unit {unit:.0f} mm')

# ---------------------------------------------------------------- drawing
INK, SOFT, GRID, OLD, NEWC, BELT = '#1f2937', '#6b7280', '#d1d5db', '#9ca3af', '#2563eb', '#c2410c'
K = 3.0
svg = []


def text(x, y, words, color=INK, size=12, anchor='middle', weight=400):
    svg.append(f'<text x="{x:.1f}" y="{y:.1f}" fill="{color}" font-size="{size}" text-anchor="{anchor}" font-weight="{weight}">{words}</text>')


class View:
    """y to the right, the other axis up (side view) or down the page (from above)."""

    def __init__(self, top, zero, up):
        self.top, self.zero, self.up = top, zero, up

    def at(self, y, v):
        return 60 + (y + 132) * K, self.top + (self.zero - v if self.up else v - self.zero) * K

    def shape(self, points, color, fill='none', width=1.5, dash=''):
        d = ' '.join(f'{a:.1f},{b:.1f}' for a, b in (self.at(*p) for p in points))
        svg.append(f'<polygon points="{d}" fill="{fill}" stroke="{color}" stroke-width="{width}" stroke-dasharray="{dash}"/>')

    def rect(self, y, v, *a, **k):
        self.shape([(y[0], v[0]), (y[1], v[0]), (y[1], v[1]), (y[0], v[1])], *a, **k)

    def circle(self, c, r, color, fill='none', width=1.5, dash=''):
        x, y = self.at(*c)
        svg.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r * K:.1f}" fill="{fill}" stroke="{color}" stroke-width="{width}" stroke-dasharray="{dash}"/>')

    def line(self, a, b, color, width=1.5, ends=''):
        (x1, y1), (x2, y2) = self.at(*a), self.at(*b)
        svg.append(f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" stroke="{color}" stroke-width="{width}" {ends}/>')

    def size(self, a, b, words, shift=(0, 0)):
        """A dimension line from a to b."""
        self.line(a, b, INK, 1, 'marker-start="url(#t)" marker-end="url(#t)"')
        (x1, y1), (x2, y2) = self.at(*a), self.at(*b)
        flat = abs(x1 - x2) > abs(y1 - y2)
        text((x1 + x2) / 2 + shift[0] + (0 if flat else 6), (y1 + y2) / 2 + shift[1] + (-5 if flat else 4), words, INK, 12, 'middle' if flat else 'start', 600)

    def note(self, y, v, words, color=INK, anchor='middle', size=12):
        x, py = self.at(y, v)
        text(x, py, words, color, size, anchor)


a = View(70, 66, True)
text(60, 34, 'Lever module cut lengthwise, seen from the right', INK, 16, 'start', 600)
text(60, 54, 'Grey: housing and frame as they are. Blue: new parts. Dashed: reach of the rotor. Sizes in mm.', SOFT, 12, 'start')
for line in side:
    a.shape(line, SOFT, '#e5e7eb')
for line in cheek[:1]:
    a.shape(line, OLD, 'none', 1.2, '2 3')
a.circle(AXLE, SWEEP, OLD, 'none', 1.2, '7 5')
n = NEW['haptic board with parts']
a.rect(n['y'], n['z'], NEWC, '#dbeafe', 1, '4 3')
a.rect(n['y'], (2, BOARD_TOP), NEWC, NEWC)
a.rect((44, 64.3), (BOARD_TOP, BOARD_TOP + MODULE), NEWC, '#bfdbfe', 1)
n = NEW['motor']
a.rect(n['y'], n['z'], NEWC, '#dbeafe', 2)
ux, uz = (MOTOR[0] - AXLE[0]) / distance, (MOTOR[1] - AXLE[1]) / distance
for s in (1, -1):
    nx, nz = math.sin(lean) * ux - s * math.cos(lean) * uz, math.sin(lean) * uz + s * math.cos(lean) * ux
    a.line((AXLE[0] + WHEEL * nx, AXLE[1] + WHEEL * nz), (MOTOR[0] + PULLEY * nx, MOTOR[1] + PULLEY * nz), BELT, 3)
a.circle(AXLE, WHEEL, BELT, '#ffedd5', 2)
a.circle(MOTOR, PULLEY, BELT, '#ffedd5', 2)
a.circle(AXLE, 4, INK, '#fff')
a.circle(MOTOR, 2.5, INK, '#fff')
a.rect((101.5, 103.1), (-44, -7), OLD, OLD)
a.rect((socket, 99.5), (-34, -16.6), OLD, '#f3f4f6')
a.note(-16, 7, 'axle', size=11)
a.note(-16, -15, '60 teeth', size=11)
a.note(MOTOR[0], -46, 'motor, pulley 20 teeth', size=11)
a.note(54, 9.5, 'driver', NEWC, size=11)
a.note(75, 9, 'board', NEWC, size=11)
a.note(106, -4, 'node board', SOFT, 'end', 11)
a.note(-66, -46, 'frame, dotted', SOFT, size=11)
a.size((AXLE[0], -70), (MOTOR[0], -70), f'{MOTOR[0] - AXLE[0]:.0f}')
a.size((MOTOR[0] - half, -53), (MOTOR[0] + half, -53), f'{SIDE}')
a.size((MOTOR[0] + half, -53), (socket, -53), f'{room["motor to the socket of the ribbon"]:.1f}', (0, 0))
a.line((AXLE[0], 0), (32, 0), INK, 0.8)
a.line((32, MOTOR[1]), MOTOR, INK, 0.8)
a.size((30, 0), (30, MOTOR[1]), f'{-MOTOR[1]:.0f}')
a.size((front, 40), (back, 40), f'opening {back - front:.0f}')
a.size((-132, -80), (114, -80), '246')

b = View(560, -50, False)
text(60, 540, 'The same from above, cut at the height of the motor shaft', INK, 16, 'start', 600)
for line in plan:
    b.shape(line, SOFT, '#e5e7eb')
b.rect((-107, 110), (46, 50), SOFT, '#e5e7eb')
for x in ((-33.4, -22), (22, 33.4)):
    b.rect((-54.9, 22.9), x, OLD, 'none', 1.2, '2 3')
b.rect((AXLE[0] - 4, AXLE[0] + 4), (-34.8, 25.5), INK, '#fff')
b.rect((AXLE[0] - WHEEL, AXLE[0] + WHEEL), (2, 8), BELT, '#ffedd5')
b.rect((AXLE[0], MOTOR[0]), (2, 8), BELT, '#fed7aa')
for name in ('motor', 'motor plate', 'motor sensor board', 'second lever sensor board'):
    n = NEW[name]
    b.rect(n['y'], n['x'], NEWC, '#dbeafe', 2 if name == 'motor' else 1.5)
b.rect((MOTOR[0] - 8, MOTOR[0] + 8), (0.5, 16.5), BELT, '#ffedd5')
b.rect((MOTOR[0] - 2.5, MOTOR[0] + 2.5), (16.5, 20), INK, '#fff')
b.rect((AXLE[0] - 13.8, AXLE[0] + 11.5), (33.6, 35.4), OLD, OLD)
b.rect((101.5, 103.1), (-32, 32), OLD, OLD)
b.note(MOTOR[0], -23, 'motor')
b.note(MOTOR[0] + 15, 26.5, 'motor sensor', NEWC, 'start')
b.note(AXLE[0] - 15, -39, 'second lever sensor', NEWC, 'end')
b.note(AXLE[0] + 14, 35.6, 'AS5600, as today', SOFT, 'start')
b.note(14, 6.5, 'belt', BELT)
b.size((86, FACE - BODY), (86, FACE), f'{BODY:.0f}')
b.size((MOTOR[0] - 40, -46), (MOTOR[0] - 40, FACE), '')
b.note(MOTOR[0] - 42, -22, '42 to the wall', INK, 'end')
b.size((-70, -46), (-70, 46), '92 inside')

width, height = 60 + 246 * K + 30, 890
out = HERE / 'plots/fit.svg'
out.write_text(
    f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.0f} {height}" font-family="system-ui, sans-serif">'
    '<defs><marker id="t" viewBox="0 0 10 10" refX="5" refY="5" markerWidth="9" markerHeight="9" orient="auto"><path d="M2 8L8 2" stroke="#1f2937" stroke-width="1.6"/></marker></defs>'
    f'<rect width="{width:.0f}" height="{height}" fill="#fff"/>' + ''.join(svg) + '</svg>\n'
)
print(out.relative_to(HERE.parents[1]))
