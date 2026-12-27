"""Does the printed lever survive real use? Closed formulas plus the stresses of fem.json. Prints the table of the README.

python calc.py          table and the SVG pictures
python calc.py --check  only the self-check
"""
import json, sys
import numpy as np
import cam

pi = np.pi
# Bambu PETG HF, Technical Data Sheet V1.0: mean and scatter, ISO 527, printed at 100 % infill
XY, Z = 34 - 4, 23 - 4  # MPa, mean less the scatter
LAYER = 0.75 * Z  # assumed: real parts cool faster and have short layers, a quarter off
E_XY, E_Z, TG = 1810.0, 1540.0, 66.0
NU = 0.38
SQUASH = 1.0  # yield in compression taken equal to tension, on the safe side
LONG = 0.5  # share of the strength above which PETG keeps creeping, doi 10.3390/polym17152075
FEM = json.load(open('fem.json'))
PULL = 100.0  # N at the grip, the upper end of "angry"
H = 111.0  # mm, axle to the middle of the grip
rows = []


def row(part, load, value, limit, unit, kind, note=''):
    rows.append(dict(part=part, load=load, value=value, limit=limit, unit=unit, margin=limit / value, kind=kind, note=note))
    return limit / value


def creep(hours):  # creep strain as a share of the elastic strain: 5 % after 5 h and 10 % after 20 h, carried on as a power law
    return 0.05 * (hours / 5) ** 0.5


def disc(s, De=16, Di=8.2, t=0.9, h0=0.35, E=206000, nu=0.3):  # one disc spring, Almen and Laszlo, DIN EN 16984
    d = De / Di
    k1 = ((d - 1) / d) ** 2 / ((d + 1) / (d - 1) - 2 / np.log(d)) / pi
    return 4 * E / (1 - nu**2) * t**4 / (k1 * De**2) * s / t * ((h0 / t - s / t) * (h0 / t - s / (2 * t)) + 1)


def disc_travel(F):
    s = np.linspace(0, 0.35, 3501)
    return float(np.interp(F, disc(s), s))


def hertz(line, r):  # peak pressure of the steel roller (5 mm) on a plastic ridge of radius r, line load in N/mm
    e = E_XY / (1 - NU**2)
    return np.sqrt(line * e * (1 / 5 + 1 / r) / pi)


def ridge_for(line, p):  # radius that keeps the pressure at p
    e = E_XY / (1 - NU**2)
    return 1 / (p**2 * pi / line / e - 1 / 5)


# ---- desk ----
def desk():
    for name, kg, share in (('three modules', 3.0, 14.7), ('lever and control module', 2.1, 10.1)):
        slide = kg * 9.81 * 0.5
        row(f'Desk, {name}', '12 N, friction 0.5', 12, slide, 'N', 'slides')
        assert abs(slide / share - 1) < 0.03, 'DESIGN.md disagrees'
    row('Desk, three modules, smooth table', '12 N, friction 0.27', 12, 3.0 * 9.81 * 0.27, 'N', 'slides')
    row('Desk, three modules', '12 N, feet 98 mm in front of the middle of mass', 12, 3.0 * 9.81 * 98 / 175, 'N', 'tips')


# ---- grip screw ----
def grip_screw(torque=3.0, series=False, friction=0.2):
    F = torque / (friction * 0.008)  # N, friction factor 0.2 for dry zinc plated threads, 0.15 when they are oiled
    A = pi / 4 * (15.9**2 - 8.4**2)
    I = pi / 64 * (15.9**4 - 8.4**4)
    soft = 74 / (E_Z * A) + (4 + 7.4) / (E_XY * pi / 4 * (16**2 - 8.4**2))  # mm/N, stem, web of the grip, roof over the nut
    one = F if series else F / 2  # N on one disc
    stiff = 90 / (205000 * 45) + (2 if series else 1) * disc_travel(one) / F  # screw and disc springs
    left = lambda h: (soft + stiff) / (soft * (1 + creep(h)) + stiff)
    opens = lambda P: P * I / A / 7.95 / (H - 52)  # N at the grip when the joint at the mouth of the rotor starts to gape
    return dict(flat=disc_travel(one) / 0.35, F=F, stress=F / A, week=left(168), year=left(8760), opens_new=opens(F), opens_year=opens(F * left(8760)), left=left)


