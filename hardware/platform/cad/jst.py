# JST PH and XH headers with their plugs, from the maker's drawings ePH.pdf and eXH.pdf: (header, pins, plug), pin 1 at x -, seat on z 0
from build123d import *


def bx(x0, y0, z0, x1, y1, z1):
    return Pos((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2) * Box(x1 - x0, y1 - y0, z1 - z0)


def ph_top(n):  # JST B*B-PH-K-S: pin 1 at x -, deeper half to y -
    w = (n - 1) * 2 + 3.9
    h = bx(-w / 2, -2.8, 0, w / 2, 1.7, 6) - bx(-w / 2 + 0.7, -2.2, 1, w / 2 - 0.7, 1.1, 6)
    return (
        h,
        [bx(-(n - 1) + 2 * i - 0.25, -0.25, -3.4, -(n - 1) + 2 * i + 0.25, 0.25, 5) for i in range(n)],
        bx(-(n - 1) - 1, -2.15, 1.05, (n - 1) + 1, 1.05, 8),
    )


def xh_top(n):  # JST B*B-XH-A, 2.5 mm pitch: pin 1 at x -, deeper half to y -, 9.8 mm high with its plug
    p = [2.5 * (i - (n - 1) / 2) for i in range(n)]
    w = (n - 1) * 2.5 + 4.9
    h = bx(-w / 2, -3.4, 0, w / 2, 2.35, 7) - bx(-w / 2 + 0.8, -2.6, 1.2, w / 2 - 0.8, 1.55, 7)
    pins = [bx(x - 0.32, -0.32, -3.4, x + 0.32, 0.32, 6) for x in p]
    return h - pins, pins, bx(p[0] - 1.6, -2.55, 1.25, p[-1] + 1.6, 1.5, 9.8)


def ph_side(n):  # S*B-PH-K-S: opening to y -
    w = (n - 1) * 2 + 3.9
    h = bx(-w / 2, -6.25, 0, w / 2, 1.35, 4.8) - bx(-w / 2 + 0.8, -6.25, 0.7, w / 2 - 0.8, -1.2, 4.1)
    return (
        h,
        [
            bx(-(n - 1) + 2 * i - 0.25, -0.25, -3.4, -(n - 1) + 2 * i + 0.25, 0.25, 2.65)
            + bx(-(n - 1) + 2 * i - 0.25, -5.4, 2.15, -(n - 1) + 2 * i + 0.25, 0.25, 2.65)
            for i in range(n)
        ],
        bx(-(n - 1) - 1, -8.25, 0.8, (n - 1) + 1, -1.3, 4.0),
    )
