"""Draws the schematics again the way a television set of the fifties had them: one sheet, the signal from left to right, real lines instead of net names.

Only the places of the parts stand here (retro_sheets.py). Parts, values and connections come from the KiCad projects in ../kicad, which stay the source and are never written.
The lines find their way by themselves. A sheet is only written after KiCad reads the same connections from it as from its source.

python3 retro.py [NAME ...]
"""
import contextlib
import heapq
import io
import json
import math
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys
import tempfile
import uuid

from boards import KICAD, every, field, first, pin_names, sexpr

OUT = KICAD.parent / 'retro'
CLI = os.environ.get('KICAD_CLI') or shutil.which('kicad-cli') or '/Applications/KiCad/KiCad.app/Contents/MacOS/kicad-cli'
U = 2.54  # one step of the grid in mm, all places are in steps
PAPER = {'A4': (297, 210), 'A3': (420, 297), 'A2': (594, 420), 'A1': (841, 594)}
WAY = {'R': (1, 0), 'L': (-1, 0), 'D': (0, 1), 'U': (0, -1)}
SMALL, TEXT, LINE = 1.3, 1.6, 0.95  # height of letters in mm
WIDE = 0.95  # width of a letter against its height, a little more than KiCad draws
IDS = random.Random()
UNITS = {'R': 'Ω', 'C': 'F', 'L': 'H'}


def new_id():  # the same drawing gets the same numbers, so git shows only what changed
    return uuid.UUID(int=IDS.getrandbits(128), version=4)


def cli(*args):
    r = subprocess.run([CLI, *map(str, args)], capture_output=True, text=True)
    if r.returncode:
        raise SystemExit(f'kicad-cli {args[1]}: {r.stdout}{r.stderr}')


def netlist(sheet):  # [(name, {(part, pin)})]
    with tempfile.TemporaryDirectory() as d:
        cli('sch', 'export', 'netlist', '-o', f'{d}/n', sheet)
        tree = sexpr(Path(d, 'n').read_text())
    return [(first(n, 'name')[1], frozenset((first(p, 'ref')[1], first(p, 'pin')[1]) for p in every(n, 'node'))) for n in every(first(tree, 'nets'), 'net')]


def value(ref, text):  # 4k7 1% -> 4,7 kΩ 1%
    m = re.match(r'(\d+x )?(\d+)([pnumkMR]?)(\d*)(?=$|[ A-Z])(.*)', text)
    unit = UNITS.get(re.match('[A-Z]+', ref)[0].replace('RN', 'R'))
    if not m or not unit:
        return text
    many, whole, prefix, part, rest = m.groups()
    rest = re.sub(r'(\d)([VAW])', r'\1 \2', rest).replace('.', ',')
    return f"{many or ''}{whole}{',' + part if part else ''} {prefix.replace('u', 'µ')}{unit}{rest}"


def q(text):
    return '"' + str(text).replace('\\', '\\\\').replace('"', '\\"') + '"'


def mm(v):
    return f'{v * U:.4f}'.rstrip('0').rstrip('.')


class Pen:
    """Lines of a symbol, or of the sheet. Places from its middle, y down."""

    def __init__(self):
        self.items = []

    def line(self, *points, width=0.25, dash=False, fill=False):
        self.items.append(('line', points, width, dash, fill))

    def box(self, x0, y0, x1, y1, **kw):
        self.line((x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0), **kw)

    def ring(self, x, y, r, width=0.25, fill=False, dash=False):
        self.items.append(('ring', x, y, r, width, fill, dash))

    def bow(self, a, b, c, width=0.25):
        self.items.append(('bow', a, b, c, width))

    def text(self, x, y, text, size=TEXT, to='left', up=False, bold=False):
        self.items.append(('text', x, y, text, size, to, up, bold))

    def arrow(self, x, y, dx, dy, s=0.45):  # solid tip at x, y
        n = math.hypot(dx, dy)
        dx, dy = dx / n * s, dy / n * s
        self.line((x, y), (x - dx * 1.5 - dy * .6, y - dy * 1.5 + dx * .6), (x - dx * 1.5 + dy * .6, y - dy * 1.5 - dx * .6), (x, y), fill=True, width=0.1)

    def coil(self, x, y, turns, r=0.4, up=False):  # from x, y on to the right or down
        for i in range(turns):
            a = 2 * r * i
            self.bow(*[(x + v, y + u) if up else (x + u, y - v) for u, v in ((a, 0), (a + r, r), (a + 2 * r, 0))])

    def write(self, ox=0, oy=0, k=1, sheet=False):  # k = -1 in symbols, where y goes up
        out, at = [], lambda p: f'{mm(ox + p[0])} {mm(oy + k * p[1])}'
        tail = (lambda: f'(uuid "{new_id()}")') if sheet else (lambda: '')
        stroke = lambda w, dash=False: f'(stroke (width {w}) (type {"dash" if dash else "default"}))'
        for kind, *a in self.items:
            if kind == 'line':
                pts, w, dash, fill = a
                out.append(f'(polyline (pts {" ".join(f"(xy {at(p)})" for p in pts)}) {stroke(w, dash)} (fill (type {"outline" if fill else "none"})) {tail()})')
            elif kind == 'ring':
                x, y, r, w, fill, dash = a
                out.append(f'(circle (center {at((x, y))}) (radius {mm(r)}) {stroke(w, dash)} (fill (type {"outline" if fill else "none"})) {tail()})')
            elif kind == 'bow':
                b, c, d, w = a
                out.append(f'(arc (start {at(b)}) (mid {at(c)}) (end {at(d)}) {stroke(w)} (fill (type none)) {tail()})')
            else:
                x, y, text, size, to, up, bold = a
                angle = (90 if sheet else 900) if up else 0
                just = '' if to == 'middle' else f' (justify {to})'
                out.append(f'(text {q(text)} (at {at((x, y))} {angle}) (effects (font (size {size} {size}) (thickness {size * (.18 if bold else .11):.3f}) (italic yes)){just}) {tail()})')
        return '\n'.join(out)


