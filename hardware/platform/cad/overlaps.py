# Every body of the desk against every other one, and both levers turned from -40 to 40 degrees against what stands still. Prints every overlap of more than 0.8 mm3 that is not meant (list MEANT in collisions.py).
# overlaps.py all     exports the saved model (three shares side by side), then checks and sweeps; about 80 s (plain python3)
# overlaps.py export K N | check | sweep   the single steps, on the meshes in build/colobj/
import sys, os, json, re, glob

if sys.argv[1] == 'all':
    import shutil, subprocess as P

    shutil.rmtree('build/colobj', ignore_errors=True)
    os.makedirs('build/colobj')
    X = [P.Popen([sys.executable, __file__, 'export', str(k), '3']) for k in range(3)]
    if any([x.wait() for x in X]):
        sys.exit('the export failed')
    U = 'uv run -q --no-project --with trimesh --with manifold3d --with scipy --with networkx --with numpy --with rtree python'.split()
    X = [P.Popen([*U, __file__, w], stdout=open(f'build/{w}.log', 'w')) for w in ('check', 'sweep')]
    [x.wait() for x in X]
    for w in ('check', 'sweep'):
        print(w + ':', open(f'build/{w}.log').read())
    sys.exit()
D = 'build/colobj/'
if sys.argv[1] == 'export':
    sys.path.insert(0, '.')
    from solidcraft import SC, MODEL

    if len(sys.argv) < 5 and sys.argv[2] == '0':  # the export reads the file on disk: it must be what the window shows. Asked once, the app takes 16 connections
        w = SC().cmd('document.list')
        w = json.loads(w[: w.rfind('}') + 1])['documents']
        assert not [d for d in w if d['dirty'] and os.path.realpath(d['path'] or '') == os.path.realpath(MODEL)], 'the open model is not saved: save it first'
    k, n = int(sys.argv[2]), int(sys.argv[3])
    s = SC(sys.argv[4] if len(sys.argv) > 4 else MODEL)
    b = s.bodies()
    os.makedirs(D, exist_ok=True)
    J = lambda t: json.loads(t[: t.rfind('}') + 1])
    C = {c['id']: c for c in J(s.cmd('component.list', compact=True, bodies=True))['components']}
    off = {
        x if isinstance(x, str) else x['name']
        for c in C.values()
        if c['name'].startswith('Other levers') or C.get(c['parent'], {}).get('name', '').startswith('Other levers')
        for x in c['bodies']
    }
    path = lambda i: (path(C[i]['parent']) + '/' if C[i]['parent'] in C else '') + C[i]['name']
    if k == 0:
        json.dump(
            {j['name']: j['values'][0]['value'] for j in J(s.cmd('joint.list'))['joints'] if j['type'] == 'revolute'}, open(D + 'angle.json', 'w')
        )  # the levers may stand anywhere
    if k == 0:
        json.dump({x if isinstance(x, str) else x['name']: path(c['id']) for c in C.values() for x in c['bodies']}, open(D + 'in.json', 'w'))
    L = sorted(x for x in b if x not in off and 'Other levers' not in x)[k::n]
    for i in range(0, len(L), 50):
        r = s.cmd('file.export', path=os.path.abspath(f'{D}{k}-{i}.obj'), bodies=L[i : i + 50], chord=0.05, curved_faces='chord', flat_faces='compact')
        if '"bytes"' not in r:
            sys.exit(r[:300])
    sys.exit()
ARG = sys.argv[:]
sys.argv = ['collisions.py', 'x']
sys.path.insert(0, '.')
import numpy as np, collisions as Q

Q.MEANT += [
    ('Rubber foot', 'Housing|Side cover|Control housing|Control side cover'),
    ('Bolt M8x65', '608|Lock nut'),
    ('Screw M3x12 DIN912 lug', 'Insert'),
]  # pressed by 0.3 mm; threads
_m = Q.meant
IN = json.load(open(D + 'in.json')) if os.path.exists(D + 'in.json') else {}
KIN = {}  # inside a linked part only the copies still say what they are: "Body171 (Screw M2x6 DIN912 display holder:2)"
for f in glob.glob(D + '*.obj'):
    for m in re.finditer(r'^[og] (Body\d+) \((?:.*/)?([^/()]*):\d+\)$', open(f).read(), re.M):
        KIN[m[1]] = m[2]


def real(n):  # a library part has a body name like Body168: the name of its component says what it is
    k = re.sub(r' \([^()]*:[^()]*\)$', '', n)
    if not re.match(r'Body\d+', k) or k not in IN:
        return n
    return KIN.get(k) or IN[k].split('/')[-1]


def meant(p, q):
    return _m(real(p), real(q))


Q.meant = meant
VOL = {}


def deep(n, v, *_):  # no exception covers this: more than a third of a screw or half of an insert lies inside another part, so its hole is missing
    for x, y in ((n[0], n[1]), (n[1], n[0])):
        a, b = real(x), real(y)
        if (
            re.match('Insert|Screw|Set screw', a)
            and not re.match('Insert|Screw|Set screw|Lock nut|Nut|Washer', b)
            and v > (0.5 if a.startswith('Insert') else 0.34) * VOL.get(x, 1e9)
        ):
            return True
    return False


