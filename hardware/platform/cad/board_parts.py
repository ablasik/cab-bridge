# The parts of every board of the desk in their place, as build/NAME.step in desk coordinates, with the shapes of models.py. board_files.py adds the board itself from its Gerber files.
# uv run --no-project --python 3.12 --with build123d python board_parts.py [NAME...]
import json, math, os, sys

os.makedirs('build', exist_ok=True)
sys.path.insert(0, '../pcb/src')
sys.dont_write_bytecode = True
from boards import B, canon, turn
from build123d import *
from jst import bx
from models import COLOURS, jst, model, soft

# parts that are files of their own in the desk
OWN = ('ONPOW_GQ16F', 'PICO_SOCKET', 'IDC_2x05', 'SOIC28', 'SOIC18', 'BOURNS_PEC11R_4')
X = 125.6  # middle of the control module
A = math.radians(57)  # slope with the display and the knobs
KW = 7.3  # the front face of the knob board lies this far below it
Y0 = 84.3695
Z0 = 34 + (Y0 - 63.026) * math.tan(A)
L = math.atan(36.75 / 42)  # slope with three buttons: their row is 4.699 mm up from its middle, the posts end 13.6 mm below its face
v, w = 4.699 - 1.5, -13.6
slope = lambda a: ((1, 0, 0), (0, -math.sin(a), math.cos(a)))
# file: board, prefix, body name of the board, where x 0 and y 0 of boards.py lie on the front face, its x and what the front looks at
PLACE = {
    'node-board': ('node', 'Node', 'PCB node', (0, 101.5, 2.2), (1, 0, 0), (0, -1, 0)),  # the posts of the rear wall stand 2.2 mm higher than the drawing of the board
    'main-board': ('main', 'Main', 'PCB main', (X, 0, 15.8), (1, 0, 0), (0, 0, 1)),
    'knob-board': ('knobs', 'Knobs', 'PCB knobs', (X, Y0 + KW * math.sin(A), Z0 - KW * math.cos(A)), *slope(A)),
    'button-board': (
        'lid',
        'Direction',
        'PCB direction',
        (0, 89.6856 + v * math.cos(L) - w * math.sin(L), 34 + 17.6856 * math.tan(L) + v * math.sin(L) + w * math.cos(L)),
        *slope(L),
    ),
    'power-board': ('power', 'Power', 'PCB power', (X, 2.3, -50.9), (1, 0, 0), (0, 0, 1)),  # on four posts of the floor, the USB-C socket just behind the rear wall
    'haptic-board': ('haptic', 'HB', 'PCB haptic', (0, -93, -52), (1, 0, 0), (0, 0, 1)),
    'haptic-sensor-lever': ('haptic-sensor', 'HS', 'PCB haptic sensor', (-40.8, -16, 0), (0, 1, 0), (1, 0, 0)),
    'haptic-sensor-motor': ('haptic-sensor', 'HS', 'PCB haptic sensor', (27.9, 61.51, -35), (0, 1, 0), (-1, 0, 0)),
}


def plugged(n):  # what stands in the sockets of the haptic boards: (name, colour, solid) on the front face of the board
    if n == 'haptic-sensor':
        return [('J1 plug', 'ivory', bx(-4.35, -14.5, 0.8, 4.35, -9.2, 3.3))]
    if n != 'haptic':
        return []
    out = [(f'{r} plug', 'ivory', bx(x - 4.35, -19.65, 1.4, x + 4.35, -17.2, 6)) for r, x in (('J3', 3.3), ('J4', 17.8))]
    for r, x, y, k in ('J2', -27.5, 6.5, 2), ('J8', -20.5, -5.71, 4):  # Molex 43645
        w = 1.5 * k + 0.7
        out.append((f'{r} plug', 'blk', soft(bx(x - 1.6, y - w, 2.6, x + 1.6, y + w, 14), 0.3)))
    x, y = -7.65, -5.71  # Watterott SilentStepStick TMC5160
    out += [
        ('driver module', 'blk', bx(x - 7.62, y - 10.16, 11, x + 7.62, y + 10.16, 12.6)),
        ('driver chip', 'blk', soft(bx(x - 3, y - 3, 12.6, x + 3, y + 3, 15), 0.2)),
    ]
    for r, x in ('J6', -1.3), ('J7', -14):
        out.append((f'driver header {r}', 'blk', bx(x - 1.27, y - 10.16, 8.5, x + 1.27, y + 10.16, 11)))
        out += [(f'driver pin {r}', 'gold', bx(x - 0.32, y - 8.89 + 2.54 * i - 0.32, 5.2, x + 0.32, y - 8.89 + 2.54 * i + 0.32, 8.5)) for i in range(8)]
    return out


if __name__ == '__main__':
    for f in sys.argv[1:] or PLACE:
        n, pre, _, at, xd, zd = PLACE[f]
        front = Plane(origin=at, x_dir=xd, z_dir=zd)
        out, look = [], {}
        for q in B[n].parts:
            if q['fp'] in OWN and n != 'haptic':
                continue
            under = q['side'] == 'B'
            own = Plane(
                origin=front.from_local_coords((q['x'], q['y'], -1.6 if under else 0)),
                x_dir=-front.x_dir if under else front.x_dir,
                z_dir=-front.z_dir if under else front.z_dir,
            )
            shapes = model(q['fp'])
            if q['fp'].startswith('JST_') and (n, q['ref']) != ('node', 'J4'):  # J4 of the node board stays free
                shapes = shapes + jst(q['fp'], canon(q['fp']), plug=True)
            for name, c, s in shapes:
                s = (own.location * Rot(0, 0, turn(q)) * s).solids()[0]
                s.label, s.color = f'{pre} {q["ref"]}{name}', Color(*COLOURS[c])
                look[s.label] = c
                out.append(s)
        for name, c, s in plugged(n):
            s = (front.location * s).solids()[0]
            s.label, s.color = f'{pre} {name}', Color(*COLOURS[c])
            look[s.label] = c
            out.append(s)
        export_step(Compound(children=out, label=f), f'build/{f}.step')
        json.dump(look, open(f'build/{f}.json', 'w'))
        print(f, len(out), all(s.is_valid for s in out))
