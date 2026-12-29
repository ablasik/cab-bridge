"""Build the app's exterior mesh from the redistributable SolidCraft assembly."""
from collections import defaultdict
from pathlib import Path
from zipfile import ZipFile
import gzip
import json
import re

import numpy as np
import trimesh

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[2] / 'crates/scene/assets'
SRC = HERE / 'build/twin'
MODEL = HERE.parent / 'dragonbridge-desk-public.sc'
# Numbers on the controller, in SolidCraft's GQ16 order.
RINGS = [3, 4, 5, 8, 10, 7, 6, 11, 60, 61, 62, 63, 2, 1, 0, 38, 37, 36]


def group(name):
    # The document includes hidden spares at the same coordinates as the
    # installed N1/N7 plates and G3/G2 handles. OBJ export includes them too.
    if re.match(r'Panel N[2-6] |Grip G[14] ', name):
        return None
    if name in ('Knob lights', 'Knob menu'):
        return 'knob_' + name.split()[-1]
    if name.startswith(('GQ16 ring', 'GQ16 body')):
        index = int(name.split('(')[1][:-1]) if '(' in name else 1
        kind = 'lamp' if name.startswith('GQ16 ring') else 'button'
        return f'{kind}_{RINGS[index - 1]}'
    if 'legend' in name:
        return 'red' if 'legend red' in name else 'ink'
    if name.startswith(('Housing', 'Control ', 'Side cover', 'Panel N')):
        return 'navy'
    if name.startswith(('Grip ', 'Rotor', 'Stem H60')):
        side = 'brake' if 'G2' in name or 'Brake kit' in name else 'drive'
        return side + ('_yellow' if name == 'Grip G3 cap' else '_black')
    if name.startswith(('Display plate', 'Start plate', 'Direction plate')):
        return 'black'
    if name == 'Alerter ring':
        return 'alerter'
    if name.startswith('Rubber foot'):
        return 'feet'
    if name.startswith(('End cheek', 'Guide')):
        return 'black'
    if re.match(r'Body16[1256]\b', name):
        return 'blackSteel'
    if re.match(r'Body163\b|Screw M2x6', name):
        return 'steel'
    if name in ('LCD 3.5 image', 'LCD 3.5 glass'):
        return name.split()[-1]


def geometry(file):
    # OBJ indices are absolute within each file. Preserve the CAD surface normals
    # at sharp edges, even when two faces share a vertex.
    points = normals = 1
    for block in file.read_text().split('\no ')[1:]:
        name, _, data = block.partition('\n')
        key = group(name)
        if key:
            v = np.array([line[2:].split() for line in data.splitlines() if line.startswith('v ')], dtype=float)
            n = np.array([line[3:].split() for line in data.splitlines() if line.startswith('vn ')], dtype=float)
            f = np.array([pair.split('//') for line in data.splitlines() if line.startswith('f ') for pair in line[2:].split()], dtype=int)
            ix, faces = np.unique(f - [points, normals], axis=0, return_inverse=True)
            assert ix.min() >= 0, name
            yield key, name, trimesh.Trimesh(vertices=v[ix[:, 0]].round(4), faces=faces.reshape(-1, 3),
                                       vertex_normals=n[ix[:, 1]].round(4), process=False)
        points += data.count('\nv ')
        normals += data.count('\nvn ')


def export():
    from solidcraft import SC
    sc = SC(str(MODEL))
    bodies = sc.bodies()
    raw = sc.cmd('joint.list')
    driven = set()
    for joint in json.loads(raw[:raw.rfind('}') + 1])['joints']:
        if joint['name'] in ('Drive lever', 'Brake lever'):
            result = sc.cmd('joint.drive', joint=joint['name'], value=0, quiet=True)
            assert '"value' in result, result[:250]
            driven.add(joint['name'])
    assert len(driven) == 2
    names = [name for name in sorted(bodies) if group(name) and 'Other levers' not in name]
    SRC.mkdir(exist_ok=True, parents=True)
    for i in range(0, len(names), 50):
        path = SRC / f'parts-{i}.obj'
        result = sc.cmd('file.export', path=str(path), bodies=names[i:i+50], chord=0.05, curved_faces='chord', flat_faces='compact')
        assert '"bytes"' in result, result[:250]
        yield path


