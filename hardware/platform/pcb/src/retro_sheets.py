"""Where each part stands on the sheets of retro.py. Places in steps of 2.54 mm from the upper left corner, y down."""
from retro import Pen, Sheet


def caption(s, number):
    text = f'Diagram {number}. DragonBridge. {s.title}'
    s.note(s.w - 6, s.h - 5, text, 3.0, 'right', bold=True)


def lid():
    s = Sheet('lid', 'A4', ['+12V'])
    for i, ref in enumerate(('SW1', 'SW2', 'SW3')):
        y = 15 + i * 18
        s.contact(ref, 28, y, '2', '1', label=(0, -1.8, 'row'))
        s.lamp(ref, 28, y + 8, '3', '4')
        s.frame(18, y - 5, 38, y + 11)
    s.plug('J1', 78, 14, ['3', '', '', '', '6', '', '', '', '', '2', '', '', '', '5', '', '', '', '', '1', '', '', '', '4', '', '8', '7'], 'L', 8)
    caption(s, 5)
    return s


def encoder(s, ref, x, y, a, b, push, common):
    """Three contacts of a knob on one common line."""
    p, pins = Pen(), []
    for row, (pin, name) in enumerate(((a, 'A'), (b, 'B'), (push, 'push'))):
        v = row * 6
        p.ring(1, v, .15)
        p.ring(-1, v, .15)
        p.line((-.9, -.1 + v), (1, -.8 + v))
        p.line((1.15, v), (5, v))
        p.line((-1.15, v), (-3, v))
        p.text(0, v + 1.1, name, 1.3, 'middle')
        pins.append((pin, 5, v, 'R'))
    p.line((-3, 0), (-3, 17))
    for v in (6, 12):
        p.ring(-3, v, .2, fill=True)
    p.box(-4, -2.5, 3, 15, dash=True)
    s.numbers(p, pins, 2)
    p.text(-2.6, 16, common.replace('+', ','), 1.3)
    s.unit(ref, x, y, p, [*pins, (common, -3, 17, 'D')], (-4, -2, 3, 15), (-4, -4.8, 'left'))


def knobs():
    s = Sheet('knobs', 'A3', ['+3V3'])
    s.note(10, 8, 'Display')
    s.plug('J1', 22, 14, ['1', 'GND=2+4+16', '', '3', '', '', '5', '', '', '6', '7', '8', '9'], 'R', 9)
    s.buffer('U1', 42, 21, '1', '6', step=True)
    s.buffer('U1', 42, 27, '3', '4', step=True)
    s.r('R1', 54, 21, 'h', '2')
    s.r('R2', 54, 27, 'h', '2')
    s.plug('J2', 74, 14, ['1', '2', '', '3', '', '', '4', '', '', '5', '6', '7', '8'], 'L', 9)
    s.chip('U1', 100, 20, 5, T=['', '5'], B=['', '2'], h=5, title=False)
    s.c('C1', 112, 22)
    s.c('C2', 120, 22)
    s.r('R71', 136, 18, top='1')
    s.d('D11', 136, 25, 'D', 'led')
    s.note(98, 12, 'Supply')
    s.note(10, 50, 'Knobs')
    for ref, y, n in (('SW1', 62, 1), ('SW2', 90, 2)):
        encoder(s, ref, 22, y, '1', '3', '4', '2+5+6+7')
        for i in range(3):
            yy = y + i * 6
            s.r(f'R{n}{i + 1}', 38, yy, 'h', '2' if i == 0 else '1')
            s.c(f'C{n}{i + 1}', 50 + 8 * (2 - i), yy + 2)
    s.plug('J1', 96, 70, ['10', '11', '12', '', '13', '14', '15'], 'L', 12)
    caption(s, 4)
    return s


PANEL = 'SW2 SW1 SW6 SW5 SW9 SW10 SW11 SW12 SW8 SW7 SW4 SW3'.split()  # in the order of the inputs of U1


