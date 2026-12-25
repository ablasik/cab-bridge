# Net lists and placements of the six boards. Millimetres, y up, seen from the F side of each board.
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
        s.pegs = []  # (x, y, diameter): bare holes for the pegs of plugs
        s.cuts = []  # (layer, x, y): no ground pour in 0.6 x 0.6 mm there, where it would leave a gap under s.clr between two of its own pieces
        # track for signals, track for power, gap and via the board is drawn with: 0.3 mm where there is room, finer where that keeps the tracks straight, never below LIMIT
        s.ws, s.wp, s.clr, s.via = 0.3, 0.6, 0.3, 1.0
        s.pour = 0.3  # gap and thinnest neck of the ground pour
        s.power = set()  # nets with wide tracks, beside those that route.py knows
        s.drill, s.limit, s.ring = 0.4, LIMIT, RING  # finer only on boards that are ordered with 1 oz copper: JLCPCB makes 0.10 mm tracks and gaps there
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
def button(b, ref, val, x, y, sig, lamp):
    b.part(
        ref,
        val,
        'ONPOW_GQ16F',
        'F',
        x,
        y,
        [
            ('1', 'NO1', sig, x - 4.65, y, T(2.6, 3.4)),
            ('2', 'NO2', 'GND', x + 4.65, y, T(2.6, 3.4)),
            ('3', 'LED+', '+12V', x, y + 4.2, T(2.6, 3.4)),
            ('4', 'LED-', lamp, x, y - 4.2, T(2.6, 3.4)),
        ],
        'ONPOW GQ16F-10E/J/x/12V/A',
        ('c', 9),
    )


# the ribbon has one pinout; the main board feeds the left and the right one from different I2C buses
def idc(b, ref, val, side, pos, bus=''):
    N_ = {
        1: ('12V', '+12V'),
        2: ('GND', 'GND'),
        3: ('SDA', 'SDA' + bus),
        4: ('GND', 'GND'),
        5: ('SCL', 'SCL' + bus),
        6: ('3V3', '+3V3'),
        7: ('GND', 'GND'),
        8: ('GND', 'GND'),
        9: ('5V', '+5V_PICO'),
        10: ('3V3', '+3V3'),
    }
    b.part(
        ref,
        val,
        'IDC_2x05',
        side,
        *[sum(p[i] for p in pos.values()) / 10 for i in (0, 1)],
        [(str(n), *N_[n], *pos[n], T(1.0, 1.6)) for n in range(1, 11)],
        'Amphenol T821110A1S100CEU',
        ('r', 20.3, 8.95) if len({round(p[1], 2) for p in pos.values()}) == 2 else ('r', 8.95, 20.3),
    )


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