from concurrent.futures import ProcessPoolExecutor

if __name__ == '__main__':
    g = glob.glob
    Q.glob.glob = lambda p: g(D + '*.obj')
    M = Q.load()
    N = sorted(M)
    lo = np.array([M[n].bounds[0] for n in N])
    hi = np.array([M[n].bounds[1] for n in N])
    if 'sweep' in ARG:
        import trimesh
        from collections import defaultdict

        b = json.load(open(D + 'in.json'))
        I = lambda n: b.get(re.sub(r' \([^()]*:[^()]*\)$', '', n), '')
        mov = lambda n: (
            'Lever arm' in n
            or 'Lever arm' in I(n)
            or re.match('Grip|Segment|Stem', n)
            or (re.search('Drive kit|Brake kit', I(n)) and re.match('.*(grip|segment)', n))
        )
        A = [n for n in M if mov(n)]
        S = [n for n in M if not mov(n)]
        J = []
        pads = [n for n in S if n.startswith('Friction pad')]
        assert len(pads) == 2, pads
        backed = {n: [] for n in pads}  # share of the face of a friction pad that has rotor behind it
        turn = lambda d: trimesh.transformations.rotation_matrix(np.radians(d), [1, 0, 0], [0, -16, 0])
        ang = json.load(open(D + 'angle.json'))
        for a in A:
            M[a].apply_transform(turn(ang['Brake lever' if M[a].bounds[0][0] > 150 else 'Drive lever']))
        for t in range(-40, 41, 8):
            R = turn(t)
            for n in pads:
                lo, hi = M[n].bounds
                c, r = (lo + hi) / 2, (hi[2] - lo[2]) / 2
                g = np.arange(-r + 0.25, r, 0.5)
                P = np.array([(hi[0] + 0.6, c[1] + y, c[2] + z) for y in g for z in g if y * y + z * z < r * r])
                m = next(M[a] for a in A if a.startswith('Rotor') and abs(M[a].bounds[0][0] - hi[0]) < 1).copy()
                m.apply_transform(R)
                backed[n].append(round(float(m.contains(P).mean()), 2))
            for a in A:
                m = M[a].copy()
                m.apply_transform(R)
                J += [((f'{a} at {t}', o), m, M[o]) for o in S if np.all(m.bounds[0] < M[o].bounds[1] - 0.01) and np.all(m.bounds[1] > M[o].bounds[0] + 0.01)]
        with ProcessPoolExecutor(4) as x:
            R = [r for r in x.map(Q.pair, J, chunksize=20) if (r[1] > 0.8 or r[1] < 0) and not Q.meant(r[0][0].rsplit(' at ', 1)[0], r[0][1])]
        O = defaultdict(list)
        [O[p.rsplit(' at ', 1)[0][:40], o[:40]].append((int(p.rsplit(' at ', 1)[1]), v)) for (p, o), v, _ in R]
        print(len(A), 'bodies move,', len(J), 'pairs, overlaps:', len(O))
        [print('  ', k, v[:6]) for k, v in O.items()]
        for n, v in backed.items():
            print('  ', n[:12], 'backed by the rotor from -40 to 40:', v, 'ok' if min(v) > 0.98 else 'NOT BACKED')
        G = [n for n in A if n.startswith('Grip')]
        for g in G:  # smallest distance of the pushed grip to what stands still
            m = M[g].copy()
            m.apply_transform(trimesh.transformations.rotation_matrix(np.radians(-40), [1, 0, 0], [0, -16, 0]))
            v = m.sample(1500)
            f = M[g].copy()
            f.apply_transform(trimesh.transformations.rotation_matrix(np.radians(40), [1, 0, 0], [0, -16, 0]))
            for d, x in ((-40, m), (40, f)):
                p = x.sample(1200)
                print(
                    '  ',
                    g[:20],
                    d,
                    'nearest',
                    sorted(
                        (round(float(trimesh.proximity.closest_point(M[o], p)[1].min()), 1), o[:34])
                        for o in S
                        if re.match(
                            'Control top|Display plate|Direction plate|Start plate|Knob|Button (reverse|neutral|forward|panto|main)(?!.*(nut|ring))|Panel|Housing',
                            o,
                        )
                        and np.all(x.bounds[0] - 45 < M[o].bounds[1])
                        and np.all(x.bounds[1] + 45 > M[o].bounds[0])
                    )[:4],
                )
        sys.exit()
    T = [(N[i], N[int(j)]) for i in range(len(N)) for j in np.nonzero(np.all((lo < hi[i] - 0.01) & (hi > lo[i] + 0.01), 1))[0] if j > i]
    VOL.update({n: abs(M[n].volume) for n in N})
    with ProcessPoolExecutor(4) as x:
        R = [r for r in x.map(Q.pair, [(t, M[t[0]], M[t[1]]) for t in T], chunksize=40) if (r[1] > 0.8 or r[1] < 0) and (not Q.meant(*r[0]) or deep(*r))]
    print(len(N), 'bodies', len(T), 'pairs, not meant:', len(R))
    [print(' ', a[:46], '|', b[:46], v, box) for (a, b), v, box in sorted(R, key=lambda r: -r[1])[:40]]
