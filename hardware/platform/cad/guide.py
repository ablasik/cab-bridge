"""The 3D model of the assembly guide on the website: every part of the public desk as a node of its own.

Run after publish.py: uv run --no-project --python 3.12 --with numpy python guide.py
Writes ../../../crates/site/assets/guide.glb.gz. The names of the nodes are the paths in bodies.json, crates/web/src/steps.rs picks parts by them."""
from collections import defaultdict
from pathlib import Path
from zipfile import ZipFile
import gzip
import json
import re
import subprocess
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
MODEL = HERE.parent / 'dragonbridge-desk-public.sc'
WORK = HERE / 'build/guide'
OUT = HERE.parents[2] / 'crates/site/assets/guide.glb.gz'
SHARES = 3
# One node for all of it: nobody mounts a single resistor, wire or letter.
WHOLE = r'.*(Main board|Pico 2 W|Panel board|Knob board|Lever board|Direction board|/Cable [^/]+|Ribbon [^/]+|Motor 17HS[^/]+)'
COARSE = r'.*(Main board|Pico 2 W|Panel board|Knob board|Lever board)'  # small things: fewer facets


def node(name, home, kin):
    if m := re.match(WHOLE, home):
        return m[0].replace(':1', '')
    base = re.sub(r'( \(.*\))+$', '', name)
    base = kin.get(base, base)
    if 'legend' in base:  # the letters go with their plate
        return home + '/' + base
    last = home.split('/')[-1]
    copy = re.search(r':\d+$', last)
    return home if copy or last.startswith(base) or re.match(r'Body\d+$', base) else home + '/' + base


def export(k):
    from solidcraft import SC

    sc = SC(str(MODEL))
    homes = json.loads((HERE / 'bodies.json').read_text())
    for joint in ('Drive lever', 'Brake lever'):
        assert '"value' in sc.cmd('joint.drive', joint=joint, value=0, quiet=True)
    # Unnamed bodies ("Body168") carry the name of their component in bodies.json, so go by the component list here as well.
    raw = sc.cmd('component.list', compact=True, bodies=True)
    parts = {c['id']: c for c in json.loads(raw[: raw.rfind('}') + 1])['components']}
    path = lambda i: (path(parts[i]['parent']) + '/' if parts[i].get('parent') in parts and parts[i]['parent'] else '') + parts[i]['name']
    home = {b if isinstance(b, str) else b['name']: path(c['id']) for c in parts.values() for b in c['bodies']}

    def where(n):
        if n in home:
            return home[n]
        if n in homes:
            return homes[n]['in']
        copy = re.search(r'\(([^()]*:[^()]*)\)$', n)
        return re.sub(r':1(?=/|$)', '', copy[1]) if copy else 'no component'

    # Of the levers that are not in this desk only the drawn plates of the drive levers, for the configurator.
    spare = lambda n: 'Other levers' in where(n) and not re.match(r'Panel N[2-5] ', n)
    names = sorted(n for n in sc.bodies() if not spare(n) and not n.startswith('Print strip'))[k::SHARES]
    (WORK / f'{k}.json').write_text(json.dumps({n: where(n) for n in names}))
    for coarse in (False, True):
        some = [n for n in names if bool(re.match(COARSE, where(n))) == coarse]
        for i in range(0, len(some), 50):
            r = sc.cmd('file.export', path=str(WORK / f'{k}-{int(coarse)}-{i}.obj'), bodies=some[i : i + 50], chord=0.4 if coarse else 0.12, curved_faces='chord', flat_faces='compact')
            assert '"bytes"' in r, r[:300]


def meshes(file):
    points = normals = 1
    for block in file.read_text().split('\no ')[1:]:
        name, _, data = block.partition('\n')
        lines = data.splitlines()
        v = np.array([line[2:].split() for line in lines if line.startswith('v ')], dtype=np.float32)
        n = np.array([line[3:].split() for line in lines if line.startswith('vn ')], dtype=np.float32)
        f = np.array([p.split('//') for line in lines if line.startswith('f ') for p in line[2:].split()], dtype=int)
        ix, faces = np.unique(f - [points, normals], axis=0, return_inverse=True)
        yield name, v[ix[:, 0]], n[ix[:, 1]], faces.reshape(-1).astype(np.uint32)
        points += len(v)
        normals += len(n)