def soic(b, ref, val, side, x, y, n, rowy, names, mpn, pin1top, w=0.6, h=2.2):  # pins 1..n/2 left to right on the row at pin1top*rowy, the rest back
    k = n // 2
    o = []
    for i in range(k):
        o.append((x - (k - 1) * 0.635 + 1.27 * i, y + pin1top * rowy))
    for i in range(k):
        o.append((x + (k - 1) * 0.635 - 1.27 * i, y - pin1top * rowy))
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
    dx, dy = (d, 0) if rot == 0 else (0, d)
    s = s if rot == 0 else ('s', s[2], s[1])
    b.part(ref, val, fp, side, x, y, [('1', '1', a, x - dx, y - dy, s), ('2', '2', c, x + dx, y + dy, s)], mpn, None)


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
TBD = lambda i, o: [(f'I{k + 1}', i[k]) for k in range(8)] + [('GND', 'GND'), ('COM', '+12V')] + [(f'O{8 - k}', o[7 - k]) for k in range(8)]
# JST PH, checked on the maker's drawing (ePH.pdf): side entry, opening down, seen from its own side: pin 1 is on the left. Top entry: pin 1 on the left when the deeper half (2.8 mm) points down.
# Every cable joins pin 1 to pin 1.
# ------------------------------------------------------------------ main: one large board under the button panel, x from the middle of the module, y of the desk
m = Board('main', -68, -55, 68, 31, 'Control module, main board with all twelve buttons')
m.viac = 100
# contacts and lamps in the order of the panel, front row first. The first eight contacts go to the Pico, the four of the back row to the expander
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
    button(m, f'SW{i + 1}', t_, BX[i % 4], BY[i // 4], 'SW_' + s_, 'LED_' + s_)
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
N = {
    'GP0': 'TFT_BL',
    'GP1': 'TFT_RST',
    'GP2': 'PICO_CLK',
    'GP3': 'PICO_DIN',
    'GP4': 'TFT_DC',
    'GP5': 'TFT_CS',
    'GP6': 'SDA1',
    'GP7': 'SCL1',
    'GP8': 'BTN_DOOR_R',
    'GP9': 'BTN_DOOR_C',
    'GP10': 'BTN_SAND',
    'GP11': 'BTN_HORN2',
    'GP12': 'LAMP_EN',
    'GP13': 'BTN_ETCS',
    'GP14': 'LIGHT_SW',
    'GP15': 'MENU_SW',
    'GP16': 'BTN_ACK',
    'GP17': 'BTN_HORN1',
    'GP18': 'BTN_DOOR_L',
    'GP19': 'MENU_B',
    'GP20': 'SDA0',
    'GP21': 'SCL0',
    'GP22': 'MENU_A',
    'GP26': 'LIGHT_B',
    'GP27': 'LIGHT_A',
    'GP28': 'VBUS_SENSE',
    'AGND': 'GND',
    '3V3': '+3V3',
    'VSYS': 'VSYS',
}
pp = []
PX = -18
for i in range(1, 41):
    x, y = (PX + 8.89, 18.63 - 2.54 * (i - 1)) if i <= 20 else (PX - 8.89, -29.63 + 2.54 * (i - 21))
    g = G.get(i, 'GND')
    pp.append((str(i), g, 'GND' if g == 'GND' else N.get(g), x, y, T(1.0, 1.6)))
m.part('A1', 'Pico 2 / Pico 2 W', 'PICO_SOCKET', 'B', PX, -5.5, pp, '2 x socket 1x20 2.54', ('r', 21, 51))
# pin 1 to the front on both plugs: the ribbon stands on edge with wire 1 at the bottom, one 45 degree fold turns it down and wire 1 to the front, then it hangs in a loop and comes up into the board
idc(
    m,
    'J1',
    'BUS LEFT',
    'B',
    {**{2 * q - 1: (-59 - 1.27, 5.8 + 2.54 * (q - 3)) for q in range(1, 6)}, **{2 * q: (-59 + 1.27, 5.8 + 2.54 * (q - 3)) for q in range(1, 6)}},
    '0',
)
idc(
    m,
    'J2',
    'BUS RIGHT',
    'B',
    {**{2 * q - 1: (59 - 1.27, 5.8 + 2.54 * (q - 3)) for q in range(1, 6)}, **{2 * q: (59 + 1.27, 5.8 + 2.54 * (q - 3)) for q in range(1, 6)}},
    '1',
)
KN = [
    ('LIGHT_A', 'LIGHT_A'),
    ('LIGHT_B', 'LIGHT_B'),
    ('LIGHT_SW', 'LIGHT_SW'),
    ('MENU_A', 'MENU_A'),
    ('MENU_B', 'MENU_B'),
    ('MENU_SW', 'MENU_SW'),
    ('GND', 'GND'),
]  # seven contacts, so it does not fit the display plug
row(
    m,
    'J3',
    'DISPLAY',
    'JST_S8B_PH',
    'B',
    [(36 + x, 24.4) for x in (-7, -5, -3, -1, 1, 3, 5, 7)],
    [('VCC', '+3V3'), ('GND', 'GND'), ('DIN', 'TFT_DIN'), ('CLK', 'TFT_CLK'), ('CS', 'TFT_CS'), ('DC', 'TFT_DC'), ('RST', 'TFT_RST'), ('BL', 'TFT_BL')],
    'JST S8B-PH-K-S',
)
# plug of the power board. A later power board must keep this order
PW = [
    ('5V', '+5V_PICO'),
    ('5V', '+5V_PICO'),
    ('GND', 'GND'),
    ('12V', '+12V'),
    ('GND', 'GND'),
    ('3V3', '+3V3'),
    ('SDA', 'SDA0'),
    ('SCL', 'SCL0'),
    ('LAMP_EN', 'LAMP_EN'),
    ('VBUS_SENSE', 'VBUS_SENSE'),
]
row(m, 'J4', 'POWER', 'JST_B10B_PH', 'B', [(-43, 14 - 2 * i) for i in range(10)], PW, 'JST B10B-PH-K-S')
row(m, 'J5', 'KNOBS', 'JST_S7B_PH', 'B', [(2 + x, 24.4) for x in (-6, -4, -2, 0, 2, 4, 6)], KN, 'JST S7B-PH-K-S')
import os

LO = ['DOOR_L', 'HORN1', 'ACK', 'HORN2', 'DOOR_C', 'ETCS', 'SAND', 'DOOR_R']
HI = ['SPRING', 'RELEASE', 'CRUISE', 'SHUNT']
soic(
    m,
    'U1',
    'MCP23017-E/SO',
    'B',
    36,
    -12.2,
    28,
    4.65,
    MCP(['BTN_' + k for k in HI] + ['L_' + k for k in HI], ['L_' + k for k in LO], ['+3V3'] * 3, 'SCL0', 'SDA0'),
    'Microchip MCP23017-E/SO, address 0x27',
    1,
)
soic(m, 'U2', 'TBD62083AFWG', 'B', 18, -30.2, 18, 4.7, TBD(['L_' + k for k in LO], ['LED_' + k for k in LO]), 'Toshiba TBD62083AFWG', 1, 0.6, 2.6)
soic(
    m,
    'U3',
    'TBD62083AFWG',
    'B',
    18,
    5.8,
    18,
    4.7,
    TBD(['L_' + k for k in HI] + ['GND'] * 4, ['LED_' + k for k in HI] + [None] * 4),
    'Toshiba TBD62083AFWG',
    1,
    0.6,
    2.6,
)
# every contact: 3k3 to 3.3 V (1 mA through the contact), 100n against static discharge and bounce, 330 ohm in series to the chip
CL = [
    (-63, -48.2),
    (-27, -48.2),
    (9, -48.2),
    (62.5, -48.2),
    (-63, -12.2),
    (-32, -12.2),
    (9, -12.2),
    (62.5, -12.2),
    (-63, 23.8),
    (-27, 26.2),
    (4.5, 13.6),
    (45.5, 14.0),
]
for i, ((s_, _), (x, y)) in enumerate(zip(SW, CL)):
    two(m, f'R{i + 1}', '3k3', 'B', x, y + 2.3, '+3V3', 'SW_' + s_)
    two(m, f'R{i + 21}', '330', 'B', x, y, 'BTN_' + s_, 'SW_' + s_)
    two(m, f'C{i + 11}', '100n', 'B', x, y - 2.3, 'GND', 'SW_' + s_, 0, 'C_0805')
for r_ in [
    ('R13', '1k5', 'SDA0', '+3V3', -32, -20.0),
    ('R14', '1k5', 'SCL0', '+3V3', -32, -22.3),
    ('R15', '1k5', 'SDA1', '+3V3', -3.5, -4.0),
    ('R16', '1k5', 'SCL1', '+3V3', -3.5, -6.3),
    ('R17', '3k3', 'LIGHT_SW', '+3V3', -3.5, -12.9),
    ('R18', '3k3', 'MENU_SW', '+3V3', -3.5, -15.2),
    ('R33', '10k', 'LIGHT_A', '+3V3', -32, -3.2),
    ('R34', '10k', 'LIGHT_B', '+3V3', -32, -5.5),
    ('R35', '10k', 'MENU_A', '+3V3', -32, -24.6),
    ('R36', '10k', 'MENU_B', '+3V3', -32, -26.9),
    ('R37', '150', 'PICO_CLK', 'TFT_CLK', -5.8, 11.01),  # slower edges in the display cable, close to the Pico
    ('R38', '150', 'PICO_DIN', 'TFT_DIN', -3.2, 9.0),
]:
    two(m, r_[0], r_[1], 'B', r_[4], r_[5], r_[2], r_[3])
for c_ in [
    ('C1', '100n', 'VBUS_SENSE', 'GND', -32, -0.9, 0),
    ('C3', '100n', '+3V3', 'GND', 36, -3.6, 0),
    ('C4', '10u', '+3V3', 'GND', -32, 12.0, 0),
    ('C6', '10u 25V', '+12V', 'GND', 18, -20.6, 0),
    ('C7', '10u 25V', 'VSYS', 'GND', -32, 14.4, 0),
    ('C8', '10u 25V', '+12V', 'GND', 18, 15.4, 0),
]:
    two(m, c_[0], c_[1], 'B', c_[4], c_[5], c_[2], c_[3], c_[6], 'C_0805')
m.part(
    'D1',
    'SS24',
    'SMB',
    'B',
    -34.6,
    19.0,
    [('1', 'K', 'VSYS', -32.45, 19.0, ('s', 2.1, 2.3)), ('2', 'A', '+5V_PICO', -36.75, 19.0, ('s', 2.1, 2.3))],
    'Vishay SS24-E3/52T',
    ('r', 4.5, 3.6),
)
m.holes = [(x, y, 2.4) for x in (-36, 0, 36) for y in (-30.2, 5.8)]
for i in (4, 8):  # these two ground legs have no room for spokes beside their resistors: a track to the capacitor and its via instead
    wire(m, 'GND', 'B', 0.6, f'SW{i}.2', ('y', at(m, f'C{i + 10}.1')[1]), f'C{i + 10}.1')
m.keep = [(PX - 7, -31.2, PX + 7, -22)]
m.cuts = [('B', -59.38, 11.77), ('B', -9.88, -20.42)]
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
row(k, 'J1', 'TO MAIN', 'JST_B7B_PH', 'B', [(55.0, 1.7 - 2 * q) for q in range(7)], KN, 'JST B7B-PH-K-S')
k.holes = [(62.55, y, 2.4) for y in (-19, 19)]
# all tracks on the back, away from the metal bodies of the encoders: the upper three come down between the switch legs, the lower three round the legs of the lower encoder
wire(k, 'LIGHT_A', 'B', 0.3, 'SW1.1', ('y', 24.6), ('d', -1.5, -1.5), ('y', 3.5), ('d', 1.8, -1.8), 'J1.1')
wire(k, 'LIGHT_B', 'B', 0.3, 'SW1.3', ('y', 24.6), ('d', 1.5, -1.5), ('y', 1.5), ('d', 1.8, -1.8), 'J1.2')
wire(k, 'LIGHT_SW', 'B', 0.3, 'SW1.4', ('y', -0.5), ('d', 1.8, -1.8), 'J1.3')
wire(k, 'MENU_A', 'B', 0.3, 'SW2.1', ('y', -4.9), ('d', 0.6, 0.6), 'J1.4')
wire(k, 'MENU_B', 'B', 0.3, 'SW2.3', ('y', -12.6), ('d', 0.6, -0.6), ('x', 51.8), ('d', 0.6, 0.6), ('y', -6.9), ('d', 0.6, 0.6), 'J1.5')
wire(k, 'MENU_SW', 'B', 0.3, 'SW2.4', ('y', -15.8), ('d', 1.9, 1.9), ('x', 52.4), ('d', 0.7, 0.7), ('y', -9.0), ('d', 0.7, 0.7), 'J1.6')
# ------------------------------------------------------------------ node
n = Board('node', -32, -46.2, 32, -9.2, 'Lever or button module, node board')
n.names = [('F', 'BUTTONS 1', -15.5, -10.25, 1.0), ('F', 'ANGLE SENSOR', 5.0, -10.25, 1.0), ('F', 'BUS IN', 5.0, -38.7, 1.0)]
n.viac = 100
n.holes = [(x, y, 2.4) for x in (-28.5, 28.5) for y in (-42.9, -12.5)]  # four M2 screws into the posts of the rear wall


def vert(x):
    return {**{2 * q - 1: (x + 1.27, -32.58 + 2.54 * (q - 1)) for q in range(1, 6)}, **{2 * q: (x - 1.27, -32.58 + 2.54 * (q - 1)) for q in range(1, 6)}}


idc(n, 'J1', 'BUS IN', 'F', vert(5))
idc(n, 'J2', 'BUS OUT', 'F', vert(19.5))
H = lambda a, d=1: (
    [(f'IN{i + 1}', f'IN{a + d * i}') for i in range(3)] + [(f'LED{i + 1}', f'OUT{a + d * i}') for i in range(3)] + [('GND', 'GND'), ('12V', '+12V')]
)
xs = (7, 5, 3, 1, -1, -3, -5, -7)
for k, y in enumerate((-12.95, -42.35)):
    row(n, ('J3', 'J4')[k], f'BUTTONS {k + 1}', 'JST_B8B_PH', 'F', [(-15.5 + d * (-1, 1)[k], y) for d in xs], H(3 * k + 1), 'JST B8B-PH-K-S')
row(
    n,
    'J5',
    'ANGLE SENSOR',
    'JST_B4B_PH',
    'F',
    [(5 + x, -12.95) for x in (-3, -1, 1, 3)],
    [('3V3', '+3V3'), ('GND', 'GND'), ('SDA', 'SDA_S'), ('SCL', 'SCL_S')],
    'JST B4B-PH-K-S',
)
soic(
    n,
    'U1',
    'MCP23017-E/SO',
    'F',
    -13,
    -33.6,
    28,
    4.65,
    MCP(['N1', 'N2', 'N3', 'N4', 'N5', 'N6', None, None], ['SENS_EN', 'L1', 'L2', 'L3', 'L4', 'L5', 'L6', None], ['ADR0', 'ADR1', 'GND'], 'SCL', 'SDA'),
    'Microchip MCP23017-E/SO',
    -1,
)
soic(
    n,
    'U2',
    'TBD62083AFWG',
    'F',
    -13,
    -21.75,
    18,
    4.7,
    TBD(['L1', 'L2', 'L3', 'L4', 'L5', 'L6', 'GND', 'GND'], ['OUT1', 'OUT2', 'OUT3', 'OUT4', 'OUT5', 'OUT6', None, None]),
    'Toshiba TBD62083AFWG',
    -1,
    0.6,
    2.2,
)
# one row per input, left of the chips: pull-up and series resistor in a line, the capacitor above them. The inputs and the lamp outputs 4 to 6 come on the back, in lanes under these rows
n.vias = []
for i in range(6):
    y, a = -37.9 + 3.6 * i, f'IN{i + 1}'
    two(n, f'R{i + 1}', '3k3', 'F', -29.6, y, '+3V3', a)
    two(n, f'R{i + 13}', '330', 'F', -25.6, y, a, f'N{i + 1}')
    two(n, f'C{i + 5}', '100n', 'F', -27.6, y + 1.8, a, 'GND', 0, 'C_0805')  # as on the main board: against static discharge and bounce
    wire(n, a, 'F', 0.3, f'C{i + 5}.1', f'R{i + 1}.2', f'R{i + 13}.1')
    wire(n, 'GND', 'F', 0.6, f'C{i + 5}.2', (-25.6, y + 1.8))
    n.vias += [(a, -27.6, y), ('GND', -25.6, y + 1.8)]
    ground(n, f'C{i + 5}.2')
wire(n, '+3V3', 'F', 0.4, 'R1.1', 'R6.1')
# number of the module on its side of the desk, 0 to 3: switch 1 adds 1, switch 2 adds 2
n.part(
    'SW1',
    'MODULE NO',
    'OMRON_A6T_2',
    'F',
    19.5,
    -41.3,
    [
        (p, nm, t, 19.5 + x, -41.3 + y, T(0.9, 1.7))
        for p, nm, t, x, y in (
            ('1', '1', 'ADR0', -3.81, 1.27),
            ('2', '2', 'ADR1', -3.81, -1.27),
            ('3', 'ON2', '+3V3', 3.81, -1.27),
            ('4', 'ON1', '+3V3', 3.81, 1.27),
        )
    ],
    'Omron A6T-2104',
    ('r', 6.2, 6.02),
)
for i in range(2):
    two(n, f'R{i + 7}', '10k', 'F', 1.0 + 5.0 * i, -42.6, f'ADR{i}', 'GND')
# memory with a factory serial number: type, revision, role and calibration travel with the module; address 0x50 plus the module number
n.part(
    'U3',
    '24AA025E48',
    'SOIC8',
    'F',
    19.5,
    -14.3,
    [
        (str(i + 1), nm, t, 19.5 + (-2.7 if i < 4 else 2.7), -14.3 + (1.905 - 1.27 * i if i < 4 else -1.905 + 1.27 * (i - 4)), ('s', 1.5, 0.6))
        for i, (nm, t) in enumerate(
            [('A0', 'ADR0'), ('A1', 'ADR1'), ('A2', 'GND'), ('VSS', 'GND'), ('SDA', 'SDA'), ('SCL', 'SCL'), ('NC', None), ('VCC', '+3V3')]
        )
    ],
    'Microchip 24AA025E48-I/SN',
    ('r', 4.0, 5.0),
)
# sensor switch: every AS5600 has the same address, so the Pico connects one sensor per bus at a time; off until GPB0 is driven
for q, s_, y in (('Q1', 'SDA', -12.6), ('Q2', 'SCL', -16.1)):
    n.part(
        q,
        'NX3020NAK',
        'SOT23',
        'F',
        12.6,
        y,
        [
            ('1', 'G', 'SENS_EN', 11.65, y - 1.05, ('s', 0.9, 1.1)),
            ('2', 'S', s_, 13.55, y - 1.05, ('s', 0.9, 1.1)),
            ('3', 'D', f'{s_}_S', 12.6, y + 1.05, ('s', 0.9, 1.1)),
        ],
        'Nexperia NX3020NAK',
    )
two(n, 'R10', '4k7', 'F', -2.8, -12.2, 'SDA_S', '+3V3')
two(n, 'R11', '4k7', 'F', -2.8, -14.4, 'SCL_S', '+3V3')
two(n, 'R12', '100k', 'F', -2.8, -16.6, 'SENS_EN', 'GND')
two(n, 'C1', '100n', 'F', -2.6, -31.2, '+3V3', 'GND', 90, 'C_0805')
two(n, 'C2', '10u', 'F', -2.6, -35.6, '+3V3', 'GND', 90, 'C_0805')
two(n, 'C3', '10u 25V', 'F', -3.2, -20.4, '+12V', 'GND', 90, 'C_0805')
two(n, 'C4', '100n', 'F', 24.4, -13.4, '+3V3', 'GND', 90, 'C_0805')
for i in range(6):  # inputs behind the series resistors: under the chip, the leftmost leg on the uppermost line
    y, lane, leg = -37.9 + 3.6 * i, ('y', -33.8 + 0.6 * i), f'U1.{21 + i}'
    bent(n, f'N{i + 1}', 'F', 0.3, f'R{i + 13}.2', *([('x', -23.4 + 0.6 * (i - 3 if i > 2 else 0))] if i != 1 and i != 2 else []), lane, ('x', at(n, leg)[0]), leg)
for i in range(6):  # lamp bus from the port chip to the driver: one via under each chip, straight lines on the back
    a, p, q = f'L{i + 1}', at(n, f'U1.{2 + i}'), at(n, f'U2.{1 + i}')
    v, w = (p[0], -36.0 + 1.2 * (i % 2)), (q[0], -24.2 + 1.2 * (i % 2))
    wire(n, a, 'F', 0.3, f'U1.{2 + i}', v)
    wire(n, a, 'F', 0.3, f'U2.{1 + i}', w)
    wire(n, a, 'B', 0.3, v, ('y', -29.6), ('d', q[0] - p[0], q[0] - p[0]), w)
    n.vias += [(a, *v), (a, *w)]
for i in range(3):
    d = at(n, f'J3.{4 + i}')[0] - at(n, f'U2.{18 - i}')[0]
    wire(n, f'OUT{i + 1}', 'F', 0.3, f'U2.{18 - i}', ('y', -12.95 - d if i == 2 else -15.7), ('d', d, d), f'J3.{4 + i}')
    v = (at(n, f'U2.{15 - i}')[0], -21.4 + 1.1 * i)
    wire(n, f'OUT{i + 4}', 'F', 0.3, f'U2.{15 - i}', v)
    bent(n, f'OUT{i + 4}', 'B', 0.3, v, ('x', -21.4 - 0.6 * i), ('y', -39.6 - 0.6 * i), ('x', at(n, f'J4.{4 + i}')[0]), f'J4.{4 + i}')
    n.vias.append((f'OUT{i + 4}', *v))
    y = -37.9 + 3.6 * i
    bent(n, f'IN{i + 1}', 'B', 0.3, f'J3.{1 + i}', ('y', -15.7 - 0.6 * i), ('x', -30.5 + 0.6 * i), ('y', y), (-27.6, y))  # 0.7 mm from the vias of the upper rows: the ground pour of the back reaches their capacitors through this gap
    bent(n, f'IN{i + 4}', 'B', 0.3, f'J4.{1 + i}', ('y', -44.9 + 0.6 * i), ('x', -25.3 + 0.6 * i), ('y', -41.0 - 0.25 * i), ('d', 0.7, 0.7), ('y', y + 10.8), (-27.6, y + 10.8), c=0.3)
for j in ('J1', 'J2'):  # the ground pins of a bus plug hang together by tracks, the pour is not their only way
    wire(n, 'GND', 'F', 0.6, f'{j}.2', f'{j}.4')
    wire(n, 'GND', 'F', 0.6, f'{j}.7', f'{j}.8')
wire(n, '+12V', 'F', 0.6, 'J4.8', ('y', -44.9), ('d', 0.4, -0.4), ('x', -6.0))  # low along the edge: the pour reaches the ground pin of J4 above it
# ------------------------------------------------------------------ lid
l = Board('lid', -38.5, -12.9, 38.5, 8.0, 'Lever module, three buttons on the slope')
l.cut = 5
l.keep = [(-38.5, 2.8, -34.2, 8.0), (34.2, 2.8, 38.5, 8.0)]  # corners cut: a screw of the end cheek ends there
for i, (v, x) in enumerate([('TYL', -27), ('0', 0), ('PRZOD', 27)]):
    button(l, f'SW{i + 1}', v, x, 1.5, f'IN{i + 1}', f'OUT{i + 1}')
row(l, 'J1', 'TO NODE', 'JST_S8B_PH', 'B', [(x, -5.85) for x in xs], H(3, -1), 'JST S8B-PH-K-S')
l.holes = [(-13.5, -9.8, 2.4), (13.5, -9.8, 2.4)]  # two M2 screws into the posts of the slope plate
# lamp supply and contacts on the front, lamps on the back: nothing crosses and no via is needed
wire(l, '+12V', 'F', 0.6, 'SW1.3', 'SW2.3', 'SW3.3')
wire(l, '+12V', 'F', 0.6, (-7, 5.7), 'J1.8')
wire(l, 'IN1', 'F', 0.3, 'SW1.1', ('y', -5.4), ('d', 1, -1), ('x', -10.9), ('d', 0.7, -0.7), ('x', 2.3), ('d', 0.7, 0.7), 'J1.3')
wire(l, 'IN2', 'F', 0.3, 'SW2.1', ('x', 0.225), ('d', 4.775, -4.775), 'J1.2')
wire(l, 'IN3', 'F', 0.3, 'SW3.1', ('y', -4.35), ('d', -1.5, -1.5), 'J1.1')
wire(l, 'OUT1', 'B', 0.3, 'SW1.4', ('x', -6.15), 'J1.6')
wire(l, 'OUT2', 'B', 0.3, 'SW2.4', ('y', -4.85), 'J1.5')
wire(l, 'OUT3', 'B', 0.3, 'SW3.4', ('x', 4.15), 'J1.4')
# ------------------------------------------------------------------ sensor: seen from the magnet, u = -y of the desk, v = z
e = Board('sensor', -11.5, -23, 11.5, 11.5, 'Lever angle sensor')
soic(
    e,
    'U1',
    'AS5600-ASOT',
    'F',
    0,
    0,
    8,
    2.6,
    [('VDD5V', '+3V3'), ('VDD3V3', '+3V3'), ('OUT', None), ('GND', 'GND'), ('PGO', None), ('SDA', 'SDA'), ('SCL', 'SCL'), ('DIR', 'GND')],
    'Infineon AS5600-ASOT-SOIC8, magnet 6 x 2.5 diametric',
    -1,
    0.6,
    1.6,
)
# both capacitors lie across the supply and ground tracks on their way from the plug to the chip, the small one next to it
two(e, 'C1', '100n', 'F', -2, -5.6, '+3V3', 'GND', 0, 'C_0805')
two(e, 'C2', '10u', 'F', -2, -10.5, '+3V3', 'GND', 0, 'C_0805')
row(
    e,
    'J1',
    'TO NODE',
    'JST_S4B_PH',
    'F',
    [(-u, -15.05) for u in (3, 1, -1, -3)],
    [('3V3', '+3V3'), ('GND', 'GND'), ('SDA', 'SDA'), ('SCL', 'SCL')],
    'JST S4B-PH-K-S',
)
e.holes = [(x, y, 2.4) for x in (-8.5, 8.5) for y in (-8.5, 8.5)]
# all tracks on the front, the back is one ground area. The two bus lines pass the chip on its right, side by side
wire(e, '+3V3', 'F', 0.6, 'J1.1', 'C2.1', 'C1.1', ('y', -4.5), ('d', 1.095, 1.095), 'U1.1', 'U1.2')
wire(e, 'GND', 'F', 0.6, 'J1.2', 'C2.2', 'C1.2', ('x', 0.3))
wire(e, 'GND', 'F', 0.6, 'U1.4', ('y', -4.6))
wire(e, 'GND', 'F', 0.6, 'U1.8', ('y', 4.4))
wire(e, 'SDA', 'F', 0.3, 'J1.3', ('y', -8.3), ('d', 2, 2), ('y', 4.4), ('d', -0.6, 0.6), ('x', 1.235), ('d', -0.6, -0.6), 'U1.6')
wire(e, 'SCL', 'F', 0.3, 'J1.4', ('y', -9.0), ('d', 0.7, 0.7), ('y', 5.1), ('d', -0.6, 0.6), ('x', -0.035), ('d', -0.6, -0.6), 'U1.7')
e.vias = [('GND', 0.3, -5.6), ('GND', at(e, 'U1.4')[0], -4.6), ('GND', at(e, 'U1.8')[0], 4.4)]
ground(e, 'U1.4', 'U1.8', 'C1.2', 'C2.2')
# ------------------------------------------------------------------ power: u = x of the module, v = y of the desk, the USB-C socket looks through the rear wall
# USB-C in: 20 V by Power Delivery, 5 V before the contract. All parts at VBUS stand 20 V. Lamps and levers work only with the 20 V contract: U3 starts above 17 V and reports it as V20_OK,
# and the Pico switches the lamps on after it has read the contract over I2C and the voltage at VBUS_SENSE. Values: power_calc.py
w = Board('power', -35, 37.5, 35, 107.5, 'Control module, power board with USB-C')
w.mask = 0  # the legs of the USB-C sockets stand 0.2 mm apart, and that is the least web of mask JLCPCB makes on 2 oz copper
w.names = [('F', 'TO PICO', 17.6, 44.35, 1.0)]
w.near = 2.75  # pad 5 of Q2 stands closer to a screw than 3 mm, still 0.25 mm clear of the washer
w.ws, w.wp, w.clr = 0.2, 0.5, 0.2  # the legs of the USB-C sockets and of U1 stand 0.5 mm apart
w.tidy, w.viac, w.back = 0, 60, 1.5  # tracks on the front wherever they fit, the back stays ground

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
    w.part(ref, val, 'GCT_USB4105', 'F', xc, yc, pads, 'GCT USB4105-GF-A', ('r', 8.94, 7.35))
    w.pegs += [(xc + s * 2.89, yc - 2.605, 0.65) for s in (-1, 1)]


def fit(ref, val, k, y, net):  # Molex Micro-Fit 3.0, lying, mouth at the left (k = -1) or right edge
    X = k * 26.3
    pads = [('1', '20V', net, X, y + k * 1.5, T(1.02, 1.8)), ('2', 'GND', 'GND', X, y - k * 1.5, T(1.02, 1.8))]
    w.part(ref, val, 'MOLEX_43650_0200', 'F', X + k * 3.97, y, pads, 'Molex 43650-0200', ('r', 10.12, 9.87))
    w.pegs.append((X + k * 4.32, y, 3.0))


def buck(ref, x, y, nets):  # LMR33630 with its input legs up: 1 to 4 from right to left, 5 to 8 below from left to right. No holes in the pad under it: a machine solders it, and the paste would run into them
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
    for s in (-1, 1):  # its heat goes out at both ends of the pad
        w.ties.append((x, y, x + s * 3.8, y, 1.6))
        w.vias += [('GND', x + s * u, y + v) for u in (2.5, 3.6) for v in (-0.6, 0.6)]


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
pair('F1', '3A 24V', 'PTC_2920', -12, 97.5, 'VBUS', 'VBUS_IN', 3.7, (2.3, 5.6), 'Bel Fuse 0ZCF0300BF2C', (8.0, 5.4))
pair('D3', 'SMBJ20A', 'SMB', -12.6, 103.9, 'GND', 'VBUS_IN', 2.15, (2.5, 2.3), 'Littelfuse SMBJ20A', (4.5, 3.6), ('A', 'K'))
sot('D4', 'ESDA25L', -4.6, 93.9, [('K1', 'CC2'), ('K2', 'CC1'), ('A', 'GND')], 'STMicroelectronics ESDA25L')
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
    -25,
    97.5,
    [
        (str(k + 1), n, t, -25 + (2.7 if k < 4 else -2.7), 97.5 + (-1.905 + 1.27 * k if k < 4 else 1.905 - 1.27 * (k - 4)), ('s', 2.0, 0.6))
        for k, (n, t) in enumerate([('S', 'VBUS')] * 3 + [('G', 'PWR_G')] + [('D', 'VMAIN')] * 4)
    ],
    'Vishay SI4435DDY-T1-GE3',
    ('r', 3.9, 5.0),
)
# ---- 12 V for the lamps and 5 V for the Pico and the display: the same circuit twice, values of the data sheet SNVSAN3F, table 9-2.
# R7 and R8 let the 12 V start only above 17.2 V (16.8 to 17.6 V) and stop below 15.8 V: with less than a 20 V contract lamps and levers stay off without any software
buck('U3', -22, 84, ('GND', 'VMAIN', 'EN12', 'V20_OK', 'FB12', 'VCC12', 'BOOT12', 'SW12'))
buck('U2', 26.5, 84, ('GND', 'VMAIN', 'VMAIN', None, 'FB5', 'VCC5', 'BOOT5', 'SW5'))
for dx, vin, coil_, val, mpn, sw, out, cs in (
    (0, 'C4', 'L2', '15u 9A', 'Bourns SRP1265A-150M', 'SW12', 'BOOST12', ('C7', 'C8', 'C25', 'C26')),
    (48.5, 'C3', 'L1', '10u 10A', 'Bourns SRP1265A-100M', 'SW5', '+5V_PICO', ('C10', 'C11', 'C22', 'C23')),
):
    c1210(vin, '10u 50V', dx - 20.73, 91.9, 'VMAIN', 'GND', 'Murata GRM32ER71H106KA12L', up=False)
    coil(coil_, val, dx - 20.5, 70.2, out, sw, mpn)
    for c, x, y in zip(cs, (-32.2, -28.9, -32.2, -28.9), (72.3, 72.3, 66.8, 66.8)):
        c1210(c, '22u 25V', dx + x, y, *((out, 'GND') if y > 70 else ('GND', out)), 'Murata GRM32ER71E226KE15L')
# current limit of the lamp rail, set by R14 and R16 to 0.81 A (0.68 to 0.94 A): 24 lamps need 0.48 A, the plugs and ribbons behind it stand 1 A. R15 lets U4 try again about every second. The Pico switches the lamps with LAMP_EN, R36 keeps its pin safe when the 12 V are there before the 3.3 V
HS = ['IN LAMP_IN', 'DIAG_EN BOOST12', 'FAULT -', 'CL CL12', 'DELAY RETRY12', 'GND GND', 'OUT +12V', 'VS BOOST12']
w.part(
    'U4',
    'TPS1H200A',
    'HVSSOP8',
    'F',
    -9,
    66,
    [
        (
            str(k + 1),
            a.split()[0],
            None if a.split()[1] == '-' else a.split()[1],
            -9 + (-2.2 if k < 4 else 2.2),
            66 + (0.975 - 0.65 * k if k < 4 else -0.975 + 0.65 * (k - 4)),
            ('s', 1.4, 0.4),
        )
        for k, a in enumerate(HS)
    ]
    + [('9', 'EP', 'GND', -9, 66, ('s', 1.6, 1.9))],
    'Texas Instruments TPS1H200AQDGNRQ1',
    ('r', 3, 3),
)
# ---- 20 V for two haptic levers, each behind a limit of 0.22 A that nobody can program: 1.25 V of U6 or U7 over 5.6 ohm. D5 and D6 let nothing back.
# Q3 and Q4 close only when the Pico asks for it (LEV_EN1, LEV_EN2) and Q7 agrees: V20_OK comes from U3 and is high only with a 20 V contract.
# Q8 and Q9 hold an output only while it stands: one that stays below about 4 to 8 V for about 0.1 s switches itself off until the Pico asks again. C34 and C35 give it that time to rise
for i, k, y, yr in ((1, -1, 55, 46.5), (2, 1, 53, 61.5)):
    x = 17 * k
    LV, LO, LA, OUT = f'LV{i}', f'LO{i}', f'LA{i}', f'LEVER{i}'
    w.part(
        f'U{5 + i}',
        'LM317',
        'D2PAK3',
        'F',
        x,
        y,
        [(n, m, t, x - k * 7.65, y + k * d, ('s', 4.6, 1.1)) for n, m, t, d in (('1', 'ADJ', LA, 2.54), ('3', 'IN', LV, -2.54))]  # the leg in the middle is cut off
        + [('4', 'TAB', LO, x + k * 1.5, y, ('s', 9.4, 10.8))],
        'onsemi LM317D2TR4G',
        ('r', 15.2, 10.3),
    )
    pair(f'R{22 + i}', '5R6 1% 1W', 'R_2512', k * 18.0, yr, LA if k < 0 else LO, LO if k < 0 else LA, 2.9625, (1.225, 3.35), 'UNI-ROYAL 25121WF560KT4E', (6.3, 3.2))
    sot(f'Q{2 + i}', 'SI2309CDS', *((-4.6, 59.4), (3.8, 48.6))[i - 1], [('G', f'LG{i}'), ('S', 'VMAIN'), ('D', LV)], 'Vishay SI2309CDS-T1-GE3')
    gx = (3.0, 7.4)[i - 1]  # one column per lever: switch, latch, its resistor and its capacitor
    sot(f'Q{4 + i}', 'BSS138P', gx, 66.4, [('G', f'LEV_EN{i}'), ('S', f'LS{i}'), ('D', f'LD{i}')], 'Nexperia BSS138P')
    sot(f'Q{7 + i}', 'BSS138P', gx, 62.6, [('G', f'LEV_G{i}'), ('S', 'LEV_COM'), ('D', f'LS{i}')], 'Nexperia BSS138P')
    two(w, f'R{36 + i}', '100k', 'F', gx, 59.9, f'LEV_G{i}', f'LEV_OK{i}')
    two(w, f'C{33 + i}', '1u 50V', 'F', gx, 57.8, f'LEV_G{i}', f'LEV_EN{i}', 0, 'C_0805')
    pair(f'D{4 + i}', 'SS14', 'SMA', k * 29.4, 46.6, LA, OUT, k * 2.0, (2.5, 1.8), 'Vishay SS14-E3/61T', (4.3, 2.6), ('A', 'K'))
    pair(f'D{6 + i}', 'SMBJ24A', 'SMB', k * 29.4, 50.0, 'GND', OUT, k * 2.15, (2.5, 2.3), 'Littelfuse SMBJ24A', (4.5, 3.6), ('A', 'K'))  # surge of a long lever cable, right at its plug
    fit(f'J{4 + i}', f'LEVER {i}', k, 57, OUT)
sot('Q7', 'BSS138P', 11.0, 62.6, [('G', 'V20_OK'), ('S', 'GND'), ('D', 'LEV_COM')], 'Nexperia BSS138P')
# more signals than the cable to the main board has wires: U8 at 0x38 switches the levers and reports their outputs, the 20 V and a computer at J4. All its pins are inputs at power-up, R21 and R22 keep the levers off
IO = ['A0 GND', 'A1 GND', 'A2 GND', 'P0 LEV_EN1', 'P1 LEV_EN2', 'P2 LEV_OK1', 'P3 LEV_OK2', 'GND GND', 'P4 USB_OK', 'P5 V20_OK', 'P6 GND', 'P7 GND', 'INT -', 'SCL SCL0', 'SDA SDA0', 'VCC +3V3']
w.part(
    'U8',
    'TCA9534A',
    'TSSOP16',
    'F',
    2.5,
    77,
    [
        (str(k + 1), a.split()[0], None if a.split()[1] == '-' else a.split()[1], 2.5 + (-2.8625 if k < 8 else 2.8625), 77 + (2.275 - 0.65 * k if k < 8 else -2.275 + 0.65 * (k - 8)), ('s', 1.475, 0.4))
        for k, a in enumerate(IO)
    ],
    'Texas Instruments TCA9534APWR',
    ('r', 4.4, 5.0),
)
# ---- computer: only data. Its 5 V feed nothing, U8 reads them so that the Pico drives the data lines only while a computer is there
usbc('J4', 'DATA', 20.95, {'GND': 'GND', 'VBUS': 'USB_5V', 'CC1': 'USB_CC1', 'CC2': 'USB_CC2', 'D+': 'D+', 'D-': 'D-'})
w.part(
    'U5',
    'USBLC6-2',
    'SOT23-6',
    'F',
    21,
    94.8,
    [
        (p, nm, t, 21 + x, 94.8 + y, ('s', 1.0, 0.6))
        for p, nm, t, x, y in (
            ('1', 'IO1', 'D+', -1.25, 0.95),
            ('2', 'GND', 'GND', -1.25, 0),
            ('3', 'IO2', 'D-', -1.25, -0.95),
            ('4', 'IO2', 'D-', 1.25, -0.95),
            ('5', 'VBUS', 'USB_CLAMP', 1.25, 0),  # its clamp on a capacitor of its own, not on the 5 V of the computer
            ('6', 'IO1', 'D+', 1.25, 0.95),
        )
    ],
    'STMicroelectronics USBLC6-2SC6Y',
)
for a in [
    ('R1', '470', 'VBUS', 'VS_RC', 8.0, 90.2),
    ('R2', '1k', 'VBUS_VS', 'VS_RC', 8.0, 88.1),
    ('R3', '68k 1%', 'VBUS', 'VBUS_SENSE', -3.4, 50.6),
    ('R4', '10k 1%', 'GND', 'VBUS_SENSE', -3.4, 48.5),
    ('R5', '100k', 'PWR_G', 'VBUS', -19.4, 101.6),
    ('R6', '22k', 'PWR_EN', 'PWR_G', -24.6, 102.6),
    ('R7', '130k 1%', 'EN12', 'VMAIN', -27.6, 88.6),
    ('R8', '10k 1%', 'EN12', 'GND', -27.6, 86.5),
    ('R9', '100k 1%', 'BOOST12', 'FB12', -29.6, 81.2),
    ('R10', '9k09 1%', 'GND', 'FB12', -29.6, 79.1),
    ('R12', '100k 1%', '+5V_PICO', 'FB5', 18.7, 81.2),
    ('R13', '24k9 1%', 'GND', 'FB5', 18.7, 79.1),
    ('R14', '3k3', 'GND', 'CL12', -11.2, 63.0),
    ('R16', '10k 1%', 'GND', 'CL12', -11.2, 60.9),
    ('R15', '100k', 'RETRY12', 'BOOST12', -6.4, 63.0),
    ('R17', '47k 1%', 'VCC12', 'V20_OK', -28.6, 84.3),  # to the 5 V of U3 itself: its output must never stand above its input
    ('R35', '100k', 'V20_OK', 'GND', 11.0, 59.9),
    ('R36', '4k7', 'LAMP_EN', 'LAMP_IN', -10.8, 75.1),
    ('R18', '4k7', 'LAMP_EN', 'GND', -10.8, 73.0),
    ('R19', '47k 1%', 'LG1', 'VMAIN', -0.8, 60.4),
    ('R20', '22k', 'LG1', 'LD1', -0.8, 62.5),
    ('R21', '10k', 'LEV_EN1', 'GND', 2.4, 70.6),
    ('R22', '10k', 'LEV_EN2', 'GND', 6.4, 70.6),
    ('R27', '47k 1%', 'LG2', 'VMAIN', 3.8, 51.9),
    ('R28', '22k', 'LG2', 'LD2', 3.8, 56.1),
    ('R25', '43k 1%', 'LEVER1', 'LEV_OK1', -27.4, 44.0),
    ('R26', '10k 1%', 'GND', 'LEV_OK1', -23.0, 43.0),
    ('R29', '43k 1%', 'LEV_OK2', 'LEVER2', 27.4, 44.0),
    ('R30', '10k 1%', 'LEV_OK2', 'GND', 25.6, 41.9),
    ('R31', '5k1 1%', 'USB_CC1', 'GND', 27.0, 97.4),
    ('R32', '5k1 1%', 'GND', 'USB_CC2', 15.8, 97.4),
    ('R33', '10k 1%', 'USB_OK', 'USB_5V', 15.8, 95.3),
    ('R34', '22k', 'USB_OK', 'GND', 15.8, 93.2),
]:
    two(w, a[0], a[1], 'F', a[4], a[5], a[2], a[3])
for a in [
    ('C1', '1u 50V', 'GND', 'V2V7', -0.2, 93.2, 0),
    ('C2', '1u 50V', 'V1V2', 'GND', 4.9, 93.2, 0),
    ('C14', '100n', 'GND', '+3V3', 4.9, 95.2, 0),
    ('C15', '1u 50V', 'GND', 'VBUS', -2.2, 90.9, 0),
    ('C20', '1u 50V', 'GND', 'VS_RC', 8.0, 86.0, 0),
    ('C18', '100n', 'PWR_G', 'VBUS', -19.4, 103.7, 0),
    ('C19', '10n', 'VMAIN', 'PWR_G', -24.6, 104.7, 0),
    ('C16', '100n', 'GND', 'VBUS_SENSE', -3.4, 46.4, 0),
    ('C5', '220n', 'VMAIN', 'GND', -20.73, 88.7, 0),
    ('C24', '220n', 'VMAIN', 'GND', 27.77, 88.7, 0),
    ('C6', '1u 50V', 'GND', 'VCC12', -26.6, 79.2, 90),
    ('C21', '1u 50V', 'GND', 'VCC5', 21.9, 79.2, 90),
    ('C9', '100n', 'SW12', 'BOOT12', -22.6, 78.4, 0),
    ('C12', '100n', 'SW5', 'BOOT5', 25.9, 78.4, 0),
    ('C17', '100n', 'BOOST12', 'GND', -4.6, 69.9, 0),
    ('C27', '1u 50V', 'LV1', 'GND', -4.6, 55.6, 0),
    ('C29', '1u 50V', 'GND', 'LV2', 9.6, 46.9, 0),
    ('C28', '2u2 25V', 'GND', 'USB_5V', 27.0, 95.3, 0),
    ('C31', '100n', 'GND', 'USB_CLAMP', 24.0, 93.8, 90),
    ('C32', '10n', 'LG1', 'VMAIN', -0.8, 58.3, 0),  # C32 and C33: a fast edge at VMAIN does not open the switch of a lever
    ('C33', '10n', 'LG2', 'VMAIN', 3.8, 54.0, 0),
    ('C36', '10n', 'GND', 'EN12', -31.2, 86.5, 0),
    ('C30', '100n', '+3V3', 'GND', 5.4, 81.2, 0),
]:
    two(w, a[0], a[1], 'F', a[4], a[5], a[2], a[3], a[6], 'C_0805')
row(w, 'J2', 'TO MAIN', 'JST_B10B_PH', 'F', [(-9 + 2 * i, 41.6) for i in range(10)], PW, 'JST B10B-PH-K-S')
row(w, 'J3', 'TO PICO', 'JST_B4B_PH', 'F', [(14.6 + 2 * i, 41.6) for i in range(4)], [('GND', 'GND'), ('D-', 'D-'), ('D+', 'D+'), ('GND', 'GND')], 'JST B4B-PH-K-S')
# ground pins next to the pad under their chip go straight to it
w.ties += [
    (0.1, 86.8, 1.1, 86.8),
    (2.3, 86.1, 2.3, 87.1),
    (3.3, 86.1, 3.3, 87.1),
    (4.0, 86.8, 3.0, 86.8),
    (-6.8, 65.675, -9, 65.675),
    (-9, 66, -9, 68.0, 1.0),
]
w.vias += [('GND', -9, 68.0)]
w.tied |= {'U1.6', 'U1.25', 'U4.6', 'U4.9'}
w.solid |= {tuple(k.split('.')) for k in w.tied} | {('U1', k) for k in ('10', '12', '13')}
w.holes = [(x, y, 2.4) for x in (-30.8, 30.8) for y in (41.0, 101.5)]
w.solid |= {(j, k) for j in ('J1', 'J4') for k in ('A1', 'B1')} | {('U5', '2'), ('C15', '1'), ('C1', '1'), ('C2', '2'), ('Q7', '2'), ('J2', '3'), ('J2', '5')} | {('U8', k) for k in ('1', '2', '3', '8', '11', '12')}
for n_ in {p[2] for q in w.parts for p in q['pads']} - {None, 'GND'}:  # no tracks under the shells of the two sockets, only the data lines cross right behind their legs
    w.away.setdefault(n_, []).extend((x - 4.4, 102.6 if n_ in ('D+', 'D-') else 100.85, x + 4.4, 107.5) for x in (0.05, 20.95))
w.zones = [
    ('VBUS_IN', 'F', -9.6, 96.4, -2.1, 99.3),
    ('VBUS', 'F', -23.3, 95.0, -14.5, 98.7),
    ('VMAIN', 'F', -30.2, 90.6, -26.7, 100.0),
    ('VMAIN', 'F', -30.2, 90.6, -21.6, 93.2),
    ('VMAIN', 'F', -22.4, 88.0, -21.2, 93.2),
    ('VMAIN', 'F', -21.95, 85.9, -21.08, 88.8),
    ('VMAIN', 'F', 26.1, 88.0, 27.3, 93.2),
    ('VMAIN', 'F', 26.55, 85.9, 27.42, 88.8),
]
for dx, sw, out in ((0, 'SW12', 'BOOST12'), (48.5, 'SW5', '+5V_PICO')):
    w.zones += [  # the output leaves its coil pad at the left and the right end: no copper between the two pads of a coil
        (sw, 'F', dx - 20.7, 76.0, dx - 18.2, 82.1),
        (out, 'F', dx - 33.5, 67.6, dx - 26.9, 71.5),
        (out, 'F', dx - 27.0, 63.2, dx - 22.0, 71.5),
    ]
w.zones += [
    ('BOOST12', 'F', -18.5, 63.2, -16.5, 70.6),
    ('BOOST12', 'F', -18.5, 69.3, -5.0, 70.6),
    ('BOOST12', 'F', -7.4, 66.8, -5.0, 70.6),
    ('+12V', 'F', -7.4, 66.15, -0.8, 66.5),
    ('+12V', 'F', -5.8, 64.6, -0.8, 66.5),
]
for i, k, y in ((1, -1, 55), (2, 1, 53)):  # copper on both sides takes the heat of the limiters: 0.5 W with a lever at work, 4 W in a short circuit until their own thermal protection acts
    a, z = sorted((k * 13.2, k * 24.9))
    top = y + (6.9 if i == 1 else 6.6)
    w.zones += [(f'LO{i}', l, a, y - 5.7, z, top) for l in 'FB']
    w.vias += [(f'LO{i}', k * u, top - 0.75) for u in (15.0, 17.0, 19.0, 21.0, 23.0)] + [(f'LO{i}', k * 24.15, y + v) for v in (-4, -2, 0, 2, 4)]
# ------------------------------------------------------------------ haptic: driver and processor of a motor lever, seen from above. It lies on the floor of the module with x = u, y = -93 + v: SERVICE and the number of the module look to the rear, where the hand comes in, the plugs of both sensors stand at the front, BUS at the right wall, 20 V and MOTOR at the left
# 1 oz copper only: the legs of U1 stand 0.4 mm apart
h = Board('haptic', -32, -22, 32, 22, 'Lever module, haptic board')
h.ws, h.wp, h.clr, h.via, h.drill, h.limit, h.ring = 0.2, 0.5, 0.15, 0.6, 0.3, 0.15, 0.15
h.mask = 0
h.inner = {'In1': 'G2L', 'In2': 'G3L'}  # two layers cut the ground under the processor into islands
h.tidy, h.viac, h.pour = 0.5, 60, 0.2
h.holes = [(x, y, 2.4) for x in (-28, 28) for y in (-18, 18)]


TINY = {  # order numbers of the 0402 parts by footprint and value
    ('R_0402', '27'): 'UNI-ROYAL 0402WGF270JTCE',
    ('R_0402', '33'): 'UNI-ROYAL 0402WGF330JTCE',
    ('R_0402', '200'): 'UNI-ROYAL 0402WGF2000TCE',
    ('R_0402', '1k'): 'UNI-ROYAL 0402WGF1001TCE',
    ('R_0402', '2k2'): 'UNI-ROYAL 0402WGF2201TCE',
    ('R_0402', '5k1'): 'UNI-ROYAL 0402WGF5101TCE',
    ('R_0402', '10k'): 'UNI-ROYAL 0402WGF1002TCE',
    ('R_0402', '47k'): 'UNI-ROYAL 0402WGF4702TCE',
    ('R_0402', '82k'): 'UNI-ROYAL 0402WGF8202TCE',
    ('R_0402', '100k'): 'UNI-ROYAL 0402WGF1003TCE',
    ('C_0402', '10p'): 'Samsung CL05C100JB5NNNC',
    ('C_0402', '15p'): 'Samsung CL05C150JB5NNNC',
    ('C_0402', '1n'): 'Murata GRM155R71H102KA01D',
    ('C_0402', '10n'): 'Murata GRM155R71H103KA88D',
    ('C_0402', '47n'): 'Samsung CL05B473KO5NNNC',
    ('C_0402', '100n'): 'Samsung CL05B104KB54PNC',
    ('C_0402', '1u'): 'Samsung CL05A105KA5NQNC',
    ('C_0402', '4u7'): 'Samsung CL05A475MQ5NRNC',
}


def small(b, ref, val, x, y, a, c, rot=0, fp='R_0402', mpn=''):  # pad 1 left or below
    d, s = {'R_0402': (0.51, (0.54, 0.64)), 'C_0402': (0.51, (0.54, 0.64)), 'LED_0603': (0.7875, (0.875, 0.95)), 'SOD123F': (1.4, (1.1, 1.1)), 'R_1206': (1.4625, (1.125, 1.75)), 'PTC_1206': (1.4625, (1.125, 1.75)), 'B3U': (1.7, (0.9, 1.7))}[fp]
    mpn = mpn or TINY[fp, val]
    k = {'LED_0603': ('K', 'A'), 'SOD123F': ('K', 'A')}.get(fp, ('1', '2'))
    dx, dy = {0: (d, 0), 90: (0, d), 180: (-d, 0), 270: (0, -d)}[rot]
    b.part(ref, val, fp, 'F', x, y, [('1', k[0], a, x - dx, y - dy, ('s', *(s if not dy else s[::-1]))), ('2', k[1], c, x + dx, y + dy, ('s', *(s if not dy else s[::-1])))], mpn, {'B3U': ('r', 3.0, 2.5)}.get(fp))


def spun(b, ref, val, fp, x, y, rot, pads, mpn, outline=None):  # pads as drawn at 0 degrees, turned counter-clockwise by rot
    c, s_ = {0: (1, 0), 90: (0, 1), 180: (-1, 0), 270: (0, -1)}[rot]
    o = outline if rot in (0, 180) or not outline else ('r', outline[2], outline[1])
    b.part(ref, val, fp, 'F', x, y, [(n_, nm, t, round(x + c * u - s_ * v, 4), round(y + s_ * u + c * v, 4), k if k[0] == 't' or rot in (0, 180) else ('s', k[2], k[1])) for n_, nm, t, u, v, k in pads], mpn, outline and o)


def qfn(names, pitch, r, size):  # square chip, pin 1 at the top of the left side: number, name, net, place, pad
    n4, o = len(names) // 4, []
    for i, a in enumerate(names):
        nm, t = a.split()
        s_, k = divmod(i, n4)
        e = round((n4 - 1) / 2 * pitch - pitch * k, 4)
        u, v = [(-r, e), (-e, -r), (r, -e), (e, r)][s_]
        o.append((str(i + 1), nm, None if t == '-' else t, u, v, ('s', *(size if s_ % 2 == 0 else size[::-1]))))
    return o


RP = (
    ['IOVDD +3V3', 'GP0 -', 'GP1 -', 'GP2 DRV_SCK', 'GP3 DRV_SDI', 'DVDD +1V1', 'GP4 DRV_SDO', 'GP5 DRV_CS', 'GP6 HB_BUS', 'GP7 HB_MOTOR', 'IOVDD +3V3', 'GP8 ADR0', 'GP9 ADR1', 'GP10 SEATED', 'GP11 -']
    + ['GP12 LEV_MISO', 'GP13 LEV_CS', 'GP14 LEV_SCK', 'GP15 LEV_SDI', 'IOVDD +3V3', 'XIN XIN', 'XOUT XOUT', 'DVDD +1V1', 'SWCLK -', 'SWDIO -', 'RUN RUN', 'GP16 MOT_MISO', 'GP17 MOT_CS', 'GP18 MOT_SCK', 'IOVDD +3V3']
    + ['GP19 MOT_SDI', 'GP20 SDA_H', 'GP21 SCL_H', 'GP22 -', 'GP23 -', 'GP24 -', 'GP25 LAMP', 'IOVDD +3V3', 'DVDD +1V1', 'GP26 VM_SENSE', 'GP27 I_SENSE', 'GP28 -', 'GP29 -', 'ADC_AVDD +3V3', 'IOVDD +3V3']
    + ['VREG_AVDD AVDD', 'VREG_PGND GND', 'VREG_LX LX', 'VREG_VIN +3V3', 'VREG_FB +1V1', 'USB_DM RP_DM', 'USB_DP RP_DP', 'USB_OTP_VDD +3V3', 'QSPI_IOVDD +3V3', 'SD3 QSPI_SD3', 'SCLK QSPI_CLK', 'SD0 QSPI_SD0', 'SD2 QSPI_SD2', 'SD1 QSPI_SD1', 'SS QSPI_SS']
)
UX, UY = 10.5, -3.5
LEG = 3.4625  # middle of its pads. They are 0.05 mm shorter at the inner end than in the data sheet, for 0.18 mm between two of them at a corner
# data sheet RP-008373, figure 148. No holes in the pad under the chip but nine small ones would carry its heat; it makes 0.05 W, so the ground comes in from the side
spun(h, 'U1', 'RP2350A', 'QFN60_7x7', UX, UY, 0, qfn(RP, 0.4, LEG, (0.825, 0.2)) + [('61', 'EP', 'GND', 0, 0, ('s', 3.4, 3.4))], 'Raspberry Pi RP2350A', ('r', 7, 7))
U = lambda u, v: (round(UX + u, 4), round(UY + v, 4))  # a place seen from the middle of U1
# ---- core supply as in Raspberry Pi's layout (RP-008280, figure 4), measured there: coil with its dot at the output, both capacitors under it, all large currents on the front
X = UX + 2.0
spun(h, 'L1', '3u3', 'L_0806', X, U(0, 7.5)[1], 0, [('1', '1', '+1V1', -0.7, 0, ('s', 0.7, 1.7)), ('2', '2', 'LX', 0.7, 0, ('s', 0.7, 1.7))], 'Abracon AOTA-B201610S3R3-101-T', ('r', 2.0, 1.6))
small(h, 'C7', '4u7', X, U(0, 5.85)[1], '+1V1', 'GND', 0, 'C_0402')
small(h, 'C6', '4u7', X, U(0, 4.85)[1], '+3V3', 'GND', 0, 'C_0402')
small(h, 'R3', '33', *U(4.3, 7.2), 'AVDD', '+3V3', 90)
small(h, 'C9', '4u7', *U(4.3, 5.2), 'GND', 'AVDD', 90, 'C_0402')
# one capacitor at every supply leg, 53 and 54 share one, as do 44 and 45
for r_, t, u, v, rot in (
    ('C12', '+3V3', -1.95, 6.71, 90),
    ('C13', '+3V3', -5.1, 2.8, 180),
    ('C8', '+1V1', -5.1, 0.9, 180),
    ('C15', '+3V3', -5.1, -1.35, 180),
    ('C18', '+3V3', -1.85, -5.9, 270),
    ('C16', '+3V3', 4.9, -4.9, 0),
    ('C14', '+3V3', 5.9, -0.9, 0),
    ('C11', '+1V1', 5.9, 0.0, 0),
    ('C17', '+3V3', 5.9, 3.3, 0),
):
    small(h, r_, '100n', *U(u, v), t, 'GND', rot, 'C_0402')
small(h, 'C10', '4u7', *U(0.95, -5.8), '+1V1', 'GND', 270, 'C_0402')
# ---- program memory: its legs in the order of U1, three on each side, so nothing crosses
FX, FY = U(-5.85, 9.79)
spun(h, 'U4', 'W25Q128JV', 'SOIC8_208', FX, FY, 90, [(str(i + 1), nm, t, -3.5875 if i < 4 else 3.5875, 1.905 - 1.27 * i if i < 4 else -1.905 + 1.27 * (i - 4), ('s', 1.625, 0.6)) for i, (nm, t) in enumerate((a.split() for a in ('CS QSPI_SS', 'IO1 QSPI_SD1', 'IO2 QSPI_SD2', 'GND GND', 'IO0 QSPI_SD0', 'CLK QSPI_CLK', 'IO3 QSPI_SD3', 'VCC +3V3')))], 'Winbond W25Q128JVSIQ', ('r', 5.3, 5.3))
small(h, 'C2', '100n', 1.6, 10.6, 'GND', '+3V3', 90, 'C_0402')
small(h, 'R1', '10k', 1.2, 2.6, 'QSPI_SS', '+3V3', 180)  # keeps the memory off until U1 drives the leg
small(h, 'R6', '1k', 1.6, 6.6, 'QSPI_SS', 'BOOT', 90)
# ---- crystal with the parts Raspberry Pi tested it with
spun(h, 'Y1', '12 MHz', 'XTAL_3225', *U(-0.1, -9.3), 0, [('1', 'XIN', 'XIN', -1.1, -0.85, ('s', 1.4, 1.2)), ('2', 'GND', 'GND', 1.1, -0.85, ('s', 1.4, 1.2)), ('3', 'XOUT', 'XTAL', 1.1, 0.85, ('s', 1.4, 1.2)), ('4', 'GND', 'GND', -1.1, 0.85, ('s', 1.4, 1.2))], 'Abracon ABM8-272-T3', ('r', 3.2, 2.5))
small(h, 'C3', '15p', *U(-1.2, -11.8), 'XIN', 'GND', 270, 'C_0402')
small(h, 'C4', '15p', *U(2.7, -8.45), 'XTAL', 'GND', 0, 'C_0402')
small(h, 'R2', '1k', *U(0.0, -6.0), 'XTAL', 'XOUT', 90)
# ---- service socket: feeds the 3.3 V on the bench, D2 lets nothing back
CX, CY = 11.25, 18.325
P_ = [('A1', 'GND', -3.2), ('A4', 'VBUS', -2.4), ('B8', 'SBU2', -1.75), ('A5', 'CC1', -1.25), ('B7', 'D-', -0.75), ('A6', 'D+', -0.25), ('A7', 'D-', 0.25), ('B6', 'D+', 0.75), ('A8', 'SBU1', 1.25), ('B5', 'CC2', 1.75), ('B4', 'VBUS', 2.4), ('B1', 'GND', 3.2)]
N_ = {'GND': 'GND', 'VBUS': 'USB_5V', 'CC1': 'CC1', 'CC2': 'CC2', 'D+': 'D+', 'D-': 'D-'}
h.part(
    'J5', 'SERVICE', 'GCT_USB4105', 'F', CX, CY,
    [(a, k, N_.get(k), CX - x, CY - (3.755 if abs(x) > 2 else 3.68), ('s', 0.6, 1.0) if abs(x) > 2 else ('s', 0.3, 1.15)) for a, k, x in P_]
    + [(f'S{i + 1}', 'SHELL', 'GND', CX + sx * 4.32, CY + y, ('t', 0.6, t + 0.6, (0.6, t, 1.2, t + 0.6))) for i, (sx, y, t) in enumerate([(1, -3.105, 1.7), (-1, -3.105, 1.7), (1, 1.075, 1.4), (-1, 1.075, 1.4)])],
    'GCT USB4105-GF-A', ('r', 8.94, 7.35),
)
h.pegs += [(CX + s_ * 2.89, CY - 2.605, 0.65) for s_ in (-1, 1)]
h.part('U5', 'USBLC6-2', 'SOT23-6', 'F', 11.2, 10.4, [(p, nm, t, 11.2 + x, 10.4 + y, ('s', 1.0, 0.6)) for p, nm, t, x, y in (('1', 'IO1', 'D+', -1.25, 0.95), ('2', 'GND', 'GND', -1.25, 0), ('3', 'IO2', 'D-', -1.25, -0.95), ('4', 'IO2', 'D-', 1.25, -0.95), ('5', 'VBUS', 'USB_5V', 1.25, 0), ('6', 'IO1', 'D+', 1.25, 0.95))], 'STMicroelectronics USBLC6-2SC6Y')
small(h, 'R7', '27', *U(-1.0, 6.41), 'RP_DP', 'D+', 90)
small(h, 'R8', '27', *U(-0.1, 6.41), 'RP_DM', 'D-', 90)
small(h, 'R9', '5k1', 14.6, 12.2, 'CC1', 'GND', 0)
small(h, 'R10', '5k1', 7.7, 12.7, 'CC2', 'GND', 180)
# ---- supply: 5 V of the ribbon (pin 9) behind a resettable fuse, or of the service socket, through one diode each. U3 holds processor and monostables in reset below 2.93 V and 0.2 s after
RX = 26.7
idc(h, 'J1', 'BUS', 'F', {**{2 * q - 1: (RX - 1.27, 3.58 - 2.54 * (q - 1)) for q in range(1, 6)}, **{2 * q: (RX + 1.27, 3.58 - 2.54 * (q - 1)) for q in range(1, 6)}})
j1 = h.parts[-1]
j1['pads'] = [(p[0], p[1], None if p[1] in ('12V', '3V3') else p[2], *p[3:]) for p in j1['pads']]  # the 12 V and the 3.3 V of the ribbon only pass by
small(h, 'F1', '350mA', 23.9, -13.3, 'V5_F', '+5V_PICO', 0, 'PTC_1206', 'Bel Fuse 0ZCJ0035AF2E')
small(h, 'D1', 'PMEG3010EH', 19.6, -13.3, 'V5', 'V5_F', 0, 'SOD123F', 'Nexperia PMEG3010EH')
small(h, 'D2', 'PMEG3010EH', 19.4, 8.0, 'V5', 'USB_5V', 90, 'SOD123F', 'Nexperia PMEG3010EH')
two(h, 'C1', '10u 25V', 'F', 17.7, -10.4, 'V5', 'GND', 90, 'C_0805')
two(h, 'C5', '10u 25V', 'F', 20.2, -6.95, 'GND', '+3V3', 0, 'C_0805')
spun(h, 'U2', 'TLV75533', 'SOT23-5', 20.4, -10.0, 0, [('1', 'IN', 'V5', -1.25, 0.95, ('s', 1.0, 0.6)), ('2', 'GND', 'GND', -1.25, 0, ('s', 1.0, 0.6)), ('3', 'EN', 'V5', -1.25, -0.95, ('s', 1.0, 0.6)), ('4', 'NC', None, 1.25, -0.95, ('s', 1.0, 0.6)), ('5', 'OUT', '+3V3', 1.25, 0.95, ('s', 1.0, 0.6))], 'Texas Instruments TLV75533PDBVR')
S23 = lambda a, b_, c_: [('1', *a, -0.95, -1.05, ('s', 0.9, 1.1)), ('2', *b_, 0.95, -1.05, ('s', 0.9, 1.1)), ('3', *c_, 0, 1.05, ('s', 0.9, 1.1))]
spun(h, 'U3', 'TLV803S', 'SOT23', 23.4, 11.6, 0, S23(('GND', 'GND'), ('RESET', 'RUN'), ('VDD', '+3V3')), 'Texas Instruments TLV803SDBZR')
small(h, 'R4', '10k', 23.4, 14.4, 'RUN', '+3V3', 0)
small(h, 'S1', 'BOOT', 20.6, 19.6, 'BOOT', 'GND', 0, 'B3U', 'Omron B3U-1000P')
small(h, 'S2', 'RESET', 20.6, 16.4, 'RUN', 'GND', 0, 'B3U', 'Omron B3U-1000P')
small(h, 'D4', 'STATE', 17.1, 5.4, 'GND', 'LAMP_R', 0, 'LED_0603', 'Lite-On LTST-C191KGKT')
small(h, 'R5', '1k', 17.2, 4.0, 'LAMP', 'LAMP_R', 0)
# ---- bus: Q1 and Q2 join the board to the ribbon only while the second half of U6 hears the heartbeat. Drain at the ribbon: the diode inside then never lets a line that hangs low on this side, or a board without power, pull the ribbon down
for q_, s_, y in (('Q1', 'SDA', -3.9), ('Q2', 'SCL', -0.6)):
    spun(h, q_, 'NX3020NAK', 'SOT23', 20.2, y, 270, S23(('G', 'BUS_ON'), ('S', s_ + '_H'), ('D', s_)), 'Nexperia NX3020NAK')
small(h, 'R11', '10k', 17.5, -6.9, 'SDA_H', '+3V3', 270)
small(h, 'R12', '10k', 18.0, 0.9, 'SCL_H', '+3V3', 90)
small(h, 'R13', '100k', 20.2, 1.8, 'BUS_ON', 'GND', 0)
# ---- socket of the driver module (Watterott SilentStepStick TMC5160 v1.5, board file of the maker): from above, EN and VM at the front, the logic row to the processor
MX, MY = -7.65, -5.71
LG = ['EN EN_M', 'SDI SDI_M', 'SCK SCK_M', 'CS CS_M', 'SDO SDO_M', 'DCO -', 'STEP STEP_M', 'DIR STEP_M']
PW_ = ['VM VM', 'GND DGND', 'M2B COIL_B-', 'M2A COIL_B+', 'M1A COIL_A-', 'M1B COIL_A+', 'VIO VIO', 'GND2 SEAT']  # in the order of the plug, so no track crosses. M2 is coil A of the chip, M1 its coil B: the motor turns the same way as with A on A, a quarter of an electrical turn ahead
for r_, v_, x, L in (('J6', 'DRIVER', MX + 6.35, LG), ('J7', 'DRIVER VM', MX - 6.35, PW_)):
    pts = [(x, MY - 8.89 + 2.54 * i) for i in range(8)]
    row(h, r_, v_, 'SSW_108', 'F', pts, [(a.split()[0], None if a.split()[1] == '-' else a.split()[1]) for a in L], 'Samtec SSW-108-01-G-S', 1.02, 1.7, ('r', 2.54, 20.32))
small(h, 'R14', '10k', 1.0, -14.6, 'EN_M', '+3V3', 0)  # off while nothing drives it
small(h, 'R15', '10k', 1.0, -11.0, 'CS_M', '+3V3', 0)
# 1 k in every logic line: without the 20 V D5 pulls VIO down below the lines, a module turned round shorts them, and with an open ground contact (J7.2) the module would find its ground through them. STEP and DIR too, or their diodes hold the module near ground and SEAT never sees the open contact
small(h, 'R30', '1k', -3.7, -13.2, 'DRV_EN', 'EN_M', 0)
small(h, 'R31', '1k', 0.95, -12.06, 'SDI_M', 'DRV_SDI', 0)
small(h, 'R32', '1k', 0.95, -9.52, 'SCK_M', 'DRV_SCK', 0)
small(h, 'R33', '1k', 1.2, -4.9, 'CS_M', 'DRV_CS', 0)
small(h, 'R34', '1k', 1.0, -2.75, 'SDO_M', 'DRV_SDO', 0)
small(h, 'R35', '1k', 1.0, 0.64, 'STEP_M', 'GND', 0)
two(h, 'R16', '150', 'F', -10.9, -0.4, 'VIO', '+3V3')  # a module one place off shorts this pin: the 3.3 V stay up and the resistor stays cool
small(h, 'D5', 'PMEG4010EH', -20.6, 3.4, 'VM', 'VIO', 0, 'SOD123F', 'Nexperia PMEG4010EH')  # asked for by the maker of the module: VIO never stands far above VM
small(h, 'R17', '2k2', -10.8, 3.18, 'SEAT', '+3V3', 0)  # strong enough for the leakage of a warm D6
# an open ground contact (J7.2) leaves the module only its second ground pin: D6 carries the current of the coils back through it (up to 0.9 A for less than a millisecond) and keeps SEAT under 7 V, haptic_calc.py
spun(h, 'D6', '1SMA5918B', 'SMA', -16.4, 6.9, 180, [('1', 'K', 'SEAT', -2.0, 0, ('s', 2.5, 1.8)), ('2', 'A', 'GND', 2.0, 0, ('s', 2.5, 1.8))], 'onsemi 1SMA5918BT3G', ('r', 4.3, 2.6))
wire(h, 'SEAT', 'F', 0.8, 'D6.1', (-14.0, 6.5), 'J7.8')
for x_ in (-18.9, -17.9):
    wire(h, 'GND', 'F', 0.6, (x_, 6.9), (x_, 8.3))
    h.vias.append(('GND', x_, 8.3))
small(h, 'R36', '2k2', -10.8, 2.0, 'SEAT', 'SEATED', 0)  # not more: the pull-up inside U1 and its leakage (erratum E9) lift the low level
# ---- two monostables of 2.2 ms. First half: EN low only while GP7 beats. Second half: the bus only while GP6 beats. Both reset by RUN
hc = ['1A GND', '1B HB_MOTOR', '1RD RUN', '1Q/ DRV_EN', '2Q BUS_ON', '2C GND', '2RC RC_BUS', 'GND GND', '2A GND', '2B HB_BUS', '2RD RUN', '2Q/ -', '1Q -', '1C GND', '1RC RC_MOTOR', 'VCC +3V3']
spun(h, 'U6', '74HC123', 'SOIC16', MX, MY - 0.8, 180, [(str(i + 1), a.split()[0], None if a.split()[1] == '-' else a.split()[1], -2.475 if i < 8 else 2.475, 4.445 - 1.27 * i if i < 8 else -4.445 + 1.27 * (i - 8), ('s', 1.95, 0.6)) for i, a in enumerate(hc)], 'Nexperia 74HC123D', ('r', 3.9, 9.9))
small(h, 'C20', '100n', MX - 2.4, -12.9, '+3V3', 'GND', 180, 'C_0402')
small(h, 'R18', '100k', -9.6, -14.9, 'RC_MOTOR', '+3V3', 180)
small(h, 'C21', '47n', -6.6, -14.9, 'RC_MOTOR', 'GND', 0, 'C_0402')
small(h, 'R19', '100k', -6.4, 1.0, 'RC_BUS', '+3V3', 0)
small(h, 'C22', '47n', -6.4, 2.2, 'RC_BUS', 'GND', 0, 'C_0402')
# ---- number of the module: closed to ground, the pull-ups are those inside U1
h.part('SW1', 'MODULE NO', 'OMRON_A6T_2', 'F', -20.2, 16.0, [(p, nm, t, -20.2 + x, 16.0 + y, T(0.9, 1.7)) for p, nm, t, x, y in (('1', '1', 'ADR0', 3.81, -1.27), ('2', '2', 'ADR1', 3.81, 1.27), ('3', 'ON2', 'GND', -3.81, 1.27), ('4', 'ON1', 'GND', -3.81, -1.27))], 'Omron A6T-2104', ('r', 6.2, 6.02))
# ---- 20 V: Q4 closes only while Q3 finds the second ground pin of the module at ground and the 3.3 V are there. D3 takes what the hand puts in, through Q4 or the diode inside it. It stands before Q4, so a turned 20 V cable never pulls VM below ground. C24 and the capacitor of the module are the whole store
def fit2(ref, val, x, y, nets, mpn, fp):  # upright Micro-Fit, pin 1 at the top, the latch at the left. x: line of the pins, y: middle
    n_ = len(nets)
    spun(h, ref, val, fp, x - 0.415, y, 270, [(str(i + 1), nm, t, 3 * (i - (n_ - 1) / 2), 0.415, T(1.02, 1.7)) for i, (nm, t) in enumerate(nets)], mpn, ('r', 3 * n_ + 3.65, 5.77))
    h.pegs.extend((x + 1.96, y + s_ * (n_ + 1) * 1.5, 1.27) for s_ in (-1, 1))


fit2('J2', '20 V', -27.5, 6.5, [('20V', 'LEVER'), ('GND', 'GND')], 'Molex 43650-0215', 'MOLEX_43650_0215')
fit2('J8', 'MOTOR', -20.5, MY, [('A+', 'COIL_A+'), ('A-', 'COIL_A-'), ('B+', 'COIL_B+'), ('B-', 'COIL_B-')], 'Molex 43650-0415', 'MOLEX_43650_0415')
spun(h, 'Q4', 'SI2309CDS', 'SOT23', -27.6, -2.3, 180, S23(('G', 'SW_G'), ('S', 'LEVER'), ('D', 'VM')), 'Vishay SI2309CDS-T1-GE3')
spun(h, 'Q3', 'BSS138P', 'SOT23', -10.2, 6.2, 180, S23(('G', '+3V3'), ('S', 'SEAT'), ('D', 'SW_D')), 'Nexperia BSS138P')
small(h, 'R22', '47k', -27.6, -0.1, 'LEVER', 'SW_G', 0)
small(h, 'C23', '10n', -27.6, 0.95, 'LEVER', 'SW_G', 0, 'C_0402')
small(h, 'R23', '47k', -25.2, -0.9, 'SW_D', 'SW_G', 90)
small(h, 'C25', '100n', -30.9, -0.9, 'GND', 'LEVER', 90, 'C_0402')
spun(h, 'D3', 'SMBJ20A', 'SMB', -29.0, -9.0, 270, [('1', 'K', 'LEVER', -2.15, 0, ('s', 2.5, 2.3)), ('2', 'A', 'GND', 2.15, 0, ('s', 2.5, 2.3))], 'Littelfuse SMBJ20A', ('r', 4.5, 3.6))
spun(h, 'C24', '10u 50V', 'C_1210', -25.6, -8.3, 270, [('1', '1', 'VM', -1.5, 0, ('s', 1.25, 2.7)), ('2', '2', 'GND', 1.5, 0, ('s', 1.25, 2.7))], 'Murata GRM32ER71H106KA12L', ('r', 3.2, 2.5))
small(h, 'R24', '0R33 1%', -16.6, -13.6, 'GND', 'DGND', 90, 'R_1206', 'Yageo RL1206FR-070R33L')
small(h, 'R25', '1k', -8.6, -17.6, 'DGND', 'I_SENSE', 0)
small(h, 'C26', '100n', *U(5.9, 2.2), 'I_SENSE', 'GND', 0, 'C_0402')
small(h, 'R26', '82k', -14.6, -17.6, 'VM', 'VM_SENSE', 0)
small(h, 'R27', '10k', -11.6, -17.6, 'VM_SENSE', 'GND', 0)
small(h, 'C27', '1n', *U(5.9, 1.1), 'VM_SENSE', 'GND', 0, 'C_0402')
# ---- angle sensors at the edge. The filters of the data line stand at the processor, those of the clock and of the answer at the sensor (MA600A data sheet, figure 47)
SPI = lambda k: [('3V3', '+3V3'), ('GND', 'GND'), ('CS', k + '_CS'), ('SCK', k + '_SCK'), ('MISO', k + '_MISO'), ('MOSI', k + '_MOSI')]
for r_, v_, x, k_ in (('J3', 'LEVER SENSOR', 3.3, 'LEV'), ('J4', 'MOTOR SENSOR', 17.8, 'MOT')):
    spun(h, r_, v_, 'BM06B_GHS', x, -18.375, 0, [(str(i + 1), nm, t, -3.125 + 1.25 * i, -2.325, ('s', 0.6, 1.7)) for i, (nm, t) in enumerate(SPI(k_))] + [(f'S{i + 1}', 'TAB', 'GND', sx * 4.975, 1.025, ('s', 1.0, 2.8)) for i, sx in enumerate((-1, 1))], 'JST BM06B-GHS-TBT', ('r', 10.75, 4.25))
small(h, 'R28', '200', 7.2, -13.0, 'LEV_MOSI', 'LEV_SDI', 90)
small(h, 'C28', '10p', 6.69, -15.2, 'LEV_MOSI', 'GND', 180, 'C_0402')
small(h, 'R29', '200', 15.5, -11.4, 'MOT_MOSI', 'MOT_SDI', 90)
small(h, 'C29', '10p', 16.15, -13.7, 'MOT_MOSI', 'GND', 0, 'C_0402')
# ---- tracks of the processor drawn by hand. Above the chip 0.15 mm wide, all bent at 45 degrees, each 0.03 mm later than its left neighbour: that keeps 0.15 mm between them
def fine(net, x, k, *pts, w=0.15):  # from the leg at x up, then through points seen from U1
    wire(h, net, 'F', w, U(x, LEG), U(x, 3.9 + 0.03 * k), *[U(*p) for p in pts])


fine('QSPI_SS', -2.8, 0, (-3.1, 4.2), (-7.4, 4.2), (-7.755, 4.555), (-7.755, 6.2))
fine('QSPI_SD1', -2.4, 1, (-3.07, 4.6), (-6.13, 4.6), (-6.485, 4.955), (-6.485, 6.2))
fine('QSPI_SD2', -2.0, 2, (-3.04, 5.0), (-4.86, 5.0), (-5.215, 5.355), (-5.215, 6.2))
fine('QSPI_SD0', -1.6, 3, (-3.35, 5.74), (-3.35, 13.0), (-3.725, 13.375), (-3.945, 13.375))
fine('QSPI_CLK', -1.2, 4, (-2.95, 5.77), (-2.95, 14.2), (-3.25, 14.5), (-4.915, 14.5), (-5.215, 14.2), (-5.215, 13.375))
fine('QSPI_SD3', -0.8, 5, (-2.55, 5.8), (-2.55, 14.6), (-2.85, 14.9), (-6.185, 14.9), (-6.485, 14.6), (-6.485, 13.375))
fine('+3V3', -0.4, 6, (-1.95, 5.63), (-1.95, 6.2))
fine('RP_DP', 0.4, 8, (-1.0, 5.54), (-1.0, 5.9))
fine('RP_DM', 0.8, 9, (-0.1, 5.07), (-0.1, 5.9))
fine('+1V1', 1.2, 10, (0.93, 4.47), (0.93, 5.85), (1.49, 5.85))
wire(h, 'LX', 'F', 0.18, U(2.0, LEG), U(2.0, 6.4), U(2.7, 7.1), U(2.7, 7.5))
wire(h, '+3V3', 'F', 0.2, U(1.6, LEG), U(1.6, 4.4), U(1.49, 4.85))
wire(h, 'GND', 'F', 0.2, U(2.4, LEG), U(2.4, 4.4), U(2.51, 4.85))
wire(h, 'GND', 'F', 0.5, U(2.51, 4.85), U(2.51, 5.85))
wire(h, 'GND', 'F', 0.4, U(2.51, 5.85), U(2.95, 5.85), U(3.2, 6.1))  # straight down to the ground area under the chip
h.vias.append(('GND', *U(3.2, 6.1)))
wire(h, '+1V1', 'F', 0.5, U(1.49, 5.85), U(1.3, 7.1))
wire(h, 'AVDD', 'F', 0.2, U(2.8, LEG), U(2.8, 3.95), U(3.6, 4.75), U(3.6, 5.3), U(4.0, 5.71), U(4.3, 5.71), U(4.3, 6.69))
# 3.3 V for the legs of this side comes from the corner, inside the row of legs
wire(h, '+3V3', 'F', 0.4, U(2.3, 2.45), U(-0.2, 2.45))
wire(h, '+3V3', 'F', 0.2, U(LEG, 2.8), U(LEG, 2.4))
wire(h, '+3V3', 'F', 0.2, U(LEG, 2.4), U(2.3, 2.4))
for x in (1.6, 0.0, -0.4):
    wire(h, '+3V3', 'F', 0.2, U(x, LEG), U(x, 2.45))
# 1.1 V: up from the coil, across under the chip on the back and out to its three legs from the inside
for y in (5.2, 5.95):
    h.vias.append(('+1V1', *U(0.67, y)))
    wire(h, '+1V1', 'F', 0.2, U(0.67, y), U(0.93, y if y < 5.5 else 5.85))
wire(h, '+1V1', 'B', 0.4, U(0.67, 5.95), U(0.67, 5.2), U(0, 4.5), U(0, -2.4))
for (a, c), (u, v) in (((-LEG, 0.8), (-2.4, 0.8)), ((LEG, 0.4), (2.4, 0.65)), ((0, -LEG), (0, -2.4))):
    wire(h, '+1V1', 'F', 0.2, U(a, c), U(a * 0.8, c), U(u, v))
    h.vias.append(('+1V1', *U(u, v)))
    if u:
        wire(h, '+1V1', 'B', 0.4, U(u, v), U(0, v))
# 3.3 V: from U2 on the front, then a trunk on the back beside the chip, with a branch under its front row
wire(h, '+3V3', 'F', 0.5, 'U2.5', (21.65, -8.2), (17.2, -8.2))
wire(h, '+3V3', 'F', 0.5, 'C5.2', (21.2, -8.2))
wire(h, '+3V3', 'F', 0.3, 'R11.2', (17.5, -8.2))
wire(h, '+3V3', 'B', 0.5, (17.2, -8.2), (15.9, -8.2))
wire(h, '+3V3', 'B', 0.5, U(5.4, 3.8), (15.9, -8.2))
wire(h, '+3V3', 'B', 0.4, U(5.4, -3.3), U(-0.3, -3.3), U(-2.4, -1.2))
for p_, (u, v), *on in (('C17.1', (4.6, 3.9), U(4.7, 3.3)), ('C16.1', (4.4, -4.1)), ('C13.1', (-4.6, 3.55))):
    wire(h, '+3V3', 'F', 0.3, *(on or [p_]), U(u, v))
    h.vias.append(('+3V3', *U(u, v)))
wire(h, '+3V3', 'B', 0.4, U(4.6, 3.9), U(5.0, 3.9), U(5.4, 3.5))
wire(h, '+3V3', 'B', 0.4, U(-4.6, 3.55), U(-3.9, 3.55))
wire(h, '+3V3', 'B', 0.4, U(4.4, -4.1), U(5.4, -4.1))
wire(h, '+3V3', 'B', 0.4, U(2.4, -0.1), U(5.4, -0.1))
for a, b_ in (((LEG, 0), (2.4, -0.1)), ((-LEG, -1.2), (-2.4, -1.2)), ((-1.2, -LEG), (-1.2, -2.4))):
    wire(h, '+3V3', 'F', 0.2, U(*a), U(*b_))
    h.vias.append(('+3V3', *U(*b_)))
h.vias.append(('+3V3', 17.2, -8.2))
# ground from the pad under the chip into holes beside it
for i, (u, v) in enumerate([(-2.35, -0.2), (-2.35, 1.6), (2.35, -0.9), (2.35, 1.45), (1.2, -2.35)]):
    h.ties.append((*U(*((u * 0.6, v) if abs(u) > 2 else (u, v * 0.6))), *U(u, v), 0.5))
    h.vias.append(('GND', *U(u, v)))
def side(net, s_, y, *pts, w=0.15, l='F'):  # from the leg at height y of the left (-1) or right (1) side
    wire(h, net, l, w, U(s_ * LEG, y), *pts)


def down(net, x, k, *pts, w=0.15):  # from the leg at x of the front side, bent later the larger k is
    wire(h, net, 'F', w, U(x, -LEG), U(x, -3.93 - 0.03 * k), *pts)


J = lambda ref: at(h, ref)
# driver: two lines straight on the front, clock and data cross under them on the back
side('+1V1', -1, 0.8, U(-4.0, 0.8), U(-4.1, 0.9), 'C8.1', w=0.2)
side('+1V1', 1, 0.4, U(4.0, 0.4), U(4.4, 0.0), 'C11.1')
side('+3V3', -1, 2.8, 'C13.1', w=0.2)
side('+3V3', -1, -1.2, U(-4.0, -1.2), U(-4.15, -1.35), 'C15.1', w=0.2)
side('+3V3', 1, 2.8, U(4.2, 2.8), U(4.7, 3.3), 'C17.1', w=0.2)
side('+3V3', 1, 0.0, U(3.95, 0.0), U(4.85, -0.9), 'C14.1')
side('VM_SENSE', 1, 0.8, U(4.2, 0.8), U(4.5, 1.1), 'C27.1')
side('I_SENSE', 1, 1.2, U(4.1, 1.2), U(4.55, 1.65), U(6.85, 1.65), U(7.2, 2.0))
side('DRV_SDO', -1, 0.4, U(-3.9, 0.4), U(-4.0, 0.3), (1.95, U(0, 0.3)[1]), 'R34.2')
wire(h, 'SDO_M', 'F', 0.2, 'R34.1', 'J6.5')
side('DRV_CS', -1, 0.0, (3.11, U(0, 0)[1]), 'R33.2')
wire(h, 'CS_M', 'F', 0.2, 'R33.1', 'J6.4')
side('DRV_SCK', -1, 1.6, U(-3.9, 1.6), U(-4.4, 2.1), (3.6, U(0, 2.1)[1]))
side('DRV_SDI', -1, 1.2, U(-3.97, 1.2), U(-4.32, 1.55), (4.3, U(0, 1.55)[1]))
bent(h, 'DRV_SCK', 'B', 0.2, (3.6, U(0, 2.1)[1]), ('y', J('J6.3')[1]), (2.25, J('J6.3')[1]), c=0.6)
wire(h, 'DRV_SCK', 'F', 0.2, (2.25, J('J6.3')[1]), 'R32.2')
wire(h, 'SCK_M', 'F', 0.2, 'R32.1', 'J6.3')
bent(h, 'DRV_SDI', 'B', 0.2, (4.3, U(0, 1.55)[1]), ('y', J('J6.2')[1]), (2.25, J('J6.2')[1]), c=0.6)
wire(h, 'DRV_SDI', 'F', 0.2, (2.25, J('J6.2')[1]), 'R31.2')
wire(h, 'SDI_M', 'F', 0.2, 'R31.1', 'J6.2')
wire(h, 'EN_M', 'F', 0.2, 'R14.1', 'J6.1')
wire(h, 'STEP_M', 'F', 0.2, 'R35.1', 'J6.7')
wire(h, 'STEP_M', 'F', 0.2, 'J6.7', 'J6.8')
h.vias += [('DRV_SCK', 3.6, U(0, 2.1)[1]), ('DRV_SDI', 4.3, U(0, 1.55)[1]), ('DRV_SCK', 2.25, J('J6.3')[1]), ('DRV_SDI', 2.25, J('J6.2')[1])]
side('LAMP', 1, -0.4, U(3.9, -0.4), U(5.1, -1.6), U(7.0, -1.6), U(7.2, -1.4))
for p_, x, y in (('C8.2', -7.6, 0.9), ('C18.2', -2.65, -6.41)):  # no room for a hole beside these two
    wire(h, 'GND', 'F', 0.2, p_, U(x, y))
    h.vias.append(('GND', *U(x, y)))
h.vias.append(('LAMP', *U(7.2, -1.4)))
side('SCL_H', 1, -2.0, (18.0, U(0, -2.0)[1]), (18.3, U(0, -1.7)[1]), (18.3, -0.2), (18.0, 0.1), 'R12.1')
wire(h, 'SCL_H', 'F', 0.15, (18.3, -1.55), 'Q2.2')
wire(h, 'BUS_ON', 'F', 0.2, 'R13.1', (19.69, 0.35), 'Q2.1')
wire(h, 'BUS_ON', 'F', 0.2, 'Q2.1', (20.0, 0.35), (20.2, 0.15), (20.2, -2.75), (20.0, -2.95), 'Q1.1')
side('SDA_H', 1, -2.4, (18.8, U(0, -2.4)[1]), (19.15, U(0, -2.05)[1]), 'Q1.2')
wire(h, 'SDA_H', 'F', 0.15, 'R11.1', ('y', U(0, -2.4)[1]))
wire(h, 'I_SENSE', 'F', 0.15, U(4.55, 1.65), U(5.1, 2.2), 'C26.1')
wire(h, 'VM_SENSE', 'F', 0.15, U(4.2, 0.8), U(4.45, 0.55), U(7.15, 0.55), U(7.2, 0.5))
for a, z, x, y in (('C26.2', 'C17.2', 6.41, 4.2), ('C14.2', 'C11.2', 7.2, -0.35), ('C27.2', 'C27.2', 7.2, 1.25)):  # one hole for the ground of these neighbours
    wire(h, 'GND', 'F', 0.3, a, z, U(x, y))
    h.vias.append(('GND', *U(x, y)))
h.vias += [('VM_SENSE', *U(7.2, 0.5)), ('I_SENSE', *U(7.2, 2.0))]
# both heartbeats pass between two contacts of the socket
side('HB_BUS', -1, -0.4, (4.1, -3.9), (-0.08, -8.08), (-2.6, -8.08), (-2.9, -7.78), (-7.35, -7.78), (-7.65, -7.48), (-7.65, -3.635), (-7.95, -3.335), 'U6.10')
side('HB_MOTOR', -1, -0.8, (4.45, -4.3), (0.33, -8.42), (-2.3, -8.42), (-3.565, -9.685), 'U6.2')
# angle sensors
down('LEV_CS', -2.4, 1, (J('J3.3')[0], U(0, -3.96)[1] - (U(-2.4, 0)[0] - J('J3.3')[0])), 'J3.3')
down('LEV_SCK', -2.0, 2, (J('J3.4')[0], U(0, -3.99)[1] - (U(-2.0, 0)[0] - J('J3.4')[0])), 'J3.4')
down('LEV_SDI', -1.6, 3, U(-3.3, -5.72), 'R28.2')
wire(h, 'LEV_MOSI', 'F', 0.2, 'R28.1', (7.2, -16.6), (6.425, -17.375), 'J3.6')
wire(h, 'MOT_SCK', 'F', 0.15, U(2.4, -LEG), U(2.4, -4.02), U(4.3, -5.92), (14.8, -15.4), (15.1, -15.7), (18.125, -15.7), (18.425, -16.0), 'J4.4')
wire(h, 'MOT_CS', 'F', 0.15, U(2.0, -LEG), U(2.0, -4.05), U(3.9, -5.95), (14.4, -15.9), (14.7, -16.2), (16.875, -16.2), (17.175, -16.5), 'J4.3')
wire(h, '+3V3', 'F', 0.2, U(2.8, -LEG), U(2.8, -3.93), U(3.77, -4.9), 'C16.1')
side('MOT_SDI', 1, -2.8, U(5.6, -2.8), U(6.15, -3.35), U(6.15, -6.05), (15.5, -10.7), 'R29.2')
wire(h, 'MOT_MOSI', 'F', 0.2, 'R29.1', (15.5, -14.6), (16.0, -15.1), (20.525, -15.1), (20.925, -15.5), 'J4.6')
wire(h, 'MOT_MOSI', 'F', 0.2, 'C29.1', (15.5, -13.7))
# crystal
wire(h, 'XIN', 'F', 0.2, U(-0.8, -LEG), U(-0.8, -6.35), U(-2.25, -7.8), U(-2.25, -9.85), U(-1.95, -10.15), 'Y1.1', 'C3.1')
wire(h, 'XOUT', 'F', 0.2, U(-0.4, -LEG), U(-0.4, -4.6), U(0, -5.0), 'R2.2')
wire(h, 'XTAL', 'F', 0.2, 'R2.1', U(0, -7.45), U(1.0, -8.45), 'Y1.3', 'C4.1')
wire(h, '+3V3', 'F', 0.2, U(-1.2, -LEG), U(-1.2, -4.3), U(-1.85, -4.95), 'C18.1')
wire(h, '+1V1', 'F', 0.15, U(0, -LEG), U(0, -4.3), U(0.95, -5.25), 'C10.1')
wire(h, 'RUN', 'F', 0.15, U(1.2, -LEG), U(1.2, -3.95), U(1.0, -4.15), U(1.0, -4.4))
wire(h, 'RUN', 'B', 0.2, U(1.0, -4.4), (13.6, -7.9), (14.4, -8.7), (14.4, -9.5), (14.8, -9.9), (17.2, -9.9), (19.1, -8.0), (19.1, -4.9), (19.6, -4.4), (19.6, 14.4))
wire(h, 'RUN', 'F', 0.2, (19.6, 14.4), 'R4.1')
wire(h, 'RUN', 'B', 0.2, (19.6, 6.0), (-3.6, 6.0), (-4.4, 5.2), (-4.4, -8.0), (-4.8, -8.4), (-6.6, -8.4))
wire(h, 'RUN', 'F', 0.2, 'U6.3', (-7.7, -8.415), (-8.1, -8.015), (-8.1, -5.425), (-8.92, -4.605), 'U6.11')
h.vias += [('RUN', 19.6, 14.4), ('RUN', -6.6, -8.4)]
wire(h, 'MOT_MISO', 'F', 0.15, U(1.6, -LEG), U(1.6, -4.1), U(2.1, -4.6), U(2.1, -5.3))
bent(h, 'MOT_MISO', 'B', 0.2, U(2.1, -5.3), ('y', -14.6), ('x', J('J4.5')[0]), ('y', -17.4), c=0.8)
wire(h, 'MOT_MISO', 'F', 0.2, (J('J4.5')[0], -17.4), 'J4.5')
h.vias += [('MOT_MISO', J('J4.5')[0], -17.4), ('RUN', *U(1.0, -4.4)), ('MOT_MISO', *U(2.1, -5.3)), ('GND', *U(5.4, -5.75))]
wire(h, 'GND', 'F', 0.3, 'C16.2', U(5.4, -5.75))
# service socket: D+ joined behind the legs, D- in front of them, both through U5
wire(h, 'D+', 'F', 0.2, 'J5.B6', ('y', 15.7), ('x', 11.5), 'J5.A6')
wire(h, 'D-', 'F', 0.2, 'J5.B7', ('y', 13.6), ('x', 11.0), 'J5.A7')
wire(h, 'D+', 'F', 0.2, 'J5.B6', (10.5, 11.9), (9.95, 11.35))
wire(h, 'D+', 'F', 0.2, 'U5.1', (9.4, 11.35), (9.1, 11.05), (9.1, 4.7), (9.5, 4.3), 'R7.2')
wire(h, 'D-', 'F', 0.2, 'J5.A7', (11.0, 12.9), (11.5, 12.4), (11.5, 9.45), 'U5.3')
wire(h, 'D-', 'F', 0.2, (11.5, 9.45), 'U5.4')
wire(h, 'GND', 'F', 0.4, 'U5.2', (10.9, 10.4))
h.vias.append(('GND', 10.9, 10.4))
wire(h, 'D-', 'F', 0.2, 'U5.3', (9.95, 4.7), (10.4, 4.25), 'R8.2')
# motor: straight across from the socket to the plug
for a, z in ((6, 1), (5, 2), (4, 3), (3, 4)):
    (xa, ya), (xz, yz) = J(f'J7.{a}'), J(f'J8.{z}')
    wire(h, next(p[2] for p in h.parts[[q['ref'] for q in h.parts].index('J8')]['pads'] if p[0] == str(z)), 'F', 0.8, f'J7.{a}', (-16.2, ya), (-16.2 - abs(yz - ya), yz), f'J8.{z}')
# long ways on the right side, side by side on the back
bent(h, 'LAMP', 'B', 0.2, U(7.2, -1.4), ('x', 18.9), ('y', 4.0), c=0.4)
wire(h, 'LAMP', 'F', 0.2, (18.9, 4.0), (18.9, 2.9), (16.99, 2.9), (16.69, 3.2), 'R5.1')
wire(h, '+3V3', 'B', 0.4, (21.0, -8.2), (21.0, 12.4))
wire(h, '+3V3', 'F', 0.4, (21.0, 12.4), (21.25, 12.65), 'U3.3')
wire(h, 'V5', 'F', 0.5, 'D2.1', (21.8, 6.6))
bent(h, 'V5', 'B', 0.5, (21.8, 6.6), ('y', -12.1), (18.9, -12.1), c=0.6)
wire(h, 'V5', 'F', 0.5, (18.9, -12.1), (18.2, -12.1), 'C1.1')
wire(h, 'V5', 'F', 0.5, (18.9, -12.1), 'U2.3')
wire(h, 'V5', 'F', 0.5, (18.2, -12.1), 'D1.1')
h.vias += [('LAMP', 18.9, 4.0), ('+3V3', 21.0, -8.2), ('+3V3', 21.0, 12.4), ('V5', 21.8, 6.6), ('V5', 18.9, -12.1)]
wire(h, 'LEVER', 'F', 0.8, 'J2.1', (-29.2, 8.0), (-30.0, 7.2), (-30.0, 0.2), (-28.55, -1.25))
wire(h, 'LEVER', 'F', 0.8, (-28.55, -1.25), (-29.3, -2.0), (-29.3, -5.6), 'D3.1')
wire(h, 'LEVER', 'F', 0.4, (-29.4, -0.4), 'C25.2')
wire(h, 'LEVER', 'F', 0.4, (-29.7, -0.1), 'R22.1')
wire(h, 'LEVER', 'F', 0.3, 'R22.1', 'C23.1')
wire(h, 'SW_G', 'F', 0.2, 'C23.2', 'R22.2', (-26.65, -0.54), 'Q4.1')
wire(h, 'SW_G', 'F', 0.2, 'R23.2', (-26.0, -0.39), 'Q4.1')
# ---- power of the motor: store beside the plug, one track round it to the socket. The current of the driver comes back through R24 alone
h.zones = [('VM', 'F', -27.4, -8.0, -24.3, -5.9), ('VM', 'F', -28.3, -6.2, -25.9, -2.9), ('LEVER', 'F', -31.2, -8.6, -28.6, -3.0)]  # LEVER: copper that cools D3
wire(h, 'VM', 'F', 0.8, (-25.6, -6.4), (-24.0, -6.4), (-23.4, -7.0), (-23.4, -15.6), (-22.6, -16.4), (-14.8, -16.4), (-14.0, -15.6), 'J7.1')
wire(h, 'VM', 'F', 0.2, 'R26.1', (-15.11, -16.4))
wire(h, 'VM', 'F', 0.4, (-24.0, -6.4), (-23.2, -5.6), (-23.2, 2.2), 'D5.1')
wire(h, 'VIO', 'F', 0.3, 'D5.2', (-18.0, 3.4), (-15.24, 0.64), 'J7.7')
wire(h, 'DGND', 'F', 0.8, 'J7.2', (-16.6, -12.1375))
wire(h, 'GND', 'F', 0.8, 'R24.1', (-18.3, -15.0625))
h.vias += [('GND', -18.3, -15.0625), ('GND', -19.1, -15.0625)]
wire(h, 'GND', 'F', 0.6, (-18.3, -15.0625), (-19.1, -15.0625))
for x_, y_, p_ in ((-26.1, -11.3, 'C24.2'), (-25.1, -11.3, 'C24.2'), (-29.7, -13.1, 'D3.2'), (-28.3, -13.1, 'D3.2')):
    wire(h, 'GND', 'F', 0.6, (x_, J(p_)[1]), (x_, y_))
    h.vias.append(('GND', x_, y_))
h.cuts = [('B', -3.4, -6.55)]
h.names = [('F', 'LEVER SENSOR', -8.8, -19.4, 1.0), ('F', 'MOTOR SENSOR', 17.8, -15.24, 0.71), ('F', 'STATE', 15.95, 6.95, 1.0), ('F', 'BUS', 29.9, 9.65, 1.0), ('F', 'DRIVER VM', -18.05, 4.95, 0.68)]
h.power = {'LEVER', 'VM', 'DGND', '+3V3', '+1V1', 'V5', 'V5_F', 'USB_5V', '+5V_PICO', 'COIL_A+', 'COIL_A-', 'COIL_B+', 'COIL_B-'}
h.solid |= {('U1', '61'), ('J5', 'A1'), ('J5', 'B1'), ('U5', '2'), ('U2', '2'), ('C1', '2')}
h.tied |= {'C16.2', 'C27.2', 'C26.2', 'C17.2', 'C11.2', 'C14.2', 'C8.2', 'C18.2', 'U5.2', 'U1.61', 'U1.47', 'C6.2', 'C7.2'}
# ------------------------------------------------------------------ haptic-sensor: angle of the motor shaft or of the lever axle, seen from the magnet, the plug down
g = Board('haptic-sensor', -13, -13, 13, 13, 'Lever module, fast angle sensor')
g.ws, g.wp, g.clr, g.via, g.drill, g.limit, g.ring, g.pour = 0.2, 0.4, 0.15, 0.6, 0.3, 0.15, 0.15, 0.2
g.mask = 0
g.holes = [(-9.5, 9.5, 2.4), (9.5, -9.5, 2.4)]
# MA600A data sheet rev. 1.1: all parts at least 5 mm from the chip, the pad under it joined to nothing, no hole in the clock line. Its sensitive point is the middle of the case
MA = ['IO1 -', 'IO2 -', 'IO3 -', 'COPI MOSI', 'CS CS', 'IO4 -', 'CIPO MISO_S', 'GND GND', 'IO5 -', 'TEST GND', 'CK100 -', 'SCLK SCK_S', 'DVDD +3V3', 'AVDD +3V3', 'IO6 -', 'NC -']
spun(g, 'U1', 'MA600A', 'QFN16_3x3', 0, 0, 0, qfn(MA, 0.5, 1.45, (0.7, 0.25)) + [('17', 'EP', None, 0, 0, ('s', 1.7, 1.7))], 'MPS MA600AGQE-0000-Z', ('r', 3, 3))
spun(g, 'J1', 'TO HAPTIC', 'SM06B_GHS', 0, -10.275, 0, [(str(i + 1), nm, nt, -3.125 + 1.25 * i, 2.275, ('s', 0.6, 1.7)) for i, (nm, nt) in enumerate((('3V3', '+3V3'), ('GND', 'GND'), ('CS', 'CS'), ('SCK', 'SCK'), ('MISO', 'MISO'), ('MOSI', 'MOSI')))] + [(f'S{i + 1}', 'TAB', 'GND', sx * 4.975, -0.925, ('s', 1.0, 2.7)) for i, sx in enumerate((-1, 1))], 'JST SM06B-GHS-TB', ('r', 10.75, 4.05))
small(g, 'C1', '1u', 0.76, 7.2, '+3V3', 'GND', 0, 'C_0402')
small(g, 'C2', '100n', 3.9, 7.2, '+3V3', 'GND', 0, 'C_0402')
small(g, 'R1', '200', 9.5, 0.75, 'SCK_S', 'SCK', 0)
small(g, 'C3', '10p', 7.6, 1.26, 'SCK_S', 'GND', 90, 'C_0402')
small(g, 'R2', '200', 7.0, -4.4, 'MISO_S', 'MISO', 0)
small(g, 'C4', '10p', 8.9, -4.4, 'MISO', 'GND', 0, 'C_0402')
wire(g, 'CS', 'F', 0.2, 'J1.3', (-0.625, -2.4), (-0.75, -2.275), 'U1.5')
wire(g, 'SCK', 'F', 0.2, 'J1.4', (0.625, -6.8), (1.125, -6.3), (10.2, -6.3), (11.0, -5.5), (11.0, 0.15), (10.4, 0.75), 'R1.2')
wire(g, 'SCK_S', 'F', 0.2, 'R1.1', 'C3.1', 'U1.12')
wire(g, 'MISO_S', 'F', 0.2, 'U1.7', (0.25, -3.0), (1.65, -4.4), 'R2.1')
wire(g, 'MISO', 'F', 0.2, 'R2.2', 'C4.1')
wire(g, 'MISO', 'F', 0.2, (7.51, -4.4), (7.51, -5.3))
wire(g, 'MISO', 'B', 0.2, (7.51, -5.3), (6.3, -6.51), (6.3, -9.9), (5.7, -10.5), (1.875, -10.5))
wire(g, 'MISO', 'F', 0.2, (1.875, -10.5), 'J1.5')
wire(g, 'MOSI', 'F', 0.2, 'J1.6', (3.125, -9.6))
wire(g, 'MOSI', 'B', 0.2, (3.125, -9.6), (3.125, -6.475), (-2.6, -0.75))
wire(g, 'MOSI', 'F', 0.2, (-2.6, -0.75), 'U1.4')
wire(g, '+3V3', 'F', 0.4, 'J1.1', (-3.125, -6.9), (-5.0, -5.025), (-5.0, 5.8), (-3.6, 7.2), 'C1.1')
wire(g, '+3V3', 'F', 0.25, 'U1.14', (0.25, 2.7))
wire(g, '+3V3', 'F', 0.25, 'U1.13', (0.75, 2.7))
wire(g, '+3V3', 'F', 0.6, (0.25, 2.7), (0.75, 2.7))
wire(g, '+3V3', 'F', 0.6, (0.5, 2.7), (0.5, 4.31), 'C2.1')
wire(g, '+3V3', 'F', 0.6, (0.5, 4.31), (0.5, 6.0), 'C1.1')
wire(g, 'GND', 'F', 0.2, 'U1.8', (0.75, -2.15), (1.2, -2.6))
wire(g, 'GND', 'F', 0.2, 'U1.10', (2.8, -0.25))
g.vias = [('MISO', 7.51, -5.3), ('MISO', 1.875, -10.5), ('MOSI', 3.125, -9.6), ('MOSI', -2.6, -0.75), ('GND', 1.2, -2.6), ('GND', 2.8, -0.25)]
g.tied |= {'U1.8', 'U1.10'}
g.solid |= {('U1', '8'), ('U1', '10')}
for b in B.values():
    b.texts.append(('F', f'DragonBridge {b.name} {"r3" if b is w else "r2" if b is m else "r1"}', (b.box[0] + b.box[2]) / 2, (b.box[1] + b.box[3]) / 2))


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
        f, k = (6.25, 1.35) if '_S' in q['fp'] else (2.8, 1.7)
        w = (n - 1) * 2 + 3.9
        a = (-w / 2, -f if dy < 0 else -k, w / 2, k if dy < 0 else f) if abs(dy) > 0.5 else (-f if dx < 0 else -k, -w / 2, k if dx < 0 else f, w / 2)
        return x + a[0], y + a[1], x + a[2], y + a[3]
    if not o:
        return None
    a, h = (o[1] / 2, o[2] / 2) if o[0] == 'r' else (o[1], o[1])
    return x - a, y - h, x + a, y + h


# ------------------------------------------------------------------ cables: (name, board, plug, board, plug, colours from pin 1 on). The far board None: a bought part
CABLES = [
    ('power', 'power', 'J2', 'main', 'J4', 'red red black orange black white blue green violet yellow'),
    ('usb', 'power', 'J3', 'Pico', None, 'black white green grey'),
    ('display', 'main', 'J3', 'display', None, 'red black blue yellow orange green white violet'),
    ('knobs', 'main', 'J5', 'knobs', 'J1', 'white yellow green blue orange violet black'),
    ('lid', 'node', 'J3', 'lid', 'J1', 'white yellow green blue orange violet black red'),
    ('sensor', 'node', 'J5', 'sensor', 'J1', 'red black yellow green'),
]
# the display hangs on a flat cable: wire number at each contact of its plug, counted from the red edge. The model still draws loose wires in the colours above
FLAT = {'display': '1 2+4 5 3 6 7 8 9'}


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
