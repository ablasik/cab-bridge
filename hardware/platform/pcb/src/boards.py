# Net lists and placements of the five boards. Millimetres, y up, seen from the F side of each board.
import math

B = {}
# JLCPCB makes two layers with 1 or 2 oz copper from 0.16 mm tracks and gaps and 0.254 mm rings round plated holes. Every board keeps these two numbers everywhere, copper.py measures them in the Gerber files
LIMIT, RING = 0.2, 0.254


class Board:
    def __init__(s, name, x0, y0, x1, y1, title):
        s.name, s.box, s.title, s.parts, s.holes, s.keep, s.zones = name, (x0, y0, x1, y1), title, [], [], [], []
        s.head = 3.0  # no copper on either side closer to the middle of a screw: an M2 washer is 5 mm wide, and a screw wears the solder mask off
        s.near = s.head  # what copper.py allows
        s.solid = set()
        s.mask = 0.05  # window of the solder mask round a pad. 0 where legs stand close: JLCPCB opens 1:1 and wants 0.13 mm of black mask between two
        s.texts = []
        s.inner = {}  # copper layers between front and back, each one ground area without tracks: {'In1': 'G2L', 'In2': 'G3L'}, the Gerber endings JLCPCB names for them
        s.shy = []  # boxes below a fast line: a step on the ground side costs SHY more there, so what has to cross does it by the shortest way
        s.names = []  # (side, text, x, y, width of the letters): names that must stand exactly there, 1 mm high, printed before all others
        s.cut = 0
        s.ties = []
        s.vias = []  # (net, x, y): fixed vias, beside the pads they serve
        s.heat = []  # (x, y): those of them that may stand in a soldered pad
        s.pegs = []  # (x, y, diameter): bare holes for the pegs of plugs
        s.split = None  # y at which the ground pour of the front is divided
        s.cuts = []  # (layer, x, y): no ground pour in 0.6 x 0.6 mm there, where it would leave a gap under s.clr between two of its own pieces
        # track for signals, track for power, gap and via the board is drawn with: 0.3 mm where there is room, finer where that keeps the tracks straight, never below LIMIT
        s.ws, s.wp, s.clr, s.via = 0.3, 0.6, 0.3, 1.0
        s.pour = 0.3  # gap and thinnest neck of the ground pour
        s.power = set()  # nets with wide tracks, beside those that route.py knows
        s.drill, s.limit, s.ring = 0.4, LIMIT, RING
        s.tidy, s.viac, s.back = 1.5, 30, 0  # prices of the router in steps of 0.1 mm: a step across the direction of the layer (front left-right, back up-down), a via, a step on the back
        s.wires = []  # (net, 'F' or 'B', [(x, y), ...], width): tracks drawn by hand. The router leaves them as they are and joins the rest of the net to them; their vias stand in s.vias
        s.tied = set()
        s.away = {}
        s.quiet = []  # boxes where no track may lie on the back, so that the ground there stays whole
        B[name] = (
            s  # cut: 45 degree cut of the two upper corners, head: radius kept free round a screw, solid: ground pads without thermal spokes, texts: (side, text, x, y) near that place, away: net -> boxes its tracks keep out of
        )

    def bores(s):  # every hole without copper: x, y, diameter, radius kept free of copper
        return [(*h, s.head) for h in s.holes] + [(*p, p[2] / 2 + 0.3) for p in s.pegs]

    # pads: (number, pin name, net or None, x, y, kind, size) kind: ('t',drill,dia), ('t',drill,dia,(slot w,h,pad w,h)) or ('s',w,h); side F/B; zones: (net, layer, x0,y0,x1,y1)
    def part(s, ref, val, fp, side, x, y, pads, mpn='', outline=None):
        s.parts.append(dict(ref=ref, val=val, fp=fp, side=side, x=x, y=y, pads=pads, mpn=mpn, outline=outline))


T = lambda d, D: ('t', d, D)


# holes with 0.3 mm of room round the 2 x 0.5 mm legs: all the legs of a panel go in together, and each button may be turned by 3 degrees
def button(b, ref, val, x, y, sig, lamp, right=False):  # right: the signal on the right leg, a contact has no direction
    b.part(
        ref,
        val,
        'ONPOW_GQ16F',
        'F',
        x,
        y,
        [
            ('1', 'NO1', 'GND' if right else sig, x - 4.65, y, T(2.6, 3.4)),
            ('2', 'NO2', sig if right else 'GND', x + 4.65, y, T(2.6, 3.4)),
            ('3', 'LED+', '+12V', x, y + 4.2, T(2.6, 3.4)),
            ('4', 'LED-', lamp, x, y - 4.2, T(2.6, 3.4)),
        ],
        'ONPOW GQ16F-10E/J/x/12V/A',
        ('c', 9),
    )


# one ribbon joins two modules: 20 V for the motor, 12 V for the lamps, the two reset lines and the RS-485 pair. Ground lies between all of them
BUS = lambda v20, bus='', run='': [('20V', v20), ('GND', 'GND'), ('12V', '+12V'), ('GND', 'GND'), ('RUN1', 'RUN1' + run), ('GND', 'GND'), ('RUN2', 'RUN2' + run), ('GND', 'GND'), ('A', 'RS_A' + bus), ('B', 'RS_B' + bus)]


