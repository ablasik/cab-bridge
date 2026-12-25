# Puts the parts on the boards of PCBCraft: every component gets a part record that joins its symbol, its footprint and a 3D model from ../models/ (cad/models.py). The models travel inside the file. Tracks, pads and nets stay as they are.
# populate.py FILE.pc... : the name of the board stands behind desk- in the file name
import hashlib, json, os, sys, zipfile

sys.dont_write_bytecode = True
from boards import B, turn
from haptic_models import NEW

LIB, OURS = 'dragonbridge', dict(license='CC-BY-NC-SA-4.0', source=dict(kind='original', reference='DragonBridge', locator='hardware/platform/cad/models.py'))
for path in sys.argv[1:]:
    b = B[os.path.basename(path)[5:-3]]
    Q = {q['ref']: q for q in b.parts}
    with zipfile.ZipFile(path) as z:
        F = {i.filename: z.read(i) for i in z.infolist()}
    F = {k: v for k, v in F.items() if not k.startswith(('assets/', f'library/parts/{LIB}/', f'library/models/{LIB}/'))}
    P = json.loads(F['project.json'])
    where = next(k for k in F if k.endswith('/board.json'))
    board = json.loads(F[where])
    board['assignments'] = []
    put = lambda k, d: F.__setitem__(k, (json.dumps(d, indent=2, ensure_ascii=False) + '\n').encode())
    ref = lambda i: dict(library=LIB, id=i, revision=1)
    lay = {f['component']: f for f in board['footprints'] if f.get('component')}
    n = 0
    for c in P['components']:
        q, f = Q.get(c['reference']), lay.get(c['id'])
        if not q or not f:
            continue
        fp = q['fp'].lower().replace('_', '-')
        data = open(f'../models/{q["fp"]}.step', 'rb').read()
        sha = hashlib.sha256(data).hexdigest()
        F[f'assets/{sha}.step'] = data
        own = dict(OURS, source=dict(OURS['source'], locator='hardware/platform/pcb/src/haptic_models.py')) if q['fp'] in NEW else OURS
        put(f'library/models/{LIB}/{fp}.r1.json', dict(format='pcbcraft-model/1', **{k: v for k, v in ref(fp).items()}, name=q['fp'], **own, redistribution='allowed', geometry=dict(kind='step', sha256=sha, size_bytes=len(data))))
        pads = {k: v if isinstance(v, list) else [v] for k, v in f['mapping'].items()}
        model = dict(kind='library', definition=ref(fp))
        if turn(q):
            model['alignment'] = dict(rotation_mdeg=dict(x=0, y=0, z=turn(q) * 1000))
        i = c['reference'].lower()
        put(
            f'library/parts/{LIB}/{i}.r1.json',
            dict(
                format='pcbcraft-part/7',
                **ref(i),
                name=q['mpn'] or q['val'] or q['fp'],
                **OURS,
                symbol=dict(library=c['library'], id=c['definition'], revision=c['definition_revision']),
                packages=dict(default=dict(name=q['fp'], footprint=dict(library=f['library'], id=f['definition'], revision=f['definition_revision']), mapping=pads, model=model)),
            ),
        )
        board['assignments'].append({k: f[k] for k in ('component', 'library', 'definition', 'definition_revision', 'mapping', 'unconnected_pads') if k in f})
        c['part'] = dict(definition=ref(i), package='default')
        n += 1
    P['format'], P['model_storage'] = 'pcbcraft-project/72', dict(default='embed')
    put('project.json', P)
    put(where, board)
    M = dict(json.loads(F.pop('manifest.json')), format='pcbcraft-container/4')
    for name, pick in (('parts', lambda k: not k.startswith('assets/')), ('assets', lambda k: k.startswith('assets/'))):
        M[name] = [dict(path=k, size_bytes=len(F[k]), sha256=hashlib.sha256(F[k]).hexdigest()) for k in sorted(F) if pick(k)]
    F['manifest.json'] = json.dumps(M, separators=(',', ':'), ensure_ascii=False).encode()
    with zipfile.ZipFile(path, 'w', zipfile.ZIP_DEFLATED) as z:
        for k in ['manifest.json', *(p['path'] for p in M['parts'] + M['assets'])]:
            z.writestr(zipfile.ZipInfo(k), F[k], zipfile.ZIP_DEFLATED)
    print(os.path.basename(path), n, 'parts,', len(Q) - n, 'without a place', os.path.getsize(path) // 1000, 'kB')
