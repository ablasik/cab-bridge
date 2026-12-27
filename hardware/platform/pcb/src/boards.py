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
        s.names = []  # (side, text, x, y, width of the letters): names that must stand exactly there, 1 mm high, printed before all others
        s.cut = 0
        s.ties = []
        s.vias = []  # (net, x, y): fixed vias, beside the pads they serve
        s.heat = []  # (x, y): those of them that may stand in a soldered pad
        s.pegs = []  # (x, y, diameter): bare holes for the pegs of plugs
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
    ('C1', '100n', '+3V3', 'GND', 0, -24.6, 0),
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
            ('1', 'A', a + '_A', x + 2.5, y + 7.5, LEG),
            ('2', 'C', 'GND', x, y + 7.5, LEG),
            ('3', 'B', a + '_B', x - 2.5, y + 7.5, LEG),
            ('4', 'S1', a + '_SW', x - 2.5, y - 7, LEG),
            ('5', 'S2', 'GND', x + 2.5, y - 7, LEG),
            ('6', 'M1', 'GND', x - 6.4, y, LUG),
            ('7', 'M2', 'GND', x + 6.4, y, LUG),
        ],
        'Bourns PEC11R-4220K-S0024',
        ('r', 12.5, 13.4),
    )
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
led(k, 1, 'B', 46.3, -14.8, 4.2, 0, '3V3', '+3V3', 'GND', '1k5')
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
w.ws, w.wp, w.clr = 0.2, 1.0, 0.2  # the legs of the USB-C sockets and of U1 stand 0.5 mm apart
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


def buck(ref, x, y, nets):  # LMR33630 with its input legs up: 1 to 4 from right to left, 5 to 8 below from left to right. 4 x 3 vias in the pad under it, as its data sheet asks
    N = ['PGND', 'VIN', 'EN', 'PG', 'FB', 'VCC', 'BOOT', 'SW']
    w.part(
        ref,
        'LMR33630A',
        'HSOP8',
        'F',
        x,
        y,
        [
            (str(i + 1), k, t, x + (1.905 - 1.27 * i if i < 4 else -1.905 + 1.27 * (i - 4)), y + (2.65 if i < 4 else -2.65), ('s', 0.6, 1.6))
            for i, (k, t) in enumerate(zip(N, nets))
        ]
        + [('9', 'EP', 'GND', x, y, ('s', 3.1, 2.41))],
        'Texas Instruments LMR33630ADDAR',
        ('r', 4.9, 3.9),
    )
    w.solid |= {(ref, '1'), (ref, '9')}
    w.tied.add(f'{ref}.9')
    heat(x, y, 4, 3, 0.9, 0.85)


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


def coil(ref, val, x, y, a, c, mpn):
    pair(ref, val, 'SRP1265A', x, y, a, c, 5.55, (3.1, 5.0), mpn, (13.5, 12.5), up=True)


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
usbc('J1', 'POWER', 0.05, {'GND': 'GND', 'VBUS': 'VBUS_IN', 'CC1': 'CC1', 'CC2': 'CC2'})
pair('F1', '3A 24V', 'PTC_2920', -12, 97.0, 'VBUS', 'VBUS_IN', 3.7, (2.3, 5.6), 'Bel Fuse 0ZCF0300BF2C', (8.0, 5.4))
pair('D3', 'SMBJ20A', 'SMB', -12.6, 102.5, 'GND', 'VBUS_IN', 2.15, (2.5, 2.3), 'Littelfuse SMBJ20A', (4.5, 3.6), ('A', 'K'))
sot('D4', 'ESDA25L', -5.0, 93.0, [('K1', 'CC2'), ('K2', 'CC1'), ('A', 'GND')], 'STMicroelectronics ESDA25L')
w.away = {n: [(-35, 37.5, -7.0, 107.5), (-35, 37.5, 35, 86.9)] for n in ('CC1', 'CC2')}  # short and away from the switching parts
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
# ---- 12 V for the lamps and 5 V for the Pico and the display: the same circuit twice, values of the data sheet SNVSAN3F, table 9-2.
# R7 and R8 let the 12 V start only above 17.2 V (16.5 to 18 V) and stop at 15.1 to 16.6 V: with less than a 20 V contract the lamps stay off without any software
buck('U3', -19.5, 84, ('GND', 'VMAIN', 'EN12', 'V20_OK', 'FB12', 'VCC12', 'BOOT12', 'SW12'))
buck('U2', 24, 84, ('GND', 'VMAIN', 'VMAIN', None, 'FB5', 'VCC5', 'BOOT5', 'SW5'))
for dx, vin, coil_, val, mpn, sw, out, cs in (
    (2.5, 'C4', 'L2', '15u 9A', 'Bourns SRP1265A-150M', 'SW12', 'BOOST12', ('C7', 'C8', 'C25', 'C26')),
    (46, 'C3', 'L1', '15u 9A', 'Bourns SRP1265A-150M', 'SW5', '+5V_PICO', ('C10', 'C11', 'C22', 'C23')),
):
    c1210(vin, '10u 50V', dx - 20.73, 91.6, 'VMAIN', 'GND', 'Murata GRM32ER71H106KA12L', up=False)
    coil(coil_, val, dx - 20.5, 69.4, out, sw, mpn)
    for c, x, y in zip(cs, (-32.2, -28.9, -32.2, -28.9), (72.3, 72.3, 66.8, 66.8)):
        c1210(c, '22u 25V', dx + x, y, *((out, 'GND') if y > 70 else ('GND', out)), 'Murata GRM32ER71E226KE15L')
