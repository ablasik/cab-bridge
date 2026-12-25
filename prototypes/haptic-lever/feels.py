#!/usr/bin/env python3
"""Writes src-firmware/firmware/feels.h: the feel of the levers S1 to S10, calculated from the same cams as the printed segments.

The cams of S1 and S10 are in cams.json: their printed segments are no part of the desk any more. The others come from
hardware/platform/part-files/other-levers.sc, spring and roller from ../missing-levers/detent.py.
`feels.py check` fails when the file does not fit the parts any more."""
import json, math, pathlib, re, sys, zipfile

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE.parent / 'missing-levers'))
import detent  # noqa: E402

TARGET = ROOT / 'src-firmware' / 'firmware' / 'feels.h'
GRIP = 105.0  # mm, as in control.h
STEEPEST = 2.3  # N per degree a force may fall, 7 % below SLOPE_MAX of control.h
SURE = 1.2  # N: what pulls the lever to a position overcomes twice the friction screw. The printed segments leave this to luck
RISE = 4.0  # N per degree a force may rise: an edge without width would chatter with the noise of the sensors
STOP, STOP_AT = 5.7, 38.0  # N and degrees: soft stop in front of the hard one
MOST = 40  # points, KNOTS_MAX of control.h
STEP = 0.1


def params(name):
    """Named sizes of a part, in mm and degrees."""
    kept = json.loads((HERE / 'cams.json').read_text())
    if name in kept:
        return kept[name]
    listed = json.loads(zipfile.ZipFile(ROOT / 'hardware/platform/part-files' / f'{name}.sc').read('document.json'))['params']
    return {p['name']: float(m[1]) for p in listed if (m := re.fullmatch(r'(-?[\d.]+)(?: (?:mm|deg))?', p['expr']))}


def ridge(p, a, h, foot):
    r, w = p['disc_r'], p['ridge_w']
    return [(a - w, r), (a - 0.75 * w, r + 0.125 * h), (a - 0.5 * w, r + 0.5 * h), (a, r + h), (a + 0.5 * w, r + 0.5 * h), (a + 0.75 * w, r + 0.125 * h), (a + foot, r)]


def segments():
    """Name: points of the cam, notches, springs."""
    p, s10, o = params('segment-s1'), params('segment-s10'), params('other-levers')
    end, disc, n = o['end_a'], o['disc_r'], o['notch_r']
    chain = lambda q, s, names: [(q[f'{s}_{k}_a'], q[f'{s}_{k}_r']) for k in names.split()]
    level = lambda points: [(-end, points[0][1])] * (points[0][0] > -end) + points + [(end, points[-1][1])]
    smooth = [(-end, disc), (end, disc)]
    low = o['s8_more_d'] - n
    far = o['s8_more_a'] - (o['s8_far_r'] - low) / o['s8_slope']
    return {
        'S1': (level(ridge(p, p['s1_ridge_a'], p['s1_ridge_h'], p['s1_foot'])), [(0, p['n_deep'], p['notch_r']), (p['s1_eb_a'], p['s1_eb_d'], p['notch_r'])], 1),
        'S2': (level(chain(o, 's2', 'start free ridge1 knee1 zero knee2 ridge2 full end')), [], 2),
        'S3': (smooth, [(o['s3_first'] - i * o['s3_step'], o['n_std'], n) for i in range(int(o['s3_n']))], 1),
        'S4': (smooth, [(o['s4_zero_a'], o['s4_zero_d'], n)], 1),
        'S5': (level(chain(o, 's5', 'start max ridge1 power ridge2 zero ridge3 brake end')), [], 2),
        'S6': (smooth, [(0, o['n_deep'], n)], 1),
        'S7': (smooth, [(o['s7_zero_a'], o['n_deep'], n), (o['s7_m_a'], o['n_std'], o['s7_m_r'])], 1),
        'S8': (
            level([(far, o['s8_far_r']), (o['s8_more_a'] - 2, low + 2 * o['s8_slope']), (o['s8_more_a'] - 1.99, disc)] + ridge(o, o['s8_ridge_a'], o['s8_ridge_h'], o['ridge_w'])),
            [(o['s8_more_a'], o['s8_more_d'], n)] + [(o['s8_first'] - i * o['s8_step'], o['n_std'], n) for i in range(3)] + [(o['s8_eb_a'], o['n_std'], n)],
            1,
        ),
        'S9': (level(chain(o, 's9', 'max ridge1 knee1 const knee2 ridge2 off')), [], 2),
        'S10': (level(chain(s10, 's10', 'fs ridge1 rp ridge2 knee1 zero knee2 ridge3 eb end')), [], 2),
    }


