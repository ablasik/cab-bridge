#!/usr/bin/env python3
"""Dimensioned SVG sketches of the detent discs and the grips: python3 sketch.py writes sketches/*.svg.
Discs are drawn from the same cams as detent.py (1 mm = 7 px); lever angle 0 points straight down, positive angles to the left,
as in the part files (x = axis_y - r*sin(a), z = -r*cos(a))."""
import math, os
import detent as D

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'sketches')
K = 7.0  # px per mm
INK, DIM, HOT = '#1b2a41', '#8a5a00', '#b3261e'


def disc(name, title, make, positions, notch_labels=()):
    cam = make()
    cx, cy, W, H = 560, 225, 1120, 750
    pts = ' '.join(f'{cx - r * K * math.sin(math.radians(a)):.1f},{cy + r * K * math.cos(math.radians(a)):.1f}'
                   for a, r in cam.poly[::4] if -48 <= a <= 48)
    o = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" font-family="Helvetica,Arial,sans-serif" font-size="12">',
         f'<rect width="{W}" height="{H}" fill="white"/>',
         f'<text x="16" y="24" font-size="16" fill="{INK}">{title}</text>',
         f'<text x="16" y="42" fill="{DIM}">Segment 8 mm thick, lever axis at the dot, roller 623 (10 mm) at the bottom. Angles are lever angles, 0 = straight down.</text>',
         f'<circle cx="{cx}" cy="{cy}" r="{31.5 * K}" fill="none" stroke="#bbb" stroke-dasharray="4 4"/>',
         f'<polygon points="{pts} {cx},{cy}" fill="#e8eef6" stroke="{INK}" stroke-width="1.6"/>',
         f'<circle cx="{cx}" cy="{cy}" r="3" fill="{INK}"/>']
    for label, a, hold in positions:
        t = math.radians(a)
        x1, y1 = cx - 25 * K * math.sin(t), cy + 25 * K * math.cos(t)
        x2, y2 = cx - 48 * K * math.sin(t), cy + 48 * K * math.cos(t)
        tx, ty = cx - 50 * K * math.sin(t), cy + 50 * K * math.cos(t)
        col = INK if isinstance(hold, int) else HOT
        o.append(f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" stroke="{col}" stroke-width="1"/>')
        anchor = 'end' if a > 3 else ('start' if a < -3 else 'middle')
        o.append(f'<text x="{tx:.1f}" y="{ty:.1f}" fill="{col}" text-anchor="{anchor}">{label} {a:+.1f}°, surface R{min(cam.poly, key=lambda p: abs(p[0] - a))[1]:.1f}</text>')
    # roller at the first holding position, with the dimensions
    a0 = next(a for _, a, h in positions if isinstance(h, int))
    d0 = D.Lever(make(), 1, 4.56).cam.d(a0)
    t = math.radians(a0)
    rx, ry = cx - d0 * K * math.sin(t), cy + d0 * K * math.cos(t)
    o.append(f'<circle cx="{rx:.1f}" cy="{ry:.1f}" r="{5 * K}" fill="none" stroke="{HOT}" stroke-width="1.2"/>')
    o.append(f'<text x="16" y="{H - 96}" fill="{HOT}">Red circle: roller Ø10 at {a0:+.1f}°, its centre {d0:.1f} mm from the axis (arm: pivot 24 mm from the roller, springs 38 mm).</text>')
    o.append(f'<text x="{cx + 8}" y="{cy - 12}" fill="{DIM}">Ø63 blank (R31.5), smooth range R30, notch R5.5</text>')
    y = H - 26 - 14 * len(notch_labels)
    for i, line in enumerate(notch_labels):
        o.append(f'<text x="16" y="{y + 14 * i}" fill="{INK}">{line}</text>')
    o.append('</svg>')
    open(os.path.join(OUT, name + '.svg'), 'w').write('\n'.join(o))


def grips():
    """Bounding sizes from cad/bodies.json (x, y, z of the body box in the lever's own position)."""
    G = [('G2 ball', 'Ø40 ball on the Ø16 core, 44 mm high', 40, 44, 'ball'), ('G3 T', 'T bar 90 x 40.7, 42.5 mm high', 90, 42.5, 'bar'),
         ('G1 cone', 'cone Ø37.6 at the base, 40.7 mm high', 37.6, 40.7, 'cone'), ('G4 narrow', 'narrow bar 40 x 26, 39.8 mm high', 40, 39.8, 'bar')]
    o = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 400" font-family="Helvetica,Arial,sans-serif" font-size="12">',
         '<rect width="1000" height="400" fill="white"/>',
         f'<text x="16" y="24" font-size="16" fill="{INK}">Grips of the desk (dimensions from cad/bodies.json), front view, 3 px per mm</text>']
    x = 20
    for n, text, w, h, kind in G:
        ww, hh, base = w * 3, h * 3, 250
        if kind == 'ball':
            o.append(f'<circle cx="{x + ww / 2}" cy="{base - hh / 2}" r="{ww / 2}" fill="#e8eef6" stroke="{INK}"/>')
        elif kind == 'cone':
            o.append(f'<polygon points="{x},{base} {x + ww},{base} {x + ww / 2 + 12},{base - hh} {x + ww / 2 - 12},{base - hh}" fill="#e8eef6" stroke="{INK}"/>')
        else:
            o.append(f'<rect x="{x}" y="{base - hh}" width="{ww}" height="{hh}" rx="12" fill="#e8eef6" stroke="{INK}"/>')
        o.append(f'<line x1="{x}" y1="{base + 12}" x2="{x + ww}" y2="{base + 12}" stroke="{DIM}"/><text x="{x + ww / 2}" y="{base + 26}" text-anchor="middle" fill="{DIM}">{w:g} mm</text>')
        o.append(f'<text x="{x + ww + 6}" y="{base - hh / 2}" fill="{DIM}">{h:g}</text>')
        o.append(f'<text x="{x}" y="{base + 44}" fill="{INK}" font-weight="bold">{n}</text>')
        o.append(f'<text x="20" y="{base + 70 + 14 * G.index((n, text, w, h, kind))}" fill="{INK}">{n}: {text}</text>')
        x += ww + 40
    o.append('</svg>')
    open(os.path.join(OUT, 'grips.svg'), 'w').write('\n'.join(o))