def grip():
    g = grip_screw()
    row('Stem under the grip screw', '3 Nm, for ever', g['stress'], LONG * Z, 'MPa', 'creeps')
    row('Grip joint, new', '100 N', PULL, g['opens_new'], 'N', 'gapes')
    row('Grip joint, a year old, not tightened again', '100 N', PULL, g['opens_year'], 'N', 'gapes')
    for t, s in ((3, False), (2, False), (2, True), (1.2, True)):
        row(f"Disc springs {'opposed' if s else 'the same way round'}, {t} Nm", 'oiled thread, friction 0.15', grip_screw(t, s, 0.15)['flat'], 0.75, 'of flat', 'no travel left', '0.75 is the usual limit of DIN 2093')
    # once it gapes the M8 screw carries everything
    row('Screw M8, alone', '100 N', PULL * (H - 30) / (pi / 32 * 6.83**3), 640, 'MPa', 'bends')
    # T grip pulled at one end: key 2.8 mm wide, 16 mm long, friction of the screw left out
    row('Upper key of the stem', '100 N at the end of the T', PULL * 40 / 8.9 / (2.8 * 14), 0.6 * XY, 'MPa', 'shears')
    return g


# ---- parts from the finite element model ----
def fem():
    for name, part, load in (
        ('rotor-side', 'Rotor at the stem socket', '100 N sideways'),
        ('rotor-side-full', 'the same, 100 % infill', '100 N sideways'),
        ('rotor-pull', 'Rotor', '100 N against the stop'),
        ('frame-stop', 'Frame', '100 N against the stop'),
        ('grip-one-end', 'T grip', '100 N at one end'),
    ):
        f = FEM[name][-1]
        row(part + ', between layers', load, f['layer'], LAYER, 'MPa', 'splits')
        row(part + ', along layers', load, max(f['tension'], f.get('grid', 0)), XY, 'MPa', 'tears')
    f = FEM['detent-arm'][-1]
    row('Detent arm, two springs', 'for ever', f['tension'], LONG * XY, 'MPa', 'creeps')
    # a lever thrown into the stop: 0.5 kg of hand and 1 m/s, assumed; stiffness from the model
    k = PULL / (FEM['rotor-pull'][-1]['work'] / PULL + FEM['frame-stop'][-1]['work'] / PULL)
    slam = np.sqrt(2 * (0.5 * (0.5 + 0.12) * 1.0**2) * k * 1000)
    row('Rotor, lever thrown into the stop', f'{slam:.0f} N at the grip', FEM['rotor-pull'][-1]['tension'] * slam / PULL, XY, 'MPa', 'tears')
    stop = PULL * H / 47.5
    row('End stop, only half of the faces touch', '100 N', stop / (20 * 7.5 / 2), XY * SQUASH, 'MPa', 'dents')
    axle = np.hypot(PULL, stop)
    row('Bore of the rotor on the axle', '100 N', axle / (20 * 8), XY * SQUASH, 'MPa', 'dents')
    row('Seat of one 608 bearing', '100 N', axle / 2 / (7 * 22), XY * SQUASH, 'MPa', 'dents')


# ---- axle nut ----
def axle(turn=30):
    travel = 1.25 * turn / 360
    ring = pi / 4 * (12**2 - 8.2**2)
    body = pi / 4 * (17**2 - 8.2**2)
    wall = pi * (6.75**2 - 4.1**2)
    rotor = wall + 0.2 * (body - wall)
    soft = 20 / (E_Z * rotor) + 3 * (0.5 / (E_Z * ring) + 2.7 / (E_Z * body))
    F = travel / (soft + 65 / (205000 * 42))
    return F, F / ring