class Sheet:
    def __init__(self, name, paper, flags=()):
        self.name, self.paper = name, paper
        self.w, self.h = (int(v / U) for v in PAPER[paper])
        source = KICAD / f'desk-{name}.kicad_sch'
        tree = sexpr(source.read_text())
        self.title = first(first(tree, 'title_block'), 'title')[1]
        self.names = {r: p for r, p in pin_names(tree).items() if not r.startswith('#')}
        self.values = {field(s, 'Reference'): field(s, 'Value') for s in every(tree, 'symbol')}
        libs = {s[1]: {first(p, 'number')[1]: p[1] for u in every(s, 'symbol') for p in every(u, 'pin')} for s in every(first(tree, 'lib_symbols'), 'symbol')}
        self.types = {field(s, 'Reference'): libs[first(s, 'lib_id')[1]] for s in every(tree, 'symbol')}
        self.source = netlist(source)
        self.net = {pin: n for n, pins in self.source for pin in pins}
        self.alone = {pin for _, pins in self.source if len(pins) == 1 for pin in pins}
        self.flags = {'GND', *flags}
        self.units, self.pins, self.wires, self.nc, self.power = {}, [], {}, [], []
        self.decor = Pen()
        self.hard, self.own, self.soft, self.boxes = {}, {}, {}, []
        self.used = {}  # cell: {net: {directions}}

    # ---------------------------------------------------------------- symbols
    def block(self, x0, y0, x1, y1, what):  # a body: no line inside, and no second body
        for x in range(math.ceil(x0), math.floor(x1) + 1):
            for y in range(math.ceil(y0), math.floor(y1) + 1):
                if self.hard.setdefault((x, y), what) != what:
                    print(f'  {self.name}: {what} lies on {self.hard[x, y]} at {x}, {y}')

    def words(self, x, y, text, size=TEXT, to='left', up=False):  # keeps lines away from the letters
        n, h = len(text) * size * WIDE / U, size / U / 2
        x0 = {'left': x, 'right': x - n, 'middle': x - n / 2}[to]
        box = (x - h, y - n, x + h, y) if up else (x0, y - h, x0 + n, y + h)
        for a, b, c, d, other in self.boxes:
            if a < box[2] - .05 and box[0] < c - .05 and b < box[3] - .05 and box[1] < d - .05:
                print(f'  {self.name}: "{text}" lies on "{other}" at {x}, {y}')
        self.boxes.append((*box, text))
        for cx in range(math.floor(box[0] - .1) + 1, math.ceil(box[2] + .1)):
            for cy in range(math.floor(box[1] - .2) + 1, math.ceil(box[3] + .2)):
                self.soft[cx, cy] = 14

    def unit(self, ref, x, y, pen, pins, body, label, show=True):
        """pins: ('1+2', x, y, way). body: box from the middle. label: (x, y, side) of the reference, the value stands below it."""
        units = self.units.setdefault(ref, [])
        written = []
        for numbers, px, py, way in pins:
            numbers = numbers.split('+')
            nets = {self.net[ref, n] for n in numbers}
            if len(nets) > 1:
                raise SystemExit(f'{self.name} {ref}: pins {numbers} belong to {nets}')
            self.pin(ref, numbers, nets.pop(), x + px, y + py, way)
            written += [(n, px, py, way) for n in numbers]
        self.block(x + body[0], y + body[1], x + body[2], y + body[3], ref)
        for _, px, py, way in pins:  # no line across the leads either
            dx, dy = WAY[way]
            cx, cy = px - dx, py - dy
            while body[0] - 6 < cx < body[2] + 6 and body[1] - 6 < cy < body[3] + 6 and not (body[0] <= cx <= body[2] and body[1] <= cy <= body[3]):
                self.hard.setdefault((x + cx, y + cy), ref)
                cx, cy = cx - dx, cy - dy
        lines = []
        if label:
            lx, ly, to = label
            text = value(ref, self.values[ref]) if show and not units else ''
            shown = ref + (chr(65 + len(units)) if ref in MANY else '')
            m = re.match(r'(.*?[ΩFH]) (.*)', text) if to != 'middle' and to != 'row' else None
            lines = [s for s in ([shown, *m.groups()] if m else [shown, text]) if s]
            if to == 'row':
                lines, to = ['  '.join(lines)], 'middle'
            for i, s in enumerate(lines):
                self.words(x + lx, y + ly + i * LINE, s, to=to)
        units.append((x, y, pen, written, label, lines))

    def pin(self, ref, numbers, net, x, y, way):
        cell = (x, y)
        if cell in self.own and self.own[cell] != net:
            print(f'  {self.name}: pin {ref}.{numbers[0]} touches {self.own[cell]} at {cell}')
        if cell in self.hard:
            print(f'  {self.name}: pin {ref}.{numbers[0]} ends in {self.hard[cell]} at {cell}')
        self.own[cell] = net
        if (ref, numbers[0]) in self.alone:
            self.nc.append(cell)
        elif net in self.flags:
            self.flag(net, x, y, way)
        else:
            dx, dy = WAY[way]
            self.own.setdefault((x + dx, y + dy), net)
            self.pins.append((net, cell, way))

    def flag(self, net, x, y, way):
        """The end of a lead: the chassis, or a terminal with the name of the supply."""
        if any(p[:3] == (net, x, y) for p in self.power):
            return
        pen, (dx, dy) = Pen(), WAY[way]
        if net == 'GND':
            if way == 'U':
                raise SystemExit(f'{self.name}: ground points up at {x}, {y}')
            if dx:
                pen.line((0, 0), (dx * .6, 0), (dx * .6, .6))
            else:
                pen.line((0, 0), (0, .6))
            pen.line((dx * .6 - .55, .6), (dx * .6 + .55, .6), width=0.7)
        else:
            pen.line((0, 0), (dx * .7, dy * .7))
            pen.ring(dx * .9, dy * .9, .2)
            at = (dx * 1.35, 0, {'R': 'left', 'L': 'right'}[way]) if dx else (0, dy * 1.6, 'middle')
            pen.text(*at[:2], net, to=at[2])
            self.words(x + at[0], y + at[1], net, to=at[2])
        self.hard.setdefault((x + dx, y + dy), net)
        self.power.append((net, x, y, way, pen))

    # two leads
    def two(self, ref, x, y, a, b, upright, draw, label=None, body=1, reach=2, show=True):
        pen = Pen()
        t = (lambda u, v: (v, u)) if upright else (lambda u, v: (u, v))  # u along the part
        draw(pen, t)
        ways = 'UD' if upright else 'LR'
        side = (-.5, -body, .5, body) if upright else (-body, -.5, body, .5)
        self.unit(ref, x, y, pen, [(a, *t(-reach, 0), ways[0]), (b, *t(reach, 0), ways[1])], side, label or ((1, -.95, 'left') if upright else (0, -1.2, 'row')), show)

    def ends(self, ref, first_, upright):  # which lead is on top or left: the supply above, ground below
        a, b = first_, next(n for n in self.names[ref] if n != first_)
        if upright and self.net[ref, a] == 'GND' or upright and self.net[ref, b] in self.flags - {'GND'} and self.net[ref, b] != self.net[ref, a] and self.net[ref, a] not in self.flags:
            return b, a
        return a, b

    def r(self, ref, x, y, way='v', top='2', label=None, pins=None):
        a, b = pins or self.ends(ref, top, way == 'v')

        def draw(p, t):
            p.line(t(-2, 0), t(-1, 0))
            p.line(t(1, 0), t(2, 0))
            p.line(*[t(*v) for v in ((-1, -.38), (1, -.38), (1, .38), (-1, .38), (-1, -.38))])
        self.two(ref, x, y, a, b, way == 'v', draw, label)

    def fuse(self, ref, x, y, way='h', top='1'):
        a, b = self.ends(ref, top, way == 'v')

        def draw(p, t):
            p.line(t(-2, 0), t(2, 0))
            p.line(*[t(*v) for v in ((-1, -.38), (1, -.38), (1, .38), (-1, .38), (-1, -.38))])
        self.two(ref, x, y, a, b, way == 'v', draw)

    def c(self, ref, x, y, way='v', top='1', label=None, plus=False):
        a, b = self.ends(ref, top, way == 'v')

        def draw(p, t):
            p.line(t(-2, 0), t(-.3, 0))
            p.line(t(.3, 0), t(2, 0))
            if plus:
                p.line(*[t(*v) for v in ((-.3, -.8), (-.3, .8), (-.02, .8), (-.02, -.8), (-.3, -.8))])
                p.line(t(.3, -.8), t(.3, .8), width=.5)
                p.text(*t(-.85, -.6), '+', to='middle')
            else:
                p.line(t(-.25, -.8), t(-.25, .8), width=.5)
                p.line(t(.25, -.8), t(.25, .8), width=.5)
        self.two(ref, x, y, a, b, way == 'v', draw, label)

    def coil(self, ref, x, y):
        def draw(p, t):
            p.line(t(-2, 0), t(-1.6, 0))
            p.line(t(1.6, 0), t(2, 0))
            p.coil(-1.6, 0, 4)
        self.two(ref, x, y, '1', '2', False, draw)

    def d(self, ref, x, y, way, kind='', label=None):
        """way: where the current flows, D, U, L or R. kind: led, z (breaks down), s (Schottky)."""
        names = {v: k for k, v in self.names[ref].items()}
        k, a = names['K'], names['A']
        s = 1 if way in 'DR' else -1

        def draw(p, t):
            p.line(t(-2, 0), t(2, 0))
            p.line(t(-.5 * s, -.6), t(.5 * s, 0), t(-.5 * s, .6), t(-.5 * s, -.6), fill=True)
            bar = [(.5, -.65), (.5, .65)]
            if kind == 'z':
                bar = [(.2, -.65), *bar]
            if kind == 's':
                bar = [(.2, -.4), (.2, -.65), *bar, (.8, .65), (.8, .4)]
            p.line(*[t(u * s, v) for u, v in bar], width=.4)
            if kind == 'led':
                p.ring(0, 0, 1.15)
                for o in (-.45, .25):
                    (x0, y0), (x1, y1) = t(o, -1), t(o + .7, -1.9)
                    p.line((x0, y0), (x1, y1), width=.15)
                    p.arrow(x1, y1, x1 - x0, y1 - y0, .28)
        first_, last = (a, k) if s > 0 else (k, a)
        far = (1.5, -.95, 'left') if way in 'UD' else (0, 1.8, 'row')
        self.two(ref, x, y, first_, last, way in 'UD', draw, label or (far if kind == 'led' else None))

    def fet(self, ref, x, y, g, d, s, kind='n', left=True, up=True, label=None):
        """A transistor in its bulb. left: gate on the left. up: drain on top. Leads 3 steps from the middle."""
        p, m, v = Pen(), 1 if left else -1, 1 if up else -1
        p.ring(-.2 * m, 0, 1.75)
        p.line((-3 * m, 0), (-1.1 * m, 0))
        p.line((-1.1 * m, -.9), (-1.1 * m, .9))
        for a, b in ((-1.05, -.55), (-.25, .25), (.55, 1.05)):
            p.line((-.75 * m, a), (-.75 * m, b), width=.45)
        p.line((0, -3 * v), (0, -.8 * v), (-.75 * m, -.8 * v))
        p.line((-.75 * m, 0), (0, 0), (0, 3 * v))
        p.line((-.75 * m, .8 * v), (0, .8 * v))
        p.arrow(*((-.7 * m, 0, -m, 0) if kind == 'n' else (-.02 * m, 0, m, 0)))
        ways = 'UD' if up else 'DU'
        side = (1.8, -.9, 'left') if left else (-1.8, -.9, 'right')
        self.unit(ref, x, y, p, [(g, -3 * m, 0, 'L' if left else 'R'), (d, 0, -3 * v, ways[0]), (s, 0, 3 * v, ways[1])], (-1.8, -1.9, 1.5, 1.9), label or side)

    def contact(self, ref, x, y, a, b, upright=False, label=None, show=True):
        def draw(p, t):
            p.line(t(-2, 0), t(-.9, 0))
            p.line(t(.9, 0), t(2, 0))
            p.ring(*t(-.75, 0), .15)
            p.ring(*t(.75, 0), .15)
            p.line(t(-.65, -.1), t(.75, -.75))
        self.two(ref, x, y, a, b, upright, draw, label, show=show)

    def lamp(self, ref, x, y, a, b, label=None):  # the lamp in a button, a on the left
        m = 1 if self.names[ref][a] == 'LED+' else -1

        def draw(p, t):
            p.line((-2, 0), (2, 0))
            p.line((-.5 * m, -.6), (.5 * m, 0), (-.5 * m, .6), (-.5 * m, -.6), fill=True)
            p.line((.5 * m, -.65), (.5 * m, .65), width=.4)
            p.ring(0, 0, 1.15)
        self.two(ref, x, y, a, b, False, draw, label or (0, -1.8, 'row'), show=False)
        text = self.values[ref]
        self.note(x, y + 1.9, text, TEXT, 'middle')

    def passes(self, ref, x, y, s, d, g):  # a P transistor lying in a supply line, the supply comes from the left
        p = Pen()
        p.ring(0, .3, 1.75)
        p.line((-3, 0), (-.8, 0), (-.8, .55))
        p.line((3, 0), (.8, 0), (.8, .55))
        p.line((0, .55), (0, -.0), (-.8, 0))
        for a, b in ((-1.05, -.55), (-.25, .25), (.55, 1.05)):
            p.line((a, .55), (b, .55), width=.45)
        p.line((-.9, .95), (.9, .95))
        p.line((0, .95), (0, 4))
        p.arrow(0, .05, 0, -1)
        pins = [(s, -3, 0, 'L'), (d, 3, 0, 'R'), (g, 0, 4, 'D')]
        self.numbers(p, pins, 1.6)
        self.unit(ref, x, y, p, pins, (-1.8, -1, 1.8, 2), (0, -3.2, 'middle'))

    def receiver(self, ref, x, y, a, b, out):  # two lines in, their difference out
        p = Pen()
        p.line((-1.5, -2.5), (2, 0), (-1.5, 2.5), (-1.5, -2.5))
        pins = [(a, -3, -1, 'L'), (b, -3, 1, 'L'), (out, 4, 0, 'R')]
        p.line((-3, -1), (-1.5, -1))
        p.line((-3, 1), (-1.5, 1))
        p.line((2, 0), (4, 0))
        p.text(-1.2, -1, '+', SMALL)
        p.text(-1.2, 1, '-', SMALL)
        self.numbers(p, pins, 1.5)
        self.unit(ref, x, y, p, pins, (-1.5, -2.5, 2, 2.5), (.3, -2.4, 'left'), show=False)

    def crystal(self, ref, x, y, a, b, case):  # the plates left and right, the case to ground
        p = Pen()
        p.line((-3, 0), (-.7, 0))
        p.line((3, 0), (.7, 0))
        p.line((-.7, -.9), (-.7, .9), width=.45)
        p.line((.7, -.9), (.7, .9), width=.45)
        p.box(-.35, -1, .35, 1)
        p.box(-1.6, -1.6, 1.6, 1.6, dash=True)
        p.line((0, 1.6), (0, 3))
        self.unit(ref, x, y, p, [(a, -3, 0, 'L'), (b, 3, 0, 'R'), (case, 0, 3, 'D')], (-1.6, -1.6, 1.6, 1.6), (0, -2.3, 'row'))

    def spring(self, ref, x, y):  # a contact that presses on a test point
        p = Pen()
        p.line((-2, 0), (-.4, 0))
        p.ring(0, 0, .4, fill=True)
        self.unit(ref, x, y, p, [('1', -2, 0, 'L')], (0, 0, 0, 0), (1, -.4, 'left'))

    def buffer(self, ref, x, y, a, b, step=False, label=None, left=False):
        p, m = Pen(), -1 if left else 1
        p.line((-3 * m, 0), (-1.5 * m, 0))
        p.line((1.5 * m, 0), (3 * m, 0))
        p.line((-1.5 * m, -1.5), (1.5 * m, 0), (-1.5 * m, 1.5), (-1.5 * m, -1.5))
        if step:
            p.line((-1.1 * m, .35), (-.55 * m, .35), (-.55 * m, -.35), (-.1 * m, -.35), width=.2)
            p.line((-.8 * m, .35), (-.8 * m, -.35), (-.55 * m, -.35), width=.2)
        self.numbers(p, [(a, -3 * m, 0, 'LR'[left]), (b, 3 * m, 0, 'RL'[left])], 1.5)
        self.unit(ref, x, y, p, [(a, -3 * m, 0, 'LR'[left]), (b, 3 * m, 0, 'RL'[left])], (-1.5, -1.2, 1.5, 1.2), label or (0, -2.2, 'middle'), show=False)

    def numbers(self, pen, pins, lead):
        for n, x, y, way in pins:
            dx, dy = WAY[way]
            if dx:
                pen.text(x - dx * lead / 2, y - .38, n.replace('+', ','), SMALL, 'middle')
            else:
                pen.text(x - .38, y - dy * lead / 2, n.replace('+', ','), SMALL, 'middle', up=True)

    def chip(self, ref, x, y, w, L=(), R=(), T=(), B=(), h=None, label=None, title=True, lead=2, pitch=2):
        """Upper left corner at x, y. Each side: a list of 'name=1+2', '1' or '' for a gap."""
        h = h or max(len(L), len(R)) * pitch
        pen, pins = Pen(), []
        pen.box(0, 0, w, h, width=.35)
        for way, side in (('L', L), ('R', R), ('U', T), ('D', B)):
            dx, dy = WAY[way]
            for i, item in enumerate(side):
                if not item:
                    continue
                name, _, numbers = item.rpartition('=')
                name = name or self.names[ref][numbers.split('+')[0]]
                if re.match(r'(GPIO|GP|AIN)\d', name):  # what the lead is for says more than its number
                    name = self.net[ref, numbers].removeprefix('/')
                px = i * pitch + 1 if dy else w if dx > 0 else 0
                py = i * pitch + 1 if dx else h if dy > 0 else 0
                wide = max(lead, math.ceil(len(numbers) * SMALL * WIDE / U + .4))
                pen.line((px, py), (px + dx * wide, py + dy * wide))
                pins.append((numbers, px + dx * wide, py + dy * wide, way))
                self.numbers(pen, pins[-1:], wide)
                if dx:
                    pen.text(px - dx * .4, py, name, SMALL, 'right' if dx > 0 else 'left')
                else:
                    pen.text(px, py - dy * .4, name, SMALL, 'left' if dy > 0 else 'right', up=True)
        self.unit(ref, x, y, pen, pins, (0, 0, w, h), label or ((0, -2.3, 'left') if not T else (w + .6, .3, 'left')), show=title)

    def plug(self, ref, x, y, rows, way='R', w=6, label=None):
        """Terminals in a column, x, y: upper corner on the side of the leads."""
        m, pen, pins = 1 if way == 'R' else -1, Pen(), []
        for i, item in enumerate(rows):
            if not item:
                continue
            name, _, numbers = item.rpartition('=')
            name = name or self.names[ref][numbers.split('+')[0]]
            yy = i * 2 + 1
            wide = max(2, math.ceil(len(numbers) * SMALL * WIDE / U + .4))
            pen.ring(-.6 * m, yy, .3)
            pen.line((-.3 * m, yy), (wide * m, yy))
            pen.text(-1.3 * m, yy, name, SMALL, 'right' if m > 0 else 'left')
            pins.append((numbers, wide * m, yy, way))
            self.numbers(pen, pins[-1:], wide)
        h = len(rows) * 2
        pen.box(-w * m, 0, 0, h, dash=True)
        box = (-w, 0, 0, h) if m > 0 else (0, 0, w, h)
        self.unit(ref, x, y, pen, pins, box, label or (box[0], -2.3, 'left'))

    # ---------------------------------------------------------------- the sheet
    def frame(self, x0, y0, x1, y1, text=None):  # a screening can
        self.decor.box(x0, y0, x1, y1, dash=True, width=.2)
        if text:
            self.note(x0 + .8, y0 + 1.1, text)

    def note(self, x, y, text, size=2.0, to='left', bold=False):
        self.decor.text(x, y, text, size, to, bold=bold)
        self.words(x, y, text, size, to)

    def route(self):
        nets = {}
        for net, cell, way in self.pins:
            nets.setdefault(net, []).append(cell)
        far = lambda a, b: abs(a[0] - b[0]) + abs(a[1] - b[1])
        span = lambda cells: max(c[0] for c in cells) - min(c[0] for c in cells) + max(c[1] for c in cells) - min(c[1] for c in cells)
        order = sorted((n for n in nets if len(set(nets[n])) > 1), key=lambda n: (span(nets[n]), n))
        for pas in range(3):  # later passes draw each line again, now that all others are known
            for net in order:
                for cell in [c for c, n in self.used.items() if net in n]:
                    del self.used[cell][net]
                cells = list(dict.fromkeys(nets[net]))
                tree, rest = {cells[0]}, cells[1:]
                while rest:
                    goal = min(rest, key=lambda c: min(far(c, t) for t in tree))
                    rest.remove(goal)
                    if goal in tree:
                        continue
                    path = self.path(net, tree, goal)
                    if not path:
                        raise SystemExit(f'{self.name}: no way for {net} to {goal}')
                    for a, b in zip(path, path[1:]):
                        self.used.setdefault(a, {}).setdefault(net, set()).add((b[0] - a[0], b[1] - a[1]))
                        self.used.setdefault(b, {}).setdefault(net, set()).add((a[0] - b[0], a[1] - b[1]))
                    tree |= set(path)
        for cell, there in self.used.items():
            for net, ways in there.items():
                self.wires.setdefault(net, {})[cell] = ways

    def path(self, net, tree, goal):
        own, hard, soft, used = self.own, self.hard, self.soft, self.used
        guess = lambda c: abs(c[0] - goal[0]) + abs(c[1] - goal[1])
        heap = [(guess(c), 0, c, None) for c in tree]
        heapq.heapify(heap)
        best, back = {(c, None): 0 for c in tree}, {}
        while heap:
            _, cost, cell, way = heapq.heappop(heap)
            if best[cell, way] < cost:
                continue
            if cell == goal:
                out, state = [cell], (cell, way)
                while state in back:
                    state = back[state]
                    out.append(state[0])
                return out[::-1]
            crossing = way and any(n != net and w for n, w in used.get(cell, {}).items())
            for d in WAY.values():
                if way and (d == (-way[0], -way[1]) or crossing and d != way):
                    continue
                new = (cell[0] + d[0], cell[1] + d[1])
                if not (1 <= new[0] < self.w - 1 and 1 <= new[1] < self.h - 1) or new in hard or own.get(new, net) != net:
                    continue
                step = 1 + soft.get(new, 0) + (2.5 if way and d != way else 0)
                others = [w for n, w in used.get(new, {}).items() if n != net and w]
                if others:
                    if len(others) > 1 or len(others[0]) != 2 or any(w[0] * d[0] + w[1] * d[1] for w in others[0]) or new == goal:
                        continue
                    step += 3
                side = (d[1], d[0])
                for s in (1, -1):  # room between lines that run side by side
                    if any(n != net and (d in w or (-d[0], -d[1]) in w) for n, w in used.get((new[0] + side[0] * s, new[1] + side[1] * s), {}).items()):
                        step += .6
                if cost + step < best.get((new, d), 1e9):
                    best[new, d], back[new, d] = cost + step, (cell, way)
                    heapq.heappush(heap, (cost + step + guess(new), cost + step, new, d))

    def write(self, path):
        IDS.seed(self.name)
        root, project = new_id(), path.stem
        libs, out = [], []
        for ref, units in self.units.items():
            text = [f'(symbol "retro:{ref}" (pin_numbers (hide yes)) (pin_names (offset 0) (hide yes)) (exclude_from_sim no) (in_bom yes) (on_board yes)', self.props(ref, '', 0, 0, None, [])]
            for i, (x, y, pen, pins, *_) in enumerate(units, 1):
                text.append(f'(symbol "{ref}_{i}_1" {pen.write(k=-1)}')
                text += [f'(pin {self.types[ref][n]} line (at {mm(px)} {mm(-py)} {dict(R=180, L=0, U=270, D=90)[way]}) (length 0) (name {q(self.names[ref][n])} (effects (font (size 1 1)))) (number {q(n)} (effects (font (size 1 1)))))' for n, px, py, way in pins]
                text.append(')')
            libs.append('\n'.join(text) + ')')
            for i, (x, y, pen, pins, label, lines) in enumerate(units, 1):
                out.append(self.instance(root, project, f'retro:{ref}', ref, i, x, y, self.props(ref, value(ref, self.values[ref]), x, y, label, lines), [p[0] for p in pins]))
        shapes = {}
        for i, (net, x, y, way, pen) in enumerate(self.power, 1):
            if (net, way) not in shapes:
                shapes[net, way] = f'{net}_{way}'.replace('/', '_')
                hidden = f'(property "Reference" "#PWR" (at 0 0 0) (effects (font (size 1 1)) (hide yes))) (property "Value" {q(net)} (at 0 0 0) (effects (font (size 1 1)) (hide yes)))'
                libs.append(f'(symbol {q("retro:" + shapes[net, way])} (power) (pin_numbers (hide yes)) (pin_names (offset 0) (hide yes)) (exclude_from_sim no) (in_bom no) (on_board yes) {hidden}\n(symbol {q(shapes[net, way] + "_1_1")} {pen.write(k=-1)} (pin power_in line (at 0 0 0) (length 0) (name {q(net)} (effects (font (size 1 1)))) (number "1" (effects (font (size 1 1)))))))')
            hidden = f'(property "Reference" "#PWR{i:03}" (at {mm(x)} {mm(y)} 0) (effects (font (size 1 1)) (hide yes))) (property "Value" {q(net)} (at {mm(x)} {mm(y)} 0) (effects (font (size 1 1)) (hide yes)))'
            out.append(self.instance(root, project, 'retro:' + shapes[net, way], f'#PWR{i:03}', 1, x, y, hidden, ['1']))
        out += [f'(no_connect (at {mm(x)} {mm(y)}) (uuid "{new_id()}"))' for x, y in self.nc]
        ends = {}
        for net, cell, _ in self.pins:
            ends[cell] = ends.get(cell, 0) + 1
        for net, cells in self.wires.items():
            for cell, ways in cells.items():
                straight = len(ways) == 2 and sum(w[0] for w in ways) == 0 == sum(w[1] for w in ways) and cell not in ends
                if len(ways) + ends.get(cell, 0) > 2:
                    out.append(f'(junction (at {mm(cell[0])} {mm(cell[1])}) (diameter 1.1) (color 0 0 0 0) (uuid "{new_id()}"))')
                if straight:
                    continue
                for d in ways & {(1, 0), (0, 1)}:
                    end = cell
                    while True:
                        end = (end[0] + d[0], end[1] + d[1])
                        if cells[end] != {d, (-d[0], -d[1])} or end in ends:
                            break
                    out.append(f'(wire (pts (xy {mm(cell[0])} {mm(cell[1])}) (xy {mm(end[0])} {mm(end[1])})) (stroke (width 0) (type default)) (uuid "{new_id()}"))')
        out.append(self.decor.write(sheet=True))
        path.write_text(f'(kicad_sch (version 20231120) (generator "retro") (uuid "{root}") (paper "{self.paper}") (title_block (title {q(self.title)}))\n(lib_symbols\n' + '\n'.join(libs) + ')\n' + '\n'.join(out) + '\n(sheet_instances (path "/" (page "1"))))\n')
        path.with_suffix('.kicad_pro').write_text(json.dumps({'erc': {'rule_severities': {'lib_symbol_issues': 'ignore'}}, 'meta': {'filename': path.stem + '.kicad_pro', 'version': 3}, 'schematic': {'drawing': {'default_line_thickness': 9.0}}}, indent=2) + '\n')

    def props(self, ref, text, x, y, label, lines):
        spot = [(x, y)] * 2
        hide = ['(hide yes)'] * 2
        rows, extra = list(lines), []
        just = ''
        if label and rows:
            lx, ly, to = label
            just = '' if to in ('row', 'middle') else f' (justify {to})'
            spot, hide = [(x + lx, y + ly + i * LINE) for i in range(3)], ['', '(hide yes)']
        font = f'(font (size {TEXT} {TEXT}) (thickness {TEXT * .11:.3f}) (italic yes))'
        prop = lambda name, val, at, hidden: f'(property {q(name)} {q(val)} (at {mm(at[0])} {mm(at[1])} 0) (effects {font}{just} {hidden}))'
        if len(rows) == 1 and '  ' in rows[0]:  # both in one line: a field of its own shows them
            return prop('Reference', ref, spot[0], '(hide yes)') + prop('Value', text, spot[0], '(hide yes)') + prop('Shown', rows[0], spot[0], '')
        extra = [prop('Shown', rows[2], spot[2], ''), prop('Shown value', rows[1], spot[1], '')] if len(rows) == 3 else []
        return prop('Reference', ref, spot[0], hide[0]) + prop('Value', text, spot[1], '' if len(rows) == 2 else '(hide yes)') + ''.join(extra)

    def instance(self, root, project, lib, ref, unit, x, y, props, pins):
        return (f'(symbol (lib_id {q(lib)}) (at {mm(x)} {mm(y)} 0) (unit {unit}) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) (uuid "{new_id()}") {props}'
                + ''.join(f'(pin {q(n)} (uuid "{new_id()}"))' for n in pins) + f'(instances (project {q(project)} (path "/{root}" (reference {q(ref)}) (unit {unit})))))')

    def check(self, path):  # the same connections as the source, and nothing for ERC
        same = lambda nets: {pins for _, pins in nets}
        ours, theirs = same(netlist(path)), same(self.source)
        for word, nets in (('only in the source', theirs - ours), ('only in the drawing', ours - theirs)):
            for pins in sorted(map(sorted, nets)):
                print(f'  {self.name}, {word}:', ' '.join('.'.join(p) for p in pins))
        report = path.with_suffix('.json')
        cli('sch', 'erc', '--format', 'json', '-o', report, path)
        faults = [v for s in json.loads(report.read_text())['sheets'] for v in s['violations']]
        report.unlink()
        for v in faults:
            print(f"  {self.name}, ERC: {v['type']}: {v['description']}", '; '.join(i['description'] for i in v['items']))
        return ours == theirs and not faults


