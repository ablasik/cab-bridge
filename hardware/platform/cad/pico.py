# The Raspberry Pi Pico 2 W with headers, drawn from figure 3 of its data sheet and the maker's photograph: ../datasheets/pico-2-w.pdf. The maker has a STEP file only for boards without radio and headers.
# Middle of the board at 0, 0, its upper face on z 0, USB towards +y, pin 1 at -x. Writes build/pico-2-w.step in its place in the desk, .json (what is what) and the print of both sides, build/pico-2-w-top.png and -bottom.png.
# uv run --no-project --python 3.12 --with build123d --with pillow python pico.py
import json, math, os, sys

sys.dont_write_bytecode = True
from build123d import *
from PIL import Image, ImageDraw, ImageFont
from jst import bx

W, L, T = 21.0, 51.0, 1.0
PINS = [(s * 8.89, 24.13 - 2.54 * i) for s in (-1, 1) for i in range(20)]
SCREWS = [(x, y) for x in (-5.7, 5.7) for y in (23.5, -23.5)]
q = lambda x0, y0, x1, y1: ((x0 - 411) / 33.8, (952.5 - y1) / 33.8, (x1 - 411) / 33.8, (952.5 - y0) / 33.8)  # from the pixels of the figure at 500 dpi
# chips with two caps: place in the figure, colour, height
CAPS = [(441, 322, 510, 362, 1.25), (445, 567, 513, 608, 1.25), (564, 570, 617, 598, 0.8), (477, 709, 495, 745, 0.5), (507, 709, 525, 745, 0.5), (574, 706, 592, 742, 0.5), (563, 625, 581, 660, 0.5), (235, 770, 270, 789, 0.5)]
SMALL = [(309, 311, 332, 323), (294, 346, 317, 358), (549, 345, 561, 367), (399, 539, 411, 561), (433, 544, 454, 555), (470, 544, 491, 555), (316, 606, 338, 617), (616, 616, 638, 627), (382, 716, 394, 738), (405, 716, 417, 738), (429, 716, 440, 738), (453, 716, 464, 738),
         (251, 737, 274, 748), (248, 803, 270, 814), (248, 928, 270, 939), (605, 765, 627, 777), (553, 797, 574, 808), (612, 881, 624, 903), (625, 936, 637, 957), (409, 1057, 421, 1079), (429, 1057, 440, 1079), (324, 1094, 336, 1116), (350, 1111, 362, 1133), (325, 1145, 337, 1167),
         (174, 1615, 185, 1636), (163, 1661, 184, 1672)]
ANTENNA = [(351, 1670, 387, 1687), (436, 1670, 471, 1687), (351, 1778, 387, 1795), (436, 1778, 471, 1795)]
out = []


def add(name, colour, shape):
    for s in shape.solids():
        s.label = 'Pico 2 W ' + name
        out.append((name, colour, s))


def soft(s, r):
    lo = s.bounding_box().min.Z
    return chamfer([e for e in s.edges() if e.center().Z > lo + 1e-6], r)


def block(box, z, r=0.05, z0=0.0):
    x0, y0, x1, y1 = box
    return soft(bx(x0, y0, z0, x1, y1, z), r)


def two(name, box, z, colour):  # caps at the short ends
    x0, y0, x1, y1 = box
    along = x1 - x0 > y1 - y0
    e = 0.24 * max(x1 - x0, y1 - y0)
    if along:
        add(name, colour, bx(x0 + e, y0 + 0.01, 0.02, x1 - e, y1 - 0.01, z - 0.02))
        ends = (x0, y0, x0 + e, y1), (x1 - e, y0, x1, y1)
    else:
        add(name, colour, bx(x0 + 0.01, y0 + e, 0.02, x1 - 0.01, y1 - e, z - 0.02))
        ends = (x0, y0, x1, y0 + e), (x0, y1 - e, x1, y1)
    for p in ends:
        add(name + ' end', 'tin', block(p, z, 0.02))


board = extrude(RectangleRounded(W, L, 0.5), -T)
for x, y in PINS:
    board -= Pos(x, y, -T / 2) * Cylinder(0.5, 2)
for x, y in SCREWS:
    board -= Pos(x, y, -T / 2) * Cylinder(1.05, 2)