def gentle(force, limit):
    """The nearest force that falls by no more than `limit` in a step, the same way from both sides."""
    high, low = list(force), list(force)
    for i in range(1, len(force)):
        high[i] = max(force[i], high[i - 1] - limit)
    for i in range(len(force) - 2, -1, -1):
        low[i] = min(force[i], low[i + 1] + limit)
    return [(a + b) / 2 for a, b in zip(high, low)]


def limited(angles, force):
    """With the soft stops, and no flank steeper than the control loop stands."""
    force = list(force)
    # Where the cam pulls the lever into a last position, its own far flank is the soft stop.
    ends = {side: STOP_AT if all(side * f < 1 for a, f in zip(angles, force) if 36 < side * a < 39) else 39.6 for side in (-1, 1)}
    for i, a in enumerate(angles):
        inward = min(STOP, (abs(a) - ends[1 if a > 0 else -1]) * STEEPEST)
        if inward > 0:
            force[i] = min(force[i], -inward) if a > 0 else max(force[i], inward)
    force = gentle(force, 2 * STEEPEST * STEP)
    for _ in range(50):
        force = gentle(force, STEEPEST * STEP)
        force = [-f for f in gentle([-f for f in force], RISE * STEP)]
    return force


def knots(points, tolerance):
    """The fewest points whose lines stay within the tolerance (Douglas and Peucker, across the force)."""
    (a, fa), (b, fb) = points[0], points[-1]
    worst, at = max(((abs(f - fa - (fb - fa) * (x - a) / (b - a)), i) for i, (x, f) in enumerate(points)), default=(0, 0))
    if worst <= tolerance:
        return [points[0], points[-1]]
    return knots(points[: at + 1], tolerance)[:-1] + knots(points[at:], tolerance)


def feel(cam, notches, springs, preload):
    """Angles in degrees and forces in N at the grip. Positive angles are away from the driver here, in the part files negative ones."""
    lever = detent.Lever(detent.Cam(cam, notches), springs, preload, GRIP)
    angles = [round(i * STEP - 40.4, 1) for i in range(809)]
    force = [lever.torque(-a) / -GRIP for a in angles]
    force = [math.copysign(max(abs(f), SURE), f) if abs(f) > 0.3 else 0 for f in force]
    inside = [abs(a) < STOP_AT - 1 for a in angles]
    peak = lambda values: max(abs(f) for f, i in zip(values, inside) if i)
    wanted, cam_force = peak(force), force
    for _ in range(4):  # a flank that is less steep than the printed one takes some of the peak, so ask for more
        made = limited(angles, cam_force)
        cam_force = [f * min(1.1, max(1, wanted / peak(made))) for f in cam_force]
    force = limited(angles, cam_force)
    tolerance = 0.1
    while True:
        found = [(round(100 * a), round(100 * f)) for a, f in knots(list(zip(angles, force)), tolerance)]
        steep = max((a[1] - b[1]) / (b[0] - a[0]) for a, b in zip(found, found[1:]))
        if len(found) <= MOST and steep < 2.45:
            return found, tolerance
        tolerance += 0.02


def text():
    preload, _, _ = detent.selftest()
    out = """// Written by prototypes/haptic-lever/feels.py from the cams of the printed segments, do not edit.
// The feel of a lever as points: angle in 0.01 degrees, positive away from the driver, and force at the grip in 0.01 N,
// positive towards larger angles, straight lines in between.
#pragma once
#include <cstdint>

struct FeelPoint {
  int16_t deg, newton;
};
constexpr int FEEL_POINTS = %d;  // the most a table may have

""" % MOST
    names = []
    for name, (cam, notches, springs) in segments().items():
        found, tolerance = feel(cam, notches, springs, preload)
        print(f'{name:4} {len(found)} points, {tolerance:.2f} N beside the cam, strongest {max(abs(f) for a, f in found if abs(a) < 3700) / 100:.1f} N', file=sys.stderr)
        out += f'constexpr FeelPoint FEEL_{name}[] = {{' + ', '.join(f'{{{a}, {f}}}' for a, f in found) + '};\n'
        names.append(name)
    out += '\nstruct Feel {\n  const char* name;\n  const FeelPoint* points;\n  int count;\n};\n/// In the order of the numbers: feel 1 is S1.\nconstexpr Feel FEELS[] = {'
    out += ', '.join(f'{{"{n}", FEEL_{n}, sizeof(FEEL_{n}) / sizeof(FeelPoint)}}' for n in names) + '};\nconstexpr int FEEL_COUNT = sizeof(FEELS) / sizeof(Feel);\n'
    return out


if __name__ == '__main__':
    made = text()
    if sys.argv[1:] == ['check']:
        sys.exit(None if TARGET.read_text() == made else f'{TARGET} does not fit the part files, run feels.py')
    TARGET.write_text(made)