def panel():
    s = Sheet('panel', 'A2', ['+3V3', '+12V'])
    s.note(6, 6, 'Twelve buttons')
    for i, ref in enumerate(PANEL):
        n, y = int(ref[2:]), 16 + i * 12
        gnd = next(p for p in '12' if s.net[ref, p] == 'GND')
        s.contact(ref, 14, y, gnd, '21'[gnd == '2'], label=(0, -1.8, 'row'))
        s.r(f'R{n}', 25, y - 2)
        s.c(f'C{n + 10}', 32, y + 2)
        s.r(f'R{n + 20}', 42, y, 'h', '1')
    s.note(80, 48, 'Reads the buttons')
    s.chip('U1', 80, 56, 16, L=['21', '22', '23', '24', '26', '27', '1', '2', '4', '5', '6', '7', '', '25', '28', '3', '8'],
           R=['VDD, RESET=9+18', '', '12', '13', '20', '', '19', '11', '14', '', '', '', 'A0, A1, A2, VSS=10+15+16+17'])
    s.c('C1', 84, 100)
    s.c('C4', 92, 100)
    s.note(130, 6, 'Drives the lamps')
    s.chip('U2', 140, 26, 16, L=['VCC, RESET, A2=4+17+20', '', '18', '19', '', '1', '', 'A0, A1, A3, GND=2+3+5+8+13+16'], R=['6', '9', '10', '11', '12', '15', '', 'OUT1, OUT6=7+14'])
    s.c('C2', 148, 48)
    s.chip('U3', 140, 98, 16, L=['VCC, RESET, A0, A2=2+4+17+20', '', '18', '19', '', '1', '', 'A1, A3, GND=3+5+8+13+16'], R=['6', '9', '10', '11', '12', '15', '', 'OUT1, OUT6=7+14'])
    s.c('C3', 148, 120)
    s.note(196, 6, 'Twelve lamps')
    for i, ref in enumerate('SW10 SW6 SW2 SW1 SW5 SW9 SW12 SW8 SW4 SW3 SW7 SW11'.split()):
        y = 16 + i * 11
        s.lamp(ref, 208, y, '4', '3')
    s.plug('J1', 88, 122, ['1', '3', 'GND=2+4+6+8', '', '7', '5', '9'], 'R', 9)
    s.r('R71', 122, 128, top='1')
    s.d('D11', 122, 136, 'D', 'led')
    caption(s, 3)
    return s


def bridge(s, x, y, ref, high, low, sense, boot, pins, extra=0):
    """One half of a coil: its part of U1, two transistors, the resistor that measures the current."""
    bs, hs, bm, ls, csp, csn = pins
    f = x + 23 + extra
    s.chip('U1', x, y, 8, R=[bs, '', hs, '', '', bm, '', ls, '', csp, '', csn], label=(0, -1.4, 'left'), title=False)
    s.c(boot, x + 13, y + 9, top=next(n for n in '12' if s.net[boot, n] == s.net['U1', bs.split('=')[1]]))
    s.fet(ref, f, y + 5, *high)
    s.fet(ref, f, y + 15, *low)
    s.r(sense, f, y + 21)


