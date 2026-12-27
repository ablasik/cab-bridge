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

COL = dict(red='#c0262b', black='#202124', white='#ffffff', yellow='#e0b400', green='#2f9e44', blue='#2b6cb0', orange='#dd6b20', violet='#805ad5', grey='#8a8f98', brown='#7b4a2b')
ROW = {r[0]: r for r in ([c.strip() for c in l.strip('|').split('|')] for l in open('../CABLES.md').read().split('<!-- generated: cuts -->')[1].split('<!-- end')[0].strip().split('\n')[2:])}
WIRES = {c[0]: c[5].split() for c in CABLES} | {'motor': 'red black yellow blue'.split(), 'encoder': 'red black brown orange blue green yellow white'.split(), 'sensor': 'white white'.split()}  # the leads of the motor, as in cables.py
PH = 'JST PHR-%s (PH series, 2.0 mm), contacts JST SPH-002T-P0.5S'
XH = 'JST XHP-%s (XH series, 2.5 mm), contacts JST SXH-001T-P0.6'
IDC = 'Amphenol T8121%d%sCEU (2 x %d, 2.54 mm, %s strain relief)'
FLAT = 'grey flat ribbon cable, 28 AWG, pitch 1.27 mm, wire 1 red'
LOOSE = 'UL1007, 26 AWG, one colour per wire as drawn'
TINNED = 'no plug: wires stripped 3 mm and tinned'
W, H = landscape(A4)
c = canvas.Canvas('../drawings/cable-order.pdf', pagesize=(W, H), invariant=1)
c.setTitle('DragonBridge desk, cables to order')
c.setAuthor('Andrzej Blasik')
number = 0


def text(x, y, s, size=9, bold=False, align='l'):
    c.setFillColor(HexColor('#000000'))
    c.setFont('Helvetica-Bold' if bold else 'Helvetica', size)
    {'l': c.drawString, 'c': c.drawCentredString, 'r': c.drawRightString}[align](x * mm, y * mm, s)


def page(name, title, sets, length, a, b, wire, pairs, notes, step=7):
    """pairs: (contact at A, colour, contact at B, signal)"""
    global number
    number += 1
    text(15, 195, f'{number}. {title}', 16, True)
    text(282, 195, f'Quantity: {sets}', 14, True, 'r')
    for i, (k, v) in enumerate((('End A', a), ('End B', b), ('Wire', wire), ('Length', f'{length} mm from {"the plug to the tinned end" if b == TINNED else "plug to plug"}, tolerance +10 / -0 mm'))):
        text(15, 185 - 6 * i, k, 10, True)
        text(35, 185 - 6 * i, v, 10)
    n = len(pairs)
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


def sheet(name, b, wire, notes, sets=None, length=None, plug_=PH, sig=None):
    r, k = ROW[name], WIRES[name]
    sig = sig or [p[1] for c in CABLES if c[0] == name for p in plug(c[1], c[2])['pads']]
    a = plug_ % len(k)
    page(name, f'Cable "{name}"', sets or r[5], length or r[7], a, a if b is None else b, wire, [(i + 1, c, i + 1 if b is None else 'tinned', s_) for i, (c, s_) in enumerate(zip(k, sig))], notes)


STRAIGHT = ['Pin 1 to pin 1, straight through. Contact 1 is marked on the housing.']
sheet('panel', None, LOOSE, STRAIGHT)
sheet('lid', None, LOOSE, STRAIGHT)
sheet('display', TINNED, 'UL1007, 28 AWG, one colour per wire as drawn', ['End B is soldered to the cable of a display by the customer.'])
sheet('motor', TINNED, 'UL1007, 24 AWG, one colour per wire as drawn', ['End B is soldered to the leads of a motor by the customer.'], length=100, plug_=XH, sig=['A+', 'A-', 'B+', 'B-'])
sheet('encoder', TINNED, 'UL1007, 28 AWG, one colour per wire as drawn', ['End B is soldered to the leads of an encoder by the customer.'], length=100, plug_=XH, sig=['5 V', 'GND', 'A+', 'A-', 'B+', 'B-', 'Z+', 'Z-'])
sheet('sensor', TINNED, 'UL1007, 26 AWG, both wires white', ['End B is soldered to the leads of a sensor by the customer. The two wires are equal.'], sig=['3.3 V', 'NTC'])
for name, n, face, last in (
    ('ribbon', 10, 'the SAME face of the ribbon: both open downwards when the ribbon lies flat', None),
    ('knobs', 16, 'OPPOSITE faces of the ribbon: end A opens upwards, end B downwards when the ribbon lies flat', 'End B has NO strain relief, end A has one.'),
):
    end = lambda relief: IDC % (n, 'A101' if relief else 'A100', n // 2, 'with' if relief else 'without')
    page(
        name,
        f'Cable "{name}"',
        ROW[name][5],
        ROW[name][7],
        end(True),
        end(last is None),
        FLAT + f', {n} wires',
        [(i, 'red' if i == 1 else 'grey', i, '') for i in range(1, n + 1)],
        ['Contact 1 (triangle) at the red wire at BOTH ends.', f'Seen with the ribbon folded back over the strain relief, the sockets sit on {face}.', last or 'Ribbon folded back over both sockets, strain relief fitted.', 'Do not fold the long part of the ribbon.'] + ([] if last is None else ['Lay the ribbon flat, seen from above, end A at the left, the red wire at the FAR edge: both sockets then sit on their faces as said above.', 'At each socket the ribbon leaves towards the side of its polarising key.']),
        step=7 if n < 16 else 5.6,
    )
c.save()
