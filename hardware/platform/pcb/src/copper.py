# copper.py NAME : measures the narrowest track and the smallest gap in ../gerber/desk-NAME.zip, also between two pieces of one net, and stops when they are finer than LIMIT in boards.py
# uv run --no-project --with gerbonara --with shapely python copper.py NAME
import sys, tempfile, warnings, zipfile

sys.dont_write_bytecode = True
warnings.simplefilter('ignore')
from boards import B, LIMIT
from gerbonara import GerberFile
from gerbonara.utils import MM
from shapely.geometry import Polygon
from shapely.ops import nearest_points, unary_union
from shapely.strtree import STRtree

n = sys.argv[1]
b, z, bad = B[n], zipfile.ZipFile(f'../gerber/desk-{n}.zip'), []
for side in ('Top', 'Bottom'):
    G, w = [], []
    for o in GerberFile.open(z.extract(f'desk-{n}-{side}.gbr', tempfile.mkdtemp())).objects:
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
    if min(w, default=9) < LIMIT - 0.002 or d < LIMIT - 0.002:
        bad.append(side)
sys.exit(f'{n}: finer than {LIMIT} mm on {bad}' if bad else 0)