add('board', 'green', board)
for x, y in PINS:  # leg of the header with its solder
    add('leg', 'tin', bx(x - 0.32, y - 0.32, -T, x + 0.32, y + 0.32, 1.1) + Pos(x, y, 0.4) * Cone(0.78, 0.42, 0.8))

# micro USB: shell with the wide side up, flared mouth, tongue, five legs
form = [(-3.75, 2.55), (3.75, 2.55), (3.75, 1.15), (2.75, 0.1), (-2.75, 0.1), (-3.75, 1.15)]
face = lambda P, y0, y1: extrude(Plane(origin=(0, y0, 0), x_dir=(1, 0, 0), z_dir=(0, -1, 0)) * make_face(Polyline(*P, close=True)), -(y1 - y0))
grow = lambda d: [(x + math.copysign(d, x), z + (d if z > 1.5 else -d if z < 1 else 0)) for x, z in form]
shell = face(form, 20.9, 26.2) + face(grow(0.3), 26.1, 26.8) - face(grow(-0.25), 21.4, 27)
for x in (-1.9, 1.9):
    shell -= bx(x - 0.4, 23.0, 2.0, x + 0.4, 24.6, 3)
    shell -= bx(x - 0.75, 20.8, 2.0, x + 0.75, 21.3, 3)
for k in (-1, 1):
    shell += bx(min(k * 3.45, k * 3.75), 21.6, 0, max(k * 3.45, k * 3.75), 23.2, 1.4)
add('USB', 'tin', shell)
add('USB tongue', 'blk', bx(-3.4, 21.42, 1.2, 3.4, 22.0, 2.25) + bx(-1.8, 21.9, 1.35, 1.8, 25.6, 1.8))
for i in range(5):
    add('USB leg', 'tin', bx(-1.42 + 0.65 * i, 20.0, 0, -1.18 + 0.65 * i, 20.88, 0.2))

# button BOOTSEL, light, diode, coils, chips
x0, y0, x1, y1 = q(235, 421, 351, 571)
add('button', 'blk', block((x0 + 0.1, y0 + 0.1, x1 - 0.1, y1 - 0.1), 0.9, 0.08))
add('button cover', 'tin', bx(x0 + 0.25, y0 + 0.35, 0.9, x1 - 0.25, y1 - 0.35, 1.05) - Pos((x0 + x1) / 2, (y0 + y1) / 2, 1) * extrude(Ellipse(1.12, 1.52), 1, both=True))
add('button cap', 'ivory', Pos((x0 + x1) / 2, (y0 + y1) / 2, 0.9) * extrude(Ellipse(1.0, 1.4), 0.75))
for x in (x0 + 0.65, x1 - 0.65):
    for y, k in ((y1, 1), (y0, -1)):
        add('button leg', 'tin', bx(x - 0.35, min(y - k * 0.1, y + k * 0.3), 0, x + 0.35, max(y - k * 0.1, y + k * 0.3), 0.2))
x0, y0, x1, y1 = q(191, 239, 246, 266)
two('light', (x0, y0, x1, y1), 0.45, 'white')
x0, y0, x1, y1 = q(580, 266, 648, 361)
add('diode', 'blk', block((x0, y0, x1, y1), 1.0, 0.12, 0.08) - bx(x0 + 0.15, y0 + 0.35, 0.97, x1 - 0.15, y0 + 0.6, 2))
add('diode mark', 'white', bx(x0 + 0.15, y0 + 0.35, 0.97, x1 - 0.15, y0 + 0.6, 1.0))
for p in ((593, 249, 634, 266), (593, 361, 634, 378)):
    a = q(*p)
    add('diode leg', 'tin', bx(a[0], a[1], 0, a[2], a[3], 0.2))
add('coil', 'coil', block(q(580, 417, 648, 502), 1.2, 0.15))
add('coil small', 'blk', block(q(451, 625, 507, 666), 1.0, 0.12))


def chip(name, box, z, dot, colour='blk'):  # dot: from the corner upper left
    s = block(box, z, 0.05)
    add(name, colour, s - Pos(box[0] + dot, box[3] - dot, z) * Cylinder(0.18, 0.06))


