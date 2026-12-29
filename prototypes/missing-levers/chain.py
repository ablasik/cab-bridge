#!/usr/bin/env python3
"""From the notch to the value the game gets, with the real code: the lever angle goes through `LeverConfig::position`
(src-firmware/firmware/lever.h, compiled here with c++) and the 14-bit result through `AxisMapping::output_value`
(crates/bridge/src/models/axis_mapping.rs, run through `cargo test`). Every new lever is checked this way; run `python3 chain.py`.
Calibration is the way the firmware does it: low and high are the two hard stops, neutral is the notch of a drive lever."""
import json, os, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))
CPP = r'''
#include <cstdio>
#include "firmware/lever.h"
int main() {
  int low, neutral, high, hasNeutral, raw;
  if (scanf("%d %d %d %d", &low, &neutral, &high, &hasNeutral) != 4) return 1;
  LeverConfig c;
  c.reset(Source::Angle);
  c.set(CAL_LOW, low);
  c.set(CAL_HIGH, high);
  if (hasNeutral) c.set(CAL_NEUTRAL, neutral);
  while (scanf("%d", &raw) == 1) printf("%d\n", c.position(raw));
}
'''


def raw(angle):  # AS5600: 4096 per turn; an offset so the wrap at 4095/0 is crossed on purpose
    return round(angle * 4096 / 360 + 4090) & 4095


def firmware(low, high, neutral, angles):
    with tempfile.TemporaryDirectory() as tmp:
        src, exe = os.path.join(tmp, 'p.cpp'), os.path.join(tmp, 'p')
        open(src, 'w').write(CPP)
        subprocess.run([os.environ.get('CXX', 'c++'), '-std=c++17', '-I', os.path.join(ROOT, 'src-firmware'), '-o', exe, src], check=True)
        text = f'{raw(low)} {raw(neutral if neutral is not None else low)} {raw(high)} {int(neutral is not None)} ' + ' '.join(str(raw(a)) for a in angles)
        out = subprocess.run([exe], input=text, text=True, capture_output=True, check=True).stdout.split()
    return [int(v) / 16383 for v in out]


class Axis:
    """The real `AxisMapping::output_value`: `cargo test` runs it for the 14-bit positions (crates/bridge/src/models/axis_mapping.rs)."""

    def __init__(self, a):
        self.a = a

    def values(self, positions):
        with tempfile.TemporaryDirectory() as tmp:
            fin, fout = os.path.join(tmp, 'in.json'), os.path.join(tmp, 'out.json')
            json.dump({'axis': self.a, 'positions': positions}, open(fin, 'w'))
            env = dict(os.environ, CHAIN_IN=fin, CHAIN_OUT=fout)
            cargo = os.path.expanduser('~/.cargo/bin/cargo')
            proc = subprocess.run([cargo, 'test', '--manifest-path', os.path.join(ROOT, 'Cargo.toml'), '-p', 'dragon-bridge', '--locked', '--lib',
                            'values_for_chain_py', '--', '--ignored'], env=env, capture_output=True, text=True)
            if not os.path.exists(fout):
                sys.exit(proc.stdout + proc.stderr)
            return json.load(open(fout))


def profile_axis(name, i):
    return json.load(open(os.path.join(ROOT, 'profiles', name + '.json')))['axes'][i]


def check(title, axis, low, high, neutral, notches, expect, spread=1.0):
    """notches: lever angles; expect: values the game must get at each, also `spread` degrees to both sides of it."""
    ax = Axis(axis)
    got = []
    for a, want in zip(notches, expect):
        vals = ax.values([round(n * 16383) for n in firmware(low, high, neutral, [a - spread, a, a + spread])])
        got.append(vals[1])
        assert all(abs(v - want) < 0.05 for v in vals), f'{title}: at {a:+.1f} deg the game gets {vals}, wanted {want}'
    print(f'ok  {title}: {got}')


def show(title, axis, low, high, neutral, angles):
    ax = Axis(axis)
    print(f'--  {title}:', list(zip([round(a, 1) for a in angles], ax.values([round(n * 16383) for n in firmware(low, high, neutral, angles)]))))


if __name__ == '__main__':
    n7 = lambda first, step, n: [first - step * i for i in range(n)]
    # EN57 master controller, real profile: 0 at +40 side, neutral = notch 0, power away from the driver; high = the stop
    drive = profile_axis('en57-desk', 0)
    show('EN57 drive as first proposed (notches +30 to -30)', drive, 40, -40, 30, n7(30, 10, 7))
    check('S13 EN57 drive, last notch at the stop', drive, 40, -40, 30, n7(30, 70 / 6, 7), [0, 1, 2, 3, 4, 5, 6])
    # EN57 brake valve: eight labelled steps, no neutral. Low end = release EP at the far end.
    brake = profile_axis('en57-desk', 1)
    check('S12 EN57 brake, 8 notches', brake, -40, 40, None, n7(-40, -80 / 7, 8), [0, 1, 2, 3, 4, 5, 5.6, 6])
    # Dragon train brake with a lever of its own: the real profile has six steps, for the lever S10 of the Impuls 2
    five = dict(profile_axis('dragon2-desk', 1), steps=5, stepValues=[0, 1, 2, 3, 4], stepLabels=['Fill', 'Decrease', 'Maintain', 'Increase', 'Emergency'])
    check('S11 Dragon train brake (proposed axis)', five, -40, 40, None, [-40, -20, 0, 20, 40], [0, 1, 2, 3, 4])
    # EU07 valve, nine notches (S3 as built)
    check('S3 EU07 brake valve', profile_axis('eu07-desk', 1), 40, -40, None, n7(40, 10, 9), list(range(9)))
    # Dragon local brake: proposed axis, the profile has none yet (field local_brake 0..4)
    local = {'index': 9, 'name': 'Local brake', 'mqttTopic': 'physics_input_general/local_brake', 'curve': 'Linear', 'displayType': 'stepped', 'manipulatorType': 'stepped', 'outputMin': 0, 'outputMax': 4, 'steps': 5, 'stepLabels': ['Release', 'Decrease', 'Maintain', 'Increase', 'Full brake'], 'stepValues': []}
    check('S2 Dragon and Traxx local brake (proposed axis)', local, -40, 40, None, [-40, -20, 0, 20, 40], [0, 1, 2, 3, 4])
    # Dragon cruise control, proposed axis -1..120 without a notion of OFF: what today's software gives
    cruise = dict(profile_axis('dragon2-desk', 2), offBelow=None)
    cruise.pop('offBelow')
    show('S4 Dragon cruise control, linear -1..120 over the travel (today): 0 km/h place is +30', cruise, 40, -40, None, [40, 30, 0, -40])
    # with `offBelow` (the real axis of profiles/dragon2-desk.json): the 0 km/h place is the neutral notch; the firmware says 8192
    # there, which is OFF (-1), as everything below it; the first value above is a little over 0
    check('S4 Dragon cruise control, offBelow, real profile: OFF at and around the 0 km/h notch', profile_axis('dragon2-desk', 2), 40, -40, 30, [40, 30, -40], [-1, -1, 120], spread=0.3)
    sys.exit(0)
