"""Linear finite element model of the printed lever parts, straight from the STEP print files.

Every part is meshed with quadratic tetrahedra. Printed parts are not solid: "0.20mm Strength" prints
six walls and a 25 % grid inside, so elements deeper than the walls get the stiffness of the grid.

python fem.py          all cases at three mesh sizes, writes fem.json and fem-*.png
python fem.py --check  only the stem against the beam formula
"""
import json, sys
from multiprocessing import Pool
import numpy as np, gmsh
from pyamg.relaxation.relaxation import gauss_seidel
from scipy.sparse import csr_matrix
from scipy.sparse.linalg import LinearOperator, cg, splu
from scipy.spatial import cKDTree
from skfem import *
from skfem.helpers import ddot, sym_grad, eye, trace

PRINT = '../../hardware/platform/print/'
E_XY, E_Z = 1810.0, 1540.0  # MPa, Bambu PETG HF data sheet V1.0, ISO 527
NU = 0.38  # assumed, not in the data sheet
WALL, SHELL = 0.42 + 5 * 0.45, 0.8  # mm, six walls; 3 bottom and 5 top layers of 0.2 mm, mean
CORE = 0.2  # stiffness of the 25 % grid against the solid, assumed


def load(name, size, to_model):  # STEP to a mesh in the coordinates of the model, axis of the lever = 0,0,0
    gmsh.initialize()
    gmsh.option.setNumber('General.Terminal', 0)
    gmsh.model.occ.importShapes(PRINT + name + '.step')
    gmsh.model.occ.synchronize()
    for k, v in {'MeshSizeMax': size, 'MeshSizeMin': size / 3, 'MeshSizeFromCurvature': 12, 'Algorithm3D': 10}.items():
        gmsh.option.setNumber('Mesh.' + k, v)
    gmsh.model.mesh.generate(3)
    gmsh.model.mesh.optimize('Netgen')  # flat elements stall the solver
    tag, xyz, _ = gmsh.model.mesh.getNodes()
    kind, _, con = gmsh.model.mesh.getElements(3)
    pos = np.zeros(int(tag.max()) + 1, int)
    pos[tag.astype(int)] = np.arange(len(tag))
    t = pos[con[list(kind).index(4)].astype(int)].reshape(-1, 4).T
    gmsh.finalize()
    use = np.unique(t)
    new = np.full(len(tag), -1)
    new[use] = np.arange(len(use))
    p = xyz.reshape(-1, 3)[use].T
    p[:2] -= 128  # middle of the print bed
    return MeshTet(p, new[t]), to_model


def skin(m):  # True where the slicer prints solid plastic
    f = m.boundary_facets()
    P = m.p[:, m.facets[:, f]]
    n = np.cross((P[:, 1] - P[:, 0]).T, (P[:, 2] - P[:, 0]).T)
    n /= np.linalg.norm(n, axis=1)[:, None]
    flat = abs(n[:, 2]) > 0.7
    c = m.p[:, m.t].mean(1).T
    # points on every facet, dense enough that the distance is not that of a far corner
    w = np.array([[1, 1, 1], [4, 1, 1], [1, 4, 1], [1, 1, 4], [3, 3, 0], [0, 3, 3], [3, 0, 3]], float)
    w /= w.sum(1)[:, None]
    pts = np.einsum('dif,ki->fkd', P, w)
    wall = cKDTree(pts[~flat].reshape(-1, 3)).query(c)[0] < WALL
    lid = cKDTree(pts[flat].reshape(-1, 3)).query(c)[0] < SHELL if flat.any() else False
    return wall | lid


