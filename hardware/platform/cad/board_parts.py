# The parts of every board of the desk in their place, as build/NAME.step in desk coordinates, with the shapes of models.py. board_files.py adds the board itself from its Gerber files.
# uv run --no-project --python 3.12 --with build123d python board_parts.py [NAME...]
import json, math, os, sys

os.makedirs('build', exist_ok=True)
sys.path.insert(0, '../pcb/src')
sys.dont_write_bytecode = True
from boards import B, canon
from build123d import *
from models import COLOURS, jst, model

# parts that are files of their own in the desk
OWN = ('ONPOW_GQ16F', 'BOURNS_PEC11R_4')
X = 125.6  # middle of the control module
A = math.radians(57)  # slope with the display and the knobs
KW = 7.3  # the front face of the knob board lies this far below it
Y0 = 84.3695
Z0 = 34 + (Y0 - 63.026) * math.tan(A)
L = math.atan(36.75 / 42)  # slope with three buttons: their row is 4.699 mm up from its middle, the posts end 13.6 mm below its face
v, w = 4.699 - 1.5, -13.6
slope = lambda a: ((1, 0, 0), (0, -math.sin(a), math.cos(a)))
# file: board, prefix, body name of the board, where x 0 and y 0 of the board (../pcb/src/boards.py) lie on the front face, its x and what the front looks at
PLACE = {
    'panel-board': ('panel', 'Panel', 'PCB panel', (X, 0, 15.8), (1, 0, 0), (0, 0, 1)),
    'main-board': ('main', 'Main', 'PCB main', (X, 2.3, -50.9), (1, 0, 0), (0, 0, 1)),  # on six posts of the floor, the USB-C sockets just behind the rear wall
    'lever-board': ('lever', 'Lever board', 'PCB lever', (0, 101.5, 0), (1, 0, 0), (0, -1, 0)),  # on four posts of the rear wall, x and y of the board are x and z of the module
    'knob-board': ('knobs', 'Knobs', 'PCB knobs', (X, Y0 + KW * math.sin(A), Z0 - KW * math.cos(A)), *slope(A)),
    'button-board': (
        'lid',
        'Direction',
        'PCB direction',
        (0, 89.6856 + v * math.cos(L) - w * math.sin(L), 34 + 17.6856 * math.tan(L) + v * math.sin(L) + w * math.cos(L)),
        *slope(L),
    ),
}


if __name__ == '__main__':
    for f in sys.argv[1:] or PLACE:
        n, pre, _, at, xd, zd = PLACE[f]
        front = Plane(origin=at, x_dir=xd, z_dir=zd)
        out, look = [], {}
        for q in B[n].parts:
            if q['fp'] in OWN:
                continue
            under = q['side'] == 'B'
            own = Plane(
                origin=front.from_local_coords((q['x'], q['y'], -1.6 if under else 0)),
                x_dir=-front.x_dir if under else front.x_dir,
                z_dir=-front.z_dir if under else front.z_dir,
            )
            shapes = model(q['fp'])
            if q['fp'].startswith('JST_'):
                shapes = shapes + jst(q['fp'], canon(q['fp']), plug=True)
            if q['fp'] == 'PICO_SOCKET':  # the Pico itself is the maker's model in the desk
                shapes = [x for x in shapes if x[0] in (' socket', ' header', ' pin')]
            for name, c, s in shapes:
                s = (own.location * Rot(0, 0, q['angle']) * s).solids()[0]
                s.label, s.color = f'{pre} {q["ref"]}{name}', Color(*COLOURS[c])
                look[s.label] = c
                out.append(s)
        export_step(Compound(children=out, label=f), f'build/{f}.step')
        json.dump(look, open(f'build/{f}.json', 'w'))
        print(f, len(out), all(s.is_valid for s in out))
