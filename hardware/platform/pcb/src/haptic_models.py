# 3D models of the parts that only the two haptic boards have, drawn from the data sheets with the helpers of ../../cad/models.py: ../models/FOOTPRINT.step
# uv run --no-project --python 3.12 --with build123d python haptic_models.py
import os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
NEW = ('R_0402', 'C_0402', 'R_1206', 'PTC_1206', 'LED_0603', 'L_0806', 'SOD123F', 'SOT23-5', 'SOIC8_208', 'SOIC16', 'QFN60_7x7', 'QFN16_3x3', 'XTAL_3225', 'B3U', 'SSW_108', 'BM06B_GHS', 'SM06B_GHS', 'MOLEX_43650_0215', 'MOLEX_43650_0415')


def haptic_model(fp):
    P = canon(fp)
    small = {'R_0402': (1.0, 0.5, 0.35, 0.2, None, 'blk'), 'C_0402': (1.0, 0.5, 0.5, 0.25, 'cer'), 'R_1206': (3.2, 1.6, 0.55, 0.45, None, 'blk'), 'PTC_1206': (3.2, 1.6, 0.85, 0.5, 'ptc'), 'LED_0603': (1.6, 0.8, 0.55, 0.3, 'white')}
    if fp in small:
        return two(P, *small[fp])
    if fp == 'L_0806':  # its dot stands at pad 1
        out = two(P, 2.0, 1.6, 1.0, 0.45, 'coil')
        dot = Pos(P[0][1] * 0.45, 0.4, 0.96) * Cylinder(0.15, 0.04)
        return [('', 'coil', out[0][2] - dot), (' mark', 'white', dot)] + out[1:]
    if fp == 'SOD123F':
        turn_ = abs(P[0][2]) > abs(P[0][1])
        Q = [(p[0], p[2], -p[1]) for p in P] if turn_ else P
        return turned(diode(Q, 2.6, 1.6, 1.1, 0.8, 'K'), 90 if turn_ else 0)
    if fp == 'SOT23-5':
        return chip(P, 1.6, 2.9, 1.1, 0.4, 2.8, dot=0.12)
    if fp == 'SOIC16':
        return chip(P, 3.9, 9.9, 1.6, 0.42, 6.0)
    if fp == 'SOIC8_208':
        return turned(chip([(p[0], -p[2], p[1]) for p in P], 5.23, 5.23, 2.0, 0.42, 7.9), -90)
    if fp.startswith('QFN'):
        r, h = (3.5, 0.9) if '60' in fp else (1.5, 0.95)
        w = 0.1 if '60' in fp else 0.125
        body = soft(bx(-r, -r, 0.02, r, r, h), 0.05) - Pos(-r + 0.6, r - 0.6, h) * Cylinder(0.22, 0.12)
        pads = []
        for n, x, y, *_ in P:
            if n == 'EP':
                continue
            X = abs(x) > abs(y)
            a, b = (r - 0.4) * (1 if (x if X else y) > 0 else -1), (r + 0.01) * (1 if (x if X else y) > 0 else -1)
            a, b = min(a, b), max(a, b)
            pads.append(bx(a, y - w, 0, b, y + w, 0.2) if X else bx(x - w, a, 0, x + w, b, 0.2))
        return [('', 'blk', body - pads)] + [(' lead', 'tin', s) for s in pads]
    if fp == 'XTAL_3225':
        return [('', 'cer', bx(-1.6, -1.25, 0, 1.6, 1.25, 0.45)), (' lid', 'tin', soft(bx(-1.45, -1.1, 0.45, 1.45, 1.1, 0.8), 0.08))]
    if fp == 'B3U':
        out = [('', 'blk', soft(bx(-1.5, -1.25, 0.05, 1.5, 1.25, 1.2), 0.1)), (' button', 'white', Pos(0, 0, 1.4) * Cylinder(0.75, 0.4))]
        return out + [(' lead', 'tin', bx(min(k * 1.5, k * 2.1), -0.75, 0, max(k * 1.5, k * 2.1), 0.75, 0.2)) for k in (-1, 1)]
    if fp == 'SSW_108':  # open at the top for the pins of the driver module
        up = abs(P[0][2]) > abs(P[0][1])
        x, y = (1.27, 10.16) if up else (10.16, 1.27)
        box = bx(-x, -y, 0.1, x, y, 8.5)
        for _, u, v, *_ in P:
            box -= bx(u - 0.45, v - 0.45, 5, u + 0.45, v + 0.45, 8.5)
        pins = [(' pin', 'gold', bx(u - 0.32, v - 0.2, -2.6, u + 0.32, v + 0.2, 4.9)) for _, u, v, *_ in P]
        for *_, s in pins:
            box -= s
        return [('', 'blk', box)] + pins
    if fp == 'BM06B_GHS':  # upright, 4.05 high; contacts at y -, the case 0.375 mm behind the middle of the pads as drawn in boards.py
        box = bx(-5.375, -2.125, 0, 5.375, 2.125, 4.05) - bx(-4.4, -1.35, 0.8, 4.4, 1.25, 4.05)
        pins = [(' pin', 'gold', bx(x - 0.1, -2.825, 0, x + 0.1, -2.0, 0.15) + bx(x - 0.1, -2.2, 0, x + 0.1, -0.4, 0.4) + bx(x - 0.1, -0.6, 0.2, x + 0.1, -0.4, 3.2)) for n, x, *_ in P if n != 'TAB']
        tabs = [(' tab', 'tin', bx(min(k * 5.375, k * 5.475), -0.2, 0, max(k * 5.375, k * 5.475), 2.1, 1.6)) for k in (-1, 1)]
    elif fp == 'SM06B_GHS':  # lying, 4.25 high; contacts at y +, mouth at y -
        box = bx(-5.375, -2.025, 0, 5.375, 2.025, 4.25) - bx(-4.4, -2.025, 0.75, 4.4, 1.2, 3.4)
        pins = [(' pin', 'gold', bx(x - 0.1, 1.9, 0, x + 0.1, 2.725, 0.15) + bx(x - 0.1, 1.9, 0, x + 0.1, 2.05, 2.1) + bx(x - 0.1, -1.2, 1.9, x + 0.1, 2.05, 2.1)) for n, x, *_ in P if n != 'TAB']
        tabs = [(' tab', 'tin', bx(min(k * 5.375, k * 5.475), -2.0, 0, max(k * 5.375, k * 5.475), 0.3, 1.6)) for k in (-1, 1)]
    if fp.endswith('GHS'):
        for *_, s in pins:
            box -= s
        return [('', 'ivory', box)] + pins + tabs
    if fp.startswith('MOLEX_43650'):  # upright, 9.9 high, pins in a column, pin 1 at the top, latch at x -
        y = max(p[2] for p in P) + 3.325
        x = P[0][1]
        box = bx(x - 1.9, -y, 0.1, x + 2.47, y, 9.9) - bx(x - 1.1, -y + 0.9, 2.0, x + 1.67, y - 0.9, 9.9)
        box += bx(x - 3.3, -0.7, 6.5, x - 1.9, 0.7, 9.9)
        pins = [(' pin', 'gold', bx(x - 0.32, p[2] - 0.32, -2.6, x + 0.32, p[2] + 0.32, 8.0)) for p in P]
        for *_, s in pins:
            box -= s
        for k in (-1, 1):
            box += Pos(x + 1.96, k * (y - 0.325), -0.7) * Cylinder(0.55, 1.8)
        return [('', 'blk', box)] + pins
    sys.exit('no model for ' + fp)


if __name__ == '__main__':
    os.chdir(HERE + '/../../cad')  # their helpers find the boards from there
    sys.path.insert(0, '.')
    from models import *
    from boards import canon

    os.makedirs('../pcb/models', exist_ok=True)
    for fp in NEW:
        out = []
        for n, c, s in haptic_model(fp):
            S = s.solids()
            assert len(S) == 1 and S[0].is_valid, (fp, n, len(S))
            S[0].label, S[0].color = (fp + n).strip(), Color(*COLOURS[c])
            out.append(S[0])
        b = Compound(children=out, label=fp)
        export_step(b, f'../pcb/models/{fp}.step', timestamp='2026-01-01T00:00:00')
        b = b.bounding_box()
        print(fp, len(out), [round(v, 2) for v in (*b.min, *b.max)], os.path.getsize(f'../pcb/models/{fp}.step') // 1000, 'kB')
