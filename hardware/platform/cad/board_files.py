# The electronics boards as part files of their own, ../part-files/*-board.sc, which the desk links. The board itself comes from the files the maker gets (../pcb/gerber/): outline, holes and the print of board_print.py. The parts come from board_parts.py.
# Works without the window. After it: "Update links" in the desk (python3 with build123d for the places: uv run --no-project --python 3.12 --with build123d python board_files.py [NAME...])
import json, os, re, sys, zipfile
from collections import defaultdict
from board_parts import PLACE
from boards import B
from build123d import Plane, Vector
from solidcraft import SC

LOOK = dict(  # material, g/cm3, colour, metallic, roughness: the same names in every file of the desk
    blk=('Moulded plastic black', 1.5, '#1c1d20', 0, 0.6),
    tin=('Plated metal', 8.4, '#c9ccd0', 0.8, 0.35),
    cer=('Capacitor ceramic', 5.8, '#9e805c', 0, 0.6),
    gold=('Gold-plated contact', 8.5, '#d8b04a', 0.9, 0.3),
    pcb=('FR-4 black', 1.85, '#141518', 0, 0.5),
    ptc=('PTC fuse', 1.9, '#1f5933', 0, 0.6),
    white=('Moulded plastic white', 1.5, '#edede8', 0, 0.5),
    res=('Resistor ceramic', 3.8, '#edede8', 0, 0.5),
    can=('Aluminium', 2.7, '#c4c7cb', 1, 0.42),
    ivory=('Nylon ivory', 1.14, '#ece9df', 0, 0.5),
    green=('FR-4 green', 1.85, '#1f6b3a', 0, 0.5),
    coil=('Ferrite', 4.8, '#3d4045', 0.2, 0.6),
)
J = lambda r: json.loads(r[: r.rfind('}') + 1])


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
    s = SC(empty=True)  # a design of its own for every board, not in the window of the owner
    # the board: the lower corner of the Gerber files is x 100, y -100 minus the height
    d = os.path.abspath(f'build/pcb/{n}')
    with open(f'build/pcb/{n}-drills.json') as src:
        geometry = json.load(src)
    with zipfile.ZipFile(f'../pcb/gerber/desk-{n}.zip') as archive:
        if geometry['checksums'] != {p.filename: p.CRC for p in archive.infolist()}:
            sys.exit(f'{n}: Gerbers changed, run board_print.py again')
        archive.extractall(d)
        drills = [f'{d}/{p}' for p in archive.namelist() if p.endswith('.drl')]
    r = do(
        'file.insert_gerber',
        outline=f'{d}/desk-{n}.GKO',
        drills=drills,
        thickness=1.6,
        name=body,
    )
    assert not r['skipped'], r['warnings']
    # the import paints the faces of the board green and its holes copper: a colour of the face would win over the body
    painted = [x['point'] for x in do('appearance.list')['faces'] if x['body'] == r['body']]
    do('appearance.assign', faces=painted, body=r['body'])
    if r.get('vias'):
        assert r['vias'] == len(geometry['small']), (n, r['vias'])
        do('sketch.edit', sketch=r['sketch'])
        for x, y, diameter in geometry['small']:
            do('sketch.circle.center', center=[x, y], diameter=diameter)
        result = do('sketch.finish')
        assert not result.get('failing'), result
    actual = s.bodies()[r['body']]['volume_mm3']
    expected = geometry['area'] * r['thickness']
    assert abs(actual - expected) < 0.001, (n, actual, expected)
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
        n = re.sub(r' \(\d+\)$', '', k)
        kind = look.get(n, 'pcb')
        group['res' if kind == 'white' and re.search(r' R\d+$', n) else 'can' if re.search(r' C\d+ can$', n) else kind].append(k)
    assert group['pcb'] == [body], group['pcb'][:5]
    have = {m['name'] for m in do('material.list')['materials']}  # the app offers the materials of the other open files too
    for k, names in group.items():
        material, density, color, metal, rough = LOOK[k]
        if material not in have:
            do('material.create', name=material, density_g_cm3=density, color=color, opacity=1, pbr=dict(metallic=metal, roughness=rough, dielectric_ior=1.5))
        do('material.assign', bodies=names, material=material)
    do('document.metadata.set', values=dict(author='Andrzej Błasik <andrzej.blasik@icloud.com>', license='CC BY-NC-SA 4.0', project='DragonBridge'))
    path = os.path.abspath(f'../part-files/{f}.sc')
    if os.path.exists(path):
        os.remove(path)
    r = do('file.save_as', path=path)
    s.p.kill()
    print(f, len(b), 'bodies, open:', [k for k in b if not b[k]['closed']], r['bytes'] // 1000, 'kB')
