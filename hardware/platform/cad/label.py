# The rating label for the underside of the control module: ../drawings/label.pdf, 70 x 40 mm.
# uv run --no-project --with reportlab python label.py
# CE stays off the label until the desk that carries it was assessed and its EU declaration of conformity is signed. Only then: label.py --ce
import math, sys

from reportlab.lib.units import mm
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen import canvas

F = '/System/Library/Fonts/Supplemental/Arial'
for n, f in (('A', F + '.ttf'), ('B', F + ' Bold.ttf')):
    pdfmetrics.registerFont(TTFont(n, f))
W, H = 70, 40
c = canvas.Canvas('../drawings/label.pdf', pagesize=(W * mm, H * mm), invariant=1)
c.setTitle('DragonBridge desk, rating label')
c.setAuthor('Andrzej Błasik')
c.scale(mm, mm)


def text(x, y, s, size=2.1, font='A'):
    c.setFont(font, size)
    c.drawString(x, y, s)


def lines(w, *P):
    c.setLineWidth(w)
    for a in P:
        c.line(*a)


def bin_(x, y, h):  # crossed-out wheeled bin with the bar for products after 13 August 2005 (EN 50419); x: middle, y: foot of the bar, h: height without the bar
    c.saveState()
    c.translate(x, y)
    c.scale(h / 10, h / 10)
    c.rect(-3.4, 0, 6.8, 1.4, fill=1, stroke=0)
    c.translate(0, 2.4)
    c.setLineCap(1)
    lines(0.35, (-2.3, 7.6, -1.8, 1.4), (2.3, 7.6, 1.8, 1.4), (-1.8, 1.4, 1.2, 1.4), (-2.8, 7.6, 2.8, 7.6), (-2.5, 7.6, -2.1, 8.5), (2.5, 7.6, 2.1, 8.5), (-2.1, 8.5, 2.1, 8.5), (-0.7, 8.5, -0.7, 9), (0.7, 8.5, 0.7, 9), (-0.7, 9, 0.7, 9))
    c.rect(-1.2, 5.6, 2.4, 0.9, fill=0)
    c.circle(1.7, 1, 0.8, fill=1)
    lines(0.45, (-3.6, 0.2, 3.6, 9.4), (-3.6, 9.4, 3.6, 0.2))
    c.restoreState()


def ce(x, y, h):  # the official drawing: both letters are arcs of circles, height h, at least 5 mm
    c.saveState()
    c.translate(x, y)
    c.scale(h / 20, h / 20)
    c.setLineWidth(3)
    a = math.degrees(math.asin(0))
    for m in (10, 27):
        c.arc(m - 8.5, 1.5, m + 8.5, 18.5, 90 + a, 180)
    lines(3, (18.5, 10, 26, 10))
    c.restoreState()


c.setLineWidth(0.2)
c.roundRect(0.3, 0.3, W - 0.6, H - 0.6, 2)
text(4, 33.2, 'DragonBridge', 4.6, 'B')
text(4, 29.4, 'Control desk for a train simulator', 2.5)
text(4, 24.6, 'Input  USB-C Power Delivery  20 V', 2.5, 'B')
x = 4 + pdfmetrics.stringWidth('Input  USB-C Power Delivery  20 V', 'B', 2.5) + 0.8
lines(0.25, (x, 25.7, x + 2.4, 25.7), *[(x + 0.9 * i, 25.1, x + 0.9 * i + 0.6, 25.1) for i in range(3)])  # direct current
text(x + 3.2, 24.6, '2.25 A' if '--three' in sys.argv else '1.5 A', 2.5, 'B')  # three motor levers need more
for i, k in enumerate(('Serial no.', 'Address')):
    text(4, 19.4 - 5 * i, k)
    lines(0.15, (17, 19.1 - 5 * i, 46, 19.1 - 5 * i))
text(4, 7.6, 'Andrzej Błasik')
text(4, 4.6, 'andrzej.blasik@icloud.com')
bin_(62, 4, 9)
if '--ce' in sys.argv:
    ce(47.5, 5, 6)
c.showPage()
c.save()