if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    for key, name, title, notes in [
        ('S11 Dragon train brake (new)', 's11-dragon-train-brake', 'S11 detent disc, Dragon train brake (new)',
         ['Points (angle, radius): (-46, 30.5) (-12, 28) (0, 26.2) (12, 28) (33, 30.5) (40, 28.8) (46, 30), joined by arcs through the mean point of each pair.',
          'Red lines: positions the lever springs back from. Dark lines: positions that hold. Two springs.']),
        ('S2 local brake (Traxx, Dragon, Elf)', 's2-local-brake', 'S2 detent disc, local brake (built, reused)',
         ['Points as in other-levers.sc: s2_* parameters. Two springs.']),
        ('S12 EN57 brake (new, S3 with 8 notches and a ramp)', 's12-en57-brake', 'S12 detent disc, EN57 brake valve (S3 with s3_n = 8, s3_step = 80/7, no notch at release EP, ramp to r 31)',
         ['7 notches every 11.43 degrees (centre 34.9 mm, radius 5.5 mm, 0.6 mm deep); at release EP a ramp from R30 (-33 deg) to R31 (-46 deg). One spring.']),
        ('S13 EN57 drive (new, S3 with 7 notches)', 's13-en57-drive', 'S13 detent disc, EN57 master controller (S3 with s3_n = 7, s3_first = 30, s3_step = 70/6)',
         ['7 notches every 11.67 degrees from +30 to -40 (the stop), centre 34.9 mm, radius 5.5 mm (0.6 mm deep), one spring.']),
        ('S4 Dragon cruise control', 's4-dragon-cruise', 'S4 detent disc, Dragon cruise control (built, reused)',
         ['Smooth disc R30, one notch, centre 33.9 mm (1.6 mm deep), at 40 degrees; its edge is at +33 degrees, 0 km/h is at +30. The wedge is held by the friction pad.'])]:
        make, n, L, pos = D.LEVERS[key]
        disc(name, title, make, pos, notes)
    grips()
    print('written', sorted(os.listdir(OUT)))
