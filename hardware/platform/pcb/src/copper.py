# copper.py NAME : measures the narrowest track and the smallest gap in ../gerber/desk-NAME.zip, also between two pieces of one net, and stops when they are finer than the least clearance set in the KiCad project, when copper lies within 3 mm of the middle of a screw hole, and when an inner layer is not one whole area without tracks
# uv run --no-project --with gerbonara --with shapely python copper.py NAME
import sys, tempfile, warnings, zipfile

sys.dont_write_bytecode = True
warnings.simplefilter('ignore')
from boards import B
from gerbonara import GerberFile
from gerbonara.utils import MM
from shapely.geometry import Point, Polygon
from shapely.ops import nearest_points, unary_union
from shapely.strtree import STRtree

n = sys.argv[1]
b, z, bad = B[n], zipfile.ZipFile(sys.argv[2] if len(sys.argv) > 2 else f'../gerber/desk-{n}.zip'), []
for side in ('.GTL', '.GBL', *(f'.{e}' for e in b.inner.values())):
    G, w = [], []
    for o in GerberFile.open(z.extract(f'desk-{n}{side}', tempfile.mkdtemp())).objects:
        if type(o).__name__ == 'Line':
            w.append(MM(o.aperture.diameter, o.aperture.unit))
        for p in o.to_primitives(unit=MM):
            q = p.to_arc_poly().approximate_arcs(max_error=0.005).outline
            if len(q) > 2:
                G.append(Polygon(q).buffer(0))
    P = [g for g in getattr(unary_union(G), 'geoms', [unary_union(G)]) if not g.is_empty]
    T = STRtree(P)
    gaps = [(a.distance(P[j]), *nearest_points(a, P[j])[0].coords[0]) for i, a in enumerate(P) for j in T.query(a.buffer(0.5)) if j > i]
    d, x, y = min(gaps, default=(9, 0, 0))
    print(f'{n} {side}: narrowest track {min(w, default=9):.2f}, smallest gap {d:.3f} at {x - 100 + b.box[0]:.2f}, {y + 100 + b.box[3]:.2f}')
    if min(w, default=9) < b.limit - 0.002 or d < b.limit - 0.002:
        bad.append(f'{side} finer than {b.limit} mm')
    screw = min(g.distance(Point(h[0] + 100 - b.box[0], h[1] - 100 - b.box[3])) for g in P for h in b.holes)
    print(f'  copper to the middle of a screw hole {screw:.3f}')
    if screw < b.near - 0.02:  # arcs are drawn as chords
        bad.append(f'{side} copper at a screw')
    if side[1:] in b.inner.values() and (w or sum(g.area > 10 for g in P) != 1):
        bad.append(f'{side} is not one whole area')
sys.exit(f'{n}: {bad}' if bad else 0)