# ---- inserts ----
def inserts():
    # Ruthex M3x5.7: 181 kg pulled out of solid PLA (cnckitchen.com). Scaled by strength, 23 against 50 MPa, halved for thin walls: assumed
    hold = 181 * 9.81 * 23 / 50 / 2
    M = PULL * (H + 58.5)  # N mm about the floor
    far, near = 46, 20  # mm from the front edge of the frame
    row('Floor inserts of the frame', '100 N', M * far / (2 * (far**2 + near**2)), hold, 'N', 'pulls out')
    solid = 2 * hold  # six walls round the hole
    for t in (0.5, 0.25, 0.2):
        F = t / (0.2 * 0.003)
        row(f'M3 insert, tightening with {t} Nm', 'at once, solid walls', F, solid, 'N', 'pulls out')
        row(f'M3 insert, tightening with {t} Nm', 'at once, thin walls', F, hold, 'N', 'pulls out')
        row(f'M3 insert, tightened with {t} Nm', 'for ever, solid walls', F, LONG * solid, 'N', 'works loose')
    # countersunk head in the 4 mm floor, a cone of 45 degrees
    row('Floor under a countersunk M3', '100 N', M * far / (2 * (far**2 + near**2)) / (pi * 6.7 * 2.3), 0.6 * LAYER, 'MPa', 'pulls through')
    return hold


# ---- detents ----
def detents():
    s1, s10 = cam.sweep('segment-s1', 1, cam.STOP), cam.sweep('segment-s10', 2, cam.STOP)
    small = (s1['touch'] > 0) & (s1['touch'] < 4)
    r1, F1 = float(s1['touch'][small].min()), float(s1['roller'][small].max())
    r10 = float(s10['touch'][s10['touch'] > 0].min())
    dent = 4 / 3**0.5 * XY  # MPa, shakedown: above it a line contact goes on flowing with every pass, below it settles
    width = 3.7  # mm, bearing 623 without its rounded edges
    row('Ridge of S1 before EB', f'roller {F1:.0f} N', hertz(F1 / width, r1), dent, 'MPa', 'flattens', f'radius {r1:.2f} mm')
    row('Cam of S10', f"roller {s10['roller'].max():.0f} N", hertz(s10['roller'].max() / width, r10), dent, 'MPa', 'flattens', f'radius {r10:.2f} mm')
    # wear with a stuck roller, 100 000 passes. Wear rate 1e-5 mm3/(N m) is assumed
    row('Cam', 'stuck roller, 100 000 passes', 1e-8 * F1 / width * 1e5, 0.15, 'mm', 'wears', 'print error the segments were made for')
    # spring, 302 stainless wire 0.63 mm. Tensile strength 1900 MPa assumed. Endless life without shot peening:
    # Zimmerli, 241 MPa swing round 379 MPa, the textbook value for steel wire, quoted from memory
    d, D = 0.63, 4.0
    C = D / d
    K = (4 * C - 1) / (4 * C - 4) + 0.615 / C
    tau = lambda length: K * 8 * cam.RATE * (cam.FREE - length) * D / pi / d**3
    shear = 0.67 * 1900
    swing = 241 / (1 - 379 / shear)
    for adjuster in (0, 0.5, cam.STOP):
        x = cam.sweep('segment-s10', 2, adjuster)['length']
        lo, hi = tau(x.max()), tau(x.min())
        row('Detent spring, endless life', f'S10, adjuster in by {adjuster} mm', (hi - lo) / 2 / swing + (hi + lo) / 2 / shear, 1, 'of Goodman', 'breaks')
    row('Detent spring, shortest length', 'S10, adjuster at its stop', cam.MIN_LEN, float(s10['length'].min()), 'mm', 'below the length the maker allows')
    # weight against the detent of S1 at rest, S10 springing back to 0 against its own friction
    back = {}
    for bump in (-0.15, 0.0, 0.15):
        r = cam.sweep('segment-s10', 2, 0, bump)
        a, g = r['lever'], r['grip']
        back[bump] = min(g[(a > 8) & (a < 23)].min(), -g[(a > -13) & (a < 2)].max())
    return dict(s1=s1, s10=s10, r1=r1, F1=F1, r_new=ridge_for(F1 / width, dent), back=back)


