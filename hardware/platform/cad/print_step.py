# Writes the print files: ../print/*.step, one exact solid per printed part, turned as it lies on the bed. No meshes are handed out: the slicer gets real cylinders and roundings.
# print_step.py raw            reads the parts of the desk from the saved model, with every linked part as its file is now
# print_step.py export [K N]   reads the designs (never saves them) and writes the STEP files, plus one fine mesh per part to build/print-check/ for the check below (plain python3)
# print_step.py verify [NAME]  compares every print file with the part as it is now, volume and size, and stops when one is older (plain python3); check does this first
# print_step.py table          collects the results of the check in slice.json
# print_step.py check [K N]    slices those meshes with Bambu Studio, because its command line cannot read STEP (needs trimesh, numpy, scipy, networkx); prints grams, minutes, arcs, warnings
import glob, json, math, os, re, sys

os.chdir(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, '.')
HOUSING = '../module-housing.sc'
COUPON = '../print/test-coupons.sc'
# file name: design, variant, body, side that lies on the bed, turn on the bed, brim, mirrored
PARTS = {
    'housing-x2': (HOUSING, 'Lever module', 'Housing', '-x', 36, 4, 0),
    'side-cover-x2': (HOUSING, 'Lever module', 'Side cover', 'x', 54, 4, 0),
    'control-housing': (HOUSING, 'Control module', 'Housing', '-x', 37, 4, 0),
    'control-side-cover': (HOUSING, 'Control module', 'Side cover', 'x', 0, 4, 0),
    'control-top': (HOUSING, 'Control module', 'Control top', '-x', 0, 4, 0),
    'end-cheek-r': (HOUSING, 'End cheek', 'End cheek', '-x', 36, 4, 0),
    'end-cheek-l': (HOUSING, 'End cheek', 'End cheek', '-x', 54, 4, 1),
    'test-t1-bearing-seats': (COUPON, None, 'T1 bearing seats', '-z', 0, 0, 0),
    'test-t2-stem-sockets': (COUPON, None, 'T2 stem sockets', '-z', 0, 0, 0),
    'test-t3-nuts-and-inserts': (COUPON, None, 'T3 nuts and inserts', '-z', 0, 0, 0),
}
# parts of the desk itself: bodies (the first is the part, the others are its letters), direction that lies on the bed, turn, brim
S = lambda deg: [0, -math.sin(math.radians(deg)), math.cos(math.radians(deg))]
SL = math.degrees(math.atan(36.75 / 42))  # faces of the two slopes
DESK = {
    'frame-x2': (['Frame'], [0, 0, -1], 0, 0),
    'rotor-x2': (['Rotor'], [-1, 0, 0], 0, 0),
    'guide-x2': (['Guide'], [0, 0, -1], 0, 0),
    'detent-arm-x2': (['Detent arm'], [0, math.sin(math.atan(2.5 / 44)), -math.cos(math.atan(2.5 / 44))], 0, 0),
    'pivot-sleeve-x2': (['Pivot sleeve'], [1, 0, 0], 0, 0),
    'spring-cup-x2': (['Spring cup'], [0, 0, -1], 0, 0),
    'segment-s1': (['Segment S1 drive and brake'], [-1, 0, 0], 0, 0),
    'segment-s10': (['Segment S10 train brake'], [-1, 0, 0], 0, 0),
    'friction-pad-x2': (['Friction pad'], [1, 0, 0], 0, 0),
    'sensor-bracket-x2': (['Sensor bracket'], [1, 0, 0], 0, 0),
    'magnet-cap-x2': (['Magnet cap'], [1, 0, 0], 0, 0),
    'spacer-x6': (['Spacer left'], [1, 0, 0], 0, 0),
    'stem-h60-x2': (['Stem H60'], [0, 0, -1], 0, 5),
    'grip-g3-t': (['Grip G3 T'], [0, 0, -1], 0, 4),
    'grip-g3-cap': (['Grip G3 cap'], [0, 0, -1], 0, 0),
    'grip-g2-ball': (['Grip G2 ball'], [0, 0, -1], 0, 4),
    'grip-g2-cap': (['Grip G2 cap'], [0, 0, -1], 0, 0),
    'panel-n1-impuls-drive': (['Panel N1 Impuls drive', 'Panel N1 legend white', 'Panel N1 legend red'], [0, 0, 1], 0, 0),
    'panel-n7-train-brake': (['Panel N7 train brake', 'Panel N7 legend white', 'Panel N7 legend red'], [0, 0, 1], 0, 0),
    'panel-n8-control': (['Panel N8 control', 'Panel N8 legend white'], [0, 0, 1], 0, 0),
    'direction-plate': (['Direction plate', 'Direction legend'], S(SL), 0, 0),
    'start-plate': (['Start plate', 'Start legend'], S(SL), 0, 0),
    'optional-ballast-box': (['Ballast box'], [0, 0, -1], 0, 0),
    'optional-ballast-lid': (['Ballast lid'], [0, 0, -1], 0, 0),
    'alerter-ring': (['Alerter ring'], [0, 0, -1], 0, 0),
    'display-plate': (['Display plate', 'Display legend'], S(57), 0, 0),
    'display-holder-x4': (['Display holder left low'], [-v for v in S(57)], 0, 0),
}
PARTS.update({n: (None, None, *v, 0) for n, v in DESK.items()})
RAW = 'build/print-raw/'
SUP = ('control-top', 'grip-g3-t')
SUPPORT = dict(
    enable_support='1', support_type='normal(auto)', support_on_build_plate_only='0', support_threshold_angle='20'
)  # guides and window of the first, undersides of the arms of the second
SOLID = {'rotor-x2': dict(sparse_infill_density='100%', sparse_infill_pattern='zig-zag')}  # the slicer refuses the grid of the profile at 100 %
TILT = {'-x': ([0, 1, 0], '-90 deg'), 'x': ([0, 1, 0], '90 deg'), 'y': ([1, 0, 0], '-90 deg'), '-z': None}  # turns that side down
W = 'build/print-check'
a = sys.argv[1:]
K, N = (int(a[1]), int(a[2])) if len(a) == 3 and a[1].isdigit() else (0, 1)
NAMES = [n for n in a[1:] if n in PARTS] or list(PARTS)[K::N]