def solve(m, tm, fixed, loads, solid=False):
    """fixed: list of (where, directions), loads: list of (where, force vector). where(x, n) works in model coordinates.
    directions: matrix whose rows are the directions held, in model coordinates."""
    R, move = tm  # model = R print + move
    ib = Basis(m, ElementVector(ElementTetP2()), intorder=3)
    s = np.ones(m.nelements, bool) if solid else skin(m)
    e = np.where(s, 1.0, CORE)[:, None] * np.ones((1, ib.X.shape[1]))
    em = (2 * E_XY + E_Z) / 3  # one isotropic modulus: the two differ by 15 %, less than the scatter between prints
    lam, mu = em * NU / (1 + NU) / (1 - 2 * NU), em / 2 / (1 + NU)

    @BilinearForm
    def a(u, v, w):
        d = sym_grad(u)
        return w.e * (lam * trace(d) * trace(sym_grad(v)) + 2 * mu * ddot(d, sym_grad(v)))

    K = a.assemble(ib, e=e).tocsr()
    f = np.zeros(ib.N)
    bf = m.boundary_facets()
    P = m.p[:, m.facets[:, bf]]
    nrm = np.cross((P[:, 1] - P[:, 0]).T, (P[:, 2] - P[:, 0]).T).T
    nrm /= np.linalg.norm(nrm, axis=0)
    # outward: away from the element behind the facet
    c = m.p[:, m.t[:, m.f2t[0, bf]]].mean(1)
    nrm *= np.sign(np.einsum('df,df->f', P.mean(1) - c, nrm))
    X, N = R @ P.mean(1) + move[:, None], R @ nrm

    def basis(where):
        k = bf[where(X, N)]
        assert len(k) > 3, 'a load or support has no surface'
        return FacetBasis(m, ElementVector(ElementTetP2()), facets=k, intorder=3)

    for where, F in loads:
        fb = basis(where)
        area = Functional(lambda w: 1 + 0 * w.x[0]).assemble(fb)
        t = R.T @ np.asarray(F, float) / area
        f += LinearForm(lambda v, w: t[0] * v[0] + t[1] * v[1] + t[2] * v[2]).assemble(fb)
    for where, D in fixed:  # stiff springs on the surface: they let a part slide where it may slide
        fb = basis(where)
        B = (np.asarray(D, float) @ R)
        B = B.T @ B
        K = K + 2e4 * BilinearForm(lambda u, v, w: sum(B[i, j] * u[i] * v[j] for i in range(3) for j in range(3) if abs(B[i, j]) > 1e-9)).assemble(fb).tocsr()
    # two grids: the corner nodes solved directly, the middles of the edges smoothed
    n1 = m.p.shape[1]
    row, col, val = [], [], []
    for i in range(3):
        row += [ib.nodal_dofs[i], ib.edge_dofs[i], ib.edge_dofs[i]]
        col += [3 * np.arange(n1) + i, 3 * m.edges[0] + i, 3 * m.edges[1] + i]
        val += [np.ones(n1), np.full(m.edges.shape[1], 0.5), np.full(m.edges.shape[1], 0.5)]
    up = csr_matrix((np.concatenate(val), (np.concatenate(row), np.concatenate(col))), shape=(ib.N, 3 * n1))
    down = up.T.tocsr()
    coarse = splu((down @ K @ up).tocsc(), permc_spec='MMD_AT_PLUS_A', options=dict(SymmetricMode=True), diag_pivot_thresh=0.0)
    K.sort_indices()

    def cycle(g):
        x = np.zeros_like(g)
        gauss_seidel(K, x, g, sweep='forward')
        x += up @ coarse.solve(down @ (g - K @ x))
        gauss_seidel(K, x, g, sweep='backward')
        return x

    u, bad = cg(K, f, rtol=1e-7, M=LinearOperator(K.shape, cycle, dtype=float), maxiter=400)
    assert not bad, 'the solver did not converge'
    du = ib.interpolate(u).grad
    eps = (du + du.transpose(1, 0, 2, 3)) / 2
    sig = e * (lam * np.einsum('iiek->ek', eps) * np.eye(3)[:, :, None, None] + 2 * mu * eps)
    sig = sig.mean(-1)  # one value per element
    vol = ib.dx.sum(1)
    return dict(u=u, sig=sig, skin=s, vol=vol, at=R @ m.p[:, m.t].mean(1) + move[:, None], work=float(f @ u), n=ib.N, R=R, ib=ib, m=m, move=move)