# ---- tolerances ----
def stack(parts):
    p = np.array(list(parts.values()))
    return float(p.sum()), float(np.hypot.reduce(p))


DIE = 0.459  # mm, top of the package to the die, +-0.1: AS5600 data sheet v1-06, figure 41


def field(gap, die=DIE, Br=1.19, R=3.0, L=2.5, circle=1.0):
    """mT, field perpendicular to the die on the circle of the Hall elements (radius 1 mm, same data sheet, limits 30 to 90 mT).
    Charge on the side of the magnet, magnetised across, summed up. Br in T, N35H."""
    p = (np.arange(360) + 0.5) * 2 * pi / 360
    s = (np.arange(200) + 0.5) * L / 200
    P, S = np.meshgrid(p, s)
    x, y, z = circle - R * np.cos(P), -R * np.sin(P), gap + die + S
    return float(1000 * Br / (4 * pi) * (np.cos(P) * z / (x * x + y * y + z * z) ** 1.5).sum() * R * (2 * pi / 360) * (L / 200))


def sensor(pocket=2.0):
    gap = 32.15 - (28.7 + 2.5) + (pocket - 2.0)  # mm, chip face less magnet face, places from the desk: there the cap stands 0.1 mm further in than in its part file
    parts = {'bracket on the frame': 0.1, 'seat of the board': 0.15, 'height of the chip': 0.1, 'bearing not pressed home': 0.1, 'axial play of the axle': 0.2, 'cap on the bolt head': 0.15, 'head of the bolt': 0.15, 'magnet pocket': 0.1}
    worst, likely = stack(parts)
    return gap, worst, likely


def radial():  # magnet against the chip, limit of the data sheet 0.25 mm
    return stack({'magnet pocket': 0.08, 'hex pocket': 0.1, 'bolt head to shank': 0.1, 'bearing seat': 0.05, 'bracket dowels': 0.1, 'M2 holes of the board': 0.15})


def tolerances():
    gap, worst, likely = sensor()
    row('Gap magnet to chip, likely stack', f'{gap:.2f} mm less {likely:.2f}', 0.5, gap - likely, 'mm', 'too near', 'AS5600: 0.5 to 3 mm')
    row('Gap, pocket 2.5 mm deep', f'{sensor(2.5)[0]:.2f} mm less {likely:.2f}', 0.5, sensor(2.5)[0] - likely, 'mm', 'too near')
    for q in (2.0, 2.5):
        g, w, l = sensor(q)
        for name, far, die in (('likely', l, DIE), ('worst', w, DIE + 0.1)):
            row(f'Field at the chip, pocket {q} mm', f'farthest gap, {name} stack', 30, field(g + far, die), 'mT', 'too weak')
        row(f'Field at the chip, pocket {q} mm', 'nearest gap, worst stack', field(max(g - w, 0), DIE - 0.1), 90, 'mT', 'too strong')
        row(f'Gap, pocket {q} mm', 'worst stack', 0.5, g - w, 'mm', 'too near' if g > w else 'touches')
    row('Magnet beside the chip, likely stack', '', radial()[1], 0.25, 'mm', 'angle error')


# ---- heat ----
def sun(absorbed, front, back, room=26.0, inside=26.0):  # W/m2 taken up, W/m2K lost to the front and to the inside
    return (absorbed + front * room + back * inside) / (front + back)


def modulus(T):  # stiffness left. 23 C bending modulus; at 62 and 69 C the heat deflection test (ISO 75, strain 0.2 % at 1.8 and 0.45 MPa)
    return np.exp(np.interp(T, [23, 62, 69], np.log([2050, 1.8 / 0.002, 0.45 / 0.002]))) / 2050