MANY = set()  # parts drawn in several pieces, main() finds them


def main(names):
    import retro_sheets
    OUT.mkdir(exist_ok=True)
    theme = json.loads((OUT / 'retro.json').read_text())
    bad = []
    for name in names or retro_sheets.SHEETS:
        # Two rounds: the first one finds out which parts are drawn in several pieces, these get a letter
        MANY.clear()
        with contextlib.redirect_stdout(io.StringIO()):
            s = retro_sheets.SHEETS[name]()
        MANY.update(r for r, u in s.units.items() if len(u) > 1)
        s = retro_sheets.SHEETS[name]()
        missing = [f'{r}.{n}' for r, pins in s.names.items() for n in pins if not any(n == p[0] for u in s.units.get(r, []) for p in u[3])]
        if missing:
            print(f'  {name}: not drawn:', ' '.join(missing))
            bad.append(name)
            continue
        s.route()
        with tempfile.TemporaryDirectory(dir=OUT) as d:
            new = Path(d, f'desk-{name}.kicad_sch')
            s.write(new)
            good = s.check(new)
            # KiCad looks for colour themes only in its own settings: give it private ones
            config = Path(d, 'config')
            for version in ('', '11.0'):
                (config / version / 'colors').mkdir(parents=True, exist_ok=True)
                (config / version / 'colors' / 'retro.json').write_text(json.dumps(theme))
            os.environ['KICAD_CONFIG_HOME'] = str(config)
            cli('sch', 'export', 'pdf', '--theme', 'retro', '--exclude-drawing-sheet', '--exclude-pdf-property-popups', '-o', new.with_suffix('.pdf'), new)
            del os.environ['KICAD_CONFIG_HOME']
            to = OUT if good else Path(tempfile.gettempdir())
            for suffix in ('.kicad_sch', '.kicad_pro', '.pdf'):
                shutil.move(new.with_suffix(suffix), to / f'desk-{name}{suffix}')
            print(f'{name}:', 'drawn, connections and ERC good' if good else f'REFUSED, look at {to}/desk-{name}.pdf')
            bad += [] if good else [name]
    return len(bad)

if __name__ == '__main__':
    sys.modules['retro'] = sys.modules['__main__']
    raise SystemExit(main(sys.argv[1:]))