# current limit of the lamp rail, set by R14 and R16 to 0.81 A (0.68 to 0.94 A): 24 lamps need 0.48 A, the plugs and ribbons behind it stand 1 A. R15 lets U4 try again about every second. The Pico switches the lamps with LAMP_EN, R36 keeps its pin safe when the 12 V are there before the 3.3 V
HS = ['IN LAMP_IN', 'DIAG_EN BOOST12', 'FAULT LAMP_FAULT', 'CL CL12', 'DELAY RETRY12', 'GND GND', 'OUT +12V', 'VS BOOST12']
w.part(
    'U4',
    'TPS1H200A',
    'HVSSOP8',
    'F',
    -5.6,
    69.5,
    [
        (
            str(k + 1),
            a.split()[0],
            None if a.split()[1] == '-' else a.split()[1],
            -5.6 + (-2.2 if k < 4 else 2.2),
            69.5 + (0.975 - 0.65 * k if k < 4 else -0.975 + 0.65 * (k - 4)),
            ('s', 1.4, 0.4),
        )
        for k, a in enumerate(HS)
    ]
    + [('9', 'EP', 'GND', -5.6, 69.5, ('s', 1.6, 1.9))],
    'Texas Instruments TPS1H200AQDGNRQ1',
    ('r', 3, 3),
)
heat(-5.6, 69.5, 2, 3, 0.85, 0.7)
heat(2.05, 88.05, 2, 2, 1.2, 1.2)
# U8 at 0x38 reports the 20 V, a computer at J4 and a short of the lamps. Its other pins are inputs and lie at ground
IO = ['A0 GND', 'A1 GND', 'A2 GND', 'P0 GND', 'P1 V20_OK', 'P2 GND', 'P3 LAMP_FAULT', 'GND GND', 'P4 USB_OK', 'P5 GND', 'P6 GND', 'P7 GND', 'INT -', 'SCL SCL0', 'SDA SDA0', 'VCC +3V3']
w.part(
    'U8',
    'TCA9534A',
    'TSSOP16',
    'F',
    2.5,
    78.9,
    [
        (str(k + 1), a.split()[0], None if a.split()[1] == '-' else a.split()[1], 2.5 + (-2.8625 if k < 8 else 2.8625), 78.9 + (2.275 - 0.65 * k if k < 8 else -2.275 + 0.65 * (k - 8)), ('s', 1.475, 0.4))
        for k, a in enumerate(IO)
    ],
    'Texas Instruments TCA9534APWR',
    ('r', 4.4, 5.0),
)
# ---- computer: only data. Its 5 V feed nothing, U8 reads them so that the Pico drives the data lines only while a computer is there
usbc('J4', 'DATA', 20.95, {'GND': 'GND', 'VBUS': 'USB_5V', 'CC1': 'USB_CC1', 'CC2': 'USB_CC2', 'D+': 'D+', 'D-': 'D-'})
w.part(
    'U5',
    'SRV05-4',
    'SOT23-6',
    'F',
    21.45,
    95.6,
    [
        (p, nm, t, 21.45 + x, 95.6 + y, ('s', 0.6, 1.0))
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
    ('R1', '470', 'VBUS', 'VS_RC', 8.3, 91.0),
    ('R2', '1k', 'VBUS_VS', 'VS_RC', 8.3, 88.0),
    ('R3', '68k 1%', 'VBUS_SENSE', 'VBUS', 8.3, 71.0),
    ('R4', '10k 1%', 'VBUS_SENSE', 'GND', 8.3, 68.0),
    ('R5', '100k', 'PWR_G', 'VBUS', -19.4, 101.2),
    ('R6', '22k', 'PWR_EN', 'PWR_G', -24.6, 101.2),
    ('R7', '56k 1%', 'VMAIN', 'EN12', -24.1, 90.8),
    ('R8', '4k3 1%', 'GND', 'EN12', -24.1, 87.8),
    ('R9', '100k 1%', 'BOOST12', 'FB12', -24.1, 81.55),
    ('R10', '9k1 1%', 'GND', 'FB12', -24.1, 78.55),
    ('R20', '10k 1%', '+3V3', 'LAMP_FAULT', -8.2, 81.0),
    ('R12', '30k 1%', '+5V_PICO', 'FB5', 19.4, 81.55),
    ('R13', '7k5 1%', 'GND', 'FB5', 19.4, 78.55),
    ('R14', '3k3', 'GND', 'CL12', -8.2, 65.95),
    ('R16', '10k 1%', 'GND', 'CL12', -8.2, 62.95),
    ('R17', '47k 1%', 'VCC12', 'V20_OK', -29.7, 87.8),
    ('R35', '100k', 'GND', 'V20_OK', -8.2, 84.0),
    ('R36', '4k7', 'LAMP_EN', 'LAMP_IN', -8.2, 75.0),
    ('R18', '4k7', 'LAMP_EN', 'GND', -8.2, 78.0),
    ('R31', '5k1 1%', 'USB_CC1', 'GND', 28.1, 97.75),
    ('R32', '5k1 1%', 'GND', 'USB_CC2', 15.8, 97.4),
    ('R33', '10k 1%', 'USB_OK', 'USB_5V', 15.8, 95.2),
    ('R34', '22k', 'USB_OK', 'GND', 15.8, 93.0),
]:
    two(w, a[0], a[1], 'F', a[4], a[5], a[2], a[3])
for a in [
    ('C1', '1u 50V', 'V2V7', 'GND', 0.55, 93.0, 90),
    ('C2', '1u 50V', 'V1V2', 'GND', 5.05, 93.0, 90),
    ('C14', '100n', '+3V3', 'GND', 2.8, 93.0, 90),
    ('C15', '1u 50V', 'VBUS', 'GND', -1.7, 93.0, 90),
    ('C20', '1u 50V', 'GND', 'VS_RC', 8.3, 85.0, 0),
    ('C18', '100n', 'PWR_G', 'VBUS', -19.4, 103.7, 0),
    ('C19', '10n', 'VMAIN', 'PWR_G', -24.6, 103.7, 0),
    ('C16', '100n', 'VBUS_SENSE', 'GND', 8.3, 65.0, 0),
    ('C5', '220n', 'VMAIN', 'GND', -18.23, 88.7, 0),
    ('C24', '220n', 'VMAIN', 'GND', 25.27, 88.7, 0),
    ('C6', '1u 50V', 'GND', 'VCC12', -21.25, 78.55, 90),
    ('C21', '1u 50V', 'GND', 'VCC5', 22.25, 78.55, 90),
    ('C9', '100n', 'BOOT12', 'SW12', -17.85, 78.55, 0),
    ('C12', '100n', 'BOOT5', 'SW5', 25.65, 78.55, 0),
    ('C17', '100n', 'BOOST12', 'GND', -1.6, 72.4, 0),
    ('C28', '2u2 50V', 'GND', 'USB_5V', 28.1, 95.15, 0),
    ('C31', '100n', 'USB_CLAMP', 'GND', 24.6, 95.15, 90),
    ('C36', '10n', 'GND', 'EN12', -24.1, 84.8, 0),
    ('C30', '100n', '+3V3', 'GND', 4.4, 83.3, 0),
]:
    two(w, a[0], a[1], 'F', a[4], a[5], a[2], a[3], a[6], 'C_0805')
two(w, 'R15', '100k', 'F', -3.4, 65.95, 'BOOST12', 'RETRY12', 90)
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
# GP16 and GP17 are UART0, GP4 and GP5 UART1, GP20 and GP21 I2C0, GP26 and GP27 clock and data of SPI1, GP7 and GP10 PWM, GP28 an analogue input. GP19 is free
N = {
    'GP0': 'MENU_SW', 'GP1': 'MENU_B', 'GP2': 'MENU_A', 'GP3': 'DE1', 'GP4': 'TX1', 'GP5': 'RX1', 'GP6': 'LIGHT_SW', 'GP7': 'LAMP_EN',
    'GP8': 'LIGHT_B', 'GP9': 'LIGHT_A', 'GP10': 'TFT_BL', 'GP11': 'TFT_RST', 'GP12': 'TFT_CS', 'GP13': 'TFT_DC', 'GP14': 'RUN1', 'GP15': 'RUN2',
    'GP16': 'TX0', 'GP17': 'RX0', 'GP18': 'DE0', 'GP20': 'SDA0', 'GP21': 'SCL0', 'GP22': 'PANEL_INT',
    'GP26': 'PICO_CLK', 'GP27': 'PICO_DIN', 'GP28': 'VBUS_SENSE', 'AGND': 'GND', '3V3': '+3V3', 'VSYS': 'VSYS',
}
PX, PY = -8, 47.4
pp = []
for i in range(1, 41):
    u, v = (24.13 - 2.54 * (i - 1), 8.89) if i <= 20 else (-24.13 + 2.54 * (i - 21), -8.89)
    g = G.get(i, 'GND')
    pp.append((str(i), g, 'GND' if g == 'GND' else N.get(g), round(PX + u, 3), round(PY + v, 3), T(1.0, 1.6)))
w.part('A1', 'Pico 2 / Pico 2 W', 'PICO_SOCKET', 'F', PX, PY, pp, '2 x socket 1x20 2.54', ('r', 51, 21))
w.keep = [(-34.0, PY - 7, -24.8, PY + 7)]
# USB of the Pico without a cable: two spring contacts press on its test points TP3 (D+) and TP2 (D-), which its maker names for this. They lie 2 mm apart under its USB socket, at the same place on the Pico 2 and the 2 W.
# The feet of the contacts are 2 mm wide, so each stands 0.25 mm off the middle of its 1.5 mm pad, both ways. Their working height, 11 mm, is what the sockets hold the Pico above the board
for r_, n_, dx, dy in (('X1', 'D+', 0.25, 1.25), ('X2', 'D-', -0.25, -1.25)):
    w.part(r_, 'USB ' + n_, 'POGO_11', 'F', PX + 24.3 + dx, PY + dy, [('1', n_, n_, PX + 24.3 + dx, PY + dy, T(0.9, 1.6))], 'Xinyangze YZP0662-20138-01', ('o', 1.0))
w.part('D1', 'SS34', 'SMB', 'F', 25.4, 51.4, [('1', 'K', 'VSYS', 23.25, 51.4, ('s', 2.1, 2.3)), ('2', 'A', '+5V_PICO', 27.55, 51.4, ('s', 2.1, 2.3))], 'hongjiacheng SS34B', ('r', 4.5, 3.6))
two(w, 'C60', '10u 25V', 'F', 25.4, 47.6, 'VSYS', 'GND', 0, 'C_0805')
two(w, 'C61', '10u', 'F', 25.4, 44.9, '+3V3', 'GND', 0, 'C_0805')
# the four supplies: which one is missing shows at a glance when the housing is open
for i, (n_, net, r_) in enumerate((('20V', 'VMAIN', '10k'), ('12V', 'BOOST12', '10k'), ('5V', '+5V_PICO', '3k3'), ('3V3', '+3V3', '1k5'))):
    led(w, i + 1, 'F', 20.3 + 4.1 * i, 40.2, 0, -2.6, n_, net, 'GND', r_)
# ---- plugs: one ribbon to each side, one cable to the button panel, one ribbon to the display and the knobs. Each has another number of contacts, only the two ribbons are alike and may be swapped
idc(w, 'J2', 'BUS LEFT', 'F', -39.5, 47.4, BUS('+20V_L', '0', '_L'), T_IDC)
idc(w, 'J7', 'BUS RIGHT', 'F', 39.5, 47.4, BUS('+20V_R', '1', '_R'), T_IDC)
idc(w, 'J6', 'DISPLAY AND KNOBS', 'F', 13.5, 27.6, DK, 'Amphenol T821116A1S100CEU', 'h')
row(w, 'J5', 'BUTTON PANEL', 'JST_B9B_PH', 'F', [(-27 + 2 * i, 25.9) for i in range(9)], PC, 'JST B9B-PH-K-S')
# each side of the desk has its own 20 V fuse, its own RS-485 and its own resistors in the reset lines: a fault on one side leaves the other one and the Pico alone
for q, X, k_, (F_, V_) in (('L', -38.6, 1, ('F2', 'U6')), ('R', 38.6, -1, ('F3', 'U7'))):
    d_ = '0' if q == 'L' else '1'
    pair(F_, '0.75A 33V', 'PTC_1812', X, 95.6, 'VMAIN', '+20V_' + q, 2.615, (1.78, 3.15), 'Littelfuse 1812L075/33DR', (4.7, 3.4), up=True)
    spun(w, V_, 'SN65HVD75', 'SOIC8_485', 'F', X, 85.0, 0 if k_ > 0 else 180, SO8(RS485('RX' + d_, 'DE' + d_, 'TX' + d_, 'RS_A' + d_, 'RS_B' + d_, '+3V3')), T_485, ('r', 3.9, 4.9))
    two(w, 'R4' + d_, '120', 'F', X, 79.6, 'RS_A' + d_, 'RS_B' + d_)
    two(w, 'C4' + d_, '100n', 'F', X, 76.9, '+3V3', 'GND', 0, 'C_0805')
    two(w, 'R5' + d_, '330', 'F', X, 73.4, 'RUN1', 'RUN1_' + q)
    two(w, 'R6' + d_, '330', 'F', X, 70.7, 'RUN2', 'RUN2_' + q)
# pull-ups in one row between the Pico and the plugs, each above the plug it serves
for i, (r_, v_, a_, c_) in enumerate([
    ('R21', '1k5', 'SDA0', '+3V3'), ('R22', '1k5', 'SCL0', '+3V3'),
    ('R37', '150', 'PICO_CLK', 'TFT_CLK'), ('R38', '150', 'PICO_DIN', 'TFT_DIN'),
    ('R25', '10k', 'LIGHT_A', '+3V3'), ('R26', '10k', 'LIGHT_B', '+3V3'), ('R27', '3k3', 'LIGHT_SW', '+3V3'), ('R28', '10k', 'MENU_A', '+3V3'), ('R29', '10k', 'MENU_B', '+3V3'), ('R30', '3k3', 'MENU_SW', '+3V3'),
]):
    two(w, r_, v_, 'F', -19.2 + 4.6 * i, 34.4, a_, c_)
for r_, n_, x in (('R23', 'RUN1', -23.4), ('R24', 'RUN2', -28.0)):  # beside their pins
    two(w, r_, '10k', 'F', x, 60.2, n_, '+3V3')
w.cuts = [('F', 5.5, y) for y in (28.2, 28.85, 29.5)]
w.solid |= {('A1', '13'), ('J2', '2'), ('J6', '2'), ('J6', '4'), ('J7', '8'), ('J7', '2'), ('C14', '2')}  # tracks on both sides leave them one spoke
w.power = {'+3V3', 'VSYS', '+20V_L', '+20V_R', '+12V'}
# ground pins next to the pad under their chip go straight to it
w.ties += [(0.1, 86.8, 1.1, 86.8), (2.3, 86.1, 2.3, 87.1), (3.3, 86.1, 3.3, 87.1), (4.0, 86.8, 3.0, 86.8), (-3.4, 69.175, -5.6, 69.175)]
w.tied |= {'U1.6', 'U1.25', 'U4.6', 'U4.9'}
w.solid |= {tuple(k.split('.')) for k in w.tied} | {('U1', k) for k in ('10', '12', '13')}
# the two data lines of the computer lie side by side from the socket through U5 to the spring contacts under the Pico, D+ on the left all the way. D- joins its two legs behind them, D+ before them, so neither goes round the other
for n_, k, z in (('D+', -1, '3 4'), ('D-', 1, '1 6')):
    a, o = z.split()
    wire(w, n_, 'F', 0.2, (21.45 + 0.25 * k, 100.14), ('y', 98.05), ('d', 0.7 * k, -0.7), f'U5.{a}', f'U5.{o}')
wire(w, 'D+', 'F', 0.2, 'J4.A6', ('y', 99.2), ('x', 20.2), 'J4.B6')
wire(w, 'D-', 'F', 0.2, 'J4.B7', ('y', 101.3), ('d', -0.2, 0.2), ('x', 20.9), ('d', -0.2, -0.2), 'J4.A7')
wire(w, 'D+', 'F', 0.3, 'U5.4', ('y', 92.3), ('d', -0.4, -0.4), ('x', 11.9), ('d', -0.7, -0.7), ('y', 64.0), ('d', 7.0, -7.0), ('y', 49.15), ('d', -0.5, -0.5), 'X1.1')
wire(w, 'D-', 'F', 0.3, 'U5.6', ('y', 91.8), ('d', -0.4, -0.4), ('x', 12.12), ('d', -0.42, -0.42), ('y', 64.23), ('d', 7.0, -7.0), ('y', 46.65), ('d', -0.5, -0.5), 'X2.1')
wire(w, 'USB_CLAMP', 'F', 0.3, 'U5.5', ('y', 93.2))
wire(w, 'USB_CLAMP', 'B', 0.3, (21.45, 93.2), (22.4, 94.15), ('x', 23.32))
wire(w, 'USB_CLAMP', 'F', 0.3, (23.32, 94.15), 'C31.1')
wire(w, 'GND', 'F', 0.3, 'U5.2', ('y', 95.6))
w.vias += [('USB_CLAMP', 21.45, 93.2), ('USB_CLAMP', 23.32, 94.15), ('GND', 21.45, 95.6)]
ground(w, 'U5.2')
w.holes = [(x, y, 2.4) for x in (-41.2, 41.2) for y in (25.8, 103.7)] + [(x, 61.6, 2.4) for x in (-34.6, 34.6)]
w.solid |= {(j, k) for j in ('J1', 'J4') for k in ('A1', 'B1')} | {('C15', '2'), ('C1', '2'), ('C2', '2'), ('C28', '1')} | {('U8', k) for k in ('1', '2', '3', '6', '8', '10', '11', '12')} | {('C20', '1'), ('R35', '1')}
for n_ in {p[2] for q in w.parts for p in q['pads']} - {None, 'GND'}:  # no tracks under the shells of the two sockets, only the data lines cross right behind their legs
    w.away.setdefault(n_, []).extend((x - 4.4, 102.6 if n_ in ('D+', 'D-') else 100.85, x + 4.4, 107.5) for x in (0.05, 20.95))
w.away['VBUS'].append((10.8, 60, 35.0, 107.5))  # never under the two data lines
w.away['VMAIN'].append((-23.5, 95.0, 11.0, 107.5))  # to U2 the short way below F1, not round it along the edge
# wide copper for everything that carries power, on the front only
w.zones = [
    ('VBUS_IN', 'F', -9.4, 95.9, -7.2, 103.5),
    ('VBUS_IN', 'F', -9.4, 95.9, -2.1, 98.2),
    ('VBUS', 'F', -22.8, 95.05, -14.6, 98.4),
    ('VMAIN', 'F', -28.2, 92.0, -26.2, 99.7),
    ('VMAIN', 'F', -28.2, 92.0, -19.1, 94.6),
    ('BOOST12', 'F', -16.5, 62.4, -10.4, 63.4),
    ('BOOST12', 'F', -11.7, 62.4, -10.4, 72.9),
    ('BOOST12', 'F', -11.7, 71.35, -2.1, 72.9),
    ('BOOST12', 'F', -4.0, 70.35, -2.8, 72.0),
    ('+5V_PICO', 'F', 23.2, 55.9, 26.2, 64.0),
]
# both supply legs of the socket get wide tracks, the right one crosses below the two CC lines
wire(w, 'VBUS_IN', 'F', 0.5, 'J1.B4', ('y', 97.9))
wire(w, 'VBUS_IN', 'F', 0.5, 'J1.A4', ('y', 97.4))
wire(w, 'VBUS_IN', 'B', 0.6, (2.45, 97.4), ('x', -2.65))
w.vias += [('VBUS_IN', 2.45, 97.4), ('VBUS_IN', -2.65, 97.4)]
wire(w, 'BOOST12', 'F', 0.3, 'U4.2', ('x', -10.8))
wire(w, '+12V', 'F', 0.35, 'U4.7', ('x', -1.8))
bent(w, '+5V_PICO', 'F', 1.0, (24.7, 56.6), ('y', 54.4), ('x', 27.55), 'D1.2')
for dx, sw, out in ((2.5, 'SW12', 'BOOST12'), (46, 'SW5', '+5V_PICO')):
    w.zones += [  # the output leaves its coil pad at the left end: no copper between the two pads of a coil
        ('VMAIN', 'F', dx - 22.25, 88.1, dx - 21.25, 93.0),
        ('VMAIN', 'F', dx - 21.75, 85.9, dx - 21.0, 88.9),
        (sw, 'F', dx - 20.4, 75.9, dx - 18.9, 82.1),
        (out, 'F', dx - 33.5, 67.7, dx - 26.9, 71.4),
        (out, 'F', dx - 27.0, 62.5, dx - 22.0, 71.4),
    ]
    # the ground of the input capacitors goes down where they stand
    w.vias += [('GND', dx + x, y) for x, y in ((-17.8, 90.9), (-17.8, 92.9), (-18.3, 88.2), (-18.3, 89.2))]
w.zones.append(('VMAIN', 'F', 23.1, 85.9, 24.9, 88.9))  # U2 starts as soon as it has power
# ------------------------------------------------------------------ lever: the only board of a lever module. It drives the motor, reads its encoder and the buttons and lights the lamps
o = Board('lever', -40, -50, 40, 6, 'Lever module, motor drive, encoder and buttons')  # on the rear wall: x and y of the board are x and z of the module
o.ws, o.wp, o.clr, o.via, o.drill, o.pour, o.mask = 0.2, 0.6, 0.15, 0.6, 0.3, 0.2, 0
o.limit, o.ring = 0.15, 0.15  # four layers with 1 oz copper: finer than the two-layer boards, because the legs of U1 stand 0.5 mm apart on all four sides
o.tidy, o.viac, o.back = 0.5, 40, 0
o.inner = {'In1': 'G2L', 'In2': 'G3L'}  # both ground: the heat of U1 spreads in them, and the currents of the motor return right below their tracks
o.power = {'VIN20', 'VM', 'VBUCK', '+3V3', '+12V', 'VDRV', 'VENC', 'X1', 'X2', 'Y1', 'Y2'}
o.holes = [(x, y, 2.4) for x in (-37.0, 37.0) for y in (-46.5, 2.5)]
# ---- TMC9660: gate driver, field-oriented control and position controller in one chip, spoken to over RS-485. Pins of the data sheet rev 4, pages 12 to 20, land pattern 90-100053.
# The encoder stands on digital pins only: an analog one reports a fault above 1.8 V until the program has set it up (page 20)
TM = ['GPIO9 -', 'GPIO10 N1', 'GPIO11 N2', 'GPIO12 N3', 'GPIO13 ENC_B', 'GPIO14 ENC_N', '1V8 V1V8', 'GND GND', 'VCC_IO +3V3', 'GPIO15 L1', 'GPIO16 L2', 'GPIO17 ENC_A', 'GPIO18 L3', 'DNC1 -', 'DNC2 -', 'GNDP GND']
TM += ['SW SW', 'VSA VM', 'WAKE VM', 'FAULTN FAULTN', 'DRV_EN +3V3', 'RSTN RSTN', 'VEXT1 VENC', 'VEXT2 VEXT2', 'VBUCK VBUCK', 'CPI CPI', 'CPO CPO', 'VDRV VDRV', 'BS_Y2 BS_Y2', 'HS_Y2 HS_Y2', 'BM_Y2 Y2', 'LS_Y2 LS_Y2']
TM += ['CSP3 SH_Y2', 'CSN3 GND', 'CSN2 GND', 'CSP2 SH_Y1', 'LS_WY1 LS_Y1', 'BM_WY1 Y1', 'HS_WY1 HS_Y1', 'BS_WY1 BS_Y1', 'BS_VX2 BS_X2', 'HS_VX2 HS_X2', 'BM_VX2 X2', 'LS_VX2 LS_X2', 'CSP1 SH_X2', 'CSN1 GND', 'CSN0 GND', 'CSP0 SH_X1']
TM += ['LS_UX1 LS_X1', 'BM_UX1 X1', 'HS_UX1 HS_X1', 'BS_UX1 BS_X1', 'VS VM', 'A1V8 VA1V8', 'GNDA GND', 'GPIO0 -', 'GPIO1 -', 'AIN0 GND', 'AIN1 GND', 'AIN2 GND', 'AIN3 GND', 'GPIO6 TX', 'GPIO7 RX', 'GPIO8 DE']
spun(o, 'U1', 'TMC9660', 'QFN64_9x9', 'F', 4.0, -27.0, 90, qfn(TM, 0.5, 4.48, (0.76, 0.27)) + [('65', 'EP', 'GND', 0, 0, ('s', 6.3, 6.3))], 'Analog Devices TMC9660ATB+T', ('r', 9, 9))
# ---- encoder in the motor (17HS15-1504-ME1K): three pairs of wires, so what the motor current couples into the lead falls out in U3. 5 V from the chip itself, 150 mA, safe against a short: the program switches them on.
# An open input gives a steady level, so a pulled plug is a missing count and never a wrong one
row(o, 'J5', 'ENCODER', 'JST_B8B_XH', 'F', [(-24.25 + 2.5 * i, 0.8) for i in range(8)], [('5V', 'VENC'), ('GND', 'GND'), ('A+', 'EA_P'), ('A-', 'EA_N'), ('B+', 'EB_P'), ('B-', 'EB_N'), ('Z+', 'EZ_P'), ('Z-', 'EZ_N')], 'JST B8B-XH-A', 1.0, 1.7)
small(o, 'C2', '1u', 'F', -23.0, -4.4, 'VENC', 'GND', 0, 'C_0603')
RX3 = ['1B EB_N', '1A EB_P', '1Y ENC_B', 'G +3V3', '2Y ENC_N', '2A EZ_P', '2B EZ_N', 'GND GND', '3B EA_N', '3A EA_P', '3Y ENC_A', '/G GND', '4Y -', '4A +3V3', '4B GND', 'VCC +3V3']
spun(o, 'U3', 'AM26LV32E', 'TSSOP16', 'F', -12.0, -28.0, 0, TSSOP(RX3), 'Texas Instruments AM26LV32EIPWR', ('r', 4.4, 5.0))
small(o, 'C1', '100n', 'F', -9.0, -23.6, '+3V3', 'GND', 0, 'C_0603')
# ---- four half bridges between the chip and the motor plug: bootstrap capacitor at the chip, then the shunt, the transistors, the motor. Each second one is the mirror of its neighbour, as the legs of the chip are. 50 mOhm: up to 2 A at gain 10 (page 52), the motor takes 1.3 A at full force, noise at most 3.6 mA
HALF = [(-7.1 + 7.4 * i, q, 1 - i % 2 * 2) for i, q in enumerate(('X1', 'X2', 'Y1', 'Y2'))]  # middle, output, 1 or -1 for the mirror
for i, (X, q, k) in enumerate(HALF):
    hi, lo = [f'S {q}', f'G HS_{q}', 'D VM'], [f'S SH_{q}', f'G LS_{q}', f'D {q}']
    t2, t1 = (hi, lo) if k > 0 else (lo, hi)  # the transistor at the legs 1, 2, 7, 8 and the one at 3 to 6
    spun(o, f'Q{i + 1}', 'AO4882', 'SOIC8_485', 'F', X, -11.4, 90, SO8([f'{a[0]}{n}{a[1:]}' for n, t in ((2, t2), (1, t1)) for a in t[:2]] + [f'{a[0]}{n}{a[1:]}' for n, t in ((1, t1), (2, t2)) for a in [t[2]] * 2]), 'Alpha Omega AO4882', ('r', 3.9, 4.9))
    small(o, f'R{i + 1}', '50m 1%', 'F', X, -17.1, *('GND', f'SH_{q}')[::k], 0, 'R_1206', 'TA-I RLM12FTCMR050')
    small(o, f'C{i + 3}', '1u', 'F', X, -19.6, *(f'BS_{q}', q)[::k], 0, 'C_0603')
cap = lambda ref, x, y, a, c, up=False: spun(o, ref, '10u 50V', 'C_1210', 'F', x, y, 90 if up else 0, [('1', '1', a, -1.5, 0, ('s', 1.25, 2.7)), ('2', '2', c, 1.5, 0, ('s', 1.25, 2.7))], 'Murata GRM32ER71H106KA12L', ('r', 3.2, 2.5))
cap('C7', -3.4, -4.4, 'VM', 'GND')
cap('C8', 11.4, -4.4, 'VM', 'GND')
spun(o, 'D1', 'SMBJ20A', 'SMB', 'F', 4.0, -4.4, 0, [('1', 'K', 'VM', -2.15, 0, ('s', 2.5, 2.3)), ('2', 'A', 'GND', 2.15, 0, ('s', 2.5, 2.3))], 'Littelfuse SMBJ20A', ('r', 4.5, 3.6))
# holds the 20 V while the motor goes from nothing to its full force in one step: with the ceramic capacitors alone they break down and the lever goes limp (simulated)
spun(o, 'C27', '100u 35V', 'CP_6.3x7.7', 'F', -14.6, -9.4, 180, [('1', '+', 'VM', -2.7, 0, ('s', 3.5, 1.6)), ('2', '-', 'GND', 2.7, 0, ('s', 3.5, 1.6))], 'KNSCHA RVE100UF35V67RV0072', ('r', 6.6, 6.6))
o.texts.append(('F', '+', -10.9, -5.5))
row(o, 'J4', 'MOTOR', 'JST_B4B_XH', 'F', [(0.25 + 2.5 * i, 0.8) for i in range(4)], [('A+', 'X1'), ('A-', 'X2'), ('B+', 'Y1'), ('B-', 'Y2')], 'JST B4B-XH-A', 1.0, 1.7)
# ---- the chip makes its own supplies out of the 20 V: coil and capacitors as its data sheet asks on page 97
spun(o, 'L1', '33u 1.8A', 'SRN6045', 'F', 14.5, -33.6, 0, [('1', '1', 'SW', -2.35, 0, ('s', 1.8, 5.1)), ('2', '2', 'VBUCK', 2.35, 0, ('s', 1.8, 5.1))], 'Bourns SRN6045TA-330M', ('r', 6, 6))
two(o, 'C9', '10u 25V', 'F', 15.9, -29.0, 'GND', 'VBUCK', 0, 'C_0805')
two(o, 'C10', '10u 25V', 'F', 15.9, -26.6, 'GND', 'VBUCK', 0, 'C_0805')
two(o, 'C11', '220n', 'F', 11.9, -25.4, 'CPI', 'CPO', 90, 'C_0805')
two(o, 'C12', '10u 25V', 'F', 15.9, -24.2, 'GND', 'VDRV', 0, 'C_0805')
two(o, 'C13', '10u 25V', 'F', 15.9, -21.8, 'GND', 'VDRV', 0, 'C_0805')
small(o, 'C14', '1u', 'F', 7.9, -34.0, 'VM', 'GND', 270, 'C_0603')
cap('C15', 3.1, -42.0, 'GND', 'VM')
small(o, 'C16', '1u', 'F', -3.5, -24.6, 'GND', 'VM', 90, 'C_0603')
two(o, 'C17', '10u', 'F', -3.5, -28.6, 'GND', 'VA1V8', 90, 'C_0805')
two(o, 'C18', '10u', 'F', 2.1, -34.0, 'V1V8', 'GND', 0, 'C_0805')
small(o, 'C19', '1u', 'F', 5.7, -34.0, '+3V3', 'GND', 270, 'C_0603')
small(o, 'C20', '4u7', 'F', 11.4, -21.6, 'VENC', 'GND', 90, 'C_0603')
small(o, 'C21', '4u7', 'F', 13.0, -21.6, 'VEXT2', 'GND', 90, 'C_0603')
# 3.3 V of its own for the logic pins, the encoder receiver and the RS-485: from the 5.8 V of the chip
spun(o, 'U5', 'AMS1117-3.3', 'SOT223', 'F', -6.5, -42.0, 90, [('1', 'GND', 'GND', -3.15, 2.3, ('s', 2.0, 1.1)), ('2', 'OUT', '+3V3', -3.15, 0, ('s', 2.0, 1.1)), ('3', 'IN', 'VBUCK', -3.15, -2.3, ('s', 2.0, 1.1)), ('4', 'TAB', '+3V3', 3.15, 0, ('s', 2.0, 3.3))], 'AMS AMS1117-3.3', ('r', 3.5, 6.5))
two(o, 'C22', '10u', 'F', -11.5, -38.0, 'GND', '+3V3', 0, 'C_0805')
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
spun(o, 'SW1', 'MODULE NO', 'OMRON_A6T_2', 'F', -22.6, -28.0, 0, [(p, nm, t, u, v, T(0.9, 1.7)) for p, nm, t, u, v in (('1', '1', 'RUN1', -3.81, 1.27), ('2', '2', 'RUN2', -3.81, -1.27), ('3', 'ON2', 'RSTN', 3.81, -1.27), ('4', 'ON1', 'RSTN', 3.81, 1.27))], 'Omron A6T-2104', ('r', 6.2, 6.02))
row(o, 'J3', 'BUTTONS', 'JST_B8B_PH', 'F', [(24.0 - x, 1.4) for x in xs], H(1), 'JST B8B-PH-K-S')
for i in range(3):
    x, a = 22.9 + 4.1 * i, f'IN{i + 1}'
    two(o, f'C{i + 30}', '100n', 'F', x, -4.0, a, 'GND', 0, 'C_0805')
    two(o, f'R{i + 20}', '3k3', 'F', x, -6.7, a, '+3V3')
    two(o, f'R{i + 23}', '330', 'F', x, -9.4, a, f'N{i + 1}')
    o.part(f'Q{i + 5}', 'NX3020NAK', 'SOT23', 'F', x, -13.4, [('1', 'G', f'L{i + 1}', x - 0.95, -14.45, ('s', 0.9, 1.1)), ('2', 'S', 'GND', x + 0.95, -14.45, ('s', 0.9, 1.1)), ('3', 'D', f'OUT{i + 1}', x, -12.35, ('s', 0.9, 1.1))], 'Nexperia NX3020NAK')
# ---- copper. The current of the motor: one VM strip above the four half bridges, each output on the short way through under its transistors, each shunt right at its leg
o.zones = [('VM', 'F', -12.8, -7.6, 16.5, -6.1), ('VM', 'F', -12.8, -10.2, -10.4, -6.1)] + [('VM', 'F', x - 0.625, -7.0, x + 0.625, -4.4) for x in (-4.9, 9.9)] + [('VM', 'F', 0.7, -7.0, 3.0, -4.4)]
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
o.solid |= {(q['ref'], p[0]) for q in o.parts if q['ref'][0] == 'U' for p in q['pads'] if p[2] == 'GND'} | {('C7', '2'), ('C8', '2'), ('D1', '2'), ('C15', '1'), ('C27', '2')}  # the machine solders them
REV = {'main': 'r6', 'knobs': 'r2', 'lid': 'r2'}
for b in B.values():
    if b is w:  # two lines: no room for one
        b.texts += [('F', 'DragonBridge', 10.5, 105.0), ('F', 'main r6', 10.5, 103.2)]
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