def assign_materials(tree, assignments, palette):
    def linear(channel):
        c = channel / 255
        return c / 12.92 if c <= .04045 else ((c + .055) / 1.055) ** 2.4

    # SolidCraft stores sRGB bytes. glTF factors are linear. Only supply a
    # finish for materials whose appearance has no explicit PBR parameters.
    defaults = {
        'PETG-CF Dusk Blue': (.59, 0), 'PETG black': (.39, 0),
        'PETG yellow': (.36, 0), 'PETG red': (.54, 0), 'PETG white': (.54, 0),
        'Aluminium black anodised': (.43, .65), 'Polyurethane clear': (.48, 0),
    }
    names = sorted(set(assignments.values()))
    tree['materials'] = []
    for name in names:
        appearance = palette[name]
        if 'pbr' in appearance:
            pbr = appearance['pbr']
            rough, metal = pbr['roughness'], pbr['metallic']
        else:
            rough, metal = defaults[name]
        alpha = appearance['opacity']
        tree['materials'].append({
            'name': name, 'alphaMode': 'BLEND' if alpha < 1 else 'OPAQUE',
            'pbrMetallicRoughness': {
                'baseColorFactor': [*map(linear, appearance['color']), alpha],
                'roughnessFactor': rough, 'metallicFactor': metal,
            },
        })
    for mesh in tree['meshes']:
        mesh['primitives'][0]['material'] = names.index(assignments[mesh['name']])


def build(files):
    with ZipFile(MODEL) as archive:
        doc = json.loads(archive.read('document.json'))
    palette = {m['name']: m['appearance'] for m in doc['user_materials']}
    assignments = {}
    parts = defaultdict(list)
    for file in files:
        for key, name, shape in geometry(file):
            # The left cheek mirrors the right. Repeated occurrences inherit
            # their source material unless the document specifies an override.
            source = 'End cheek R' if name == 'End cheek L' else name.split(' (')[0]
            material = doc['materials'].get(name) or doc['materials'][source]
            if assignments.setdefault(key, material) != material:
                raise ValueError(f'Mixed materials for {key}: {name} has {material}')
            parts[key].append(shape)
    scene = trimesh.Scene()
    assert len(parts['drive_black']) == 3 and len(parts['brake_black']) == 4
    # Set each encoder's origin on its own spindle. The two knob axes are
    # normal to the LCD. Keep origins in scene metadata, in CAD millimetres.
    pivots = {}
    for key in ('knob_menu', 'knob_lights'):
        knob, = parts[key]
        pivot = knob.bounds.mean(axis=0)
        pivots[key] = pivot.tolist()
        knob.apply_translation(-pivot)
        knob.apply_transform(trimesh.transformations.rotation_matrix(np.radians(-57), [1, 0, 0]))
    # Split the circular centre out of the one-piece GQ16 model. Derive
    # the press direction from the ring on each of the three panels.
    for i in RINGS:
        ring, = parts[f'lamp_{i}']
        button, = parts.pop(f'button_{i}')
        axis = np.linalg.eigh(np.cov(ring.vertices.T))[1][:, 0]
        if axis[2] < 0:
            axis *= -1
        rel = button.vertices - ring.bounds.mean(axis=0)
        depth = rel @ axis
        radius = np.linalg.norm(rel - np.outer(depth, axis), axis=1)
        cap = ((radius < 4.73) & (depth > -.35))[button.faces].all(axis=1)
        assert cap.any() and not cap.all(), i
        pivots[f'cap_{i}'] = axis.tolist()
        material = assignments.pop(f'button_{i}')
        for key, keep in ((f'cap_{i}', cap), ('bezels', ~cap)):
            if assignments.setdefault(key, material) != material:
                raise ValueError(f'Mixed button materials for {key}')
            shape = button.copy()
            shape.update_faces(keep)
            shape.remove_unreferenced_vertices()
            parts[key].append(shape)
    display, = parts.pop('image')
    glass, = parts['glass']
    assignments.pop('image')
    # Front face just above the glass, in the same frame as the original desk.
    a = np.radians(57)
    normal = np.array([0, -np.sin(a), np.cos(a)])
    center = display.bounds.mean(axis=0)
    center += normal * ((glass.vertices @ normal).max() - center @ normal + .15)
    for key, meshes in parts.items():
        mesh = trimesh.util.concatenate(meshes)
        scene.add_geometry(mesh, node_name=key, geom_name=key)
        print(key, len(mesh.faces))

    def finalize(tree):
        assign_materials(tree, assignments, palette)
        tree['scenes'][0]['extras'] = {
            'pivots': pivots, 'lcd': center.tolist(),
            'width': float(display.extents[0]),
            'height': float(display.extents @ [0, np.cos(a), np.sin(a)]),
        }

    data = trimesh.exchange.gltf.export_glb(scene, include_normals=True, tree_postprocessor=finalize)
    (OUT / 'desk.glb.gz').write_bytes(gzip.compress(data, mtime=0))


if __name__ == '__main__':
    build(export())
