# The electronics boards as part files of their own, ../part-files/*-board.sc, which the desk links. The board itself comes from the files the maker gets (../pcb/gerber/): outline, holes and the print of board_print.py. The parts come from board_parts.py.
# Works in tabs of the open window. After it: "Update links" in the desk (python3 with build123d for the places: uv run --no-project --python 3.12 --with build123d python board_files.py [NAME...])
import json, os, re, sys, zipfile
from collections import defaultdict
from board_parts import PLACE
from boards import B
from build123d import Plane, Vector
from solidcraft import SC

LOOK = dict(  # colour, metallic, roughness
    blk=('#1c1d20', 0, 0.6),
    tin=('#c9ccd0', 0.8, 0.35),
    cer=('#9e805c', 0, 0.6),
    gold=('#d8b04a', 0.9, 0.3),
    pcb=('#141518', 0, 0.5),
    ptc=('#1f5933', 0, 0.6),
    white=('#edede8', 0, 0.5),
    ivory=('#ece9df', 0, 0.5),
    green=('#1f6b3a', 0, 0.5),
    coil=('#3d4045', 0.2, 0.6),
)
J = lambda r: json.loads(r[: r.rfind('}') + 1])
s = SC()


def do(command, **p):
    r = s.cmd(command, **p)
    if r.lstrip()[:1] != '{':
        sys.exit(f'{command}: {r[:400]}')
    return J(r)


def canvas(name, png, middle, x, y, width):
    do('canvas.insert', path=os.path.abspath(png), plane=dict(origin=list(middle), x_dir=list(x), y_dir=list(y)), center=[0, 0], width=width, opacity=1, name=name)


for f in sys.argv[1:] or PLACE:
    n, _, body, at, xd, zd = PLACE[f]
    x0, y0, x1, y1 = B[n].box
    s.doc = {}
    s.doc = {'document': do('file.new', name=f, new_tab=True)['document_id']}
    # the board: the lower corner of the Gerber files is x 100, y -100 minus the height
    d = os.path.abspath(f'build/pcb/{n}')
    zipfile.ZipFile(f'../pcb/gerber/desk-{n}.zip').extractall(d)
    r = do(
        'file.insert_gerber',
        outline=f'{d}/desk-{n}-Outline.gbr',
        drills=[p for p in (f'{d}/desk-{n}-PTH.drl', f'{d}/desk-{n}-NPTH.drl') if os.path.exists(p)],
        thickness=1.6,
        name=body,
    )
    assert not r['skipped'], r['warnings']
    # the import paints the faces of the board green and its holes copper: a colour of the face would win over the body
    painted = [x['point'] for x in do('appearance.list')['faces'] if x['body'] == r['body']]
    do('appearance.assign', faces=painted, body=r['body'])
    P = Plane(origin=at, x_dir=xd, z_dir=zd)
    o = P.from_local_coords(Vector(x0 - 100, y1 + 100, -1.6))
    c = next(c for c in do('component.list', compact=True)['components'] if c['id'] == r['component'])
    do(
        'occurrence.move',
        occurrence=c['occurrences'][0]['id'],
        to_matrix=[v for i in range(3) for v in (*(tuple(k)[i] for k in (P.x_dir, P.y_dir, P.z_dir)), tuple(o)[i])],
        move_grounded=True,
    )
    do('body.rename', body=r['body'], name=body)
    # the print on both sides
    m = ((x0 + x1) / 2, (y0 + y1) / 2)
    canvas('Front print', f'build/pcb/{n}-top.png', P.from_local_coords((*m, 0)), P.x_dir, P.y_dir, x1 - x0)
    canvas('Back print', f'build/pcb/{n}-bottom.png', P.from_local_coords((*m, -1.6)), -P.x_dir, P.y_dir, x1 - x0)
    # the parts
    r = do('file.insert_step', path=os.path.abspath(f'build/{f}.step'), name='parts', flatten=True)
    c = next(c['id'] for c in do('component.list', compact=True)['components'] if c['name'] == 'parts')  # without its component there is no link to the folder build/
    do('component.move_features', features=[r['feature']], component=0)
    do('component.delete', component=c)
    look, group = json.load(open(f'build/{f}.json')), defaultdict(list)
    b = s.bodies()
    for k in b:
        group[look.get(re.sub(r' \(\d+\)$', '', k), 'pcb')].append(k)
    assert group['pcb'] == [body], group['pcb'][:5]
    for k, names in group.items():
        color, metal, rough = LOOK[k]
        do('appearance.assign', bodies=names, color=color, opacity=1, pbr=dict(metallic=metal, roughness=rough, dielectric_ior=1.5))
    do('document.metadata.set', values=dict(author='Andrzej Błasik <andrzej.blasik@icloud.com>', license='CC BY-NC-SA 4.0', project='DragonBridge'))
    path = os.path.abspath(f'../part-files/{f}.sc')
    if os.path.exists(path):
        os.remove(path)
    r = do('file.save_as', path=path)
    do('document.close', document_id=s.doc['document'])
    print(f, len(b), 'bodies, open:', [k for k in b if not b[k]['closed']], r['bytes'] // 1000, 'kB')