def lever():
    s = Sheet('lever', 'A1', ['+3V3', '+12V'])
    # supply
    s.note(10, 7, 'Ribbons')
    bus = ['1', '3', '9', '10', '5', '7', 'GND=2+4+6+8']
    s.plug('J1', 20, 14, bus, 'R', 9)
    s.plug('J2', 20, 36, bus, 'R', 9)
    s.r('R71', 42, 17, top='1')
    s.d('D11', 42, 24, 'D', 'led')
    s.note(48, 7, 'Fuse of the module, 0,5 A')
    s.c('C24', 53, 17, top='2')
    s.r('R6', 62, 17, top='2')
    s.r('R7', 62, 24)
    s.chip('U6', 74, 14, 12, L=['1', '', '', '2', '', '4'], R=['10', '', '7', '8', '', '9'], B=['', '', 'GND=3+5+6+11'])
    s.r('R8', 101, 25)
    s.c('C25', 93, 25)
    s.c('C27', 109, 17, plus=True)
    s.d('D1', 117, 17, 'U', 'z')
    s.c('C15', 125, 17)
    s.c('C14', 133, 17)
    s.c('C16', 141, 17)
    s.note(154, 7, 'Supplies of the motor chip')
    s.chip('U1', 154, 14, 16, L=['VSA, WAKE=18+19', 'VS=53', '', '', '', 'VCC_IO, DRV_EN=9+21', '', '14', '15'],
           R=['17', '', '25', '23', '24', '28', '7', '54', '', '27', '', '26'], B=['', '', '', 'GND=8+16+55+65'])
    s.c('C19', 144, 31)
    s.coil('L1', 178, 15)
    s.c('C11', 178, 35, top='1')
    for ref, x in (('C17', 188), ('C18', 196), ('C12', 204), ('C21', 212), ('C20', 220), ('C13', 228)):
        s.c(ref, x, 38)
    s.c('C9', 236, 17)
    s.c('C10', 246, 17)
    s.c('C23', 256, 17)
    s.note(264, 7, '3,3 V')
    s.chip('U5', 266, 14, 10, L=['3'], R=['OUT, TAB=2+4'], B=['', '', '1'], h=5)
    s.c('C22', 290, 18, plus=True)
    s.r('R72', 302, 18, top='1')
    s.d('D12', 302, 25, 'D', 'led')
    # which of the two run lines the module listens to
    s.contact('SW1', 46, 44, '1', '4', label=(0, -1.8, 'row'))
    s.contact('SW1', 46, 50, '2', '3')
    s.r('R33', 56, 47, 'h', '1')
    s.c('C28', 64, 49)
    # power stage
    s.note(10, 58, 'Coil A')
    bridge(s, 12, 66, 'Q1', ('2', '7+8', '1'), ('4', '5+6', '3'), 'R1', 'C3', ('BS=52', 'HS=51', 'BM=50', 'LS=49', 'CSP=48', 'CSN=47'))
    bridge(s, 50, 66, 'Q2', ('4', '5+6', '3'), ('2', '7+8', '1'), 'R2', 'C4', ('BS=41', 'HS=42', 'BM=43', 'LS=44', 'CSP=45', 'CSN=46'))
    s.note(88, 58, 'Coil B')
    bridge(s, 90, 66, 'Q3', ('2', '7+8', '1'), ('4', '5+6', '3'), 'R3', 'C5', ('BS=40', 'HS=39', 'BM=38', 'LS=37', 'CSP=36', 'CSN=35'))
    bridge(s, 128, 66, 'Q4', ('4', '5+6', '3'), ('2', '7+8', '1'), 'R4', 'C6', ('BS=29', 'HS=30', 'BM=31', 'LS=32', 'CSP=33', 'CSN=34'), 18)
    s.d('D2', 152, 74, 'U', 's')
    s.fet('Q8', 160, 84, '1', '3', '2')
    s.plug('J4', 196, 74, ['1', '', '2', '', '3', '', '4'], 'L', 8)
    motor(s, 213, 81)
    # brake
    s.note(228, 58, 'Brake resistor')
    s.buffer('U7', 250, 89, '1', '6', step=True)
    s.r('R41', 240, 91)
    s.r('R44', 260, 91)
    s.fet('Q10', 272, 89, '1', '3', '2')
    s.r('R43', 272, 82, top='1')
    s.r('R42', 272, 76, top='1')
    s.r('R45', 272, 70, top='1')
    s.c('C7', 284, 70)
    s.c('C8', 294, 70)
    s.chip('U7', 288, 84, 5, T=['', '5'], B=['', '2'], h=5, title=False)
    s.c('C36', 300, 86)
    s.buffer('U7', 314, 87, '3', '4', step=True)
    # control
    s.note(10, 100, 'RS-485')
    s.chip('U4', 40, 104, 10, L=['6', '', '7'], R=['1', '4', 'RE, DE=2+3'], T=['', '', '8'], B=['', '', '5'], h=6, label=(6, 7.3, 'left'))
    s.c('C26', 24, 108)
    s.r('R9', 62, 112)
    s.r('R74', 74, 112, top='1')
    s.d('D14', 74, 119, 'D', 'led')
    s.note(10, 122, 'Encoder of the motor')
    s.plug('J5', 20, 128, ['1', '2', '', '3', '4', '', '', '5', '6', '', '', '7', '8'], 'R', 9)
    s.c('C2', 34, 126)
    s.receiver('U3', 58, 136, '10', '9', '11')
    s.receiver('U3', 58, 144, '2', '1', '3')
    s.receiver('U3', 58, 152, '6', '7', '5')
    s.receiver('U3', 98, 134, '14', '15', '13')
    s.chip('U3', 108, 131, 5, T=['', 'VCC, G=4+16'], B=['', 'GND, /G=8+12'], h=7, title=False, label=(5.6, 3, 'left'))
    s.c('C1', 122, 135)
    s.note(10, 160, 'Motor temperature')
    s.plug('J6', 20, 164, ['1', '2'], 'R', 9)
    s.r('R30', 34, 167, 'h', '1')
    s.r('R31', 42, 169)
    s.c('C34', 50, 169, top='2')
    s.note(74, 160, 'Crystal')
    s.crystal('Y1', 82, 168, '1', '3', '2+4')
    s.c('C29', 74, 170)
    s.c('C33', 90, 170)
    s.note(74, 180, 'Memory')
    s.chip('U8', 78, 186, 12, L=['E0-E2, WC, VSS=1+2+3+4+7'], R=['8', '', '5', '6'], h=8)
    s.c('C35', 100, 185)
    s.r('R26', 110, 186)
    s.r('R27', 118, 186)
    s.note(10, 180, 'Three buttons')
    s.plug('J3', 20, 188, ['1', '', '', '', '', '', '2', '', '', '', '', '', '3', '', '7'], 'R', 9)
    for i in range(3):
        y = 189 + i * 12
        s.r(f'R{20 + i}', 34, y - 2)
        s.c(f'C{30 + i}', 42, y + 2)
        s.r(f'R{23 + i}', 52, y, 'h', '1')
    s.note(146, 122, 'Motor chip, control')
    s.chip('U1', 146, 128, 18, L=['63', '62', '64', '', '12', '5', '6', '', '22', '', '61', '', '56', '57', '', '3', '4', '', '2', '10', '11'],
           R=['13', '', '20', '', '', '58', '', '', '', '', '', '59', '', '', '', '', '', '60', '', '', '1'], title=False, label=(0, -1.4, 'left'))
    s.r('R73', 184, 122, top='1')
    s.d('D13', 184, 128, 'D', 'led')
    s.note(208, 122, 'Lamps of the buttons and their glow')
    for i, y in enumerate((139, 151, 163)):
        s.r(f'R{34 + i}', 200, y + 2, top='1')
        s.fet(f'Q{5 + i}', 214, y, '1', '3', '2')
        s.r(f'R{37 + i}', 232, y - 3, 'h', '1')
        s.d(f'D{3 + i}', 242, y - 3, 'R', label=(0, -1.5, 'row'))
    s.r('R40', 236, 181, top='1')
    s.fet('Q9', 250, 179, '1', '3', '2')
    s.plug('J3', 280, 130, ['4', '', '', '', '', '', '5', '', '', '', '', '', '6', '', '8'], 'L', 9)
    caption(s, 2)
    return s