def heat():
    flat = sun(0.95 * 500, 10, 3)  # black panel behind a window: 500 W/m2 assumed
    lit = sun(0.95 * 500, 10, 3, inside=26 + 25)  # and all lamps lit: DESIGN.md allows 25 K inside
    white = sun(0.35 * 500, 10, 3, inside=26 + 25)  # a light colour takes up about 0.35 of it, assumed
    stem = sun(0.95 * 500 / pi, 12, 0)  # a round bar sees the sun with 1/pi of its skin
    row('Black panel in the sun behind a window', '500 W/m², room 26 °C', flat, 62, '°C', 'sags', 'heat deflection at 1.8 MPa')
    row('Black panel in the sun, all lamps lit', '500 W/m², 25 K inside', lit, 62, '°C', 'sags', f'glass transition {TG:.0f} °C')
    row('White panel in the sun, all lamps lit', '500 W/m², 25 K inside', white, 62, '°C', 'sags')
    row('Stem and grip in the sun', 'the same', stem, 62, '°C', 'sags')
    row('Inside, all lamps on, warm room', '30 °C and 25 K', 55, 62, '°C', 'sags', 'the 25 K of DESIGN.md')
    print('sun a black panel may get, all lamps lit, to stay below 55 °C:', round((55 * 13 - 260 - 3 * 51) / 0.95), 'W/m²')


def pictures(g, d):
    import matplotlib
    matplotlib.use('Agg')
    import matplotlib.pyplot as plt

    plt.rcParams.update({'svg.hashsalt': 'dragonbridge', 'font.size': 9})
    save = lambda f, n: (f.tight_layout(), f.savefig(n, metadata={'Date': None}), plt.close(f))
    f, ax = plt.subplots(1, 2, figsize=(9, 3.4), sharey=True)
    for a, k, t in zip(ax, ('s1', 's10'), ('S1, one spring', 'S10, two springs')):
        a.axhline(0, color='0.6', lw=0.8)
        a.plot(d[k]['lever'], d[k]['grip'])
        a.set(title=t, xlabel='lever, degrees, + towards the driver')
    ax[0].set_ylabel('push at the grip, N')
    save(f, 'detent-force.svg')
    f, ax = plt.subplots(figsize=(6, 3.4))
    h = np.geomspace(1, 8760, 200)
    ax.semilogx(h, [g['F'] * g['left'](x) for x in h])
    ax.axvspan(20, 8760, color='0.92')
    ax.text(25, 100, 'beyond the 20 h of the creep test', fontsize=8)
    ax.set(xlabel='hours after tightening with 3 Nm', ylabel='force left in the grip screw, N', ylim=(0, None))
    save(f, 'preload.svg')
    s = sorted(rows, key=lambda r: -r['margin'])
    s = [r for r in s if r['margin'] < 5]
    f, ax = plt.subplots(figsize=(8, 0.26 * len(s) + 1))
    ax.barh([f"{r['part']}: {r['kind']}" for r in s], [r['margin'] for r in s], color=['#b2182b' if r['margin'] < 1 else '#ef8a62' if r['margin'] < 1.5 else '#4393c3' for r in s])
    ax.axvline(1, color='k', lw=1)
    ax.set_xlabel('margin, limit / load')
    save(f, 'margins.svg')