def raw():  # the bodies of the desk as they stand, both levers at zero; the desk itself is only read
    from solidcraft import SC, MODEL

    os.makedirs(RAW, exist_ok=True)
    s = SC(MODEL)
    r = s.cmd('component.update_links')  # in memory only: the saved desk may still hold an older copy of a part
    assert '"failed": []' in r, r[:300]
    for j in ('Drive lever', 'Brake lever'):
        r = s.cmd('joint.drive', joint=j, value=0, quiet=True)
        assert '"values"' in r or '"value"' in r, r[:200]
    have = list(s.bodies())
    for n, (B, *_) in DESK.items():
        r = s.cmd(
            'file.export', path=os.path.abspath(f'{RAW}{n}.step'), bodies=[x for x in have if any(re.fullmatch(re.escape(y) + r'( \(\d+\))?', x) for y in B)]
        )
        assert '"bytes"' in r, (n, r[:200])
    print(len(DESK), 'parts read from the desk')


def lay(d):  # axis and angle that turn the direction d straight down
    a = [-d[1] * 1.0, d[0] * 1.0, 0]
    l = math.hypot(*a)
    return None if l < 1e-12 and d[2] < 0 else (([1, 0, 0] if l < 1e-12 else [x / l for x in a]), f'{math.degrees(math.acos(max(-1, min(1, -d[2]))))} deg')


def laid(n, src=None):  # the part as it lies on the bed: session, command, bodies, size. src: the file of a part of the desk, else its raw file
    from solidcraft import SC

    B, d, turn, brim = DESK.get(n) or (None,) * 4
    s = SC(src) if src else SC(empty=True) if B else SC(PARTS[n][0])

    def c(cmd, **p):
        r = s.cmd(cmd, **p)
        assert not r.startswith(('invalid', 'unknown', 'Error')) and '"error"' not in r[:200], (cmd, r[:300])
        return r

    if B:
        if not src:
            c('file.insert_step', path=os.path.abspath(f'{RAW}{n}.step'), flatten=True, link=False)
        L = [x for x in s.bodies() if not src or any(re.fullmatch(re.escape(y) + r'( \(\d+\))?', x) for y in B)]
        assert L and all(any(x == y or x.startswith(y + ' (') for y in B) for x in L), (n, L)  # every letter is a solid of its own
        z = lay(d)
    else:
        _, row, body, side, turn, _, mir = PARTS[n]
        if row:
            c('config.activate', row=row, reply='short')
        have = set(s.bodies())
        if mir:
            c('solid.mirror', bodies=[body], plane='YZ')
            body = (set(s.bodies()) - have).pop()
            side = 'x' if side == '-x' else side
        L, z = [body], TILT[side]
    if z:
        c('solid.move', bodies=L, axis=z[0], angle=z[1], origin=[0, 0, 0])
    if turn:
        c('solid.move', bodies=L, axis=[0, 0, 1], angle=f'{turn} deg', origin=[0, 0, 0])
    b = s.bodies()
    m = [min(b[x]['bbox']['min'][i] for x in L) for i in range(3)]
    M = [max(b[x]['bbox']['max'][i] for x in L) for i in range(3)]
    c('solid.move', bodies=L, translate=[128 - (m[0] + M[0]) / 2, 128 - (m[1] + M[1]) / 2, -m[2]])
    return s, c, L, [v - u for u, v in zip(m, M)]