def motor(s, x, y):  # belongs to no part of the board, as the picture tube on the diagram of a television set
    p = s.decor
    p.ring(x, y, 5, width=.35)
    p.ring(x, y, 1.6, width=.35)
    p.text(x, y, 'M', 2.4, 'middle')
    p.line((x - 9, y - 6), (x - 9, y - 6.5), (x, y - 6.5), (x, y - 4.4), width=.2)
    p.coil(x - 1.6, y - 3, 4)
    p.coil(x - 3, y - 1.6, 4, up=True)
    s.words(x - 3, y + 6.6, 'stepper motor')
    p.text(x, y + 6.6, 'stepper motor', 1.6, 'middle')
    s.block(x - 5, y - 5, x + 5, y + 5, 'motor')


def buzzer(s, ref, x, y):
    p, pins = Pen(), [('1', 0, -3, 'U'), ('2', 0, 3, 'D'), ('3', 4, -1, 'R'), ('4', 4, 1, 'R')]
    p.line((0, -3), (0, 3))
    p.line((0, -1.5), (0, 1.5), width=.5)
    p.bow((0, -1.5), (1.5, 0), (0, 1.5), width=.35)
    p.line((2, -1), (4, -1))
    p.line((2, 1), (4, 1))
    p.box(-1, -2, 2, 2, dash=True)
    s.numbers(p, pins, 1.5)
    s.unit(ref, x, y, p, pins, (-1, -2, 2, 2), (3, 2.6, 'left'))


