#!/usr/bin/env python3
"""Builds and runs the simulation and its checks, counts the cycles on the Pico 2, and draws plots/*.svg.

Needs a C++17 compiler. The cycle count also needs the RISC-V compiler that `pnpm build:firmware` downloads.
The code it tests is in src-firmware/haptic. The tables of the feels are written by feels.py, which this checks."""
import csv, glob, math, os, pathlib, subprocess, sys

HERE = pathlib.Path(__file__).resolve().parent
OUT = HERE.parents[1] / 'build' / 'haptic-lever'
SHARED = f"-I{HERE.parents[1] / 'src-firmware' / 'firmware'}"
CXX = [os.environ.get('CXX', 'c++'), '-std=c++17', '-O2', '-Wall', '-Wextra', SHARED]
INK, SOFT, GRID = '#191919', '#666666', '#e4e4e4'
BLUE, ORANGE, AQUA = '#257de0', '#f47230', '#00b894'


def build(name, *flags):
    subprocess.run([*CXX, *flags, HERE / f'{name}.cpp', '-o', OUT / name], check=True)
    return OUT / name


def cycles():
    packages = pathlib.Path.home() / ('AppData/Local/Arduino15' if os.name == 'nt' else 'Library/Arduino15' if sys.platform == 'darwin' else '.arduino15')
    found = sorted(glob.glob(str(packages / 'packages/rp2040/tools/pqt-gcc-riscv/*/bin/riscv32-unknown-elf-g++*')))
    if not found:
        return print('\nSKIPPED: cycles on the Pico 2, no RISC-V compiler. Run pnpm build:firmware once.')
    print('\nTime of one control step on the Pico 2, calculated', flush=True)
    flags = '-std=c++17 -O3 -Wall -Wextra -march=rv32imac -mabi=ilp32 -fno-exceptions -fno-rtti -fno-threadsafe-statics -nostartfiles -Wl,-Ttext-segment=0'
    subprocess.run([found[-1], *flags.split(), SHARED, HERE / 'bench.cpp', '-o', OUT / 'bench.elf'], check=True)
    here = subprocess.run([build('bench', '-ffp-contract=off')], check=True, capture_output=True, text=True).stdout.strip()
    there = subprocess.run([build('cycles'), OUT / 'bench.elf'], capture_output=True, text=True)
    print(there.stdout.strip())
    if there.returncode or not there.stdout.startswith(f'sum {here},'):
        sys.exit(f'FAILED: too slow, or not the result of this computer ({here})')


def read(name):
    with open(OUT / f'{name}.csv') as f:
        return [{k: float(v) for k, v in row.items()} for row in csv.DictReader(f)]


class Panel:
    """One chart with its axes, 360 x 220 inside."""

    W, H = 360, 220

    def __init__(self, left, title, x, y, xname, yname, log=False):
        self.left, self.top, self.x, self.y, self.log = left, 56, x, y, log
        self.svg = [self.text(left, 30, title, INK, 14, 'start', 600)]
        for v in y:
            self.svg.append(f'<line x1="{left}" x2="{left + self.W}" y1="{self.py(v):.1f}" y2="{self.py(v):.1f}" stroke="{SOFT if v == 0 else GRID}"/>')
            self.svg.append(self.text(left - 8, self.py(v) + 4, f'{v:g}'.replace('-', '−'), SOFT, 11, 'end'))
        for v in x:
            self.svg.append(self.text(self.px(v), self.top + self.H + 18, f'{v:g}'.replace('-', '−'), SOFT, 11))
        self.svg.append(self.text(left + self.W / 2, self.top + self.H + 38, xname, SOFT, 11))
        self.svg.append(self.text(left, 48, yname, SOFT, 11, 'start'))

    @staticmethod
    def text(x, y, words, color=INK, size=12, anchor='middle', weight=400):
        return f'<text x="{x:.1f}" y="{y:.1f}" fill="{color}" font-size="{size}" font-weight="{weight}" text-anchor="{anchor}">{words}</text>'

    def px(self, v):
        a, b, v = (math.log(n) for n in (self.x[0], self.x[-1], v)) if self.log else (self.x[0], self.x[-1], v)
        return self.left + (v - a) / (b - a) * self.W

    def py(self, v):
        return self.top + self.H - (v - self.y[0]) / (self.y[-1] - self.y[0]) * self.H

    def line(self, points, color, width=2, dash='', dots=False):
        inside = [(self.px(a), self.py(b)) for a, b in points if self.x[0] <= a <= self.x[-1] and self.y[0] <= b <= self.y[-1]]
        self.svg.append(f'<polyline fill="none" stroke="{color}" stroke-width="{width}" stroke-linejoin="round" stroke-dasharray="{dash}" points="{" ".join(f"{a:.1f},{b:.1f}" for a, b in inside)}"/>')
        if dots:
            self.svg += [f'<circle cx="{a:.1f}" cy="{b:.1f}" r="4" fill="{color}" stroke="#fff" stroke-width="2"/>' for a, b in inside]
        return self

    def label(self, x, y, words, anchor='start'):
        self.svg.append(self.text(self.px(x), self.py(y), words, INK, 12, anchor))
        return self

    def key(self, entries):
        for i, (words, color) in enumerate(entries):
            x = self.left + self.W + 8 - 98 * (len(entries) - i)
            self.svg.append(f'<line x1="{x}" x2="{x + 16}" y1="44" y2="44" stroke="{color}" stroke-width="3"/>' + self.text(x + 21, 48, words, INK, 11, 'start'))
        return self


