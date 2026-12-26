# One drawing of every cable for a maker of cables: ../drawings/cable-order.pdf, from ../pcb/src/boards.py and the cutting list in ../CABLES.md.
# uv run --no-project --with reportlab python cable_order.py
import sys

sys.path.insert(0, '../pcb/src')
sys.dont_write_bytecode = True
from boards import CABLES, plug
from reportlab.lib.colors import HexColor
from reportlab.lib.pagesizes import A4, landscape
from reportlab.lib.units import mm
from reportlab.pdfgen import canvas

COL = dict(red='#c0262b', black='#202124', white='#ffffff', yellow='#e0b400', green='#2f9e44', blue='#2b6cb0', orange='#dd6b20', violet='#805ad5', grey='#8a8f98')
ROW = {r[0]: r for r in ([c.strip() for c in l.strip('|').split('|')] for l in open('../CABLES.md').read().split('<!-- generated: cuts -->')[1].split('<!-- end')[0].strip().split('\n')[2:])}
WIRES = {c[0]: c[5].split() for c in CABLES}
PH = 'JST PHR-%s (PH series, 2.0 mm), contacts JST SPH-002T-P0.5S'
IDC = 'Amphenol T812110A101CEU (2 x 5, 2.54 mm, with strain relief)'
FLAT = 'grey flat ribbon cable, 28 AWG, pitch 1.27 mm, wire 1 red'
LOOSE = 'UL1007, 26 AWG, one colour per wire as drawn'
W, H = landscape(A4)
c = canvas.Canvas('../drawings/cable-order.pdf', pagesize=(W, H), invariant=1)
c.setTitle('DragonBridge desk, cables to order')
c.setAuthor('Andrzej Blasik')
number = 0


def text(x, y, s, size=9, bold=False, align='l'):
    c.setFillColor(HexColor('#000000'))
    c.setFont('Helvetica-Bold' if bold else 'Helvetica', size)
    {'l': c.drawString, 'c': c.drawCentredString, 'r': c.drawRightString}[align](x * mm, y * mm, s)


def page(name, title, sets, length, a, b, wire, pairs, notes):
    """pairs: (contact at A, colour, contact at B, signal)"""
    global number
    number += 1
    text(15, 195, f'{number}. {title}', 16, True)
    text(282, 195, f'Quantity: {sets}', 14, True, 'r')
    for i, (k, v) in enumerate((('End A', a), ('End B', b), ('Wire', wire), ('Length', f'{length} mm from plug to plug, tolerance +10 / -0 mm'))):
        text(15, 185 - 6 * i, k, 10, True)
        text(35, 185 - 6 * i, v, 10)
    n, step = len(pairs), 7
    top = 150
    c.setLineWidth(1)
    for x, lab in ((60, 'A'), (220, 'B')):
        c.setStrokeColor(HexColor('#000000'))
        c.rect((x - 9) * mm, (top - n * step - 0) * mm, 18 * mm, (n * step + 3) * mm)
        text(x, top + 6, f'End {lab}', 11, True, 'c')
    for i, (p, col, q, sig) in enumerate(pairs):
        y = top - 3 - i * step
        text(48, y - 1, sig, 9, False, 'r')
        text(60, y - 1.3, str(p), 11, True, 'c')
        text(220, y - 1.3, str(q), 11, True, 'c')
        for w, k in ((4.2, '#000000'), (3, COL[col])):  # dark edge, so that a white wire shows
            c.setLineWidth(w)
            c.setStrokeColor(HexColor(k))
            c.line(69 * mm, y * mm, 211 * mm, y * mm)
        text(140, y + 1.2, col, 8, False, 'c')
    for i, s in enumerate(notes):
        text(15, 48 - 6 * i, '- ' + s, 10)
    text(15, 10, 'DragonBridge desk, cable order. Every cable is tested for continuity and shorts, all contacts, before shipping.', 8)
    c.showPage()


one = lambda name, sig: [(i + 1, k, i + 1, s) for i, (k, s) in enumerate(zip(WIRES[name], sig))]
signals = lambda name: [p[1] for k in CABLES if k[0] == name for p in plug(k[1], k[2])['pads']]
for name in ('power', 'knobs', 'lid', 'sensor'):
    r = ROW[name]
    page(name, f'Cable "{name}"', r[5], r[7], PH % r[3], PH % r[3], LOOSE, one(name, signals(name)), ['Pin 1 to pin 1, straight through. Contact 1 is marked on the housing.'])
page(
    'display',
    'Cable "display"',
    1,
    ROW['display'][7],
    PH % 9,
    'no plug: wires separated over the last 12 mm, stripped 3 mm and tinned',
    FLAT + ', 9 wires (wire 10 removed)',
    [(i, 'red' if i == 1 else 'grey', 'cut', s) for i, s in enumerate(signals('display'), 1)],
    ['Wire 1 (red edge) goes into contact 1, wire 2 into contact 2 and so on.', 'At end A separate the wires over the last 12 mm at most. Do not use loose wires: the order in the ribbon matters.'],
)
page(
    'usb',
    'Cable "USB data"',
    1,
    ROW['usb'][7],
    PH % 4,
    'USB 2.0 Micro-B plug, straight, overmoulded, housing at most 11 mm wide and 7.5 mm thick',
    '28 AWG, white and green twisted round each other over the whole length',
    [(1, 'black', '5', 'GND'), (2, 'white', '2', 'D-'), (3, 'green', '3', 'D+')],
    ['Contacts 1 (+5 V) and 4 (ID) of the USB plug stay OPEN. Contact 4 of the PHR-4 stays empty.', 'D- and D+ are a twisted pair, about one turn per 20 mm.'],
)
for name, key, side in (('ribbon left', 'ribbon left', 'WITH THE KEY'), ('ribbon right', 'ribbon right', 'WITHOUT THE KEY (smooth side)')):
    page(
        name,
        f'Cable "{name}"',
        1,
        ROW[key][7],
        IDC,
        IDC,
        FLAT + ', 10 wires',
        [(i, 'red' if i == 1 else 'grey', i, '') for i in range(1, 11)],
        [
            'Contact 1 (triangle) at the red wire at BOTH ends.',
            'The two sockets sit on OPPOSITE faces of the ribbon: end A opens upwards, end B downwards when the ribbon lies flat.',
            f'At both sockets the ribbon leaves on the side {side}.',
            'Ribbon folded back over the socket, strain relief fitted. Do not fold the ribbon anywhere else.',
        ],
    )
c.save()