def peaks(r, keep):  # worst values in the solid skin away from loads and supports; 0.1 % of the volume may lie above
    def pick(ok):
        return r['sig'][:, :, ok].transpose(2, 0, 1), r['vol'][ok]

    def top(a, v):
        i = np.argsort(a)[::-1]
        return float(a[i][np.searchsorted(np.cumsum(v[i]), v.sum() * 1e-3)])

    s, v = pick(r['skin'] & keep(r['at']))
    p = np.linalg.eigvalsh(s)
    out = dict(tension=top(p[:, 2], v), layer=top(s[:, 2, 2], v), layer_shear=top(np.hypot(s[:, 0, 2], s[:, 1, 2]), v), compression=top(-p[:, 0], v))
    s, v = pick(~r['skin'] & keep(r['at']))
    if len(v):  # stress in the walls of the grid, not smeared over its holes
        out['grid'] = top(np.linalg.eigvalsh(s)[:, 2], v) / CORE
    return out


# print bed to model: rows of R give model x, y, z
UP = np.eye(3)
ROTOR = (np.array([[0, 0, 1], [0, 1, 0], [-1, 0, 0]], float), np.array([-10, 0, 13.0]))
FRAME = (UP, np.array([0, 0, -58.5]))
T = np.arctan(2.5 / 44)  # the arm lies on its sloping underside
ARM = (np.array([[1, 0, 0], [0, np.cos(T), -np.sin(T)], [0, np.sin(T), np.cos(T)]]), np.array([-1.35, -4.929, -38.827]))
STEM = (UP, np.array([0, 0, 30.0]))
GRIP = (UP, np.array([0, 0, 86.0]))
ALL = np.eye(3)
F, H = 100.0, 111.0  # N at the middle of the grip, mm above the axle



def cyl(x, n, a, b, r, ca=0, cb=0):  # facets of a hole or shaft of radius r round (ca, cb); their middles lie a little inside the arc
    u, v = x[a] - ca, x[b] - cb
    d = np.hypot(u, v)
    return (abs(d - r) < 0.1 * r) & (abs(u * n[a] + v * n[b]) > 0.9 * d)




def stem(size):  # stem alone as a cantilever: against the beam formula
    m, tm = load('stem-h60-x2', size, STEM)
    r = solve(m, tm, [(lambda x, n: n[2] < -0.9, ALL)], [(lambda x, n: n[2] > 0.9, [10, 0, 0])], solid=True)
    return r


def couple(z1, z2, h):  # forces at the two ends of a socket that hold a force of 1 at height h
    b = (h - z2) / (z2 - z1)
    return -b, 1 + b


def rotor_pull(size):  # pulled hard against the end stop, stem loose in its socket: the worst way to carry it
    m, tm = load('rotor-x2', size, ROTOR)
    lo, up = couple(34, 48, H)
    sock = lambda x, n: cyl(x, n, 0, 1, 8.2) & (x[2] > 30)
    return solve(
        m, tm,
        [(lambda x, n: cyl(x, n, 1, 2, 4.1), [[0, 1, 0], [0, 0, 1]]), (lambda x, n: (x[1] < -44) & (n[2] < -0.9), [[0, 0, 1]]), (lambda x, n: (n[0] < -0.9) & (np.hypot(x[1], x[2]) < 8.5), [[1, 0, 0]])],
        [(lambda x, n: sock(x, n) & (x[1] < -5) & (x[2] > 44) & (x[2] < 52), [0, -F * up, 0]), (lambda x, n: sock(x, n) & (x[1] > 3) & (x[2] < 38), [0, -F * lo, 0])],
    )