def check():
    # known answers, worked by hand or from the documents
    assert abs(creep(5) - 0.05) < 1e-9 and abs(creep(20) - 0.10) < 1e-9
    s = np.linspace(0.001, 0.35, 50)
    assert (np.diff(disc(s)) > 0).all() and abs(disc(0.35) / 1255 - 1) < 0.15, disc(0.35)
    assert abs(hertz(5.0, ridge_for(5.0, 50.0)) - 50) < 1e-6
    assert stack({'a': 3, 'b': 4}) == (7.0, 5.0)
    assert field(0.5) > field(1.0) > field(3.0) > 0
    far = 60.0  # mm, far away the magnet is a dipole: 3 M r z / d^5
    dipole = 3 * 1000 * 1.19 * pi * 9 * 2.5 / (4 * pi) * (far + 1.25) / (1 + (far + 1.25) ** 2) ** 2.5
    assert abs(field(far, 0) / dipole - 1) < 0.01
    assert abs(modulus(23) - 1) < 1e-9
    a = cam.sweep('segment-s1', 1, cam.SET)
    near = abs(a['lever']) < 8
    assert abs(a['grip'][near].max() - 2.5) < 0.25, 'DESIGN.md: 2.5 N to leave zero on S1'
    ridge = (a['lever'] > 28) & (a['lever'] < 34)
    assert abs(a['grip'][ridge].max() - 2.2) < 0.2, a['grip'][ridge].max()  # DESIGN.md: 2.2 N over the ridge
    b = cam.sweep('segment-s10', 2)
    assert abs(abs(b['grip']).max() - 3.8) < 0.2, 'DESIGN.md: 3.8 N for the strongest detent'
    b = FEM['beam check']
    assert abs(b['deflection'] / b['deflection_formula'] - 1) < 0.05 and abs(b['stress'] / b['stress_formula'] - 1) < 0.05
    for k, v in FEM.items():
        if k != 'beam check':
            assert abs(v[-1]['tension'] / v[-2]['tension'] - 1) < 0.1, f'{k}: the mesh is too coarse'
    print('self-check passed')


if __name__ == '__main__':
    check()
    if '--check' in sys.argv:
        sys.exit()
    desk()
    g = grip()
    fem()
    F, p = axle()
    row('Collars of the spacers', f'axle nut 30° past tight, {F:.0f} N', p, LONG * Z, 'MPa', 'creeps')
    row('Collars of the spacers', f'axle nut 90°, {axle(90)[0]:.0f} N', axle(90)[1], LONG * Z, 'MPa', 'creeps')
    inserts()
    d = detents()
    tolerances()
    heat()
    rows.sort(key=lambda r: r['margin'])
    print('\n| Part | Load | Value | Limit | Margin | What happens |\n| --- | --- | --- | --- | --- | --- |')
    for r in rows:
        n = 0 if r['value'] >= 100 else 1 if r['value'] >= 5 else 2 if r['value'] >= 0.05 else 4
        print(f"| {r['part']} | {r['load']} | {r['value']:.{n}f} {r['unit']} | {r['limit']:.{min(n, 2)}f} | {r['margin']:.2f} | {r['kind']}{', ' + r['note'] if r['note'] else ''} |")
    for t, s, mu in ((3, False, 0.2), (2, False, 0.2), (2, False, 0.15), (2, True, 0.2), (1.2, True, 0.2), (1.2, True, 0.15)):
        q = grip_screw(t, s, mu)
        print(f"grip screw {t} Nm, disc springs {'opposed' if s else 'same way'}, friction {mu}: {q['flat']:.2f} of flat, {q['F']:.0f} N, {q['stress']:.1f} MPa, left after a week {q['week']:.2f}, a year {q['year']:.2f} = {q['F'] * q['year']:.0f} N, gapes at {q['opens_year']:.0f} N")
    for q in (2.0, 2.5):
        gap, w, l = sensor(q)
        print(f'magnet pocket {q}: gap {gap:.2f} mm, worst {gap - w:.2f} to {gap + w:.2f}, likely {gap - l:.2f} to {gap + l:.2f}, field {field(gap - l):.0f} / {field(gap):.0f} / {field(gap + l):.0f} mT, worst far end {field(gap + w, DIE + 0.1):.0f}')
    print('radial, worst and likely', np.round(radial(), 2), ' ridge radius now', round(d['r1'], 2), 'needed', round(d['r_new'], 2))
    print('S10 springs back with at least (N at the grip), print error -0.15, 0, +0.15:', {k: round(float(v), 2) for k, v in d['back'].items()})
    print('stiffness left at 45, 55, 62 C', [round(float(modulus(t)), 2) for t in (45, 55, 62)], 'weight at 40 degrees', round(cam.WEIGHT * np.sin(np.radians(40)) / H, 2), 'N')
    pictures(g, d)