def build():
    with ZipFile(MODEL) as z:
        doc = json.loads(z.read('document.json'))
    look = {m['name']: m['appearance'] for m in doc['user_materials']}
    own = doc['appearances']['bodies']
    homes = {n: h for k in range(SHARES) for n, h in json.loads((WORK / f'{k}.json').read_text()).items()}

    # A fastener without a name of its own ("Body168") goes by the component its copies name.
    last = lambda n: re.search(r'([^/(]*):\d+\)$', n)
    kin = {n.split(' (')[0]: m[1] for n in homes if n.startswith('Body') and (m := last(n))}
    single = lambda n: re.sub(r'( \(.*\))+$', '', n)

    def colour(name):
        base = 'End cheek R' if name == 'End cheek L' else name.split(' (')[0]
        a = own.get(name) or own.get(base) or look.get(doc['materials'].get(name) or doc['materials'].get(base)) or {'color': [120, 124, 130], 'opacity': 1}
        pbr = a.get('pbr') or {}
        return (*a['color'][:3], round(pbr.get('roughness', 0.5), 2), round(pbr.get('metallic', 0), 2))

    parts = defaultdict(lambda: defaultdict(list))
    bodies = defaultdict(list)
    for file in sorted(WORK.glob('*.obj')):
        for name, *mesh in meshes(file):
            key = node(name, homes[name], kin)
            parts[key][colour(name)].append(mesh)
            bodies[key].append(single(name))

    # A small writer of its own: 16-bit positions and 8-bit normals keep the file at a third (KHR_mesh_quantization).
    blob, views, access, gl, nodes, mats = bytearray(), [], [], [], [], {}

    def put(data, count, kind, comp, target, normalized=False, stride=None, **more):
        while len(blob) % 4:
            blob.append(0)
        views.append({'buffer': 0, 'byteOffset': len(blob), 'byteLength': data.nbytes, 'target': target, **({'byteStride': stride} if stride else {})})
        blob.extend(data.tobytes())
        access.append({'bufferView': len(views) - 1, 'componentType': comp, 'count': count, 'type': kind, **({'normalized': True} if normalized else {}), **more})
        return len(access) - 1

    lin = lambda c: c / 255 / 12.92 if c / 255 <= 0.04045 else ((c / 255 + 0.055) / 1.055) ** 2.4
    for name, by in sorted(parts.items()):
        all_v = np.concatenate([m[0] for g in by.values() for m in g])
        low, high = all_v.min(0), all_v.max(0)
        scale = float((high - low).max()) / 65535 or 1.0
        prims = []
        for key, group in by.items():
            v = np.concatenate([m[0] for m in group])
            n = np.concatenate([m[1] for m in group])
            offsets = np.cumsum([0, *[len(m[0]) for m in group[:-1]]])
            f = np.concatenate([m[2] + o for m, o in zip(group, offsets)]).astype(np.uint32)
            q = np.zeros((len(v), 4), np.uint16)
            q[:, :3] = np.round((v - low) / scale).clip(0, 65535)
            b = np.zeros((len(v), 4), np.int8)
            b[:, :3] = np.round(n / np.linalg.norm(n, axis=1, keepdims=True).clip(1e-9) * 127)
            small = len(v) < 65536
            pos = put(q, len(v), 'VEC3', 5123, 34962, stride=8, min=q[:, :3].min(0).tolist(), max=q[:, :3].max(0).tolist())
            nor = put(b, len(v), 'VEC3', 5120, 34962, True, 4)
            idx = put(f.astype(np.uint16) if small else f, len(f), 'SCALAR', 5123 if small else 5125, 34963)
            prims.append({'attributes': {'POSITION': pos, 'NORMAL': nor}, 'indices': idx, 'material': mats.setdefault(key, len(mats))})
        gl.append({'primitives': prims})
        # Model is Z up, glTF is Y up: the root node turns it.
        same = len(bodies[name]) if len(set(bodies[name])) == 1 else 1  # six feet are one node
        nodes.append({'name': name, 'extras': {'n': same}, 'mesh': len(gl) - 1, 'translation': low.astype(float).round(4).tolist(), 'scale': [scale] * 3})
    nodes.append({'name': 'desk', 'rotation': [-(0.5**0.5), 0, 0, 0.5**0.5], 'children': list(range(len(nodes)))})
    tree = {
        'asset': {'version': '2.0', 'generator': 'guide.py', 'copyright': 'Andrzej Błasik, CC BY-NC-SA 4.0'},
        'extensionsUsed': ['KHR_mesh_quantization'],
        'extensionsRequired': ['KHR_mesh_quantization'],
        'scene': 0,
        'scenes': [{'nodes': [len(nodes) - 1]}],
        'nodes': nodes,
        'meshes': gl,
        'accessors': access,
        'bufferViews': views,
        'buffers': [{'byteLength': len(blob)}],
        'materials': [
            {'name': '-'.join(map(str, k)), 'pbrMetallicRoughness': {'baseColorFactor': [*map(lin, k[:3]), 1], 'roughnessFactor': k[3], 'metallicFactor': k[4]}} for k in mats
        ],
    }
    pad = lambda b, c: b + c * (-len(b) % 4)
    head, body = pad(json.dumps(tree, separators=(',', ':')).encode(), b' '), pad(bytes(blob), b'\0')
    word = lambda *n: b''.join(int(i).to_bytes(4, 'little') for i in n)
    data = b'glTF' + word(2, 28 + len(head) + len(body)) + word(len(head)) + b'JSON' + head + word(len(body)) + b'BIN\0' + body
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(gzip.compress(data, 9, mtime=0))
    (WORK / 'nodes.txt').write_text('\n'.join(sorted(parts)))
    print(len(parts), 'parts,', sum(a['count'] for a in access if a['type'] == 'SCALAR') // 3, 'triangles,', len(mats), 'materials,', OUT.stat().st_size // 1024, 'kB')


if __name__ == '__main__':
    if len(sys.argv) > 1:
        export(int(sys.argv[1]))
    else:
        WORK.mkdir(parents=True, exist_ok=True)
        for old in WORK.glob('*'):
            old.unlink()
        jobs = [subprocess.Popen([sys.executable, __file__, str(k)]) for k in range(SHARES)]
        if any([j.wait() for j in jobs]):
            sys.exit('the export failed')
        build()