def export():
    os.makedirs(W, exist_ok=True)
    for n in NAMES:
        s, c, L, size = laid(n)
        p = f'../print/{n}.step'
        c('file.export', path=os.path.abspath(p), bodies=L)
        c('file.export', path=os.path.abspath(f'{W}/{n}.stl'), bodies=L, chord=0.01 if n in DESK else 0.005)
        t = open(p).read()
        print(
            n,
            [round(v, 1) for v in size],
            os.path.getsize(p) // 1024,
            'kB; exact faces:',
            len(re.findall('= ?CYLINDRICAL_SURFACE', t)),
            'cylinders; solids',
            t.count('MANIFOLD_SOLID_BREP('),
            'mesh faces',
            len(re.findall('TRIANGULATED|TESSELLATED', t)),
            flush=True,
        )


def verify():  # a print file is written from a copy of its part: here it is measured against the file of the part itself
    # shortcut: a hole that only moves keeps volume and size and is not seen, compare the centre of mass when that happens
    from solidcraft import SC

    home = {}
    if any(n in DESK for n in NAMES):
        for f in sorted(glob.glob('../part-files/*.sc')):
            for x in SC(f).bodies():
                home.setdefault(x, f)
    old = []
    for n in NAMES:
        s, _, L, size = laid(n, home[DESK[n][0][0]] if n in DESK else None)
        b = s.bodies()
        q = SC(empty=True)
        q.cmd('file.insert_step', path=os.path.abspath(f'../print/{n}.step'), flatten=True, link=False)
        p = q.bodies().values()
        assert p, f'{n}: no print file'
        have = [max(x['bbox']['max'][i] for x in p) - min(x['bbox']['min'][i] for x in p) for i in range(3)]
        v, w = sum(b[x]['volume_mm3'] for x in L), sum(x['volume_mm3'] for x in p)
        bad = abs(v - w) > max(0.5, 2e-5 * v) or any(abs(i - j) > 0.02 for i, j in zip(size, have))
        print('OLD' if bad else 'ok ', n, f'part {v:.1f} mm3', [round(x, 2) for x in size], f'print file {w:.1f} mm3', [round(x, 2) for x in have], flush=True)
        old += [n] * bad
    if old:
        sys.exit(f'{len(old)} print files do not match their part, run raw and export again: ' + ' '.join(old))


def check():
    import trimesh
    from slice import write, slice3mf, BLACK

    verify()
    for n in NAMES:
        m = trimesh.load(f'{W}/{n}.stl', force='mesh')
        m.merge_vertices()
        br = PARTS[n][5]
        w = f'{W}/{n}'
        f = w + '.3mf'
        write(
            f,
            n,
            [(n, m, BLACK)],
            brim_type='outer_only' if br else 'no_brim',
            brim_width=str(br),
            **(SUPPORT if n in SUP else {}),
            **(dict(wall_generator='arachne') if re.match('panel|direction|start|display-plate', n) else {}),
            **SOLID.get(n, {}),
        )
        r = slice3mf(f, n, w)
        g = open(w + '/plate_1.gcode').read() if r['g'] else ''
        json.dump(
            dict(
                g=r['g'],
                min=r['min'],
                warn=r['warn'],
                brim=br,
                support=n in SUP,
                **(dict(infill=100) if n in SOLID else {}),
                part=DESK[n][0][0] if n in DESK else PARTS[n][2],
                solid=m.is_watertight or n in DESK and len(DESK[n][0]) > 1,
            ),
            open(w + '.json', 'w'),
        )
        print(
            n,
            r['g'],
            'g',
            r['min'],
            'min, arcs',
            len(re.findall(r'^G[23] ', g, re.M)),
            'lines',
            len(re.findall(r'^G1 .*E', g, re.M)),
            'watertight',
            m.is_watertight,
            r['warn'],
            r['log'][-200:],
            flush=True,
        )


def table():  # slice.json, the source of the print table in ../ASSEMBLY.md
    json.dump({n: json.load(open(f'{W}/{n}.json')) for n in PARTS}, open('slice.json', 'w'), indent=0, ensure_ascii=False)
    print(len(PARTS), 'parts in slice.json')


if __name__ == '__main__':
    {'raw': raw, 'export': export, 'check': check, 'verify': verify, 'table': table}[a[0]]()
