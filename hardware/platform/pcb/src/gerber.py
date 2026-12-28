"""Keep the board maker's names stable across KiCad exports and the CAD reader."""
from pathlib import Path
import zipfile

ENDING = {'Top': 'GTL', 'Bottom': 'GBL', 'Mask_Top': 'GTS', 'Mask_Bottom': 'GBS', 'Silkscreen_Top': 'GTO', 'Silkscreen_Bottom': 'GBO', 'Paste_Top': 'GTP', 'Paste_Bottom': 'GBP', 'Outline': 'GKO'}


def pack(board, directory, archive):
    stem = f'desk-{board.name}'
    layers = {ext.lower(): ext for ext in ENDING.values() if ext != 'GKO'}
    layers['gm1'] = 'GKO'
    layers.update({f'g{i}': ext for i, ext in enumerate(board.inner.values(), 1)})
    files = {}
    for suffix, ext in layers.items():
        path, = Path(directory).glob(f'{stem}-*.{suffix}')
        files[f'{stem}.{ext}'] = path
    for kind in ('PTH', 'NPTH'):
        name = f'{stem}-{kind}.drl'
        files[name] = Path(directory) / name
    with zipfile.ZipFile(archive, 'w', zipfile.ZIP_DEFLATED) as out:
        for name, path in files.items():
            if not path.stat().st_size:
                raise ValueError(f'Empty fabrication file: {path}')
            out.write(path, name)


def outline_points(edges):
    """Walk a single closed board outline. KiCad can reorder and reverse its segments."""
    neighbours = {}
    for a, b in edges:
        neighbours.setdefault(a, []).append(b)
        neighbours.setdefault(b, []).append(a)
    if len(neighbours) < 3 or any(len(group) != 2 for group in neighbours.values()):
        raise ValueError('Expected one closed board outline')
    start = min(neighbours)
    path = [start]
    previous, point = start, neighbours[start][0]
    while point != start:
        path.append(point)
        a, b = neighbours[point]
        previous, point = point, b if a == previous else a
    if len(path) != len(neighbours):
        raise ValueError('Multiple board outlines')
    return path