chip('processor', q(293, 782, 529, 1017), 0.85, 0.65)
chip('converter', q(418, 407, 557, 513), 0.8, 0.45)
chip('memory', q(248, 625, 350, 692), 0.6, 0.4)
add('switch', 'blk', block(q(600, 674, 660, 707), 0.9, 0.08, 0.05))
for p in ((625, 659, 634, 676), (608, 705, 617, 721), (642, 705, 651, 721)):
    a = q(*p)
    add('switch leg', 'tin', bx(a[0], a[1], 0, a[2], a[3], 0.15))
x0, y0, x1, y1 = q(199, 1077, 307, 1159)
add('crystal', 'cer', bx(x0, y0, 0, x1, y1, 0.55))
add('crystal lid', 'tin', block((x0 + 0.2, y0 + 0.2, x1 - 0.2, y1 - 0.2), 0.75, 0.05, 0.55))
for x0, y0, x1, y1, z in CAPS:
    two('capacitor', q(x0, y0, x1, y1), z, 'cer')
for i, p in enumerate(SMALL):
    two('part', q(*p), 0.32, 'cer' if i % 3 else 'blk')
for p in ANTENNA:
    two('antenna part', q(*p), 0.4, 'white')

# radio under its can
x0, y0, x1, y1 = q(205, 1194, 617, 1543)
add('radio', 'tin', bx(x0, y0, 0, x1, y1, 0.3) + block((x0 + 0.2, y0 + 0.2, x1 - 0.2, y1 - 0.2), 1.75, 0.15))

# debug plug JST SH, three pins, upright
x, y = 3.3, -5.35
house = bx(x - 2.5, y - 1.45, 0.05, x + 2.5, y + 1.45, 4.25) + bx(x - 3.0, y - 0.6, 0.05, x + 3.0, y + 0.7, 2.2)
house -= bx(x - 2.05, y - 0.85, 1.0, x + 2.05, y + 1.0, 5)
house -= bx(x - 1.3, y - 1.6, 1.0, x + 1.3, y - 0.8, 5)
add('debug plug', 'ivory', house)
for i in (-1, 0, 1):
    add('debug pin', 'gold', bx(x + i - 0.15, y - 0.15, 1.0, x + i + 0.15, y + 0.15, 3.6))
    add('debug leg', 'tin', bx(x + i - 0.12, y + 1.45, 0, x + i + 0.12, y + 2.05, 0.2))

os.makedirs('build', exist_ok=True)
C = dict(blk=(0.11, 0.115, 0.125), tin=(0.79, 0.8, 0.82), cer=(0.62, 0.5, 0.36), gold=(0.85, 0.69, 0.29), white=(0.93, 0.93, 0.91), ivory=(0.93, 0.91, 0.87), green=(0.12, 0.42, 0.23), coil=(0.24, 0.25, 0.27))
for _, c, s in out:
    s.color = Color(*C[c])
AT = Plane(origin=(117.6, 49.7, -38.9), x_dir=(0, -1, 0), z_dir=(0, 0, 1))  # its place in the desk: on the header of A1, main board
placed = [AT.location * s for *_, s in out]
for a, (_, c, s) in zip(placed, out):
    a.label, a.color = s.label, s.color
export_step(Compound(children=placed, label='Pico 2 W'), 'build/pico-2-w.step', timestamp='2026-01-01T00:00:00')
json.dump({'Pico 2 W ' + n: c for n, c, _ in out}, open('build/pico-2-w.json', 'w'))
print(len(out), 'bodies, sound:', all(s.is_valid and s.volume > 0 for *_, s in out))

# ------------------------------------------------------------------ print
N, FINE = 60, 2
K = N * FINE
POUR, GAP, GOLD, TIN, WHITE = (22, 122, 76), (13, 86, 54), (214, 172, 84), (206, 208, 211), (240, 242, 238)
GND = {2, 7, 12, 17, 22, 27, 32, 37}  # from 0, each side from the top; the square ones
NAMES = 'GP0 GP1 GND GP2 GP3 GP4 GP5 GND GP6 GP7 GP8 GP9 GND GP10 GP11 GP12 GP13 GND GP14 GP15 VBUS VSYS GND 3V3_EN 3V3 ADC_VREF GP28_A2 AGND GP27_A1 GP26_A0 RUN GP22 GND GP21 GP20 GP19 GP18 GND GP17 GP16'.split()
FONT = '/System/Library/Fonts/Supplemental/DIN Alternate Bold.ttf'


