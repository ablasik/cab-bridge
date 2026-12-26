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
m = Board('main', -65, -55, 65, 31, 'Control module, main board with all twelve buttons')
m.tidy, m.viac, m.back = 0, 50, -9  # the front is ground: a step there costs ten times as much
# contacts and lamps in the order of the panel, front row first. Each contact goes to the nearest free pin: DOOR_C, DOOR_R, CRUISE and SHUNT to the expander, the others to the Pico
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
    button(m, f'SW{i + 1}', t_, BX[i % 4], BY[i // 4], 'SW_' + s_, 'LED_' + s_, i in (0, 4, 8, 10))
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
    'GP8': 'LIGHT_A',
    'GP9': 'LIGHT_B',
    'GP10': 'LIGHT_SW',
    'GP11': 'MENU_A',
    'GP12': 'MENU_B',
    'GP13': 'MENU_SW',
    'GP14': 'BTN_SAND',
    'GP15': 'BTN_HORN2',
    'GP16': 'BTN_ACK',
    'GP17': 'BTN_HORN1',
    'GP18': 'BTN_DOOR_L',
    'GP19': 'BTN_ETCS',
    'GP20': 'SDA0',
    'GP21': 'SCL0',
    'GP22': 'LAMP_EN',
    'GP26': 'BTN_SPRING',
    'GP27': 'BTN_RELEASE',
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
]  # seven contacts, so it does not fit the display plug, which has nine
row(
    m,
    'J3',
    'DISPLAY',
    'JST_S9B_PH',
    'B',
    [(x, 24.4) for x in (-8, -6, -4, -2, 0, 2, 4, 6, 8)],  # contact 1 to 9 are the wires 1 to 9 of the flat cable, ground on both sides of the clock
    [('VCC', '+3V3'), ('GND', 'GND'), ('CLK', 'TFT_CLK'), ('GND', 'GND'), ('DIN', 'TFT_DIN'), ('DC', 'TFT_DC'), ('CS', 'TFT_CS'), ('RST', 'TFT_RST'), ('BL', 'TFT_BL')],
    'JST S9B-PH-K-S',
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
row(m, 'J5', 'KNOBS', 'JST_S7B_PH', 'B', [(36 + x, 24.4) for x in (-6, -4, -2, 0, 2, 4, 6)], KN, 'JST S7B-PH-K-S')
LA = ['DOOR_C', 'DOOR_L', 'ETCS', 'ACK', 'HORN1', 'HORN2', 'SAND', 'DOOR_R']  # lamps from I1 of U2 on, GPA7 down to GPA0
LB = ['SHUNT', 'CRUISE', 'RELEASE', 'SPRING']  # from I1 of U3 on
soic(
    m,
    'U1',
    'MCP23017-E/SO',
    'B',
    36,
    -12.2,
    28,
    4.65,
    MCP(
        ['L_' + k for k in LA[::-1]],
        ['BTN_DOOR_C', 'L_SPRING', 'L_RELEASE', 'L_CRUISE', 'BTN_CRUISE', 'BTN_SHUNT', 'BTN_DOOR_R', 'L_SHUNT'],  # GPB7 and GPA7 are outputs only
        ['+3V3'] * 3,
        'SCL0',
        'SDA0',
    ),
    'Microchip MCP23017-E/SO, address 0x27',
    1,
)
soic(m, 'U2', 'TBD62083AFWG', 'B', 20, -30.2, 18, 4.7, TBD(['L_' + k for k in LA], ['LED_' + k for k in LA]), 'Toshiba TBD62083AFWG', 1, 0.6, 2.6)
soic(m, 'U3', 'TBD62083AFWG', 'B', 20, 5.8, 18, 4.7, TBD(['L_' + k for k in LB] + ['GND'] * 4, ['LED_' + k for k in LB] + [None] * 4), 'Toshiba TBD62083AFWG', 1, 0.6, 2.6, True)
# every contact: 3k3 to 3.3 V (1 mA through the contact), 100n against static discharge and bounce right between the legs of the button, 330 ohm in series to the chip
CL = [  # middle between the two resistors, and the side of their contact end
    (-44.6, -48.2, -1),
    (-32, -48.2, 1),
    (8.5, -48.2, 1),
    (44.5, -48.2, 1),
    (-44.6, -12.2, -1),
    (-31.8, -23.4, 1),
    (8.5, -12.2, 1),
    (45.4, -23.0, 1),
    (-44.6, 23.8, -1),
    (-32, 23.8, 1),
    (29.6, 16.6, -1),
    (45.6, 16.6, 1),
]
for i, ((s_, _), (x, y, k)) in enumerate(zip(SW, CL)):
    # pad 1 is the contact on all three, so that they share one label in the schematic
    two(m, f'R{i + 1}', '3k3', 'B', x, y - 1.35, 'SW_' + s_, '+3V3', 180 if k > 0 else 0)
    two(m, f'R{i + 21}', '330', 'B', x, y + 1.35, 'SW_' + s_, 'BTN_' + s_, 180 if k > 0 else 0)
    two(m, f'C{i + 11}', '100n', 'B', BX[i % 4], BY[i // 4], 'SW_' + s_, 'GND', 180 if i in (0, 4, 8, 10) else 0, 'C_0805')
for r_ in [
    ('R13', '1k5', '+3V3', 'SDA0', -31.8, -16.93),
    ('R14', '1k5', '+3V3', 'SCL0', -31.8, -14.39),
    ('R15', '1k5', 'SDA1', '+3V3', -4.6, -1.69),
    ('R16', '1k5', 'SCL1', '+3V3', -4.6, -4.23),
    ('R33', '10k', 'LIGHT_A', '+3V3', -4.6, -6.77),
    ('R34', '10k', 'LIGHT_B', '+3V3', -4.6, -9.31),
    ('R17', '3k3', 'LIGHT_SW', '+3V3', -4.6, -14.39),
    ('R35', '10k', 'MENU_A', '+3V3', -4.6, -16.93),
    ('R36', '10k', 'MENU_B', '+3V3', -4.6, -19.47),
    ('R18', '3k3', 'MENU_SW', '+3V3', -4.6, -22.01),
    ('R37', '150', 'PICO_CLK', 'TFT_CLK', -4.6, 11.01),  # slower edges in the display cable, close to the Pico
    ('R38', '150', 'PICO_DIN', 'TFT_DIN', -4.6, 8.47),
]:
    two(m, r_[0], r_[1], 'B', r_[4], r_[5], r_[2], r_[3])
for c_ in [
    ('C1', '100n', 'GND', 'VBUS_SENSE', -29.9, 2.4, 1),
    ('C3', '100n', '+3V3', 'GND', 38.5, -5.0, 0),
    ('C4', '10u', '+3V3', 'GND', -29.9, 9.4, 1),
    ('C6', '10u 25V', '+12V', 'GND', 28.0, -34.9, 0),
    ('C7', '10u 25V', 'GND', 'VSYS', -29.9, 14.9, 1),
    ('C8', '10u 25V', 'GND', '+12V', 11.9, 10.5, 0),
]:
    two(m, c_[0], c_[1], 'B', c_[4], c_[5], c_[2], c_[3], c_[6], 'C_0805')
m.part(
    'D1',
    'SS24',
    'SMB',
    'B',
    -34.5,
    16.9,
    [('1', 'K', 'VSYS', -32.35, 16.9, ('s', 2.1, 2.3)), ('2', 'A', '+5V_PICO', -36.65, 16.9, ('s', 2.1, 2.3))],
    'Vishay SS24-E3/52T',
    ('r', 4.5, 3.6),
)
m.holes = [(x, y, 2.4) for x in (-36, 0, 36) for y in (-30.2, 5.8)]
m.power = {'+3V3', 'VSYS'}
m.wp = 1.0
# the display by hand, all on the back over whole ground: clock and data apart, the slow lines round the plug
wire(m, 'PICO_CLK', 'B', 0.3, 'A1.4', 'R37.1')
wire(m, 'PICO_DIN', 'B', 0.3, 'A1.5', 'R38.1')
wire(m, 'TFT_CLK', 'B', 0.3, 'R37.2', ('y', 22.4), (-4, 22.8), 'J3.3')
wire(m, 'TFT_DIN', 'B', 0.3, 'R38.2', (0, 12.07), 'J3.5')
wire(m, 'TFT_DC', 'B', 0.3, 'A1.6', ('x', -7.5), (-3.77, 2.2), ('x', 2.6), (4, 3.6), ('y', 9), (2, 11), 'J3.6')
wire(m, 'TFT_CS', 'B', 0.3, 'A1.7', ('x', -8), (-6.01, 1.4), ('x', 3), (4.8, 3.2), ('y', 12), (4, 12.8), 'J3.7')
wire(m, 'TFT_RST', 'B', 0.3, 'A1.2', (-7.7, 17.5), ('y', 20.7), (-9.8, 22.8), ('y', 26.4), (-9.2, 27), ('x', 5.4), (6, 26.4), 'J3.8')
wire(m, 'TFT_BL', 'B', 0.3, 'A1.1', (-10.6, 20.12), ('y', 27.2), (-10, 27.8), ('x', 7.4), (8, 27.2), 'J3.9')
for n_ in {p[2] for q in m.parts for p in q['pads']} - {None, 'GND', 'PICO_CLK', 'PICO_DIN', 'TFT_CLK', 'TFT_DIN', 'TFT_DC'}:  # nothing else beside or across clock and data
    m.away[n_] = [(-8.0, 9.2, 1.0, 23.4)]
m.cuts = [('B', -56.6, -0.05), ('B', -56.6, 1.5)]
m.keep = [(PX - 7, -31.2, PX + 7, -22)]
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
n = Board('node', -32, -46.2, 32, -9.2, 'Lever module, node board')
n.tidy, n.viac, n.back = 0, 50, 9  # the back is ground: a step there costs ten times as much
n.wp, n.power = 1.0, {'+3V3'}
n.names = [('F', 'BUTTONS', -15.5, -10.25, 1.0), ('F', 'ANGLE SENSOR', 5.0, -10.25, 1.0), ('F', 'R1', -28.0, -20.13, 1.0), ('F', 'R2', -23.1, -20.13, 1.0), ('F', 'R3', -18.2, -20.13, 1.0)]
n.holes = [(x, y, 2.4) for x in (-28.5, 28.5) for y in (-42.9, -12.5)]  # four M2 screws into the posts of the rear wall


def vert(x):
    return {**{2 * q - 1: (x + 1.27, -32.58 + 2.54 * (q - 1)) for q in range(1, 6)}, **{2 * q: (x - 1.27, -32.58 + 2.54 * (q - 1)) for q in range(1, 6)}}


idc(n, 'J1', 'BUS IN', 'F', vert(5))
idc(n, 'J2', 'BUS OUT', 'F', vert(19.5))
H = lambda a, d=1: (
    [(f'IN{i + 1}', f'IN{a + d * i}') for i in range(3)] + [(f'LED{i + 1}', f'OUT{a + d * i}') for i in range(3)] + [('GND', 'GND'), ('12V', '+12V')]
)
xs = (7, 5, 3, 1, -1, -3, -5, -7)
row(n, 'J3', 'BUTTONS', 'JST_B8B_PH', 'F', [(-15.5 - x, -12.95) for x in xs], H(1), 'JST B8B-PH-K-S')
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
# three contacts and three lamps are all a lever module has. The free inputs of U1 hold their level by the pull-ups in the chip
soic(
    n,
    'U1',
    'MCP23017-E/SO',
    'F',
    -13.5,
    -34.6,
    28,
    4.65,
    MCP(['N1', 'N2', 'N3', None, None, None, None, None], ['SENS_EN', 'L1', 'L2', 'L3', None, None, None, None], ['ADR0', 'ADR1', 'GND'], 'SCL', 'SDA'),
    'Microchip MCP23017-E/SO',
    -1,
)
soic(n, 'U2', 'TBD62083AFWG', 'F', -9, -22.3, 18, 4.7, TBD(['L1', 'L2', 'L3'] + ['GND'] * 5, ['OUT1', 'OUT2', 'OUT3'] + [None] * 5), 'Toshiba TBD62083AFWG', -1, 0.6, 2.2)
for i in range(3):  # as on the main board: 100n against static discharge and bounce, 3k3 to 3.3 V, 330 ohm in series. One column below each contact
    x, a = -27.4 + 4.9 * i, f'IN{i + 1}'
    two(n, f'C{i + 5}', '100n', 'F', x, -18.4, a, 'GND', 0, 'C_0805')
    two(n, f'R{i + 1}', '3k3', 'F', x, -21.86, a, '+3V3')
    two(n, f'R{i + 13}', '330', 'F', x, -25.0, a, f'N{i + 1}')
# number of the module on its side of the desk, 0 to 3: switch 1 adds 1, switch 2 adds 2
n.part(
    'SW1',
    'MODULE NO',
    'OMRON_A6T_2',
    'F',
    12.25,
    -41.5,
    [
        (p, nm, t, 12.25 + x, -41.5 + y, T(0.9, 1.7))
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
    two(n, f'R{i + 7}', '10k', 'F', 3.2, -39.9 - 2.7 * i, 'GND', f'ADR{i}')
# sensor switch: every AS5600 has the same address, so the Pico connects one sensor per bus at a time; off until GPB0 is driven
for q, s_, x in (('Q1', 'SDA', 12.8), ('Q2', 'SCL', 17.2)):
    n.part(
        q,
        'NX3020NAK',
        'SOT23',
        'F',
        x,
        -14.0,
        [
            ('1', 'G', 'SENS_EN', x - 0.95, -15.05, ('s', 0.9, 1.1)),
            ('2', 'S', s_, x + 0.95, -15.05, ('s', 0.9, 1.1)),
            ('3', 'D', f'{s_}_S', x, -12.95, ('s', 0.9, 1.1)),
        ],
        'Nexperia NX3020NAK',
    )
two(n, 'R10', '4k7', 'F', 21.9, -13.0, 'SDA_S', '+3V3')
two(n, 'R11', '4k7', 'F', 21.9, -15.7, 'SCL_S', '+3V3')
two(n, 'R12', '100k', 'F', -23.9, -42.2, 'GND', 'SENS_EN')
two(n, 'C1', '100n', 'F', -10.9, -42.0, '+3V3', 'GND', 0, 'C_0805')
two(n, 'C2', '10u', 'F', -0.9, -24.0, 'GND', '+3V3', 90, 'C_0805')
two(n, 'C3', '10u 25V', 'F', -1.3, -18.6, 'GND', '+12V', 90, 'C_0805')
# ------------------------------------------------------------------ lid
l = Board('lid', -38.5, -12.9, 38.5, 8.0, 'Lever module, three buttons on the slope')
l.cut = 5
l.keep = [(-38.5, 2.8, -34.2, 8.0), (34.2, 2.8, 38.5, 8.0)]  # corners cut: a screw of the end cheek ends there
for i, (v, x) in enumerate([('TYL', -27), ('0', 0), ('PRZOD', 27)]):
    button(l, f'SW{i + 1}', v, x, 1.5, f'IN{i + 1}', f'OUT{i + 1}')
row(l, 'J1', 'TO NODE', 'JST_S8B_PH', 'B', [(x, -7.85) for x in xs], H(3, -1), 'JST S8B-PH-K-S')  # stands 1.2 mm over the edge: room for the iron at SW2
l.holes = [(-13.5, -9.8, 2.4), (13.5, -9.8, 2.4)]  # two M2 screws into the posts of the slope plate
l.tidy, l.viac, l.back = 0, 50, -9  # the front is ground: a step there costs ten times as much
l.wp = 1.0
wire(l, '+12V', 'B', 1.0, 'SW1.3', 'SW2.3', 'SW3.3')
# ------------------------------------------------------------------ sensor: seen from the magnet, u = -y of the desk, v = z
e = Board('sensor', -11.5, -23, 11.5, 11.5, 'Lever angle sensor')
soic(
    e,
    'U1',
    'AS5600-ASOM',
    'F',
    0,
    0,
    8,
    2.6,
    [('VDD5V', '+3V3'), ('VDD3V3', '+3V3'), ('OUT', None), ('GND', 'GND'), ('PGO', None), ('SDA', 'SDA'), ('SCL', 'SCL'), ('DIR', 'GND')],
    'ams AS5600-ASOM, magnet 6 x 2.5 diametric',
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
# USB-C in: 20 V by Power Delivery, 5 V before the contract. All parts at VBUS stand 20 V. The lamps work only with the 20 V contract: U3 starts above 17 V and reports it as V20_OK,
# and the Pico switches the lamps on after it has read the contract over I2C and the voltage at VBUS_SENSE. Values: power_calc.py
w = Board('power', -35, 55.5, 35, 107.5, 'Control module, power board with USB-C')
w.mask = 0  # the legs of the USB-C sockets stand 0.2 mm apart, and that is the least web of mask JLCPCB makes on 2 oz copper
w.names = [('F', 'TO PICO', 14.6, 61.6, 1.0), ('F', 'C14', 2.5, 97.3, 1.0), ('F', 'C31', 24.55, 97.75, 1.0)]  # C14 above C1 and C2, whose numbers stand closer
w.via, w.drill = 0.82, 0.3  # small, because the heat of U2 to U4 goes through vias in their soldered pads
w.ws, w.wp, w.clr = 0.2, 0.5, 0.2  # the legs of the USB-C sockets and of U1 stand 0.5 mm apart
w.tidy, w.viac, w.back = 0, 60, 4  # tracks on the front, the back is ground: a short bridge only where two must cross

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


def heat(x, y, nx, ny, px, py):  # vias for the heat in the soldered pad of a chip
    w.heat += [(round(x + (i - (nx - 1) / 2) * px, 3), round(y + (j - (ny - 1) / 2) * py, 3)) for i in range(nx) for j in range(ny)]
    w.vias += [('GND', *v) for v in w.heat[-nx * ny :]]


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
sot('D4', 'ESDA25L', -4.6, 93.3, [('K1', 'CC2'), ('K2', 'CC1'), ('A', 'GND')], 'STMicroelectronics ESDA25L')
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
# R7 and R8 let the 12 V start only above 17.2 V (16.5 to 18 V) and stop at 15.1 to 16.5 V: with less than a 20 V contract the lamps stay off without any software
buck('U3', -19.5, 84, ('GND', 'VMAIN', 'EN12', 'V20_OK', 'FB12', 'VCC12', 'BOOT12', 'SW12'))
buck('U2', 24, 84, ('GND', 'VMAIN', 'VMAIN', None, 'FB5', 'VCC5', 'BOOT5', 'SW5'))
for dx, vin, coil_, val, mpn, sw, out, cs in (
    (2.5, 'C4', 'L2', '15u 9A', 'Bourns SRP1265A-150M', 'SW12', 'BOOST12', ('C7', 'C8', 'C25', 'C26')),
    (46, 'C3', 'L1', '10u 10A', 'Bourns SRP1265A-100M', 'SW5', '+5V_PICO', ('C10', 'C11', 'C22', 'C23')),
):
    c1210(vin, '10u 50V', dx - 20.73, 91.6, 'VMAIN', 'GND', 'Murata GRM32ER71H106KA12L', up=False)
    coil(coil_, val, dx - 20.5, 69.4, out, sw, mpn)
    for c, x, y in zip(cs, (-32.2, -28.9, -32.2, -28.9), (72.3, 72.3, 66.8, 66.8)):
        c1210(c, '22u 25V', dx + x, y, *((out, 'GND') if y > 70 else ('GND', out)), 'Murata GRM32ER71E226KE15L')
# current limit of the lamp rail, set by R14 and R16 to 0.81 A (0.68 to 0.94 A): 24 lamps need 0.48 A, the plugs and ribbons behind it stand 1 A. R15 lets U4 try again about every second. The Pico switches the lamps with LAMP_EN, R36 keeps its pin safe when the 12 V are there before the 3.3 V
HS = ['IN LAMP_IN', 'DIAG_EN BOOST12', 'FAULT -', 'CL CL12', 'DELAY RETRY12', 'GND GND', 'OUT +12V', 'VS BOOST12']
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
# more signals than the cable to the main board has wires: U8 at 0x38 reports the 20 V and a computer at J4. All its pins are inputs, those without a signal lie at ground
IO = ['A0 GND', 'A1 GND', 'A2 GND', 'P0 GND', 'P1 GND', 'P2 GND', 'P3 GND', 'GND GND', 'P4 USB_OK', 'P5 V20_OK', 'P6 GND', 'P7 GND', 'INT -', 'SCL SCL0', 'SDA SDA0', 'VCC +3V3']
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
    'USBLC6-2',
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
            ('4', 'IO2', 'D+', -0.95, -1.25),
            ('5', 'VBUS', 'USB_CLAMP', 0, -1.25),  # its clamp on a capacitor of its own, not on the 5 V of the computer
            ('6', 'IO1', 'D-', 0.95, -1.25),
        )
    ],
    'STMicroelectronics USBLC6-2SC6Y',
)
for a in [
    ('R1', '470', 'VBUS', 'VS_RC', 8.0, 90.2),
    ('R2', '1k', 'VBUS_VS', 'VS_RC', 8.0, 88.1),
    ('R3', '68k 1%', 'VBUS_SENSE', 'VBUS', 7.6, 68.6),
    ('R4', '10k 1%', 'VBUS_SENSE', 'GND', 7.6, 66.5),
    ('R5', '100k', 'PWR_G', 'VBUS', -19.4, 101.5),
    ('R6', '22k', 'PWR_EN', 'PWR_G', -24.6, 101.5),
    ('R7', '130k 1%', 'VMAIN', 'EN12', -24.8, 90.7),
    ('R8', '10k 1%', 'GND', 'EN12', -24.8, 88.6),
    ('R9', '100k 1%', 'BOOST12', 'FB12', -24.8, 81.2),
    ('R10', '9k09 1%', 'GND', 'FB12', -24.8, 79.1),
    ('R12', '100k 1%', '+5V_PICO', 'FB5', 18.7, 81.2),
    ('R13', '24k9 1%', 'GND', 'FB5', 18.7, 79.1),
    ('R14', '3k3', 'GND', 'CL12', -8.6, 66.5),
    ('R16', '10k 1%', 'GND', 'CL12', -8.6, 62.7),
    ('R17', '47k 1%', 'VCC12', 'V20_OK', -24.8, 84.4),
    ('R35', '100k', 'V20_OK', 'GND', 8.6, 77.9),
    ('R36', '4k7', 'LAMP_EN', 'LAMP_IN', -8.2, 74.0),
    ('R18', '4k7', 'LAMP_EN', 'GND', -8.2, 76.1),
    ('R31', '5k1 1%', 'USB_CC1', 'GND', 28.1, 97.4),
    ('R32', '5k1 1%', 'GND', 'USB_CC2', 15.8, 97.4),
    ('R33', '10k 1%', 'USB_OK', 'USB_5V', 15.8, 95.3),
    ('R34', '22k', 'USB_OK', 'GND', 15.8, 93.2),
]:
    two(w, a[0], a[1], 'F', a[4], a[5], a[2], a[3])
for a in [
    ('C1', '1u 50V', 'V2V7', 'GND', 0.6, 92.8, 90),
    ('C2', '1u 50V', 'V1V2', 'GND', 4.4, 92.8, 90),
    ('C14', '100n', '+3V3', 'GND', 2.5, 92.8, 90),
    ('C15', '1u 50V', 'VBUS', 'GND', -1.3, 92.8, 90),
    ('C20', '1u 50V', 'GND', 'VS_RC', 8.0, 86.0, 0),
    ('C18', '100n', 'PWR_G', 'VBUS', -19.4, 103.6, 0),
    ('C19', '10n', 'VMAIN', 'PWR_G', -24.6, 103.6, 0),
    ('C16', '100n', 'VBUS_SENSE', 'GND', 7.6, 64.4, 0),
    ('C5', '220n', 'VMAIN', 'GND', -18.23, 88.7, 0),
    ('C24', '220n', 'VMAIN', 'GND', 25.27, 88.7, 0),
    ('C6', '1u 50V', 'GND', 'VCC12', -21.25, 78.55, 90),
    ('C21', '1u 50V', 'GND', 'VCC5', 22.25, 78.55, 90),
    ('C9', '100n', 'BOOT12', 'SW12', -17.85, 78.5, 0),
    ('C12', '100n', 'BOOT5', 'SW5', 25.65, 78.5, 0),
    ('C17', '100n', 'BOOST12', 'GND', -1.6, 72.4, 0),
    ('C28', '2u2 25V', 'GND', 'USB_5V', 28.1, 95.3, 0),
    ('C31', '100n', 'USB_CLAMP', 'GND', 24.6, 95.15, 90),
    ('C36', '10n', 'GND', 'EN12', -24.8, 86.5, 0),
    ('C30', '100n', '+3V3', 'GND', 5.4, 83.1, 0),
]:
    two(w, a[0], a[1], 'F', a[4], a[5], a[2], a[3], a[6], 'C_0805')
two(w, 'R15', '100k', 'F', -3.4, 65.95, 'BOOST12', 'RETRY12', 90)
row(w, 'J2', 'TO MAIN', 'JST_B10B_PH', 'F', [(-11.4 + 2 * i, 59.0) for i in range(10)], PW, 'JST B10B-PH-K-S')
row(w, 'J3', 'TO PICO', 'JST_B4B_PH', 'F', [(17.6 - 2 * i, 57.9) for i in range(4)], [('GND', 'GND'), ('D-', 'D-'), ('D+', 'D+'), ('GND', 'GND')], 'JST B4B-PH-K-S')
# ground pins next to the pad under their chip go straight to it
w.ties += [(0.1, 86.8, 1.1, 86.8), (2.3, 86.1, 2.3, 87.1), (3.3, 86.1, 3.3, 87.1), (4.0, 86.8, 3.0, 86.8), (-3.4, 69.175, -5.6, 69.175)]
w.tied |= {'U1.6', 'U1.25', 'U4.6', 'U4.9'}
w.solid |= {tuple(k.split('.')) for k in w.tied} | {('U1', k) for k in ('10', '12', '13')}
# the two data lines of the computer lie side by side from the socket through U5 to the plug, D+ on the left all the way. D- joins its two legs behind them, D+ before them, so neither goes round the other
for n_, k, z in (('D+', -1, '3 4'), ('D-', 1, '1 6')):
    a, o = z.split()
    wire(w, n_, 'F', 0.2, (21.45 + 0.25 * k, 100.14), ('y', 98.05), ('d', 0.7 * k, -0.7), f'U5.{a}', f'U5.{o}')
wire(w, 'D+', 'F', 0.2, 'J4.A6', ('y', 99.2), ('x', 20.2), 'J4.B6')
wire(w, 'D-', 'F', 0.2, 'J4.B7', ('y', 101.3), ('d', -0.2, 0.2), ('x', 20.9), ('d', -0.2, -0.2), 'J4.A7')
wire(w, 'D+', 'F', 0.3, 'U5.4', ('y', 92.3), ('d', -0.4, -0.4), ('x', 11.9), ('d', -0.7, -0.7), ('y', 63.9), ('d', 0.7, -0.7), ('x', 13.2), ('d', 0.4, -0.4), 'J3.3')
wire(w, 'D-', 'F', 0.3, 'U5.6', ('y', 91.8), ('d', -0.4, -0.4), ('x', 12.12), ('d', -0.42, -0.42), ('y', 64.12), ('d', 0.42, -0.42), ('x', 15.2), ('d', 0.4, -0.4), 'J3.2')
wire(w, 'USB_CLAMP', 'F', 0.3, 'U5.5', ('y', 93.2))
wire(w, 'USB_CLAMP', 'B', 0.3, (21.45, 93.2), (22.4, 94.15), ('x', 23.32))
wire(w, 'USB_CLAMP', 'F', 0.3, (23.32, 94.15), 'C31.1')
wire(w, 'GND', 'F', 0.3, 'U5.2', ('y', 95.6))
w.vias += [('USB_CLAMP', 21.45, 93.2), ('USB_CLAMP', 23.32, 94.15), ('GND', 21.45, 95.6)]
ground(w, 'U5.2')
w.holes = [(x, y, 2.4) for x in (-30.8, 30.8) for y in (59.0, 101.5)]
w.solid |= {(j, k) for j in ('J1', 'J4') for k in ('A1', 'B1')} | {('C15', '2'), ('C1', '2'), ('C2', '2'), ('J2', '3'), ('J2', '5'), ('C28', '1')} | {('U8', k) for k in ('1', '2', '3', '4', '5', '6', '7', '8', '11', '12')}
for n_ in {p[2] for q in w.parts for p in q['pads']} - {None, 'GND'}:  # no tracks under the shells of the two sockets, only the data lines cross right behind their legs
    w.away.setdefault(n_, []).extend((x - 4.4, 102.6 if n_ in ('D+', 'D-') else 100.85, x + 4.4, 107.5) for x in (0.05, 20.95))
w.away['VBUS'].append((10.8, 55.5, 35.0, 107.5))  # never under the two data lines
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
wire(w, '+12V', 'F', 0.35, 'U4.7', ('x', -1.8))
bent(w, '+12V', 'F', 1.0, (-1.8, 69.825), ('y', 62.5), ('x', -5.4), 'J2.4')
# both supply legs of the socket get wide tracks, the right one crosses below the two CC lines
wire(w, 'VBUS_IN', 'F', 0.5, 'J1.B4', ('y', 97.9))
wire(w, 'VBUS_IN', 'F', 0.5, 'J1.A4', ('y', 97.4))
wire(w, 'VBUS_IN', 'B', 0.6, (2.45, 97.4), ('x', -2.65))
w.vias += [('VBUS_IN', 2.45, 97.4), ('VBUS_IN', -2.65, 97.4)]
bent(w, '+5V_PICO', 'F', 1.0, (25.5, 63.8), ('y', 56.4), ('x', -11.4), 'J2.1')  # below both plugs, where it crosses nothing
wire(w, '+5V_PICO', 'F', 1.0, (-9.4, 56.4), 'J2.2')
wire(w, 'BOOST12', 'F', 0.3, 'U4.2', ('x', -10.8))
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
REV = {'main': 'r4', 'node': 'r2', 'lid': 'r2'}
for b in B.values():
    if b is w:  # two lines: no room for one
        b.texts += [('F', 'DragonBridge', -8.8, 89.0), ('F', 'power r6', -10.2, 87.4)]
    else:
        at0 = ('B', 18, -40) if b is n else ('F', (b.box[0] + b.box[2]) / 2, (b.box[1] + b.box[3]) / 2)  # on `node` only the back has room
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
    ('display', 'main', 'J3', 'display', None, 'red black yellow black blue green orange white violet'),
    ('knobs', 'main', 'J5', 'knobs', 'J1', 'white yellow green blue orange violet black'),
    ('lid', 'node', 'J3', 'lid', 'J1', 'white yellow green blue orange violet black red'),
    ('sensor', 'node', 'J5', 'sensor', 'J1', 'red black yellow green'),
]
# the display hangs on a flat cable: wire number at each contact of its plug, counted from the red edge. The model still draws loose wires in the colours above
FLAT = {'display': '1 2 3 4 5 6 7 8 9'}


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