def rotor_side(size, solid=False):  # pushed sideways: the socket has only 1.8 mm of plastic there
    m, tm = load('rotor-x2', size, ROTOR)
    lo, up = couple(34, 48, H)
    sock = lambda x, n: cyl(x, n, 0, 1, 8.2) & (x[2] > 30)
    clamp = lambda x, n: (abs(n[0]) > 0.9) & (np.hypot(x[1], x[2]) < 8.5) & (abs(x[0]) > 9.9)
    return solve(
        m, tm,
        [(lambda x, n: cyl(x, n, 1, 2, 4.1), [[0, 1, 0], [0, 0, 1]]), (clamp, ALL)],
        [(lambda x, n: sock(x, n) & (x[0] > 4) & (x[2] > 44), [F * up, 0, 0]), (lambda x, n: sock(x, n) & (x[0] < -4) & (x[2] < 38), [F * lo, 0, 0])],
        solid,
    )


def frame_stop(size):  # the same pull seen by the frame, lever at 40 degrees towards the driver
    m, tm = load('frame-x2', size, FRAME)
    N = F * H / 47.5
    c, s = np.cos(np.radians(40)), np.sin(np.radians(40))
    axle = np.array([0, -F * c - N * s, -F * s + N * c])
    stop = np.array([0, N * s, -N * c])
    seat = lambda x, n: cyl(x, n, 1, 2, 11.05) & ((x[1] * axle[1] + x[2] * axle[2]) > 0.3 * 11 * np.hypot(*axle[1:]))
    screws = lambda x, n: (x[2] < -51) & (np.hypot(abs(x[0]) - 27, abs(x[1]) - 13) < 2.1) & (abs(n[2]) < 0.3)
    return solve(
        m, tm,
        [(screws, ALL), (lambda x, n: (n[2] < -0.95) & (x[2] < -58.4) & (x[1] < -25), [[0, 0, 1]])],
        [(seat, axle), (lambda x, n: (x[1] < -30.8) & (x[2] < -30.05) & (x[2] > -37) & (n[2] > 0.6) & (n[1] < -0.6), stop)],
    )


SPRING = 2 * 1.67 * (20 - 11.7)  # N, two springs with the adjuster at its stop and the roller on the highest ridge


def arm(size):
    m, tm = load('detent-arm-x2', size, ARM)
    roll = SPRING * 38 / 24
    return solve(
        m, tm,
        [(lambda x, n: cyl(x, n, 1, 2, 5.05, -24, -33.4), [[0, 1, 0], [0, 0, 1]]), (lambda x, n: (x[0] > 8.4) & (x[1] < -18), [[1, 0, 0]])],
        [(lambda x, n: (cyl(x, n, 1, 2, 1.6, 0, -33.4) | cyl(x, n, 1, 2, 1.3, 0, -33.4)) & (x[2] < -33.4), [0, 0, -roll]), (lambda x, n: (n[2] < -0.9) & (abs(x[2] + 32.7) < 0.5), [0, 0, SPRING])],
    )


def grip(size):  # T grip pulled at one end only
    m, tm = load('grip-g3-t', size, GRIP)
    return solve(
        m, tm,
        [(lambda x, n: (n[2] > 0.9) & (abs(x[2] - 108) < 0.1), [[0, 0, 1]]), (lambda x, n: cyl(x, n, 0, 1, 8.2) & (x[2] < 104), [[1, 0, 0], [0, 1, 0]]), (lambda x, n: (abs(abs(x[0]) - 1.7) < 0.05) & (x[1] > 8) & (x[2] < 104.3), [[1, 0, 0]])],
        [(lambda x, n: (x[0] > 32) & (n[1] > 0.5), [0, -F, 0])],
    )


CASES = {
    'rotor-pull': (rotor_pull, (9, 6, 4.5), lambda x: (np.hypot(x[1], x[2]) > 6) & (x[2] < 60) & (x[1] > -43)),
    'rotor-side': (rotor_side, (9, 6, 4.5), lambda x: np.hypot(x[1], x[2]) > 11),
    'rotor-side-full': (lambda h: rotor_side(h, True), (9, 6), lambda x: np.hypot(x[1], x[2]) > 11),  # printed with 100 % infill
    'frame-stop': (frame_stop, (10, 7, 5), lambda x: x[2] > -48),
    'detent-arm': (arm, (2.5, 1.6, 1.0), lambda x: (x[1] > -17) & (np.hypot(x[1], x[2] + 33.4) > 2.2)),
    'grip-one-end': (grip, (4, 3, 2), lambda x: (x[2] > 87) & (x[0] < 30)),
}