def side(top):
    im = Image.new('RGB', (round(W * K), round(L * K)), POUR)
    d = ImageDraw.Draw(im)
    k = 1 if top else -1  # the lower side is drawn as seen from below
    at = lambda x, y: ((k * x + W / 2) * K, (L / 2 - y) * K)

    def rect(x0, y0, x1, y1, c):
        (a, b), (e, f) = at(x0, y1), at(x1, y0)
        d.rectangle((min(a, e), b, max(a, e), f), fill=c)

    def dot(x, y, r, c):
        a, b = at(x, y)
        d.ellipse((a - r * K, b - r * K, a + r * K, b + r * K), fill=c)

    def track(P, w=0.16):
        for width, c in ((w + 0.26, GAP), (w, POUR)):
            d.line([at(*p) for p in P], fill=c, width=round(width * K), joint='curve')

    def text(x, y, s, h, turn=0, box=False):  # h: height of a capital
        f = ImageFont.truetype(FONT, round(h * K / 0.72))
        a, b, e, g = f.getbbox(s)
        m = round(0.28 * h * K) if box else 2
        t = Image.new('L', (e - a + 2 * m, g - b + 2 * m), 0)
        q = ImageDraw.Draw(t)
        if box:
            q.rounded_rectangle((0, 0, t.width - 1, t.height - 1), m * 0.6, fill=255)
        q.text((m - a, m - b), s, font=f, fill=0 if box else 255)
        t = t.rotate(turn, expand=True)
        a, b = at(x, y)
        im.paste(WHITE, (round(a - t.width / 2), round(b - t.height / 2)), t)

    # tracks from the pins to the processor, then the open field of the antenna and vias
    for i, (x, y) in enumerate(PINS):
        s = 1 if x > 0 else -1
        if i in GND or not -9 < y < 19:
            continue
        v = max(-1.7, min(4.8, 1.6 + (y - 2) * 0.33)) if top else y * 0.45
        lane = s * (4.6 + 0.24 * (abs(y - 2) / 2.54))
        reach = abs(y - v)
        track([(x, y), (s * min(8, abs(lane) + reach), y), (lane, v), (s * 3.4, v)] if abs(lane) + reach < 7.8 else [(x, y), (s * 7.7, y), (s * 7.4, y - 0.3 * math.copysign(1, y - v)), (s * 7.4, v + math.copysign(7.4 - abs(lane), y - v)), (lane, v), (s * 3.4, v)])
    a = [at(*p) for p in ((-10.4, -25.4), (10.4, -25.4), (10.4, -24.9), (7.2, -24.9), (3.6, -20.6), (-3.6, -20.6), (-7.2, -24.9), (-10.4, -24.9))]
    d.polygon(a, fill=GAP)
    d.polygon([at(*p) for p in ((-3.2, -21.0), (3.2, -21.0), (6.6, -25.1), (-6.6, -25.1))], fill=(17, 104, 65))
    vias = [(s * (3.95 + 0.26 * i), -20.5 - 0.31 * i) for i in range(13) for s in (-1, 1)] + [(-3.7 + 0.62 * i, -20.1) for i in range(13)]
    vias += [(s * 6.8, -7.5 - 0.75 * i) for i in range(14) for s in (-1, 1)] + [(-4.6 + 1.1 * i, 6.3) for i in range(9)] + [(s * 7.1, 18.5 - 1.3 * i) for i in range(6) for s in (-1, 1)]
    for x, y in vias:
        dot(x, y, 0.22, GAP)
        dot(x, y, 0.13, (30, 104, 72))
    for i, (x, y) in enumerate(PINS):
        s = 1 if x > 0 else -1
        for c, m in ((GAP, 0.17), (GOLD, 0)):
            if i in GND:
                rect(x - 0.85 - m, y - 0.85 - m, x + 0.85 + m, y + 0.85 + m, c)
            else:
                dot(x, y, 0.88 + m, c)
    for x, y in SCREWS:
        dot(x, y, 2.0, GAP)
        dot(x, y, 1.65, GOLD)
    if top:
        for p in SMALL + ANTENNA + [c[:4] for c in CAPS] + [(191, 239, 246, 266), (593, 245, 634, 382)]:
            x0, y0, x1, y1 = q(*p)
            e, w = (0.13, 0.03) if x1 - x0 > y1 - y0 else (0.03, 0.13)
            rect(x0 - e - 0.1, y0 - w - 0.1, x1 + e + 0.1, y1 + w + 0.1, GAP)
            rect(x0 - e, y0 - w, x1 + e, y1 + w, TIN)
        for box, n, pitch, sides in ((q(293, 782, 529, 1017), 15, 0.4, 'xy'), (q(418, 407, 557, 513), 7, 0.5, 'y'), (q(248, 625, 350, 692), 4, 0.65, 'y')):
            mx, my = (box[0] + box[2]) / 2, (box[1] + box[3]) / 2
            for i in range(n):
                u = (i - (n - 1) / 2) * pitch
                if 'x' in sides:
                    for a, b in ((box[0] - 0.25, box[0] + 0.1), (box[2] - 0.1, box[2] + 0.25)):
                        rect(a, my + u - 0.1, b, my + u + 0.1, TIN)
                for a, b in ((box[1] - 0.25, box[1] + 0.1), (box[3] - 0.1, box[3] + 0.25)):
                    rect(mx + u - 0.11, a, mx + u + 0.11, b, TIN)
        x0, y0, x1, y1 = q(205, 1194, 617, 1543)
        rect(x0 - 0.25, y0 - 0.25, x1 + 0.25, y1 + 0.25, TIN)
        rect(-4.7, 20.3, -2.9, 21.5, GOLD), rect(2.9, 20.3, 4.7, 21.5, GOLD)
        dot(-6.05, 17.75, 0.75, GAP), dot(-6.05, 17.75, 0.55, GOLD)
        text(-6.55, -1.0, 'Pico', 1.55, 90), text(-6.55, 2.35, '2', 1.35, 90, True), text(-6.55, 4.75, 'W', 1.55, 90)
        text(-6.35, 13.5, 'BOOTSEL', 0.95, 90), text(-5.7, 19.6, 'LED', 0.8), text(0, 19.45, 'USB', 0.8), text(7.05, -5.35, 'DEBUG', 0.75, 90)
        text(-7.2, 24.4, '1', 0.8), text(-7.35, 21.6, '2', 0.8), text(7.2, 21.6, '39', 0.8)
        text(-6.75, -12.2, 'KC:R-R-P2R-PICO2W', 0.75, 90), text(0, -18.45, 'FCC:2ABCB-PICO2W', 0.8), text(0, -19.55, 'IC:20953-PICO2W', 0.8)
    else:
        # figure 5, from the corner of the board there: test points, plug of the debugger, shell of the USB socket
        rect(0.584 - 0.787, -5.7 - 0.787, 0.584 + 0.787, -5.7 + 0.787, GOLD)
        for x in (3.124, 5.664):
            dot(x, -5.7, 0.787, GOLD)
        for x, y in ((-2.725, 24.0), (2.725, 24.0), (-2.425, 20.97), (2.425, 20.97)):
            for v in (-0.3, 0, 0.3):
                dot(x, y + v, 0.55 if y > 22 else 0.525, TIN)
        for n, x, y in (('TP1', 0, 21.0), ('TP2', 1, 24.3), ('TP3', -1, 24.3), ('TP4', -2.5, 16.0), ('TP5', -2.5, 13.5), ('TP6', -2.5, 11.0)):
            rect(x - 0.75, y - 0.75, x + 0.75, y + 0.75, GOLD)
            text(*((x + 1.7, y) if y < 17 else (0, 19.8) if n == 'TP1' else (x * 1.05, 23.05)), n, 0.6)
        for i, (x, y) in enumerate(PINS):
            if abs(y) > 24:  # beside the screw
                continue
            text(x - math.copysign(1.3 + 0.3 * len(NAMES[i]), x), y, NAMES[i], 0.75)
    alpha = Image.new('L', im.size, 0)
    m = ImageDraw.Draw(alpha)
    m.rounded_rectangle((0, 0, im.width - 1, im.height - 1), 0.5 * K, fill=255)
    for P, r in ((PINS, 0.5), (SCREWS, 1.05)):
        for x, y in P:
            a, b = at(x, y)
            m.ellipse((a - r * K, b - r * K, a + r * K, b + r * K), fill=0)
    im.putalpha(alpha)
    im.resize((im.width // FINE, im.height // FINE), Image.LANCZOS).save(f'build/pico-2-w-{"top" if top else "bottom"}.png', optimize=True)


side(True), side(False)