def main():
    s = Sheet('main', 'A1', ['+3V3', '+12V'])
    # from the charger to VMAIN
    s.note(10, 7, 'Charger, 20 V')
    s.plug('J1', 20, 14, ['VBUS=A4+B4', '', '', '', '', '', '', '', '', '', 'CC1=A5', '', 'CC2=B5', '', 'GND=A1+B1+S1+S2+S3+S4', '', 'A6', 'B6', 'A7', 'B7', 'A8', 'B8'], 'R', 9)
    s.d('D3', 36, 17, 'U', 'z')
    s.fuse('F1', 46, 15, 'h', '2')
    s.c('C15', 54, 17)
    s.r('R3', 64, 17, top='2')
    s.r('R4', 64, 24)
    s.c('C16', 72, 24)
    s.chip('D4', 34, 46, 6, T=['K1=2', '', 'K2=1'], B=['', '3'], h=4, label=(6.6, 2.4, 'left'))
    s.note(60, 30, 'Asks the charger for 20 V')
    s.chip('U1', 64, 34, 16, L=['CC1=1+2', 'CC2=4+5', '', '7', '8', '', '3', '9', '11'], R=['24', '22', '18', '23', '21', '16', '', '17', '15', '19', '20', '14'], B=['', '', 'GND, ADDR, RESET=6+10+12+13+25'])
    s.c('C14', 58, 57)
    s.r('R1', 96, 27, top='1')
    s.c('C20', 104, 33)
    s.r('R2', 92, 39, 'h', '1')
    s.c('C1', 104, 47)
    s.c('C2', 94, 51)
    s.r('R6', 112, 33, top='2')
    s.r('R5', 112, 17, top='2')
    s.c('C18', 120, 17, top='2')
    s.passes('Q2', 128, 15, '1+2+3', '5+6+7+8', '4')
    s.c('C19', 136, 17)
    s.r('R71', 144, 17, top='1')
    s.d('D11', 144, 24, 'D', 'led')
    # 12 V
    s.note(152, 7, '12 V for the lamps')
    s.c('C5', 154, 17)
    s.c('C4', 162, 17)
    s.r('R7', 172, 17, top='1')
    s.r('R8', 172, 25)
    s.c('C36', 164, 25)
    s.chip('U3', 184, 14, 12, L=['3', '', '', '2', '', '', '8', '', 'RT, GND=10+11'], R=['4', '', '', '9', '', '5', '6', '7', '', '1'])
    s.c('C6', 176, 34)
    s.d('D6', 190, 9, 'L', 's', label=(0, -1.5, 'row'))
    s.r('R9', 206, 17, top='1')
    s.r('R10', 206, 25)
    s.r('R17', 200, 38, top='1')
    s.r('R35', 208, 38, top='2')
    s.c('C7', 216, 17)
    s.c('C8', 226, 17)
    s.r('R72', 236, 17, top='1')
    s.d('D12', 236, 24, 'D', 'led')
    s.note(248, 7, 'Switch and fuse of the lamps')
    s.c('C17', 246, 17)
    s.r('R15', 254, 31, top='1')
    s.chip('U4', 280, 14, 14, L=['VS, DIAG_EN=2+8', '', '', '1', '', '4', '', '', '5'], R=['7', '', '', '3'], B=['', '', '', 'GND=6+9'])
    s.r('R36', 268, 21, 'h', '1')
    s.r('R18', 262, 23, top='1')
    s.r('R16', 262, 40)
    s.r('R14', 270, 40)
    s.r('R20', 304, 19)
    # 5 V and the Pico
    s.note(120, 48, '5 V for the Pico')
    s.c('C24', 124, 57)
    s.c('C3', 132, 57)
    s.chip('U2', 146, 54, 12, L=['VIN, EN=2+3', '', '', 'VCC, RT=8+11', '', '10'], R=['4', '', '', '9', '', '5', '6', '7', '1'])
    s.c('C21', 138, 63)
    s.r('R12', 168, 57, top='1')
    s.r('R13', 168, 65)
    s.c('C10', 176, 57)
    s.c('C11', 186, 57)
    s.d('D5', 196, 57, 'U', 'z')
    s.r('R73', 204, 57, top='1')
    s.d('D13', 204, 64, 'D', 'led')
    s.d('D1', 214, 55, 'R', 's')
    s.c('C60', 222, 57)
    s.note(236, 48, 'Pico, supply')
    s.chip('A1', 238, 54, 12, L=['39', '', '40', '37', '30'], R=['3V3=36', '', '35'], B=['', '', 'GND=3+8+13+18+23+28+33+38'], label=(8, 11.4, 'left'))
    s.c('C61', 262, 59)
    s.r('R74', 272, 58, top='1')
    s.d('D14', 272, 65, 'D', 'led')
    # control
    s.note(10, 84, 'Button panel')
    s.plug('J5', 20, 90, ['1', '3', 'GND=2+4+6+8', '', '9', '5', '7'], 'R', 9)
    s.r('R21', 40, 92)
    s.r('R22', 48, 92)
    s.note(60, 104, 'Reports of the supply')
    s.chip('U8', 62, 110, 14, L=['15', '14', '', '16', 'A0-A2, GND=1+2+3+8', '', '13'], R=['P1=5', 'P3=7', 'P4=9', 'P0=4', 'P5=10', 'P2, P6-P7=6+11+12'])
    s.r('R84', 86, 116, top='1')
    s.c('C30', 46, 119)
    s.note(136, 80, 'Pico, control')
    s.chip('A1', 136, 86, 18, L=['34', '', '29', '26', '27', '', '10', '', '', '', '', '', '', '', '', '', '', '', '', '', '', '', '16'],
           R=['21', '22', '24', '', '19', '20', '', '6', '7', '5', '', '', '31', '32', '17', '25', '14', '', '12', '11', '9', '', '4', '2', '15', '', '1'], title=True, label=(0, -2.3, 'left'))
    for name, y, rows, u, c, fuse, run1, run2, term, plug in (('Lever modules, left side', 84, 0, 'U6', 'C40', 'F2', 'R50', 'R60', 'R40', 'J2'), ('Lever modules, right side', 116, 0, 'U7', 'C41', 'F3', 'R51', 'R61', 'R41', 'J7')):
        s.note(200, y - 4, name)
        s.chip(u, 204, y + 4, 10, L=['4', '1', 'RE, DE=2+3'], R=['6', '', '7'], T=['', '', '8'], B=['', '', '5'], h=6, label=(6, 7.3, 'left'))
        s.c(c, 192, y + 2)
        s.r(term, 226, y + 7, top='1')
        s.plug(plug, 286, y, ['1', '3', '9', '', '10', '', '5', '', '7', 'GND=2+4+6+8'], 'L', 9)
        s.fuse(fuse, 270, y + 1, 'h', next(n for n in '12' if s.net[fuse, n] == 'VMAIN'))
        s.r(run1, 262, y + 13, 'h', '1')
        s.r(run2, 262, y + 17, 'h', '1')
    s.r('R23', 184, 107, top='1')
    s.r('R24', 176, 107, top='1')
    s.note(200, 148, 'Display and knobs')
    s.r('R37', 226, 157, 'h', '1')
    s.r('R38', 226, 161, 'h', '1')
    s.plug('J6', 286, 152, ['1', 'GND=2+4+16', '3', '', '5', '', '6', '7', '9', '', '10', '11', '12', '', '13', '14', '15', '', '8'], 'L', 12)
    s.r('R83', 268, 189)
    s.c('C63', 276, 193)
    for i, (ref, pins) in enumerate((('RN2', '81'), ('RN2', '72'), ('R27', '12'), ('RN2', '63'), ('RN2', '54'), ('R30', '12'))):
        s.r(ref, 208 + 9 * i, 194, pins=pins)
    s.note(222, 203, 'Buzzer')
    s.r('R81', 232, 218, 'h', '1')
    s.r('R82', 240, 220)
    s.fet('Q3', 252, 218, '1', '3', '2')
    buzzer(s, 'BZ1', 252, 209)
    s.d('D7', 244, 209, 'U', label=(-1, -.95, 'right'))
    s.r('R80', 262, 206, 'h', '2')
    s.c('C62', 270, 208)
    # computer
    s.note(10, 142, 'Computer, data only')
    s.plug('J4', 20, 148, ['VBUS=A4+B4', '', '', 'CC1=A5', '', 'CC2=B5', '', '', '', '', 'D+=A6+B6', '', 'D-=A7+B7', '', 'GND=A1+B1+S1+S2+S3+S4', '', 'A8', 'B8'], 'R', 9)
    s.c('C28', 36, 151)
    s.r('R33', 44, 149, 'h', '2')
    s.r('R34', 52, 151)
    s.r('R31', 44, 161)
    s.r('R32', 34, 163)
    s.chip('U5', 60, 166, 12, L=['', 'IO2, IO3=3+4', 'IO1, IO4=1+6'], R=['5', '', '2'], label=(0, -2.3, 'left'))
    s.c('C31', 82, 169)
    s.spring('X1', 54, 181)
    s.spring('X2', 54, 185)
    # card
    s.note(96, 170, '3,3 V for the card')
    s.c('C34', 100, 179)
    s.chip('U9', 108, 176, 10, L=['3'], R=['OUT, TAB=2+4'], B=['', '', '1'], h=5)
    s.c('C35', 130, 179, plus=True)
    s.c('C32', 140, 179)
    s.c('C33', 148, 179)
    s.note(96, 194, 'microSD card')
    s.r('R47', 108, 205, 'h', '1')
    s.r('R48', 108, 209, 'h', '1')
    for i, pins in enumerate(('18', '27', '36', '45')):
        s.r('RN1', 124 + 8 * i, 197, pins=pins)
    s.chip('U10', 160, 212, 12, L=['6', '3', '4', '1'], R=['5', '', '', '2'])
    s.plug('J8', 180, 192, ['4', '2', '5', '3', '7', '8', '1', 'GND=6+S1+S2+S3+S4', '9', '10'], 'L', 9)
    caption(s, 1)
    return s


SHEETS = {'main': main, 'lever': lever, 'panel': panel, 'knobs': knobs, 'lid': lid}