def beam_check():
    r = stem(2.5)
    I = np.pi / 64 * (15.9**4 - 8.4**4)
    em = (2 * E_XY + E_Z) / 3
    A = np.pi / 4 * (15.9**2 - 8.4**2)
    G = em / 2 / (1 + NU)
    formula = 10 * 74**3 / 3 / em / I + 10 * 74 / (0.53 * G * A)  # shear factor of a thick tube about 0.53
    model = r['work'] / 10
    x = r['at']
    mid = abs(x[2] - 60) < 3  # clear of both keys
    s = r['sig'][2, 2]
    k = float((s[mid] * -x[0][mid] * r['vol'][mid]).sum() / (x[0][mid] ** 2 * r['vol'][mid]).sum())  # slope of the bending stress
    want = 10 * (104 - 60) / I
    print(f'stem as a cantilever, 10 N: deflection {model:.4f} mm, formula {formula:.4f}; stress at the skin {k * 7.95:.3f} MPa, formula {want * 7.95:.3f}')
    assert abs(model / formula - 1) < 0.05 and abs(k / want - 1) < 0.05
    return dict(deflection=model, deflection_formula=formula, stress=k * 7.95, stress_formula=want * 7.95)


def picture(name, r):
    import matplotlib
    matplotlib.use('Agg')
    import matplotlib.pyplot as plt
    from mpl_toolkits.mplot3d.art3d import Poly3DCollection

    m = r['m']
    bf = m.boundary_facets()
    el = m.f2t[0, bf]
    P = (r['R'] @ m.p + r['move'][:, None])[:, m.facets[:, bf]].transpose(2, 1, 0)
    top = np.linalg.eigvalsh(r['sig'].transpose(2, 0, 1))[el, 2]
    fig = plt.figure(figsize=(7, 6))
    ax = fig.add_subplot(projection='3d')
    norm = plt.Normalize(0, max(1, np.percentile(top, 99.7)))
    ax.add_collection3d(Poly3DCollection(P, facecolors=plt.cm.viridis(norm(top)), edgecolors='none'))
    lo, hi = P.reshape(-1, 3).min(0), P.reshape(-1, 3).max(0)
    for k, a in enumerate('xyz'):
        getattr(ax, f'set_{a}lim')(lo[k], hi[k])
        getattr(ax, f'set_{a}label')(a + ', mm')
    ax.set_box_aspect(hi - lo)
    ax.view_init(18, -50)
    fig.colorbar(plt.cm.ScalarMappable(norm, 'viridis'), ax=ax, shrink=0.6, label='largest tension, MPa')
    ax.set_title(name)
    fig.savefig(f'fem-{name}.png', dpi=80, bbox_inches='tight')


def run(name):
    case, sizes, keep = CASES[name]
    rows = []
    for h in sizes:
        r = case(h)
        rows.append(dict(size=h, unknowns=int(r['n']), work=r['work'], skin=float(r['vol'][r['skin']].sum() / r['vol'].sum()), **peaks(r, keep)))
        print(name, {k: round(v, 3) for k, v in rows[-1].items()}, flush=True)
    picture(name, r)
    return name, rows


if __name__ == '__main__':
    out = {'beam check': beam_check()}
    if '--check' not in sys.argv:  # names of cases as arguments run only those and leave the others in fem.json
        with Pool(5) as pool:
            out.update(pool.map(run, [x for x in sys.argv[1:] if x in CASES] or CASES, chunksize=1))
        old = json.load(open('fem.json')) if len(sys.argv) > 1 else {}
        open('fem.json', 'w').write(json.dumps(old | out, indent=4) + '\n')