def save(name, *panels):
    width = panels[-1].left + Panel.W + 30
    body = '\n'.join(line for p in panels for line in p.svg)
    (HERE / 'plots' / f'{name}.svg').write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} 326" width="{width}" height="326" font-family="system-ui, sans-serif">\n<rect width="100%" height="100%" fill="#fff"/>\n{body}\n</svg>\n'
    )


def plots():
    (HERE / 'plots').mkdir(exist_ok=True)
    panels = []
    for i, (name, title) in enumerate((('S1', 'S1, drive and brake'), ('S10', 'S10, train brake'))):
        rows = read(f'sweep-{name}')
        p = Panel(50 + i * 440, title, range(-40, 41, 20), range(-6, 7, 2), 'lever angle, degrees', 'force at the grip, N')
        p.line([(r['deg'], r['felt']) for r in rows], ORANGE, 3).line([(r['deg'], r['table']) for r in rows], BLUE, 1.5)
        panels.append(p.key((('table', BLUE), ('simulated', ORANGE))))
    save('feel', *panels)

    back = Panel(50, 'S10 let go at BR, springs back to 0 at -5', [-0.05, 0, 0.1, 0.2, 0.3], range(-25, 6, 5), 'seconds after letting go', 'lever angle, degrees')
    back.line([(r['s'], r['deg']) for r in read('spring-back')], BLUE)
    rows = read('follow')
    follow = Panel(490, 'The game moves the lever from 10 to 35 degrees', [0, 0.2, 0.4, 0.6, 0.8, 1], range(0, 41, 10), 'seconds after the command', 'lever angle, degrees')
    follow.line([(r['s'], r['free']) for r in rows], BLUE).line([(r['s'], r['held']) for r in rows], ORANGE)
    save('motion', back, follow.label(0.62, 31, 'free').label(0.62, 13, 'held by a hand: it gives up'))

    rates = [500, 1000, 2000, 5000]
    margin = Panel(50, 'Stability over the loop rate', rates, range(0, 26, 5), 'control steps per second', 'gain margin', log=True)
    rows = read('margins')
    for hand, color in enumerate((BLUE, ORANGE, AQUA)):
        margin.line([(r['rate'], r['gain']) for r in rows if r['hand'] == hand], color, dots=True)
    margin.line([(500, 2), (5000, 2)], SOFT, 1, '4 4').label(4900, 0.6, 'wanted: more than 2, unstable below 1', 'end')
    margin.key((('no hand', BLUE), ('light hand', ORANGE), ('firm grip', AQUA)))
    heat = Panel(490, 'Heat in the motor while it holds', range(0, 9), range(0, 11, 2), 'force at the grip, N', 'copper, W')
    force = [n / 20 for n in range(161)]
    watts = lambda kt, ohm, ratio: [(n, (n * 0.105 / ratio / kt) ** 2 * ohm) for n in force]
    # Gimbal motor: KV 26 and 15 ohm between two wires give 0.318 Nm per A of phase current and 11.25 ohm for it.
    heat.line(watts(0.318, 11.25, 1), ORANGE).line(watts(0.318, 11.25, 3), AQUA).line(watts(0.3394, 3.9, 3), BLUE)
    heat.line([(0, 2), (8, 2)], SOFT, 1, '4 4').label(0.05, 2.25, 'limit of a minute')
    save('margins', margin, heat.key((('gimbal direct', ORANGE), ('gimbal 3:1', AQUA), ('stepper 3:1', BLUE))))


OUT.mkdir(parents=True, exist_ok=True)
subprocess.run([sys.executable, HERE / 'feels.py', 'check'], check=True)
result = subprocess.run([build('sim'), OUT]).returncode
cycles()
plots()
sys.exit(result)