def idc(b, ref, val, side, x, y, names, mpn, way='v', end=1):  # box header, 2.54 mm, seen from its own side. way v: pin 1 at the lower end, odd pins at the right; h: pin 1 at the left end, odd pins below. end -1: turned by 180 degrees, never mirrored
    m, k = len(names) // 2, end if side == 'F' else -end
    o = []
    for i, (nm, t) in enumerate(names):
        a, c = 2.54 * end * (i // 2 - (m - 1) / 2), 1.27 * k * (1 if i % 2 == 0 else -1)
        o.append((str(i + 1), nm, t, *((round(x + c, 3), round(y + a, 3)) if way == 'v' else (round(x + a, 3), round(y - c, 3))), T(1.0, 1.6)))
    L = 20.3 + 2.54 * (m - 5)
    b.part(ref, val, f'IDC_2x{m:02}', side, x, y, o, mpn, ('r', 8.95, L) if way == 'v' else ('r', L, 8.95))


def spun(b, ref, val, fp, side, x, y, rot, pads, mpn, outline=None):  # pads as seen from their own side at 0 degrees, turned counter-clockwise by rot
    c, s_ = {0: (1, 0), 90: (0, 1), 180: (-1, 0), 270: (0, -1)}[rot]
    k = 1 if side == 'F' else -1
    turned = rot in (90, 270)
    b.part(
        ref, val, fp, side, x, y,
        [(n_, nm, t, round(x + k * (c * u - s_ * v), 4), round(y + s_ * u + c * v, 4), q if q[0] == 't' or not turned else ('s', q[2], q[1])) for n_, nm, t, u, v, q in pads],
        mpn,
        ('r', outline[2], outline[1]) if outline and turned else outline,
    )


PIN = lambda a: (a.split()[0], None if a.split()[1] == '-' else a.split()[1])  # 'NAME NET', a net - stays open


def rows(names, pitch, r, size):  # two rows, pin 1 at the top of the left one
    n_, o = len(names) // 2, []
    for i, a in enumerate(names):
        e = (n_ - 1) / 2 * pitch - pitch * (i % n_)
        o.append((str(i + 1), *PIN(a), -r if i < n_ else r, round(e if i < n_ else -e, 4), ('s', *size)))
    return o


def qfn(names, pitch, r, size):  # square chip, pin 1 at the top of the left side
    n4, o = len(names) // 4, []
    for i, a in enumerate(names):
        q, k = divmod(i, n4)
        e = round((n4 - 1) / 2 * pitch - pitch * k, 4)
        u, v = [(-r, e), (-e, -r), (r, -e), (e, r)][q]
        o.append((str(i + 1), *PIN(a), u, v, ('s', *(size if q % 2 == 0 else size[::-1]))))
    return o


def small(b, ref, val, side, x, y, a, c, rot=0, fp='R_0603', mpn=''):  # 0603, and 1206 with the pads of the shunt (RLM12 data sheet, page 3). Pad 1 left or below as seen from the front
    d, z = {'0603': (0.8, (0.8, 0.95)), '1206': (1.65, (1.7, 1.8))}[fp[-4:]]
    dx, dy = {0: (d, 0), 90: (0, d), 180: (-d, 0), 270: (0, -d)}[rot]
    z = ('s', *(z if not dy else z[::-1]))
    b.part(ref, val, fp, side, x, y, [('1', '1', a, x - dx, y - dy, z), ('2', '2', c, x + dx, y + dy, z)], mpn, None)


TSSOP = lambda names: rows(names, 0.65, 2.8625, (1.475, 0.4))
SO8 = lambda names: rows(names, 1.27, 2.7, (1.6, 0.6))
# lamp driver: eight open drains up to 17 V (data sheet SLDS162). o: nets of the eight outputs, a: nets of the four address pins, 0x40 to 0x4F without 0x48 and 0x4B
TLC = lambda o, a, scl, sda, res: (
    ['NC -'] + [f'A{i} {a[i]}' for i in range(4)] + [f'OUT0 {o[0]}', f'OUT1 {o[1]}', 'GND GND', f'OUT2 {o[2]}', f'OUT3 {o[3]}', f'OUT4 {o[4]}', f'OUT5 {o[5]}', 'GND GND', f'OUT6 {o[6]}', f'OUT7 {o[7]}', 'GND GND']
    + [f'RESET {res}', f'SCL {scl}', f'SDA {sda}', 'VCC +3V3']
)
# half-duplex RS-485 for 3.3 V: the receiver listens whenever the driver is off
RS485 = lambda rx, de, tx, a, c, v: [f'R {rx}', f'RE {de}', f'DE {de}', f'D {tx}', 'GND GND', f'A {a}', f'B {c}', f'VCC {v}']
T_TLC, T_485, T_IDC = 'Texas Instruments TLC59108FIPWR', 'Texas Instruments SN65HVD75DR', 'Amphenol T821110A1S100CEU'


def row(b, ref, val, fp, side, pts, names, mpn, drill=0.8, dia=1.5, outline=None):
    xs = [p[0] for p in pts]
    ys = [p[1] for p in pts]
    b.part(
        ref,
        val,
        fp,
        side,
        sum(xs) / len(xs),
        sum(ys) / len(ys),
        [(str(i + 1), n[0], n[1], *p, T(drill, dia)) for i, (p, n) in enumerate(zip(pts, names))],
        mpn,
        outline,
    )


def soic(b, ref, val, side, x, y, n, rowy, names, mpn, pin1top, w=0.6, h=2.2, half=False):  # pins 1..n/2 left to right on the row at pin1top*rowy, the rest back
    k = n // 2
    o = []
    for i in range(k):
        o.append((x - (k - 1) * 0.635 + 1.27 * i, y + pin1top * rowy))
    for i in range(k):
        o.append((x + (k - 1) * 0.635 - 1.27 * i, y - pin1top * rowy))
    if half:  # turned by 180 degrees
        o = [(2 * x - u, 2 * y - v) for u, v in o]
    b.part(
        ref,
        val,
        f'SOIC{n}',
        side,
        x,
        y,
        [(str(i + 1), names[i][0], names[i][1], *o[i], ('s', w, h)) for i in range(n)],
        mpn,
        ('r', k * 1.27 + 0.4, 2 * rowy - h - 0.6),
    )


def two(b, ref, val, side, x, y, a, c, rot=0, fp='R_0805', mpn=''):
    d = 1.0 if '0805' in fp else 1.55
    s = ('s', 1.1, 1.4) if '0805' in fp else ('s', 1.3, 1.9)
    dx, dy = {0: (d, 0), 180: (-d, 0)}.get(rot, (0, d))
    s = s if rot in (0, 180) else ('s', s[2], s[1])
    b.part(ref, val, fp, side, x, y, [('1', '1', a, x - dx, y - dy, s), ('2', '2', c, x + dx, y + dy, s)], mpn, None)


def led(b, i, side, x, y, dx, dy, name, hi, lo, r, colour='green'):  # control lamp on the board, about 1 mA: D1i with its resistor R7i at dx, dy from it, lights with hi above lo
    n_, z = f'STATE{i}', ('s', 1.1, 1.4)
    b.part(f'D1{i}', f'LED {colour}', 'LED_0805', side, x, y, [('1', 'K', lo, x - 1, y, z), ('2', 'A', n_, x + 1, y, z)], {'green': 'Kento KT-0805G', 'red': 'NationStar NCD0805R1', 'yellow': 'Kento KT-0805Y'}[colour], None)
    two(b, f'R7{i}', r, side, x + dx, y + dy, hi, n_)
    if dy:  # in a row of several: exactly beside each one, away from the resistor
        b.names.append((side, name, x, y - math.copysign(1.75, dy), 1.0))
    else:
        b.texts.append((side, name, x, y - 1.6))


def at(b, name):  # middle of the pad REF.PAD
    ref, pad = name.split('.')
    return next((p[3], p[4]) for q in b.parts if q['ref'] == ref for p in q['pads'] if p[0] == pad)


def wire(b, net, layer, width, *pts):  # a track drawn by hand through pads (REF.PAD) and points; ('x', v) or ('y', v) moves only along that axis, ('d', dx, dy) by that much
    o = []
    for p in pts:
        p = at(b, p) if isinstance(p, str) else p
        o.append({'x': lambda: (p[1], o[-1][1]), 'y': lambda: (o[-1][0], p[1]), 'd': lambda: (o[-1][0] + p[1], o[-1][1] + p[2])}.get(p[0], lambda: p)())
    b.wires.append((net, layer, [(round(x, 4), round(y, 4)) for x, y in o], width))


def bent(b, net, layer, width, *pts, c=0.4):  # as wire, with every right-angled corner cut by c
    wire(b, net, layer, width, *pts)
    o = b.wires.pop()[2]
    q = [o[0]]
    for a, p, z in zip(o, o[1:], o[2:]):
        u, v = (a[0] - p[0], a[1] - p[1]), (z[0] - p[0], z[1] - p[1])
        lu, lv = (u[0] ** 2 + u[1] ** 2) ** 0.5, (v[0] ** 2 + v[1] ** 2) ** 0.5
        if abs(u[0] * v[0] + u[1] * v[1]) < 1e-6 and min(lu, lv) > c:
            q += [(p[0] + u[0] * c / lu, p[1] + u[1] * c / lu), (p[0] + v[0] * c / lv, p[1] + v[1] * c / lv)]
        else:
            q.append(p)
    b.wires.append((net, layer, [(round(x, 4), round(y, 4)) for x, y in q + [o[-1]]], width))


def ground(b, *pads):  # ground pads joined by hand: no via of their own from the router, and solid in the pour
    b.tied |= set(pads)
    b.solid |= {tuple(k.split('.')) for k in pads}


MCP = lambda ga, gb, a, scl, sda: (
    [(f'GPB{i}', gb[i]) for i in range(8)]
    + [('VDD', '+3V3'), ('VSS', 'GND'), ('NC1', None), ('SCL', scl), ('SDA', sda), ('NC2', None)]
    + [(f'A{i}', a[i]) for i in range(3)]
    + [('RESET', '+3V3'), ('INTB', None), ('INTA', None)]
    + [(f'GPA{i}', ga[i]) for i in range(8)]
)
# JST PH, checked on the maker's drawing (ePH.pdf): side entry, opening down, seen from its own side: pin 1 is on the left. Top entry: pin 1 on the left when the deeper half (2.8 mm) points down.
# Every cable joins pin 1 to pin 1.
# ------------------------------------------------------------------ panel: the twelve buttons, x from the middle of the module, y of the desk. One cable with nine wires joins it to the main board
m = Board('panel', -65, -55, 65, 31, 'Control module, panel with all twelve buttons')
m.tidy, m.viac, m.back = 0, 150, -2  # the front is ground: tracks cross there on short bridges, few of them because every one takes two vias
m.ws, m.clr = 0.25, 0.2  # the legs of U2 and U3 stand 0.65 mm apart
SW = [
    ('ACK', 'CZUWAK/SHP'),
    ('HORN1', 'SYRENA 1'),
    ('HORN2', 'SYRENA 2'),
    ('SAND', 'PIASEK'),
    ('ETCS', 'ETCS'),
    ('DOOR_L', 'DRZWI L'),
    ('DOOR_C', 'ZAMKNIJ'),
    ('DOOR_R', 'DRZWI P'),
    ('SPRING', 'HAM. SPR.'),
    ('RELEASE', 'ODBL. HAM.'),
    ('CRUISE', 'TEMPOMAT'),
    ('SHUNT', 'MANEWRY'),
]
BX, BY = (-54, -18, 18, 54), (-48.2, -12.2, 23.8)
for i, (s_, t_) in enumerate(SW):
    button(m, f'SW{i + 1}', t_, BX[i % 4], BY[i // 4], 'SW_' + s_, 'LED_' + s_, i % 2 == 0)  # the contact on the side of its resistors
PC = [('12V', '+12V'), ('GND', 'GND'), ('3V3', '+3V3'), ('GND', 'GND'), ('SDA', 'SDA0'), ('GND', 'GND'), ('SCL', 'SCL0'), ('GND', 'GND'), ('INT', 'PANEL_INT')]  # nine contacts: fits no other plug of the desk
row(m, 'J1', 'TO MAIN', 'JST_B9B_PH', 'B', [(8 - 2 * i, 23.8) for i in range(9)], PC, 'JST B9B-PH-K-S')
B_ = lambda i: 'BTN_' + SW[i][0]
# all contacts at one expander: GPA7 and GPB7 are outputs only and stay open. INTA tells the Pico of a change at once
PORT = lambda p, L_: [f'GP{p}{q} ' + ('-' if i is None else B_(i)) for q, i in enumerate(L_)]  # each port serves the buttons on its side, in the order in which the tracks do not cross
MC = PORT('B', (10, 11, None, 7, 6, 3, 2, None)) + [ 'VDD +3V3', 'VSS GND', 'NC1 -', 'SCL SCL0', 'SDA SDA0', 'NC2 -', 'A0 GND', 'A1 GND', 'A2 GND', 'RESET +3V3', 'INTB -', 'INTA PANEL_INT']
MC += PORT('A', (1, 0, 5, 4, None, 8, 9, None))
spun(m, 'U1', 'MCP23017-E/SO', 'SOIC28', 'B', 0, -12.2, 0, rows(MC, 1.27, 4.65, (2.2, 0.6)), 'Microchip MCP23017-E/SO', ('r', 7.5, 18.2))
for ref, x, L_, a0 in (('U2', -18, (9, None, 5, 1, 0, 4, None, 8), 'GND'), ('U3', 18, (11, None, 7, 3, 2, 6, None, 10), '+3V3')):  # 0x44 and 0x45, each for the six lamps on its side, in the order in which the tracks do not cross
    spun(m, ref, 'TLC59108F', 'TSSOP20', 'B', x, 5.8, 0, TSSOP(TLC(['GND' if q is None else 'LED_' + SW[q][0] for q in L_], [a0, 'GND', '+3V3', 'GND'], 'SCL0', 'SDA0', '+3V3')), T_TLC, ('r', 4.4, 6.5))
# every contact: 3k3 to 3.3 V (1 mA through the contact), 100n against static discharge and bounce right between the legs of the button, 330 ohm in series to the chip
# The same cell at every button: both resistors on the line of its row, 10.6 mm from its middle, in the gap between columns 1 and 2 or 3 and 4. So the left half is the mirror of the right one
for i, (s_, _) in enumerate(SW):
    k = 1 if i % 2 == 0 else -1  # side of the resistors
    x, y = BX[i % 4] + 10.6 * k, BY[i // 4]
    # pad 1 is the contact on all three, so that they share one label in the schematic
    two(m, f'R{i + 1}', '3k3', 'B', x, y - 1.7, 'SW_' + s_, '+3V3', 0 if k > 0 else 180)
    two(m, f'R{i + 21}', '330', 'B', x, y + 1.7, 'SW_' + s_, 'BTN_' + s_, 0 if k > 0 else 180)
    two(m, f'C{i + 11}', '100n', 'B', BX[i % 4], y, 'SW_' + s_, 'GND', 180 if k > 0 else 0, 'C_0805')
for c_ in [
    ('C1', '100n', '+3V3', 'GND', 8.3, -14.1, 0),  # at the supply leg of U1
    ('C2', '100n', '+3V3', 'GND', -18, 11.0, 0),
    ('C3', '100n', '+3V3', 'GND', 18, 11.0, 0),
    ('C4', '10u', '+3V3', 'GND', 0, 18.2, 0),
]:
    two(m, c_[0], c_[1], 'B', c_[4], c_[5], c_[2], c_[3], c_[6], 'C_0805')
led(m, 1, 'B', -2.1, 0.4, 4.2, 0, '3V3', '+3V3', 'GND', '1k5')
m.holes = [(x, y, 2.4) for x in (-36, 0, 36) for y in (-30.2, 5.8)]
m.power = {'+3V3'}
m.cuts = [('B', 19.5, 9.7)]
m.solid |= {(q['ref'], p[0]) for q in m.parts if q['ref'][0] == 'U' for p in q['pads'] if p[2] == 'GND'}  # no spokes between fine legs, the machine solders them
m.wp = 1.0
# ------------------------------------------------------------------ knobs
LUG = ('t', 1.5, 3.9, (1.5, 3.0, 2.6, 3.9))  # the lug lies between 5.9 and 7.0 mm from the middle and is 2.5 mm wide in the maker's STEP file. JLCPCB wants a slot at least twice as long as wide
LEG = T(1.1, 1.8)  # Bourns asks for 1.0 mm or more, and a 1.0 mm hole of JLCPCB may come out at 0.92
# x across the display plate from its middle, y along its slope from its middle: headlights above, menu below
k = Board('knobs', 40.2, -28.6, 65.5, 28.6, 'Control module, knob board')
for r_, v, y, a in (('SW1', 'HEADLIGHTS', 19, 'LIGHT'), ('SW2', 'MENU', -19, 'MENU')):
    x = 48.4
    k.part(
        r_,
        v,
        'BOURNS_PEC11R_4',
        'F',
        x,
        y,
        [
            ('1', 'A', a + '_A0', x + 2.5, y + 7.5, LEG),
            ('2', 'C', 'GND', x, y + 7.5, LEG),
            ('3', 'B', a + '_B0', x - 2.5, y + 7.5, LEG),
            ('4', 'S1', a + '_SW0', x - 2.5, y - 7, LEG),
            ('5', 'S2', 'GND', x + 2.5, y - 7, LEG),
            ('6', 'M1', 'GND', x - 6.4, y, LUG),
            ('7', 'M2', 'GND', x + 6.4, y, LUG),
        ],
        'Bourns PEC11R-4220K-S0024',
        ('r', 12.5, 13.4),
    )
    # what a hand touches: 330 Ohm in series and a capacitor to ground behind every contact. 10 nF let the fastest turn pass, the push gets 100 nF
    for i, (n_, u, v, d_, c_) in enumerate((('_A', 1.8, 4.9, -1.4, '10n'), ('_B', -1.8, 4.9, -1.4, '10n'), ('_SW', -1.8, -4.4, 1.4, '100n'))):
        j = i + (11 if a == 'LIGHT' else 21)
        small(k, f'R{j}', '330', 'B', x + u, y + v, *((a + n_, a + n_ + '0') if u > 0 else (a + n_ + '0', a + n_)))
        small(k, f'C{j}', c_, 'B', x + u, y + v + d_, *(('GND', a + n_)[:: 1 if u < 0 else -1]), 0, 'C_0603')
# one ribbon for the display and both knobs. Ground on both sides of the clock, and U1 makes its edges and those of the data clean again right before the display
DK = [('3V3', '+3V3'), ('GND', 'GND'), ('CLK', 'TFT_CLK'), ('GND', 'GND'), ('DIN', 'TFT_DIN'), ('DC', 'TFT_DC'), ('CS', 'TFT_CS'), ('RST', 'TFT_RST'), ('BL', 'TFT_BL')]
DK += [(q, q) for q in ('LIGHT_A', 'LIGHT_B', 'LIGHT_SW', 'MENU_A', 'MENU_B', 'MENU_SW')] + [('GND', 'GND')]
idc(k, 'J1', 'TO MAIN', 'B', 62.6, -11.5, DK, 'Amphenol T821116A1S100CEU')  # low, so that its ribbon passes in front of the screw post of the housing
row(k, 'J2', 'DISPLAY', 'JST_S8B_PH', 'B', [(48.6, -7 + 2 * q) for q in range(8)], [('VCC', '+3V3'), ('GND', 'GND'), ('CLK', 'LCD_CLK'), ('DIN', 'LCD_DIN'), ('DC', 'TFT_DC'), ('CS', 'TFT_CS'), ('RST', 'TFT_RST'), ('BL', 'TFT_BL')], 'JST S8B-PH-K-S')
k.part('U1', '74LVC2G17', 'SOT23-6', 'B', 52.4, 4.4, [(p, nm, t, 52.4 + x, 4.4 + y, ('s', 1.1, 0.6)) for p, nm, t, x, y in (('1', '1A', 'TFT_CLK', 1.3, 0.95), ('2', 'GND', 'GND', 1.3, 0), ('3', '2A', 'TFT_DIN', 1.3, -0.95), ('4', '2Y', 'LCD_DIN_R', -1.3, -0.95), ('5', 'VCC', '+3V3', -1.3, 0), ('6', '1Y', 'LCD_CLK_R', -1.3, 0.95))], 'Texas Instruments SN74LVC2G17DBVR')
small(k, 'R1', '47', 'B', 52.4, 1.6, 'LCD_CLK', 'LCD_CLK_R')
small(k, 'R2', '47', 'B', 52.4, -0.4, 'LCD_DIN', 'LCD_DIN_R')
small(k, 'C1', '100n', 'B', 52.4, 7.2, '+3V3', 'GND', 0, 'C_0603')
two(k, 'C2', '10u', 'B', 52.4, -3.2, '+3V3', 'GND', 0, 'C_0805')
led(k, 1, 'B', 58.2, 25.6, 4.0, 0, '3V3', '+3V3', 'GND', '1k5')
# the clock of the display goes the short way, on the side of the parts over whole ground: the router led it once round the board
wire(k, 'TFT_CLK', 'B', 0.3, 'J1.3', ('x', 58.7), ('y', 3.6), ('d', -1.75, 1.75), 'U1.1')
k.shy = [(57.9, -19.5, 59.5, 4.5), (53.0, 3.8, 59.0, 6.2)]
k.solid.add(('U1', '2'))
k.tidy, k.viac = 0.3, 60
k.cuts = [('F', 51.9, y) for y in (11.4, 12.0, 12.6)]
k.holes = [(62.55, y, 2.4) for y in (7, 19)]
# ------------------------------------------------------------------ what a lever module needs for its three buttons and its number
H = lambda a, d=1: (
    [(f'IN{i + 1}', f'IN{a + d * i}') for i in range(3)] + [(f'LED{i + 1}', f'OUT{a + d * i}') for i in range(3)] + [('GND', 'GND'), ('12V', '+12V')]
)
xs = (7, 5, 3, 1, -1, -3, -5, -7)


# ------------------------------------------------------------------ lid
l = Board('lid', -38.5, -12.9, 38.5, 8.0, 'Lever module, three buttons on the slope')
l.cut = 5
l.keep = [(-38.5, 2.8, -34.2, 8.0), (34.2, 2.8, 38.5, 8.0)]  # corners cut: a screw of the end cheek ends there
for i, (v, x) in enumerate([('TYL', -27), ('0', 0), ('PRZOD', 27)]):
    button(l, f'SW{i + 1}', v, x, 1.5, f'IN{i + 1}', f'OUT{i + 1}')
row(l, 'J1', 'TO LEVER', 'JST_S8B_PH', 'B', [(x, -7.85) for x in xs], H(3, -1), 'JST S8B-PH-K-S')  # stands 1.2 mm over the edge: room for the iron at SW2
l.holes = [(-13.5, -9.8, 2.4), (13.5, -9.8, 2.4)]  # two M2 screws into the posts of the slope plate
l.tidy, l.viac, l.back = 0, 50, -9  # the front is ground: a step there costs ten times as much
l.wp = 1.0
wire(l, '+12V', 'B', 1.0, 'SW1.3', 'SW2.3', 'SW3.3')
# ------------------------------------------------------------------ main: supply, Pico and all plugs on one board behind the rear wall. u = x of the module, v = y of the desk
# USB-C in: 20 V by Power Delivery, 5 V before the contract. All parts at VBUS stand 20 V. The lamps work only with the 20 V contract: U3 starts above 17 V and reports it as V20_OK,
# and the Pico switches the lamps on after it has read the contract over I2C and the voltage at VBUS_SENSE. Values: power_calc.py
w = Board('main', -45, 22, 45, 107.5, 'Control module, main board with supply and Pico')
w.mask = 0  # the legs of the USB-C sockets stand 0.2 mm apart, and that is the least web of mask JLCPCB makes on 2 oz copper
w.via, w.drill = 0.82, 0.3  # small, because the heat of U2 to U4 goes through vias in their soldered pads
w.ws, w.wp, w.clr = 0.2, 0.7, 0.2  # the legs of the USB-C sockets and of U1 stand 0.5 mm apart. 0.7 mm of 2 oz copper carry 3 A at 10 degrees more, the whole desk takes 2.2 A
w.tidy, w.viac, w.back = 0, 100, 3  # tracks on the front, the back is ground: a short bridge only where two must cross

SL = lambda sw, sh, pw, ph: ('t', sw, ph, (sw, sh, pw, ph))

def usbc(ref, val, xc, nets):  # xc ends in 0.05, so that the legs meet the 0.1 mm grid of the router. GCT USB4105, the maker's land pattern, mouth at the rear edge. Rings of 0.3 mm instead of 0.2 for 2 oz copper; the wide pads end 0.32 mm before the holes of the two pegs
    yc = 103.825
    P = [('A1', 'GND', -3.2), ('A4', 'VBUS', -2.4), ('B8', 'SBU2', -1.75), ('A5', 'CC1', -1.25), ('B7', 'D-', -0.75), ('A6', 'D+', -0.25)]
    P += [('A7', 'D-', 0.25), ('B6', 'D+', 0.75), ('A8', 'SBU1', 1.25), ('B5', 'CC2', 1.75), ('B4', 'VBUS', 2.4), ('B1', 'GND', 3.2)]
    pads = [(a, k, nets.get(k), xc - x, yc - (3.755 if abs(x) > 2 else 3.68), ('s', 0.6, 1.0) if abs(x) > 2 else ('s', 0.3, 1.15)) for a, k, x in P]
    pads += [
        (f'S{i + 1}', 'SHELL', 'GND', xc + sx * 4.32, yc + y, SL(0.6, h, 1.2, h + 0.6))
        for i, (sx, y, h) in enumerate([(1, -3.105, 1.7), (-1, -3.105, 1.7), (1, 1.075, 1.4), (-1, 1.075, 1.4)])
    ]
    w.part(ref, val, 'GCT_USB4105', 'F', xc, yc, pads, 'GCT USB4105-GF-A-060', ('r', 8.94, 7.35))
    w.pegs += [(xc + s * 2.89, yc - 2.605, 0.65) for s in (-1, 1)]


def heat(x, y, nx, ny, px, py, b=w):  # vias for the heat in the soldered pad of a chip
    b.heat += [(round(x + (i - (nx - 1) / 2) * px, 3), round(y + (j - (ny - 1) / 2) * py, 3)) for i in range(nx) for j in range(ny)]
    b.vias += [('GND', *v) for v in b.heat[-nx * ny :]]


def buck(ref, x, y, nets):  # TPSM33615 with coil and bootstrap capacitor inside, seen from above. Pads as in the footprint of JLCPCB, 10, 1 and 8 made 0.03 to 0.05 mm narrower for the gaps of 2 oz copper
    P = [('PGOOD', -1.5, 1.95, 1.3, 0.42), ('EN', -1.5, 1.15, 1.3, 0.3), ('VIN', -1.5, 0.65, 1.3, 0.3), ('VOUT', -1.21, -1.0, 1.6, 2.1), ('SW', 1.26, -1.0, 1.6, 2.1), ('SW', 1.5, 0.65, 1.3, 0.3),
         ('BOOT', 1.5, 1.15, 1.3, 0.3), ('VCC', 1.5, 1.95, 1.3, 0.42), ('FB', 0.5, 2.125, 0.3, 0.95), ('GND', 0, 1.75, 0.3, 1.7), ('RT', -0.5, 2.125, 0.3, 0.95)]
    w.part(ref, 'TPSM33615', 'TPSM33615', 'F', x, y, [(str(i + 1), k, t, round(x + a, 3), round(y + b, 3), ('s', c, d)) for i, ((k, a, b, c, d), t) in enumerate(zip(P, nets))], 'Texas Instruments TPSM33615RDNR', ('r', 3.5, 4.5))
    w.solid.add((ref, '10'))
    w.tied.add(f'{ref}.10')


def pair(ref, val, fp, x, y, a, c, d, pad, mpn, size, names=('1', '2'), up=False):
    w.part(
        ref,
        val,
        fp,
        'F',
        x,
        y,
        [
            ('1', names[0], a, *((x, y - d) if up else (x - d, y)), ('s', *(pad[::-1] if up else pad))),
            ('2', names[1], c, *((x, y + d) if up else (x + d, y)), ('s', *(pad[::-1] if up else pad))),
        ],
        mpn,
        ('r', *(size[::-1] if up else size)),
    )


def c1210(ref, val, x, y, a, c, mpn, up=True):  # a: lower or left pad, c: upper or right pad
    pair(ref, val, 'C_1210', x, y, a, c, 1.5, (1.25, 2.7), mpn, (3.2, 2.5), up=up)


sot = lambda ref, val, x, y, p, mpn: w.part(
    ref,
    val,
    'SOT23',
    'F',
    x,
    y,
    [('1', *p[0], x - 0.95, y - 1.05, ('s', 0.9, 1.1)), ('2', *p[1], x + 0.95, y - 1.05, ('s', 0.9, 1.1)), ('3', *p[2], x, y + 1.05, ('s', 0.9, 1.1))],
    mpn,
)
# ---- charger: socket, fuse, surge protection, controller, main switch
usbc('J1', 'POWER', -2.35, {'GND': 'GND', 'VBUS': 'VBUS_IN', 'CC1': 'CC1', 'CC2': 'CC2'})
pair('F1', '3A 24V', 'PTC_2920', -14.9, 97.5, 'VBUS', 'VBUS_IN', 3.7, (2.3, 5.6), 'Bel Fuse 0ZCF0300BF2C', (8.0, 5.4))
pair('D3', 'SMBJ20A', 'SMB', -14.9, 103.1, 'GND', 'VBUS_IN', 2.15, (2.5, 2.3), 'Littelfuse SMBJ20A', (4.5, 3.6), ('A', 'K'))
sot('D4', 'ESDA25L', -6.2, 93.0, [('K1', 'CC2'), ('K2', 'CC1'), ('A', 'GND')], 'STMicroelectronics ESDA25L')
w.away = {n: [(-35, 37.5, -10.0, 107.5), (-35, 37.5, 35, 86.9)] for n in ('CC1', 'CC2')}  # short and away from the switching parts
# Power Delivery: no resistors of our own on CC, CC1DB and CC2DB on CC1 and CC2 (they announce the desk before it has power). VSYS keeps the I2C bus free when only the Pico has power.
# R1, C20 and R2 filter the voltage U1 watches (data sheet DS12499 rev 8, figure 10): below its limit U1 drops the charger at once, a short dip must not do that
PD = [
    'CC1DB CC1',
    'CC1 CC1',
    'NC -',
    'CC2 CC2',
    'CC2DB CC2',
    'RESET GND',
    'SCL SCL0',
    'SDA SDA0',
    'DISCH -',
    'GND GND',
    'ATTACH -',
    'ADDR0 GND',
    'ADDR1 GND',
    'POWER_OK3 -',
    'GPIO -',
    'VBUS_EN_SNK PWR_EN',
    'A_B_SIDE -',
    'VBUS_VS_DISCH VBUS_VS',
    'ALERT -',
    'POWER_OK2 -',
    'VREG_1V2 V1V2',
    'VSYS +3V3',
    'VREG_2V7 V2V7',
    'VDD VBUS',
]


def ring(x, y, k):
    s_, i = divmod(k, 6)
    o = 1.25 - 0.5 * i
    return [(x - 1.95, y + o, 0.8, 0.25), (x - o, y - 1.95, 0.25, 0.8), (x + 1.95, y - o, 0.8, 0.25), (x + o, y + 1.95, 0.25, 0.8)][s_]


w.part(
    'U1',
    'STUSB4500',
    'QFN24_4x4',
    'F',
    2.05,
    88.05,
    [
        (str(k + 1), a.split()[0], None if a.split()[1] == '-' else a.split()[1], *ring(2.05, 88.05, k)[:2], ('s', *ring(2.05, 88.05, k)[2:]))
        for k, a in enumerate(PD)
    ]
    + [('25', 'EP', 'GND', 2.05, 88.05, ('s', 2.6, 2.6))],  # no holes in this pad either
    'STMicroelectronics STUSB4500QTR',
    ('r', 4, 4),
)
# main switch, driven by U1 as in its data sheet: closed only while a charger is attached. C18 and C19 let it open slowly, so that the capacitors behind it do not pull a port down
w.part(
    'Q2',
    'SI4435DDY',
    'SOIC8',
    'F',
    -24.5,
    97.5,
    [
        (str(k + 1), n, t, -24.5 + (2.7 if k < 4 else -2.7), 97.5 + (-1.905 + 1.27 * k if k < 4 else 1.905 - 1.27 * (k - 4)), ('s', 2.0, 0.6))
        for k, (n, t) in enumerate([('S', 'VBUS')] * 3 + [('G', 'PWR_G')] + [('D', 'VMAIN')] * 4)
    ],
    'Vishay SI4435DDY-T1-GE3',
    ('r', 3.9, 5.0),
)
# ---- 12 V for the lamps and 5 V for the Pico, the display and the card: the same module twice, values of the data sheet SNVSCB1, tables 7-1 and 7-6. RT at ground: 2.2 MHz for 12 V, RT at VCC: 1 MHz for 5 V
# R7 and R8 let the 12 V start only above 17.2 V (16.1 to 18.4 V): with less than a 20 V contract the lamps stay off without any software. Once running they stop at about 12 V, the program switches the lamps off before
CELLS = (-20.4, 73, 'BOOST12'), (24, 73, '+5V_PICO')
buck('U3', *CELLS[0][:2], ('V20_OK', 'EN12', 'VMAIN', 'BOOST12', 'SW12', 'SW12', None, 'VCC12', 'FB12', 'GND', 'GND'))
buck('U2', *CELLS[1][:2], (None, 'VMAIN', 'VMAIN', '+5V_PICO', 'SW5', 'SW5', None, 'VCC5', 'FB5', 'GND', 'VCC5'))
for (x, y, out), vin, cs in zip(CELLS, ('C4', 'C3'), (('C7', 'C8'), ('C10', 'C11'))):
    c1210(vin, '10u 50V', x - 8.3, y + 0.65, 'GND', 'VMAIN', 'Murata GRM32ER71H106KA12L', up=False)
    for c, a in zip(cs, (-1.25, -4.95)):
        c1210(c, '22u 25V', x + a, y - 5.4, 'GND', out, 'Murata GRM32ER71E226KE15L')
# when the charger is pulled out, the 20 V fall before the 12 V: D6 empties C7 and C8 into them, because the output of the module must not stand above its input (chapter 8.3)
pair('D6', 'SS34', 'SMB', -24.5, 84.6, 'VMAIN', 'BOOST12', 2.15, (2.1, 2.3), 'hongjiacheng SS34B', (4.5, 3.6), ('K', 'A'))
# current limit of the lamp rail, set by R14 and R16 to 0.81 A (0.68 to 0.94 A): 24 lamps need 0.48 A, the plugs and ribbons behind it stand 1 A. R15 lets U4 try again about every second. The Pico switches the lamps with LAMP_EN, R36 keeps its pin safe when the 12 V are there before the 3.3 V
HS = ['IN LAMP_IN', 'DIAG_EN BOOST12', 'FAULT LAMP_FAULT', 'CL CL12', 'DELAY RETRY12', 'GND GND', 'OUT +12V', 'VS BOOST12']
w.part(
    'U4',
    'TPS1H200A',
    'HVSSOP8',
    'F',
    -5.6,
    69.0,
    [
        (
            str(k + 1),
            a.split()[0],
            None if a.split()[1] == '-' else a.split()[1],
            -5.6 + (-2.2 if k < 4 else 2.2),
            69.0 + (0.975 - 0.65 * k if k < 4 else -0.975 + 0.65 * (k - 4)),
            ('s', 1.4, 0.4),
        )
        for k, a in enumerate(HS)
    ]
    + [('9', 'EP', 'GND', -5.6, 69.0, ('s', 1.6, 1.9))],
    'Texas Instruments TPS1H200AQDGNRQ1',
    ('r', 3, 3),
)
heat(-5.6, 69.0, 2, 3, 0.85, 0.7)
heat(2.05, 88.05, 2, 2, 1.2, 1.2)
# U8 at 0x38 reports the 20 V, a computer at J4 and a short of the lamps, and P0 selects the card. Its other pins are inputs and lie at ground
IO = ['A0 GND', 'A1 GND', 'A2 GND', 'P0 SD_CS', 'P1 V20_OK', 'P2 GND', 'P3 LAMP_FAULT', 'GND GND', 'P4 USB_OK', 'P5 GND', 'P6 GND', 'P7 GND', 'INT -', 'SCL SCL0', 'SDA SDA0', 'VCC +3V3']
w.part(
    'U8',
    'TCA9534A',
    'TSSOP16',
    'F',
    2.05,
    78.0,
    [
        (str(k + 1), a.split()[0], None if a.split()[1] == '-' else a.split()[1], 2.05 + (-2.8625 if k < 8 else 2.8625), 78.0 + (2.275 - 0.65 * k if k < 8 else -2.275 + 0.65 * (k - 8)), ('s', 1.475, 0.4))
        for k, a in enumerate(IO)
    ],
    'Texas Instruments TCA9534APWR',
    ('r', 4.4, 5.0),
)
# ---- computer: only data. Its 5 V feed nothing, U8 reads them so that the Pico drives the data lines only while a computer is there
usbc('J4', 'DATA', 30.25, {'GND': 'GND', 'VBUS': 'USB_5V', 'CC1': 'USB_CC1', 'CC2': 'USB_CC2', 'D+': 'D+', 'D-': 'D-'})
# ---- microSD card, at the rear between the two USB sockets: the card goes in from outside. It shares SPI1 with the display. Its select line is slow, so U8 gives it
TF = [('1', 'DAT2', 'SD_D2', 2.775, 7.725), ('2', 'CS', 'SD_CS', 1.675, 7.725), ('3', 'DI', 'SD_DI', 0.575, 7.725), ('4', 'VDD', '+3V3_SD', -0.525, 7.725), ('5', 'CLK', 'SD_CLK', -1.625, 7.725), ('6', 'VSS', 'GND', -2.725, 7.725), ('7', 'DO', 'SD_DO', -3.825, 7.725), ('8', 'DAT1', 'SD_D1', -4.925, 7.725), ('9', 'DET_B', None, -5.875, 7.725)]
TF = [(p, nm, t, -x, -y, ('s', 0.7, 1.2)) for p, nm, t, x, y in TF] + [('10', 'DET_A', None, 6.825, 2.775, ('s', 1.0, 0.8))]
TF += [(f'S{i + 1}', 'SHELL', 'GND', -x, y, ('s', a, c)) for i, (x, y, a, c) in enumerate(((-6.825, -3.425, 1.0, 1.2), (-6.825, 6.925, 1.0, 2.8), (4.325, -7.725, 1.0, 1.2), (6.675, 7.375, 1.3, 1.9)))]
TX, TY = 13.7, 98.7  # its front stands 0.5 mm behind the edge of the board, for the two solder pads there
w.part('J8', 'CARD', 'MICROSD_DM3AT', 'F', TX, TY, [(p, nm, t, round(TX + x, 3), round(TY + y, 3), k) for p, nm, t, x, y, k in TF], 'Hirose DM3AT-SF-PEJM5', ('r', 13.85, 15.95))
# its channels in the order of the socket, so that no line crosses another
w.part('U10', 'SRV05-4', 'SOT23-6', 'F', 15.6, 86.6, [(p, nm, t, 15.6 + x, 86.6 + y, ('s', 0.6, 1.0)) for p, nm, t, x, y in (('1', 'IO1', 'SD_DO', 0.95, 1.25), ('2', 'GND', 'GND', 0, 1.25), ('3', 'IO2', 'SD_CLK', -0.95, 1.25), ('4', 'IO3', 'SD_DI', -0.95, -1.25), ('5', 'VBUS', '+3V3_SD', 0, -1.25), ('6', 'IO4', 'SD_CS', 0.95, -1.25))], 'ProTek SRV05-4-P-T7')
# no copper under the springs and the sliding parts of the socket (drawing of Hirose, page 3: no conductive traces), only on its own side
w.keep += [(TX + a, TY + b, TX + c, TY + d, 'F') for a, b, c, d in ((-3.275, -2.725, 5.425, -1.125), (6.475, -7.275, 7.225, -4.025), (6.475, -2.825, 7.225, 0.775), (5.425, -1.425, 6.125, 6.175), (-5.475, 6.975, -2.925, 8.325))]
two(w, 'C32', '10u', 'F', 19.0, 86.6, '+3V3_SD', 'GND', 90, 'C_0805')
two(w, 'C33', '100n', 'F', 12.2, 86.6, '+3V3_SD', 'GND', 90, 'C_0805')
# no line of a card may float, and without the Pico it is not selected
def array(ref, x, y, nets, rail):  # four of 10 kOhm: legs 1 to 4 below, from left to right, all at the rail, 8 to 5 above them
    P = [(rail, a, -0.85) for a in (-1.2, -0.4, 0.4, 1.2)] + [(n_, a, 0.85) for n_, a in zip(nets[::-1], (1.2, 0.4, -0.4, -1.2))]
    w.part(ref, '4x 10k', 'R_ARRAY_0603X4', 'F', x, y, [(str(k + 1), str(k + 1), n_, round(x + a, 3), round(y + b, 3), ('s', 0.5, 0.9)) for k, (n_, a, b) in enumerate(P)], 'UNI-ROYAL 4D03WGJ0103T5E')


array('RN1', 8.1, 79.4, ('SD_CS', 'SD_D2', 'SD_D1', 'SD_DO'), '+3V3_SD')
# in series at the pins of the Pico: the branch to the card must not ring on the lines of the display
for r_, a_, c_, x in (('R47', 'PICO_CLK', 'SD_CLK', -6.85), ('R48', 'PICO_DIN', 'SD_DI', -4.31)):
    two(w, r_, '150', 'F', x, 42.4, a_, c_, 90)
# a card takes up to 0.1 A or more while it writes: its 3.3 V do not come out of the Pico, which feeds the display already
spun(w, 'U9', 'AMS1117-3.3', 'SOT223', 'F', 2.05, 66.0, 90, [('1', 'GND', 'GND', -3.15, 2.3, ('s', 2.0, 1.1)), ('2', 'OUT', '+3V3_SD', -3.15, 0, ('s', 2.0, 1.1)), ('3', 'IN', '+5V_PICO', -3.15, -2.3, ('s', 2.0, 1.1)), ('4', 'TAB', '+3V3_SD', 3.15, 0, ('s', 2.0, 3.3))], 'AMS AMS1117-3.3', ('r', 3.5, 6.5))
two(w, 'C34', '10u', 'F', 8.1, 62.8, '+5V_PICO', 'GND', 0, 'C_0805')
spun(w, 'C35', '22u 10V', 'TANT_A', 'F', 2.05, 72.2, 0, [('1', '+', '+3V3_SD', -1.3, 0, ('s', 1.4, 1.8)), ('2', '-', 'GND', 1.3, 0, ('s', 1.4, 1.8))], 'Kyocera AVX TAJA226K010RNJ', ('r', 3.2, 1.6))
w.part(
    'U5',
    'SRV05-4',
    'SOT23-6',
    'F',
    30.75,
    94.6,
    [
        (p, nm, t, 30.75 + x, 94.6 + y, ('s', 0.6, 1.0))
        for p, nm, t, x, y in (
            ('1', 'IO1', 'D-', 0.95, 1.25),
            ('2', 'GND', 'GND', 0, 1.25),
            ('3', 'IO2', 'D+', -0.95, 1.25),
            ('4', 'IO3', 'D+', -0.95, -1.25),
            ('5', 'VBUS', 'USB_CLAMP', 0, -1.25),  # its clamp on a capacitor of its own, not on the 5 V of the computer
            ('6', 'IO4', 'D-', 0.95, -1.25),
        )
    ],
    'ProTek SRV05-4-P-T7',
)
for a in [
    ('R1', '470', 'VBUS', 'VS_RC', 8.1, 87.5),
    ('R2', '1k', 'VBUS_VS', 'VS_RC', 8.1, 85.0),
    ('R3', '68k 1%', 'VBUS_SENSE', 'VBUS', 8.1, 72.2),
    ('R4', '10k 1%', 'VBUS_SENSE', 'GND', 8.1, 69.0),
    ('R5', '100k', 'PWR_G', 'VBUS', -24.5, 101.7),
    ('R6', '22k', 'PWR_EN', 'PWR_G', -28.7, 101.7),
    ('R8', '10k 1%', 'GND', 'EN12', -24.5, 78.0),
    ('R9', '100k 1%', 'BOOST12', 'FB12', -20.4, 81.0),
    ('R10', '9k1 1%', 'GND', 'FB12', -20.4, 78.0),
    ('R20', '10k 1%', '+3V3', 'LAMP_FAULT', -8.2, 81.0),
    ('R12', '30k 1%', '+5V_PICO', 'FB5', 24.0, 81.0),
    ('R13', '7k5 1%', 'GND', 'FB5', 24.0, 78.0),
    ('R14', '3k3', 'GND', 'CL12', -8.2, 65.8),
    ('R16', '10k 1%', 'GND', 'CL12', -8.2, 62.8),
    ('R17', '10k 1%', 'VCC12', 'V20_OK', -15.7, 78.0),
    ('R35', '100k', 'GND', 'V20_OK', -15.7, 81.0),
    ('R36', '4k7', 'LAMP_EN', 'LAMP_IN', -8.2, 75.0),
    ('R18', '4k7', 'LAMP_EN', 'GND', -8.2, 78.0),
    ('R31', '5k1 1%', 'USB_CC1', 'GND', 29.7, 87.1),
    ('R32', '5k1 1%', 'USB_CC2', 'GND', 29.7, 89.6),
    ('R33', '10k 1%', 'USB_OK', 'USB_5V', 29.7, 82.1),
    ('R34', '22k', 'USB_OK', 'GND', 29.7, 79.6),
]:
    two(w, a[0], a[1], 'F', a[4], a[5], a[2], a[3])
for a in [
    ('C1', '1u 50V', 'V2V7', 'GND', -0.7, 93.0, 90),
    ('C2', '1u 50V', 'V1V2', 'GND', 4.1, 93.0, 90),
    ('C14', '100n', '+3V3', 'GND', 1.7, 93.0, 90),
    ('C15', '1u 50V', 'VBUS', 'GND', -3.1, 93.0, 90),
    ('C20', '1u 50V', 'GND', 'VS_RC', 8.1, 82.5, 0),
    ('C18', '100n', 'PWR_G', 'VBUS', -24.5, 104.2, 0),
    ('C19', '10n', 'VMAIN', 'PWR_G', -28.7, 104.2, 0),
    ('C16', '100n', 'VBUS_SENSE', 'GND', 8.1, 65.8, 0),
    ('C5', '220n', 'VMAIN', 'GND', -24.5, 74.0, 90),
    ('C24', '220n', 'VMAIN', 'GND', 19.9, 74.0, 90),
    ('C6', '1u 50V', 'VCC12', 'GND', -15.7, 75.0, 0),
    ('C21', '1u 50V', 'VCC5', 'GND', 28.7, 75.0, 0),
    ('C17', '100n', 'BOOST12', 'GND', -2.6, 72.2, 0),
    ('C28', '2u2 50V', 'GND', 'USB_5V', 29.7, 84.6, 0),
    ('C31', '100n', 'USB_CLAMP', 'GND', 33.7, 94.6, 90),
    ('C36', '10n', 'GND', 'EN12', -28.7, 78.0, 0),
    ('C30', '100n', '+3V3', 'GND', 2.05, 82.5, 180),
]:
    two(w, a[0], a[1], 'F', a[4], a[5], a[2], a[3], a[6], 'C_0805')
small(w, 'R7', '130k 1%', 'F', -24.5, 81.0, 'VMAIN', 'EN12')
two(w, 'R15', '100k', 'F', -3.8, 65.8, 'BOOST12', 'RETRY12')
# ---- Pico: along the board, its own USB end towards J3 for the shortest lead, the antenna at the free end
G = {
    1: 'GP0',
    2: 'GP1',
    4: 'GP2',
    5: 'GP3',
    6: 'GP4',
    7: 'GP5',
    9: 'GP6',
    10: 'GP7',
    11: 'GP8',
    12: 'GP9',
    14: 'GP10',
    15: 'GP11',
    16: 'GP12',
    17: 'GP13',
    19: 'GP14',
    20: 'GP15',
    21: 'GP16',
    22: 'GP17',
    24: 'GP18',
    25: 'GP19',
    26: 'GP20',
    27: 'GP21',
    29: 'GP22',
    30: 'RUN',
    31: 'GP26',
    32: 'GP27',
    33: 'AGND',
    34: 'GP28',
    35: 'VREF',
    36: '3V3',
    37: '3V3_EN',
    39: 'VSYS',
    40: 'VBUS',
}
# VBUS stays open and the desk feeds VSYS through D1: a computer plugged into the Pico itself cannot feed the desk
# The pins follow the order of the plugs, so that the tracks do not cross: what goes to the display and the knobs passes under the Pico side by side, what goes to the modules leaves at the other side.
# GP16 and GP17 are UART0, GP4 and GP5 UART1, GP20 and GP21 I2C0, GP26 and GP27 clock and data of SPI1, GP7 and GP10 PWM, GP28 an analogue input. The card shares SPI1 with the display, GP12 is its only line of data to the Pico that is free
N = {
    'GP0': 'MENU_SW', 'GP1': 'MENU_B', 'GP2': 'MENU_A', 'GP3': 'DE1', 'GP4': 'TX1', 'GP5': 'RX1', 'GP6': 'LIGHT_SW', 'GP7': 'LAMP_EN',
    'GP8': 'LIGHT_B', 'GP9': 'LIGHT_A', 'GP10': 'TFT_BL', 'GP11': 'TFT_RST', 'GP12': 'SD_DO', 'GP13': 'TFT_DC', 'GP14': 'RUN1', 'GP15': 'RUN2',
    'GP16': 'TX0', 'GP17': 'RX0', 'GP18': 'DE0', 'GP19': 'TFT_CS', 'GP20': 'SDA0', 'GP21': 'SCL0', 'GP22': 'PANEL_INT',
    'GP26': 'PICO_CLK', 'GP27': 'PICO_DIN', 'GP28': 'VBUS_SENSE', 'AGND': 'GND', '3V3': '+3V3', 'VSYS': 'VSYS',
}
PX, PY = -8, 47.4
pp = []
for i in range(1, 41):
    u, v = (24.13 - 2.54 * (i - 1), 8.89) if i <= 20 else (-24.13 + 2.54 * (i - 21), -8.89)
    g = G.get(i, 'GND')
    pp.append((str(i), g, 'GND' if g == 'GND' else N.get(g), round(PX + u, 3), round(PY + v, 3), T(1.0, 1.6)))
w.part('A1', 'Pico 2 / Pico 2 W', 'PICO_SOCKET', 'F', PX, PY, pp, '2 x socket 1x20 2.54', ('r', 51, 21))
w.keep.append((-45, PY - 7, -24.8, PY + 7))  # to the edge of the board, as if the antenna stood there
# USB of the Pico without a cable: two spring contacts press on its test points TP3 (D+) and TP2 (D-), which its maker names for this. They lie 2 mm apart under its USB socket, at the same place on the Pico 2 and the 2 W.
# The feet of the contacts are 2 mm wide, so each stands 0.25 mm off the middle of its 1.5 mm pad, both ways. Their working height, 11 mm, is what the sockets hold the Pico above the board
for r_, n_, dx, dy in (('X1', 'D+', 0.25, 1.25), ('X2', 'D-', -0.25, -1.25)):
    w.part(r_, 'USB ' + n_, 'POGO_11', 'F', PX + 24.3 + dx, PY + dy, [('1', n_, n_, PX + 24.3 + dx, PY + dy, T(0.9, 1.6))], 'Xinyangze YZP0662-20138-01', ('o', 1.0))
w.part('D1', 'SS34', 'SMB', 'F', 25.5, 51.4, [('1', 'K', 'VSYS', 23.35, 51.4, ('s', 2.1, 2.3)), ('2', 'A', '+5V_PICO', 27.65, 51.4, ('s', 2.1, 2.3))], 'hongjiacheng SS34B', ('r', 4.5, 3.6))
# should the upper transistor of U2 ever break and put 20 V on this line, D5 holds it down until the charger switches off
w.part('D5', 'SMBJ5.0A', 'SMB', 'F', 35.0, 51.4, [('1', 'K', '+5V_PICO', 32.85, 51.4, ('s', 2.5, 2.3)), ('2', 'A', 'GND', 37.15, 51.4, ('s', 2.5, 2.3))], 'hongjiacheng SMBJ5.0A', ('r', 4.5, 3.6))
two(w, 'C60', '10u 25V', 'F', 25.5, 47.8, 'VSYS', 'GND', 0, 'C_0805')
two(w, 'C61', '10u', 'F', 25.5, 45.2, '+3V3', 'GND', 0, 'C_0805')
# the four supplies: which one is missing shows at a glance when the housing is open
for i, (n_, net, r_) in enumerate((('20V', 'VMAIN', '10k'), ('12V', 'BOOST12', '10k'), ('5V', '+5V_PICO', '3k3'), ('3V3', '+3V3', '1k5'))):
    led(w, i + 1, 'F', 20.75 + 4.75 * i, 40.2, 0, -2.6, n_, net, 'GND', r_)
# ---- plugs: one ribbon to each side, one cable to the button panel, one ribbon to the display and the knobs. Each has another number of contacts, only the two ribbons are alike and may be swapped
# both ribbon plugs stand behind the Pico, 15 mm from its antenna: plugs, ribbon and 20 V beside it would take range from the radio (Pico 2 W data sheet, 2.2.1)
idc(w, 'J2', 'BUS LEFT', 'F', -39.5, 79.6, BUS('+20V_L', '0', '_L'), T_IDC)
idc(w, 'J7', 'BUS RIGHT', 'F', 39.5, 79.6, BUS('+20V_R', '1', '_R'), T_IDC)
idc(w, 'J6', 'DISPLAY AND KNOBS', 'F', 13.5, 27.6, DK, 'Amphenol T821116A1S100CEU', 'h')
row(w, 'J5', 'BUTTON PANEL', 'JST_B9B_PH', 'F', [(-27 + 2 * i, 25.9) for i in range(9)], PC, 'JST B9B-PH-K-S')
# each side of the desk has its own 20 V fuse, its own RS-485 and its own resistors in the reset lines: a fault on one side leaves the other one and the Pico alone
for q, X, k_, (F_, V_) in (('L', -39.5, 1, ('F2', 'U6')), ('R', 39.5, -1, ('F3', 'U7'))):  # fuse behind the plug, transceiver in front of it, the small parts in one column beside it
    d_, x_ = '0' if q == 'L' else '1', -33.3 * k_
    pair(F_, '1.1A 33V', 'PTC_1812', X, 94.6, 'VMAIN', '+20V_' + q, 2.615, (1.78, 3.15), 'Littelfuse 1812L110/33MR', (4.7, 3.4), up=True)
    spun(w, V_, 'SN65HVD75', 'SOIC8_485', 'F', -35.0 * k_, 61.4, 0 if k_ > 0 else 180, SO8(RS485('RX' + d_, 'DE' + d_, 'TX' + d_, 'RS_A' + d_, 'RS_B' + d_, '+3V3')), T_485, ('r', 3.9, 4.9))
    two(w, 'C4' + d_, '100n', 'F', *((x_, 66.7) if q == 'L' else (35.0, 57.0)), '+3V3', 'GND', 90 if q == 'L' else 0, 'C_0805')  # U7 is turned round, its supply leg lies below
    two(w, 'R5' + d_, '330', 'F', x_, 70.8, 'RUN1', 'RUN1_' + q, 90)
    two(w, 'R6' + d_, '330', 'F', x_, 74.9, 'RUN2', 'RUN2_' + q, 90)
    two(w, 'R4' + d_, '120', 'F', x_, 79.0, 'RS_A' + d_, 'RS_B' + d_, 90)
# pull-ups in one row between the Pico and the plugs, each above the plug it serves
for x, (r_, v_, a_, c_) in zip((-20.65, -16.05, -11.45, -6.85, 2.35, 11.55), [
    ('R21', '1k5', 'SDA0', '+3V3'), ('R22', '1k5', 'SCL0', '+3V3'), ('R37', '150', 'PICO_CLK', 'TFT_CLK'), ('R38', '150', 'PICO_DIN', 'TFT_DIN'), ('R27', '3k3', 'LIGHT_SW', '+3V3'), ('R30', '3k3', 'MENU_SW', '+3V3'),
]):
    two(w, r_, v_, 'F', x, 34.4, a_, c_)
array('RN2', 6.95, 34.4, ('LIGHT_A', 'LIGHT_B', 'MENU_A', 'MENU_B'), '+3V3')
# the reset lines rest at ground: while the Pico does not drive them (in its own reset, during an update, after its watchdog) every motor chip stands in reset. 3.3 kOhm: an input of the RP2350 may leak 120 uA (erratum E9), that needs 8.2 kOhm or less
for r_, n_, x in (('R23', 'RUN1', -21.8), ('R24', 'RUN2', -26.4)):  # beside their pins
    two(w, r_, '3k3', 'F', x, 61.4, n_, 'GND')
w.split = 58.6
w.cuts = [('F', 26.44, 35.9), ('F', -20.95, 74.4)]
w.solid |= {(j, k) for j in ('J2', 'J7') for k in '2468'} | {('A1', '13'), ('J6', '2'), ('J6', '4'),  ('C40', '2'), ('C41', '2'), ('J5', '4'), ('J5', '8'), ('A1', '33'), ('C14', '2')}  # tracks on both sides leave them one spoke
w.quiet = [(x - 10.6, y - 7.5, x + 2.5, y + 3.0) for x, y, _ in CELLS]  # the current of a converter runs back from its output capacitors to its chip
w.power = {'+3V3', '+3V3_SD', 'VSYS', '+20V_L', '+20V_R', '+12V'}
# ground pins next to the pad under their chip go straight to it
w.ties += [(0.1, 86.8, 1.1, 86.8), (2.3, 86.1, 2.3, 87.1), (3.3, 86.1, 3.3, 87.1), (4.0, 86.8, 3.0, 86.8), (-3.4, 68.675, -5.6, 68.675)]
w.tied |= {'U1.6', 'U1.25', 'U4.6', 'U4.9'}
w.solid |= {tuple(k.split('.')) for k in w.tied} | {('U1', k) for k in ('10', '12', '13')}
# the two data lines of the computer lie side by side from the socket through U5 to the spring contacts under the Pico, D+ on the left all the way. D- joins its two legs behind them, D+ before them, so neither goes round the other
for n_, k, z in (('D+', -1, '3 4'), ('D-', 1, '1 6')):
    a, o = z.split()
    wire(w, n_, 'F', 0.2, (30.75 + 0.25 * k, 100.14), ('y', 98.05), ('d', 0.7 * k, -0.7), f'U5.{a}', f'U5.{o}')
wire(w, 'D+', 'F', 0.2, 'J4.A6', ('y', 99.2), ('x', 29.5), 'J4.B6')
wire(w, 'D-', 'F', 0.2, 'J4.B7', ('y', 101.3), ('d', -0.2, 0.2), ('x', 30.2), ('d', -0.2, -0.2), 'J4.A7')
# over C3, down between the card and U2, below the parts of the card and down between R3 and C10
wire(w, 'D+', 'F', 0.3, 'U5.4', ('x', 28.46), ('d', -0.55, 0.55), ('x', 22.0), ('d', -0.7, -0.7), ('y', 83.7), ('d', -0.1, -0.1), ('x', 12.3), ('d', -0.7, -0.7), ('y', 64.0), ('d', 7.0, -7.0), ('y', 49.15), ('d', -0.5, -0.5), 'X1.1')
wire(w, 'D-', 'F', 0.3, 'U5.6', ('y', 91.5), ('d', -0.4, -0.4), ('x', 30.0), ('d', -2.3, 2.3), ('x', 22.21), ('d', -0.4, -0.4), ('y', 83.49), ('d', -0.4, -0.4), ('x', 12.52), ('d', -0.42, -0.42), ('y', 64.23), ('d', 7.0, -7.0), ('y', 46.65), ('d', -0.5, -0.5), 'X2.1')
wire(w, 'USB_CLAMP', 'F', 0.3, 'U5.5', ('y', 92.2))
wire(w, 'USB_CLAMP', 'B', 0.3, (30.75, 92.2), ('x', 33.7))
wire(w, 'USB_CLAMP', 'F', 0.3, (33.7, 92.2), 'C31.1')
wire(w, 'GND', 'F', 0.3, 'U5.2', ('y', 94.6))
w.vias += [('USB_CLAMP', 30.75, 92.2), ('USB_CLAMP', 33.7, 92.2), ('GND', 30.75, 94.6)]
ground(w, 'U5.2')
w.holes = [(x, y, 2.4) for x in (-41.2, 41.2) for y in (25.8, 103.7)] + [(x, 58.3, 2.4) for x in (-42.0, 42.0)]
w.solid |= {('C17', '2'), ('A1', '38'), ('A1', '3'), ('U10', '2'), ('J8', '6'), ('U9', '1'), ('C30', '2'), ('J8', 'S3'), ('J8', 'S1'), ('C2', '2'), ('C5', '2'), ('C24', '2'), ('A1', '28'), ('U3', '11'), ('R18', '2')}
w.solid |= {(j, k) for j in ('J1', 'J4') for k in ('A1', 'B1')} | {('C15', '2'), ('C1', '2'), ('C2', '2'), ('C28', '1')} | {('U8', k) for k in ('1', '2', '3', '6', '8', '10', '11', '12')} | {('C20', '1'), ('R35', '1')}
for n_ in {p[2] for q in w.parts for p in q['pads']} - {None, 'GND'}:  # no tracks under the shells of the two sockets, only the data lines cross right behind their legs
    w.away.setdefault(n_, []).extend((x - 4.4, 102.6 if n_ in ('D+', 'D-') else 100.85, x + 4.4, 107.5) for x in (-2.35, 30.25))
for n_ in ('SDA0', 'SCL0', 'LAMP_EN', 'LAMP_FAULT', 'USB_OK', 'RUN1', 'RUN2', 'TX0', 'RX0', 'DE0', 'TX1', 'RX1', 'DE1', 'RS_A0', 'RS_B0', 'RS_A1', 'RS_B1', 'PANEL_INT', '+3V3'):  # no signal under a converter
    w.away.setdefault(n_, []).extend((x - 3, y - 2.5, x + 3, y + 2.5) for x, y, _ in CELLS)
w.away['VBUS'].append((10.8, 60, 35.0, 107.5))  # never under the two data lines
w.away['VMAIN'].append((-23.5, 95.0, 11.0, 107.5))  # to U2 the short way below F1, not round it along the edge
# wide copper for everything that carries power, on the front only
w.shy = [(27.5, 90.6, 32.2, 94.4), (20.8, 92.7, 28.6, 94.4), (20.8, 82.6, 22.3, 94.0), (11.4, 82.6, 22.0, 84.1), (11.1, 64.0, 12.6, 83.6), (18.2, 46.0, 20.8, 57.4)] + [(11.1 + i, 63.0 - i, 14.1 + i, 65.0 - i) for i in range(8)]  # below D+ and D-
w.zones = [
    ('VBUS_IN', 'F', -12.4, 95.9, -10.2, 103.5),
    ('VBUS_IN', 'F', -12.4, 95.9, -5.0, 98.2),
    ('VBUS', 'F', -22.8, 95.05, -17.6, 98.4),
    ('VMAIN', 'F', -28.2, 92.0, -26.2, 99.7),
    ('BOOST12', 'F', -21.0, 68.4, -10.4, 69.4),
    ('BOOST12', 'F', -11.7, 68.4, -10.4, 72.7),
    ('BOOST12', 'F', -11.7, 71.0, -2.7, 72.7),
    ('BOOST12', 'F', -4.0, 69.8, -2.8, 72.0),
    ('+5V_PICO', 'F', 23.5, 68.4, 26.4, 69.4),
    ('+5V_PICO', 'F', 24.4, 55.9, 26.4, 69.4),
]
# both supply legs of the socket get wide tracks, the right one crosses below the two CC lines
wire(w, 'VBUS_IN', 'F', 0.5, 'J1.B4', ('y', 97.9))
wire(w, 'VBUS_IN', 'F', 0.5, 'J1.A4', ('y', 97.4))
wire(w, 'VBUS_IN', 'B', 0.6, (0.05, 97.4), ('x', -5.05))
w.vias += [('VBUS_IN', 0.05, 97.4), ('VBUS_IN', -5.05, 97.4)]
wire(w, 'BOOST12', 'F', 0.3, 'U4.2', ('x', -10.8))
wire(w, '+12V', 'F', 0.35, 'U4.7', ('x', -1.4))
w.vias.append(('+12V', -1.4, 69.325))
w.vias += [('GND', x, y) for x, y in ((-26.2, 58.3), (24.2, 33.2))]  # the pour on the front would be an island there
bent(w, '+5V_PICO', 'F', 1.0, (25.4, 56.6), ('y', 54.4), ('x', 27.65), 'D1.2')
for (x, y, out), sw in zip(CELLS, ('SW12', 'SW5')):
    w.zones += [
        ('VMAIN', 'F', x - 7.4, y - 0.4, x - 2.6, y + 1.0),
        ('VMAIN', 'F', x - 2.8, y + 0.5, x - 0.9, y + 0.8),
        (out, 'F', x - 6.3, y - 4.4, x - 0.45, y - 1.0),
        (sw, 'F', x + 0.9, y - 0.1, x + 2.0, y + 0.7),
    ]
    wire(w, 'GND', 'F', 0.3, (x, y + 1.75), (x, y + 0.53))
    wire(w, 'VMAIN', 'F', 0.3, (x - 1.5, y + 0.65), ('x', x - 3.0), ('d', -0.4, -0.4), ('x', x - 4.1))
    # heat: the maker has five holes in the strip between the two large pads, rings for 2 oz copper do not fit there. The strip leads the ground to three holes below the module
    wire(w, 'GND', 'F', 0.4, (x, y + 0.53), (x, y - 2.3), (x + 0.45, y - 2.75), (x + 2.5, y - 2.75))
    # the ground of the capacitors goes down where they stand
    w.vias += [('GND', round(x + a, 3), round(y + b, 3)) for a, b in ((0, 0.53), (0.7, -2.75), (1.6, -2.75), (2.5, -2.75), (-11.1, 0.15), (-11.1, 1.15), (-4.1, 3.75), (-1.85, -8.1), (-0.65, -8.1), (-5.55, -8.1), (-4.35, -8.1), (7.0, 2.0))]
# ground where the pour alone does not reach: a spine under U8 for its seven legs, and a hole of its own for pads between crowded tracks
wire(w, 'GND', 'F', 0.4, (2.05, 80.275), ('y', 75.725))
for k in ('1', '2', '3', '6', '8', '10', '11', '12'):
    wire(w, 'GND', 'F', 0.25, f'U8.{k}', ('x', 2.05))
    w.tied.add(f'U8.{k}')
w.vias += [('GND', 2.05, 76.9), ('GND', 2.05, 79.1)]
wire(w, 'GND', 'F', 0.5, 'U9.1', ('y', 66.4), ('x', 1.2))
wire(w, 'GND', 'F', 0.4, 'J8.S3', ('x', 7.1), ('d', -2.4, 2.4), (4.1, 94.0), 'C2.2')  # the wide tracks behind the card cut this corner off
w.vias.append(('GND', 1.2, 66.4))
w.tied.add('U9.1')
wire(w, 'GND', 'F', 0.4, 'C33.2', ('x', 10.2), ('y', 88.8), ('d', -0.7, 0.7), ('y', 90.6))  # one ground for the socket, U10 and both capacitors
wire(w, 'GND', 'F', 0.4, 'U10.2', ('y', 86.6), ('x', 17.2), ('d', 0.4, 0.4), ('y', 87.2), ('d', 0.4, 0.4), 'C32.2')
wire(w, 'GND', 'F', 0.4, (-6.2, 94.0), 'C15.2', 'C1.2', 'C14.2', 'C2.2')  # the capacitors of U1 and D4 on one line of ground
wire(w, 'GND', 'B', 0.4, 'J6.2', 'J6.4', ('y', 34.61), ('d', 3.9, 3.9), 'A1.38')  # the return of the display clock, straight to the Pico
for p, x, y in (('C17.2', -1.6, 73.6), ('C20.1', 5.75, 82.5), ('C32.2', 20.25, 87.6), ('C33.2', 10.95, 87.6), ('J8.6', 16.0, 89.4), ('U10.2', 16.0, 89.4)) + tuple((f'D{i + 11}.1', 18.4 + 4.75 * i, 40.2) for i in range(4)):
    wire(w, 'GND', 'F', 0.4, p, (x, y))
    w.tied.add(p)
    if ('GND', x, y) not in w.vias:
        w.vias.append(('GND', x, y))
# ------------------------------------------------------------------ lever: the only board of a lever module. It drives the motor, reads its encoder and the buttons and lights the lamps
o = Board('lever', -40, -50, 40, 6, 'Lever module, motor drive, encoder and buttons')  # on the rear wall: x and y of the board are x and z of the module
o.ws, o.wp, o.clr, o.via, o.drill, o.pour, o.mask = 0.2, 0.6, 0.15, 0.6, 0.3, 0.2, 0
o.limit, o.ring = 0.15, 0.15  # four layers with 1 oz copper: finer than the two-layer boards, because the legs of U1 stand 0.5 mm apart on all four sides
o.tidy, o.viac, o.back = 0.5, 40, 0
o.inner = {'In1': 'G2L', 'In2': 'G3L'}  # both ground: the heat of U1 spreads in them, and the currents of the motor return right below their tracks
o.power = {'VIN20', 'VM', 'VBUCK', '+3V3', '+12V', 'VDRV', 'VENC', 'X1', 'X2', 'Y1', 'Y2'}
o.holes = [(x, y, 2.4) for x in (-37.0, 37.0) for y in (-46.5, 2.5)]
# ---- TMC9660: gate driver, field-oriented control and position controller in one chip, spoken to over RS-485. Pins of the data sheet rev 4, pages 12 to 20, land pattern 90-100053. Every pin has a job.
# The lamps hang on pins that start as analog inputs without a pull-up (page 20): they stay dark until the program lights them. AIN3 is the only pin that takes a temperature. An analog pin reports a fault above 1.8 V
TM = ['GPIO9 GLOW', 'GPIO10 N1', 'GPIO11 MSDA', 'GPIO12 MSCL', 'GPIO13 ENC_B', 'GPIO14 ENC_N', '1V8 V1V8', 'GND GND', 'VCC_IO +3V3', 'GPIO15 N2', 'GPIO16 N3', 'GPIO17 ENC_A', 'GPIO18 CHOP', 'DNC1 -', 'DNC2 -', 'GNDP GND']
TM += ['SW SW', 'VSA VM', 'WAKE VM', 'FAULTN FAULTN', 'DRV_EN +3V3', 'RSTN RSTN', 'VEXT1 VENC', 'VEXT2 VEXT2', 'VBUCK VBUCK', 'CPI CPI', 'CPO CPO', 'VDRV VDRV', 'BS_Y2 BS_Y2', 'HS_Y2 HS_Y2', 'BM_Y2 Y2', 'LS_Y2 LS_Y2']
TM += ['CSP3 SH_Y2', 'CSN3 GND', 'CSN2 GND', 'CSP2 SH_Y1', 'LS_WY1 LS_Y1', 'BM_WY1 Y1', 'HS_WY1 HS_Y1', 'BS_WY1 BS_Y1', 'BS_VX2 BS_X2', 'HS_VX2 HS_X2', 'BM_VX2 X2', 'LS_VX2 LS_X2', 'CSP1 SH_X2', 'CSN1 GND', 'CSN0 GND', 'CSP0 SH_X1']
TM += ['LS_UX1 LS_X1', 'BM_UX1 X1', 'HS_UX1 HS_X1', 'BS_UX1 BS_X1', 'VS VM', 'A1V8 VA1V8', 'GNDA GND', 'GPIO0 XIN', 'GPIO1 XOUT', 'GPIO2 L1', 'GPIO3 L2', 'GPIO4 L3', 'AIN3 TEMP', 'GPIO6 TX', 'GPIO7 RX', 'GPIO8 DE']
spun(o, 'U1', 'TMC9660', 'QFN64_9x9', 'F', 4.0, -27.0, 90, qfn(TM, 0.5, 4.48, (0.76, 0.27)) + [('65', 'EP', 'GND', 0, 0, ('s', 6.3, 6.3))], 'Analog Devices TMC9660ATB+T', ('r', 9, 9))
# its clock: with the oscillator inside (5 % off) RS-485 stops at 250 kbit/s, with the crystal it runs at 1 Mbit/s, enough for three levers on a side. 16 MHz, 9 pF, below 70 Ohm as page 66 asks
spun(o, 'Y1', '16 MHz', 'XTAL_3225', 'F', -6.0, -28.2, 180, [('1', '1', 'XIN', -1.1, -0.85, ('s', 1.4, 1.15)), ('2', 'G', 'GND', 1.1, -0.85, ('s', 1.4, 1.15)), ('3', '3', 'XOUT', 1.1, 0.85, ('s', 1.4, 1.15)), ('4', 'G', 'GND', -1.1, 0.85, ('s', 1.4, 1.15))], 'YXC X322516MLB4SI', ('r', 3.2, 2.5))
small(o, 'C29', '12p', 'F', -5.3, -25.2, 'XIN', 'GND', 90, 'C_0603')
small(o, 'C33', '12p', 'F', -7.1, -31.0, 'XOUT', 'GND', 270, 'C_0603')
# its memory: the module keeps its own zero, settings and programs, whatever desk it is plugged into. Two address bytes, address 0x50 (page 77)
spun(o, 'U8', 'M24C64', 'SOIC8_485', 'F', -5.6, -35.0, 0, SO8(['E0 GND', 'E1 GND', 'E2 GND', 'VSS GND', 'SDA MSDA', 'SCL MSCL', 'WC GND', 'VCC +3V3']), 'STMicroelectronics M24C64-RMN6TP', ('r', 3.9, 4.9))
small(o, 'C35', '100n', 'F', -0.3, -33.4, '+3V3', 'GND', 0, 'C_0603')
small(o, 'R26', '2k2 1%', 'F', -0.3, -35.0, '+3V3', 'MSDA')
small(o, 'R27', '2k2 1%', 'F', -0.3, -36.6, '+3V3', 'MSCL')
# ---- encoder in the motor (17HS15-1504-ME1K): three pairs of wires, so what the motor current couples into the lead falls out in U3. 5 V from the chip itself, 150 mA, safe against a short: the program switches them on.
# An open input gives a steady level, so a pulled plug is a missing count and never a wrong one
row(o, 'J5', 'ENCODER', 'JST_B8B_XH', 'F', [(-24.25 + 2.5 * i, 0.8) for i in range(8)], [('5V', 'VENC'), ('GND', 'GND'), ('A+', 'EA_P'), ('A-', 'EA_N'), ('B+', 'EB_P'), ('B-', 'EB_N'), ('Z+', 'EZ_P'), ('Z-', 'EZ_N')], 'JST B8B-XH-A', 1.0, 1.7)
small(o, 'C2', '1u', 'F', -23.0, -4.4, 'VENC', 'GND', 0, 'C_0603')
RX3 = ['1B EB_N', '1A EB_P', '1Y ENC_B', 'G +3V3', '2Y ENC_N', '2A EZ_P', '2B EZ_N', 'GND GND', '3B EA_N', '3A EA_P', '3Y ENC_A', '/G GND', '4Y -', '4A +3V3', '4B GND', 'VCC +3V3']
spun(o, 'U3', 'AM26LV32E', 'TSSOP16', 'F', -13.0, -28.0, 0, TSSOP(RX3), 'Texas Instruments AM26LV32EIPWR', ('r', 4.4, 5.0))
small(o, 'C1', '100n', 'F', -10.9, -23.8, '+3V3', 'GND', 0, 'C_0603')
# ---- four half bridges between the chip and the motor plug: bootstrap capacitor at the chip, then the shunt, the transistors, the motor. Each second one is the mirror of its neighbour, as the legs of the chip are. 50 mOhm: up to 2 A at gain 10 (page 52), the motor takes 1.3 A at full force, noise at most 3.6 mA
HALF = [(-7.1 + 7.4 * i, q, 1 - i % 2 * 2) for i, q in enumerate(('X1', 'X2', 'Y1', 'Y2'))]  # middle, output, 1 or -1 for the mirror
for i, (X, q, k) in enumerate(HALF):
    hi, lo = [f'S {q}', f'G HS_{q}', 'D VM'], [f'S SH_{q}', f'G LS_{q}', f'D {q}']
    t2, t1 = (hi, lo) if k > 0 else (lo, hi)  # the transistor at the legs 1, 2, 7, 8 and the one at 3 to 6
    spun(o, f'Q{i + 1}', 'AO4882', 'SOIC8_485', 'F', X, -11.4, 90, SO8([f'{a[0]}{n}{a[1:]}' for n, t in ((2, t2), (1, t1)) for a in t[:2]] + [f'{a[0]}{n}{a[1:]}' for n, t in ((1, t1), (2, t2)) for a in [t[2]] * 2]), 'Alpha Omega AO4882', ('r', 3.9, 4.9))
    small(o, f'R{i + 1}', '50m 1%', 'F', X, -17.1, *('GND', f'SH_{q}')[::k], 0, 'R_1206', 'TA-I RLM12FTCMR050')
# bootstrap capacitors right at the legs of the chip (page 97), the line to the gate leaves between their pads
for ref, x, y, a, c, rot in (('C3', -2.6, -22.6, 'BS_X1', 'X1', 90), ('C4', 2.65, -20.3, 'X2', 'BS_X2', 0), ('C5', 5.35, -20.3, 'BS_Y1', 'Y1', 0), ('C6', 10.6, -22.6, 'BS_Y2', 'Y2', 90)):
    small(o, ref, '1u', 'F', x, y, a, c, rot, 'C_0603')
# erratum EDS-4 (pages 105 and 106): the chip does not hold the upper gate of Y2 down while the lower one switches on, both transistors could conduct. Q8 pulls that gate down with the lower one, D2 keeps it from going below its source
o.part('Q8', 'IRLML0060', 'SOT23', 'F', 19.7, -13.4, [('1', 'G', 'LS_Y2', 18.75, -14.45, ('s', 0.9, 1.1)), ('2', 'S', 'GND', 20.65, -14.45, ('s', 0.9, 1.1)), ('3', 'D', 'HS_Y2', 19.7, -12.35, ('s', 0.9, 1.1))], 'Infineon IRLML0060TRPBF')
spun(o, 'D2', 'B5819W', 'SOD123', 'F', 19.7, -18.0, 90, [('1', 'K', 'HS_Y2', 1.65, 0, ('s', 1.0, 1.2)), ('2', 'A', 'Y2', -1.65, 0, ('s', 1.0, 1.2))], 'JSCJ B5819W SL', ('r', 2.8, 1.8))
cap = lambda ref, x, y, a, c, up=False: spun(o, ref, '10u 50V', 'C_1210', 'F', x, y, 90 if up else 0, [('1', '1', a, -1.5, 0, ('s', 1.25, 2.7)), ('2', '2', c, 1.5, 0, ('s', 1.25, 2.7))], 'Murata GRM32ER71H106KA12L', ('r', 3.2, 2.5))
cap('C7', -3.4, -5.0, 'VM', 'GND')
cap('C8', 11.4, -5.0, 'VM', 'GND')
spun(o, 'D1', 'SMBJ20A', 'SMB', 'F', 4.0, -5.15, 0, [('1', 'K', 'VM', -2.15, 0, ('s', 2.5, 2.3)), ('2', 'A', 'GND', 2.15, 0, ('s', 2.5, 2.3))], 'Littelfuse SMBJ20A', ('r', 4.5, 3.6))
# holds the 20 V while the motor goes from nothing to its full force in one step: with the ceramic capacitors alone they break down and the lever goes limp (simulated)
spun(o, 'C27', '100u 35V', 'CP_63x77', 'F', -15.0, -9.4, 180, [('1', '+', 'VM', -2.7, 0, ('s', 3.5, 1.6)), ('2', '-', 'GND', 2.7, 0, ('s', 3.5, 1.6))], 'KNSCHA RVE100UF35V67RV0072', ('r', 6.6, 6.6))
o.texts.append(('F', '+', -10.9, -5.5))
row(o, 'J4', 'MOTOR', 'JST_B4B_XH', 'F', [(0.25 + 2.5 * i, 0.8) for i in range(4)], [('A+', 'X1'), ('A-', 'X2'), ('B+', 'Y1'), ('B-', 'Y2')], 'JST B4B-XH-A', 1.0, 1.7)
# ---- the chip makes its own supplies out of the 20 V: coil and capacitors as its data sheet asks on pages 13 and 97, the small ones right at their legs
spun(o, 'L1', '33u 1.8A', 'SRN6045', 'F', 15.8, -32.7, 0, [('1', '1', 'SW', -2.35, 0, ('s', 1.8, 5.1)), ('2', '2', 'VBUCK', 2.35, 0, ('s', 1.8, 5.1))], 'Bourns SRN6045TA-330M', ('r', 6, 6))
small(o, 'C14', '1u', 'F', 10.6, -31.3, 'GND', 'VM', 90, 'C_0603')  # SW leaves between its pads
cap('C15', 7.0, -37.4, 'VM', 'GND')
two(o, 'C9', '10u 25V', 'F', 21.4, -32.0, 'VBUCK', 'GND', 0, 'C_0805')
two(o, 'C10', '10u 25V', 'F', 21.4, -34.4, 'VBUCK', 'GND', 0, 'C_0805')
small(o, 'C13', '4u7', 'F', 10.7, -27.75, 'VBUCK', 'GND', 0, 'C_0603')
small(o, 'C11', '220n', 'F', 10.7, -25.95, 'CPO', 'CPI', 0, 'C_0603')
cap('C12', 15.4, -24.4, 'VDRV', 'GND')  # 1210 and 50 V: keeps more than the 4.7 uF at 12 V that the chip asks for, two small ones do not
small(o, 'C20', '4u7', 'F', 10.7, -29.0, 'VENC', 'GND', 0, 'C_0603')
small(o, 'C21', '4u7', 'F', 14.6, -28.4, 'VEXT2', 'GND', 0, 'C_0603')
small(o, 'C16', '1u', 'F', -2.8, -25.35, 'GND', 'VM', 0, 'C_0603')
small(o, 'C17', '10u', 'F', -2.8, -26.6, 'GND', 'VA1V8', 0, 'C_0603')
small(o, 'C18', '10u', 'F', 3.05, -33.3, 'GND', 'V1V8', 90, 'C_0603')
small(o, 'C19', '1u', 'F', 4.45, -33.3, 'GND', '+3V3', 90, 'C_0603')
# 3.3 V of its own for the logic pins, the encoder receiver and the RS-485: from the 5.8 V of the chip
spun(o, 'U5', 'AMS1117-3.3', 'SOT223', 'F', -6.5, -42.0, 90, [('1', 'GND', 'GND', -3.15, 2.3, ('s', 2.0, 1.1)), ('2', 'OUT', '+3V3', -3.15, 0, ('s', 2.0, 1.1)), ('3', 'IN', 'VBUCK', -3.15, -2.3, ('s', 2.0, 1.1)), ('4', 'TAB', '+3V3', 3.15, 0, ('s', 2.0, 3.3))], 'AMS AMS1117-3.3', ('r', 3.5, 6.5))
# the regulator needs the resistance of a tantalum capacitor at its output, a ceramic one alone can make it swing (its data sheet, page 4)
spun(o, 'C22', '22u 10V', 'TANT_A', 'F', -12.4, -38.0, 180, [('1', '+', '+3V3', -1.3, 0, ('s', 1.4, 1.8)), ('2', '-', 'GND', 1.3, 0, ('s', 1.4, 1.8))], 'Kyocera AVX TAJA226K010RNJ', ('r', 3.2, 1.6))
o.texts.append(('F', '+', -9.9, -36.3))
two(o, 'C23', '10u', 'F', -1.1, -42.0, 'VBUCK', 'GND', 90, 'C_0805')
# ---- 20 V from the ribbon: U6 limits what one motor may take to 0.51 A (0.48 at least), whatever a program does, and starts only above 17 V. Full force held takes 0.25 A, the program keeps the motor below 7 W.
# C25 lets C27 fill within 40 ms with 0.1 A. SHDN stays open, the chip holds it high (data sheet 7.5)
FU = ['IN VIN20', 'UVLO UV20', 'OVP GND', 'SHDN -', 'RTN GND', 'GND GND', 'ILIM ILIM', 'dVdT DVDT', 'FLT -', 'OUT VM']
spun(o, 'U6', 'TPS26625', 'VSON10_3x3', 'F', 10.1, -42.0, 180, rows(FU, 0.5, 1.4, (0.6, 0.24)) + [('11', 'EP', 'GND', 0, 0, ('s', 1.65, 2.4))], 'Texas Instruments TPS26625DRCR', ('r', 3, 3))
small(o, 'C24', '100n', 'F', 13.9, -40.2, 'GND', 'VIN20', 0, 'C_0603')
small(o, 'R6', '130k 1%', 'F', 13.9, -42.0, 'UV20', 'VIN20')
small(o, 'R7', '10k 1%', 'F', 11.1, -45.4, 'GND', 'UV20')
small(o, 'R8', '13k 1%', 'F', 7.1, -45.4, 'ILIM', 'GND')
small(o, 'C25', '100n', 'F', 7.1, -41.4, 'DVDT', 'GND', 90, 'C_0603')
# ---- plugs of the ribbon: each right in front of the slot in its side wall (z -37 to -17), so the ribbon goes straight through, without a fold
idc(o, 'J1', 'BUS LEFT', 'F', -33.0, -27.0, BUS('VIN20'), T_IDC)
idc(o, 'J2', 'BUS RIGHT', 'F', 33.0, -27.0, BUS('VIN20'), T_IDC)
spun(o, 'U4', 'SN65HVD75', 'SOIC8_485', 'F', -19.1, -42.0, 0, SO8(RS485('RX', 'DE', 'TX', 'RS_A', 'RS_B', '+3V3')), T_485, ('r', 3.9, 4.9))
two(o, 'C26', '100n', 'F', -19.1, -38.0, 'GND', '+3V3', 0, 'C_0805')
two(o, 'R9', '10k', 'F', -24.9, -38.0, 'DE', 'GND')
# ---- control lamps: 20 V from the ribbon, 3.3 V, a fault of the chip (it pulls FAULTN low, also until it is ready for commands) and every answer it sends
for i, (n_, hi, lo, r_, c_) in enumerate((('20V', 'VIN20', 'GND', '10k', 'green'), ('3V3', '+3V3', 'GND', '1k5', 'green'), ('ERR', '+3V3', 'FAULTN', '1k5', 'red'), ('TX', 'DE', 'GND', '1k5', 'yellow'))):
    led(o, i + 1, 'F', -25.6 + 4.1 * i, -19.4, 0, 2.6, n_, hi, lo, r_, c_)
# ---- which of the two reset lines runs this module: exactly one switch on. Without a line the chip stays in reset, it pulls RSTN down itself
spun(o, 'SW1', 'MODULE NO', 'OMRON_A6T_2', 'F', -22.6, -28.0, 0, [(p, nm, t, u, v, T(0.9, 1.7)) for p, nm, t, u, v in (('1', '1', 'RUN1', -3.81, 1.27), ('2', '2', 'RUN2', -3.81, -1.27), ('3', 'ON2', 'RUN_ON', 3.81, -1.27), ('4', 'ON1', 'RUN_ON', 3.81, 1.27))], 'Omron A6T-2104', ('r', 6.2, 6.02))
small(o, 'R33', '1k 1%', 'F', -14.0, -33.2, 'RUN_ON', 'RSTN')
small(o, 'C28', '10n', 'F', 14.6, -27.0, 'RSTN', 'GND', 0, 'C_0603')  # a spark at the ribbon must not reset the motor
# ---- temperature of the motor, one sensor (10 kOhm, B 3984) on two wires. The chip reads it at AIN3, at most 1.65 V even with the wires shorted, lowers the force and stops the motor. No second guard: the owner wants no more sensors and chips than the job needs
row(o, 'J6', 'MOTOR TEMP', 'JST_B2B_PH', 'F', [(-31.3, 1.4), (-29.3, 1.4)], [('3V3', '+3V3'), ('NTC', 'TNODE')], 'JST B2B-PH-K-S')
small(o, 'R30', '2k2 1%', 'F', -25.6, -6.8, 'TNODE', 'TEMP')
small(o, 'R31', '2k2 1%', 'F', -25.6, -8.4, 'TEMP', 'GND')
small(o, 'C34', '100n', 'F', -3.4, -30.6, 'GND', 'TEMP', 0, 'C_0603')
# ---- a hand that pushes the lever fast makes a generator of the motor. The chip measures the 20 V and burns what comes back in R45, R42 and R43 (brake chopper, manual page 87): 99 Ohm, 5 W for the moment of a push. D1 is the second line behind it, and its legs are the place to measure VM.
# Three of 2 W in series: should Q10 ever break and stay on, each gets 1.5 W at 21 V and 1.9 W at 23.2 V, the highest start of the chopper. GPIO18 must not drive a gate by itself (manual page 15), so U7 does. R41 and R44 keep Q10 off while the chip or the 3.3 V are away
o.part('Q10', 'SI2356DS', 'SOT23', 'F', 29.4, -43.4, [('1', 'G', 'GATE', 28.45, -44.45, ('s', 0.9, 1.1)), ('2', 'S', 'GND', 30.35, -44.45, ('s', 0.9, 1.1)), ('3', 'D', 'BRAKE', 29.4, -42.35, ('s', 0.9, 1.1))], 'Vishay SI2356DS-T1-GE3')
small(o, 'R44', '3k3 1%', 'F', 29.4, -46.6, 'GATE', 'GND')
spun(o, 'U7', '74LVC2G17', 'SOT23-6', 'F', 33.7, -42.6, 180, [('1', '1A', 'CHOP', -1.3, 0.95, ('s', 1.1, 0.6)), ('2', 'GND', 'GND', -1.3, 0, ('s', 1.1, 0.6)), ('3', '2A', 'GND', -1.3, -0.95, ('s', 1.1, 0.6)), ('4', '2Y', None, 1.3, -0.95, ('s', 1.1, 0.6)), ('5', 'VCC', '+3V3', 1.3, 0, ('s', 1.1, 0.6)), ('6', '1Y', 'GATE', 1.3, 0.95, ('s', 1.1, 0.6))], 'Texas Instruments SN74LVC2G17DBVR')
small(o, 'C36', '100n', 'F', 33.7, -39.7, '+3V3', 'GND', 0, 'C_0603')
small(o, 'R41', '3k3 1%', 'F', 29.4, -39.7, 'CHOP', 'GND')
for q, y, a, c, rot in (('R45', -38.3, 'VM', 'BRAKE_1', 0), ('R42', -42.25, 'BRAKE_1', 'BRAKE_2', 180), ('R43', -46.2, 'BRAKE_2', 'BRAKE', 0)):
    spun(o, q, '33 2W', 'R_2512', 'F', 22.9, y, rot, [('1', '1', a, -3.05, 0, ('s', 1.4, 3.4)), ('2', '2', c, 3.05, 0, ('s', 1.4, 3.4))], 'YAGEO RC2512FK-7W33RL', ('r', 6.4, 3.2))
row(o, 'J3', 'BUTTONS', 'JST_B8B_PH', 'F', [(24.0 - x, 1.4) for x in xs], H(1), 'JST B8B-PH-K-S')
for i in range(3):
    x, a = 23.7 + 4.1 * i, f'IN{i + 1}'
    two(o, f'C{i + 30}', '100n', 'F', x, -3.6, a, 'GND', 0, 'C_0805')
    two(o, f'R{i + 20}', '3k3', 'F', x, -6.0, a, '+3V3')
    two(o, f'R{i + 23}', '330', 'F', x, -8.4, a, f'N{i + 1}')
    small(o, f'R{i + 37}', '47k 1%', 'F', x, -10.4, f'OUT{i + 1}', 'DIM')  # Q9 joins these to ground: a faint glow of the idle lamps, a setting of the driver
    o.part(f'Q{i + 5}', 'NX3020NAK', 'SOT23', 'F', x, -13.0, [('1', 'G', f'L{i + 1}', x - 0.95, -14.05, ('s', 0.9, 1.1)), ('2', 'S', 'GND', x + 0.95, -14.05, ('s', 0.9, 1.1)), ('3', 'D', f'OUT{i + 1}', x, -11.95, ('s', 0.9, 1.1))], 'Nexperia NX3020NAK')
    small(o, f'R{i + 34}', '10k 1%', 'F', x, -15.6, f'L{i + 1}', 'GND')
o.part('Q9', 'NX3020NAK', 'SOT23', 'F', 26.3, -22.0, [('1', 'G', 'GLOW', 25.35, -23.05, ('s', 0.9, 1.1)), ('2', 'S', 'GND', 27.25, -23.05, ('s', 0.9, 1.1)), ('3', 'D', 'DIM', 26.3, -20.95, ('s', 0.9, 1.1))], 'Nexperia NX3020NAK')
small(o, 'R40', '10k 1%', 'F', 22.7, -23.0, 'GLOW', 'GND')
# ---- copper. The current of the motor: one VM strip above the four half bridges, each output on the short way through under its transistors, each shunt right at its leg
o.zones = [('VM', 'F', -13.2, -7.6, 16.5, -6.6), ('VM', 'F', -13.2, -10.2, -10.8, -6.6)] + [('VM', 'F', x - 0.625, -7.0, x + 0.625, -4.4) for x in (-4.9, 9.9)] + [('VM', 'F', 0.7, -7.0, 3.0, -4.4)]
for i, (X, q, k) in enumerate(HALF):
    low, high = (0.34, -2.2) if k > 0 else (-2.2, 0.34)  # left edges of the legs at the shunt and of the source of the upper transistor
    for net, a, y0, c, y1 in ((q, -2.2, -12.0, 2.2, -10.6), (q, high, -14.9, high + 0.59, -10.6), (f'SH_{q}', low, -17.0, low + 0.59, -13.3)):
        o.zones.append((net, 'F', X + a, y0, X + c, y1))
    for net, a, y0, c, y1 in (('VM', -2.2, -9.5, -0.34, -7.4), (q, 0.34, -12.0, 2.2, -7.9), (f'SH_{q}', 0.8, -18.0, 2.5, -15.6)):  # these are the same in the mirror
        a, c = sorted((k * a, k * c))
        o.zones.append((net, 'F', X + a, y0, X + c, y1))
    o.vias += [('GND', X - 3.2 * k, y) for y in (-17.6, -16.6)] + [(q, X + d, -11.3) for d in (-0.4, 0.4)]  # two vias side by side carry each output to the back
    wire(o, q, 'B', 0.6, (X - 0.4, -11.3), (X + 0.4, -11.3))
    o.solid.add((f'R{i + 1}', '1' if k > 0 else '2'))
heat(4.0, -27.0, 4, 4, 1.4, 1.4, o)
# the legs of U1 by hand: the front belongs to the capacitors that stand at their legs, every other line dives between the legs and the pad in the middle and leaves on the back. Ends lie on the 0.1 mm grid of the router
for k, a, b_, c, z in ((1, 'Y1', (40, 39, 38, 37, 36), 'C5.1', 'C5.2'), (-1, 'X2', (41, 42, 43, 44, 45), 'C4.2', 'C4.1')):  # above, X2 is the mirror of Y1
    X, (bs, hs, bm, ls, sh) = (lambda v: 4 + k * v), [f'U1.{n}' for n in b_]
    wire(o, 'BS_' + a, 'F', 0.2, bs, ('y', -20.6), c)
    wire(o, 'HS_' + a, 'F', 0.2, hs, ('y', -21.95), (X(1.4), -21.3), ('y', -19.6))
    wire(o, a, 'F', 0.2, bm, ('y', -22.12), (X(2.15), -21.22), z)
    wire(o, 'LS_' + a, 'F', 0.2, ls, ('y', -22.12), (X(2.9), -20.97), ('y', -20.2))
    wire(o, 'SH_' + a, 'F', 0.2, sh, ('y', -22.12), (X(3.3), -21.07), ('y', -20.6))
for k, a, b_, c, z in ((1, 'Y2', (29, 30, 31, 32), 'C6.1', 'C6.2'), (-1, 'X1', (52, 51, 50, 49), 'C3.1', 'C3.2')):  # right, X1 is the mirror of Y2
    X, (bs, hs, bm, ls) = (lambda v: 4 + k * v), [f'U1.{n}' for n in b_]
    wire(o, 'LS_' + a, 'F', 0.2, ls, ('x', X(4.86)), (X(5.0), -23.11), ('y', -21.8))
    wire(o, a, 'F', 0.2, bm, ('x', X(5.1)), (X(5.4), -23.45), ('y', -22.0), (X(5.6), -21.8), z)
    wire(o, 'HS_' + a, 'F', 0.2, hs, ('x', X(5.5)), (X(5.8), -23.95), ('y', -22.9), (X(6.1), -22.6), ('x', X(7.5)))
    wire(o, 'BS_' + a, 'F', 0.2, bs, ('x', X(5.05)), (X(5.2), -24.6), ('x', X(6.1)), (X(6.6), -24.1), c)
wire(o, 'VDRV', 'F', 0.3, 'U1.28', ('x', 9.1), (9.25, -25.1), ('x', 13.9), 'C12.1')
wire(o, 'CPO', 'F', 0.2, 'U1.27', ('x', 9.3), (9.5, -25.95), 'C11.1')
wire(o, 'CPI', 'F', 0.2, 'U1.26', ('x', 8.95), (9.45, -26.75), ('x', 11.2), (11.5, -26.45), 'C11.2')
wire(o, 'VBUCK', 'F', 0.2, 'U1.25', ('x', 8.9), 'C13.1')
wire(o, 'VENC', 'F', 0.2, 'U1.23', ('x', 9.05), (9.25, -27.95), ('y', -28.75), (9.5, -29.0), 'C20.1')
wire(o, 'VM', 'F', 0.3, 'U1.19', ('x', 9.3), ('y', -30.25))
wire(o, 'VM', 'F', 0.3, 'U1.18', ('x', 10.35), 'C14.2', ('x', 11.9))
o.vias.append(('VM', 11.9, -30.5))
wire(o, 'SW', 'F', 0.4, 'U1.17', ('x', 8.9), (9.45, -31.3), ('x', 13.0), (13.45, -31.75), 'L1.1')
wire(o, 'VM', 'F', 0.2, 'U1.53', ('x', -1.9), 'C16.2')
wire(o, 'VENC', 'F', 0.2, 'C20.1', (10.7, -29.8), ('x', 12.5), (12.7, -29.6))
o.vias.append(('VENC', 12.7, -29.6))
wire(o, 'VA1V8', 'F', 0.2, 'U1.54', ('x', -1.0), (-1.2, -25.95), ('y', -26.3), (-1.5, -26.6), 'C17.2')
wire(o, 'XIN', 'F', 0.2, 'U1.56', ('x', -0.88), (-1.48, -27.35), 'Y1.1', ('x', -5.3), 'C29.1')
wire(o, 'XOUT', 'F', 0.2, 'U1.57', ('x', -0.88), (-1.83, -28.2), ('x', -5.7), (-6.1, -28.6), ('y', -29.05), 'Y1.3', 'C33.1')
wire(o, 'TEMP', 'F', 0.2, 'U1.61', ('x', -0.88), (-2.23, -30.6), 'C34.2')
wire(o, 'MSDA', 'F', 0.2, 'U1.3', ('y', -34.25), 'R26.2')
wire(o, 'MSCL', 'F', 0.2, 'U1.4', ('y', -35.35), 'R27.2')
wire(o, 'V1V8', 'F', 0.2, 'U1.7', ('y', -32.3), 'C18.2')
wire(o, '+3V3', 'F', 0.2, 'U1.9', ('y', -32.3), 'C19.2')
for n_, *pts in (('L2', 'U1.59', ('x', -0.88), (-1.5, -28.87), (-1.5, -28.9)), ('RX', 'U1.63', ('x', -0.88), (-1.6, -30.97), (-1.6, -31.0)), ('DE', 'U1.64', ('x', -0.75), (-0.8, -30.8), ('y', -32.0)),
                 ('L1', 'U1.58', ('x', 0.35), (0.4, -27.7)), ('L3', 'U1.60', ('x', 0.35), (0.4, -28.7)), ('TX', 'U1.62', ('x', 0.35), (0.4, -29.7)),
                 ('VM', 'U1.53', ('x', 0.35), (0.4, -25.3)), ('VBUCK', 'U1.25', ('x', 7.95), (7.6, -26.4)), ('VEXT2', 'U1.24', ('x', 7.65), (7.6, -27.2)), ('RSTN', 'U1.22', ('x', 7.85), (7.6, -28.0)), ('+3V3', 'U1.21', ('x', 7.65), (7.6, -28.8)), ('FAULTN', 'U1.20', ('x', 7.95), (7.6, -29.6)),
                 ('GLOW', 'U1.1', ('y', -30.75), (0.4, -30.6)), ('N1', 'U1.2', ('y', -31.05), (1.2, -30.6)), ('ENC_B', 'U1.5', ('y', -35.1), (2.3, -35.2)), ('N3', 'U1.11', ('y', -31.95), (5.6, -32.3), ('y', -34.2), (5.9, -34.5)), ('+3V3', 'C19.2', ('x', 5.2), ('y', -35.2)), ('CHOP', 'U1.13', ('y', -32.9), (6.3, -33.0)), ('ENC_N', 'U1.6', ('y', -30.65), (2.7, -30.6)), ('N2', 'U1.10', ('y', -30.65), (4.8, -30.6)), ('ENC_A', 'U1.12', ('y', -30.65), (5.8, -30.6))):
    wire(o, n_, 'F', 0.2, *pts)
    o.vias.append((n_, *o.wires[-1][2][-1]))
heat(10.1, -42.0, 2, 3, 0.8, 0.8, o)
# ground legs beside the pad under their chip go straight to it
for ref in ('U1', 'U6'):
    q = next(q for q in o.parts if q['ref'] == ref)
    e = q['pads'][-1]
    for p in q['pads'][:-1]:
        u, v = p[3] - q['x'], p[4] - q['y']
        flat = abs(u) * e[5][2] > abs(v) * e[5][1] if ref == 'U1' else True
        if p[2] == 'GND' and abs(v if flat else u) < (e[5][2] if flat else e[5][1]) / 2 - 0.1:
            o.ties.append((p[3], p[4], *((q['x'] + math.copysign(e[5][1] / 2 - 0.3, u), p[4]) if flat else (p[3], q['y'] + math.copysign(e[5][2] / 2 - 0.3, v)))))
            ground(o, f'{ref}.{p[0]}')
    o.tied.add(f'{ref}.{e[0]}')
    o.solid.add((ref, e[0]))
o.cuts = [('B', -5.45, -35.1), ('B', -5.2, -35.6), ('B', 15.98, 0.9), ('F', 9.92, -31.84), ('B', 9.83, -31.86), ('F', 6.25, -38.96), ('F', 31.23, -23.68)]
o.solid |= {(q['ref'], p[0]) for q in o.parts if q['ref'][0] == 'U' for p in q['pads'] if p[2] == 'GND'} | {('C7', '2'), ('C8', '2'), ('D1', '2'), ('C15', '2'), ('C27', '2'), ('C17', '1'), ('Y1', '2'), ('Y1', '4'), ('Q5', '2'), ('Q6', '2'), ('Q7', '2'), ('Q9', '2')}  # the machine solders them
PRINT = -20.0, 90.0  # free place on main
REV = {'main': 'r8', 'knobs': 'r3', 'lid': 'r2', 'lever': 'r3'}
for b in B.values():
    if b is w:  # two lines: no room for one
        b.texts += [('F', 'DragonBridge', *PRINT), ('F', f'main {REV["main"]}', PRINT[0], PRINT[1] - 1.8)]
    else:
        at0 = ('F', (b.box[0] + b.box[2]) / 2, (b.box[1] + b.box[3]) / 2)
        b.texts.append((at0[0], f'DragonBridge {b.name} {REV.get(b.name, "r1")}', *at0[1:]))


def seen(q):  # pads from the middle of the part, looking at its own side of the board: (name, x, y, number, size)
    k = 1 if q['side'] == 'F' else -1
    return [(p[1], k * (p[3] - q['x']), p[4] - q['y'], p[0], p[5]) for p in q['pads']]


def canon(fp=None):  # the pads of the first part with this footprint: the direction in which its model is drawn. Without fp the names of all footprints
    first = {}
    for b in B.values():
        for q in b.parts:
            first.setdefault(q['fp'], q)
    return seen(first[fp]) if fp else list(first)


def turn(q):  # degrees from the direction of canon to this part, looking at its own side
    P, C = seen(q), canon(q['fp'])
    if {p[0] for p in P} == {'A', 'K'}:  # a diode is matched by the names of its pads, not by their numbers
        P, C = sorted(P), sorted(C)
    for a, (c, s) in ((0, (1, 0)), (90, (0, 1)), (180, (-1, 0)), (270, (0, -1))):
        if all(abs(c * o[1] - s * o[2] - p[1]) < 0.15 and abs(s * o[1] + c * o[2] - p[2]) < 0.15 for o, p in zip(C, P)):
            return a
    raise SystemExit(q['ref'] + ': other pads than the first ' + q['fp'])


def down(q):  # direction of the deeper side or the opening of a JST plug, see the note above
    a, z = q['pads'][0], q['pads'][-1]
    L = math.dist(a[3:5], z[3:5])
    ex, ey = (z[3] - a[3]) / L, (z[4] - a[4]) / L
    return (ey, -ex) if q['side'] == 'F' else (-ey, ex)


def body(q):  # x0,y0,x1,y1 of the part as it lies on its board, None for small two-pole parts
    o = q['outline']
    x, y = q['x'], q['y']
    if 'JST' in q['fp']:
        n = len(q['pads'])
        dx, dy = down(q)
        f, k = (3.4, 2.35) if '_XH' in q['fp'] else (6.25, 1.35) if '_S' in q['fp'] else (2.8, 1.7)
        w = (n - 1) * 2.5 + 4.9 if '_XH' in q['fp'] else (n - 1) * 2 + 3.9
        a = (-w / 2, -f if dy < 0 else -k, w / 2, k if dy < 0 else f) if abs(dy) > 0.5 else (-f if dx < 0 else -k, -w / 2, k if dx < 0 else f, w / 2)
        return x + a[0], y + a[1], x + a[2], y + a[3]
    if not o:
        return None
    a, h = (o[1] / 2, o[2] / 2) if o[0] == 'r' else (o[1], o[1])
    return x - a, y - h, x + a, y + h


# ------------------------------------------------------------------ cables: (name, board, plug, board, plug, colours from pin 1 on). The far board None: a bought part
CABLES = [
    ('panel', 'main', 'J5', 'panel', 'J1', 'red black orange black white black green black yellow'),
    ('display', 'knobs', 'J2', 'display', None, 'red black yellow blue green orange white violet'),
    ('lid', 'lever', 'J3', 'lid', 'J1', 'white yellow green blue orange violet black red'),
]
FLAT = {}


def plug(b, ref):
    return next(q for q in B[b].parts if q['ref'] == ref)


if __name__ == '__main__':
    from collections import Counter

    for b in B.values():
        c = Counter(p[2] for q in b.parts for p in q['pads'] if p[2])
        print(b.name, b.box, len(b.parts), 'parts', len(c), 'nets', 'single:', [k for k, v in c.items() if v == 1])
        P = [(q['ref'] + '.' + p[0], p[3], p[4], p[5], q['side'], p[2]) for q in b.parts for p in q['pads']]
        ext = lambda p: (
            (p[3][3][2] / 2, p[3][3][3] / 2) if len(p[3]) > 3 and p[3][0] == 't' else (p[3][2] / 2,) * 2 if p[3][0] == 't' else (p[3][1] / 2, p[3][2] / 2)
        )
        for i, a in enumerate(P):
            for d in P[i + 1 :]:
                if a[3][0] == 's' and d[3][0] == 's' and a[4] != d[4]:
                    continue
                ea, ed = ext(a), ext(d)
                gx, gy = abs(a[1] - d[1]) - ea[0] - ed[0], abs(a[2] - d[2]) - ea[1] - ed[1]
                if a[3][0] == 't' and d[3][0] == 't':
                    g = math.hypot(a[1] - d[1], a[2] - d[2]) - ea[0] - ed[0]
                else:
                    g = max(gx, gy) if min(gx, gy) < 0 else math.hypot(gx, gy)
                if g < 0.195:
                    print('  close', a[0], d[0], round(g, 2), a[5], d[5])
            x0, y0, x1, y1 = b.box
            if min(a[1] - ext(a)[0] - x0, x1 - a[1] - ext(a)[0], a[2] - ext(a)[1] - y0, y1 - a[2] - ext(a)[1]) < 0.4:
                print('  edge', a[0])
            for h in b.holes:
                if math.hypot(a[1] - h[0], a[2] - h[1]) - max(ext(a)) - h[2] / 2 - 1.0 < 0:
                    print('  screw head', a[0], h)
