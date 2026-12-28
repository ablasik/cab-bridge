"""Export JLCPCB BOM and CPL from KiCad 11. No component database or network required."""
import argparse
import csv
from contextlib import closing
from datetime import datetime, timezone
import io
import math
from pathlib import Path
import re
import sqlite3
import tempfile

from boards import B, Board, KICAD, every, field, sexpr
from board_checks import check_project, cli

# Pins of the footprint that JLCPCB places at 0 degrees, as directions from its middle, y up, seen from the side of the part. Read from the footprint viewer of the part pages
# (jlcpcb.com/user-center/lcsvg/svg.html?code=NUMBER&detail=1), so the key is the order number: JLCPCB turns two parts of one package differently, S8B one way and S7B, S9B and S4B the other
SO = lambda a, b, c: {a: (-1, -1), b: (1, -1), c: (1, 1)}  # pin 1 lower left, last pin of the row lower right
ROW = lambda n, side: {'1': (side, 0), n: (-side, 0)}
SOT = {'1': (1, -1), '2': (1, 1), '3': (-1, 0)}
DIODE = {'K': (-1, 0), 'A': (1, 0)}  # by name: our own footprints count from either end
EVEN = 'R_', 'C_', 'PTC_', 'SRP1265A'  # two equal ends, pin 1 at the left
ZERO = {
    'C47023': SO('1', '14', '15'),
    'C165895': SO('1', '9', '10'),
    'C79815': SO('1', '4', '5'),
    'C2678061': {'1': (-1.25, -2), '7': (2, -1.25), '13': (1.25, 2)},
    'C551603': SOT,
    'C20917': SOT,
    'C94599': SO('1', '2', '3'),  # its sound opening looks up
    'C7420366': DIODE,
    'C158038': ROW('10', 1),
    'C157974': ROW('8', 1),
    'C157981': ROW('7', 1),
    'C131334': ROW('4', 1),
    'C157915': ROW('8', 1),
    'C157912': ROW('9', -1),
    'C157917': ROW('7', -1),
    'C157926': ROW('4', -1),
    'C7509519': ROW('20', -1),
    'C7500615': {'1': (-1, 4), '2': (1, 4), '10': (1, -4)},  # JLCPCB shows no footprint for it, taken as in the KiCad library: their engineers go by the printed dot
    'C19273364': {'1': (-1.5, 1.95), '8': (1.5, 1.95), '4': (-1.2, -1.0), '5': (1.2, -1.0)},
    'C114218': {'1': (2.8, 7.7), '8': (-4.9, 7.7), '9': (-5.9, 7.7)},
    'C29718': SO('1', '4', '5'),
    'C10491': SO('1', '4', '5'),
    'C2653785': SO('1', '4', '5'),
    'C206010': SO('1', '8', '9'),
    'C85364': {'1': (1, -1), '3': (1, 1), '4': (-1, 1)},  # a quarter turn from the other SOT23-6
    'C55266': {'1': (1, -1), '3': (1, 1), '4': (-1, 1)},
    'C8545': SOT,
    'C95343': SOT,
    'C151257': DIODE,
    'C19077558': DIODE,
    'C8598': DIODE,
    'C2297': DIODE,
    'C2296': DIODE,
    'C84256': DIODE,
    'C81598': DIODE,
    'C2836437': ROW('2', -1),  # pad 1 is the plus; the viewer does not name it: look at the preview
    'C2044311': ROW('2', -1),
    'C11366': ROW('2', -1),  # pad 1 is the plus
    'C157968': ROW('9', -1),
    'C157972': ROW('8', 1),
    'C144395': ROW('4', 1),
    'C131337': ROW('2', 1),
    'C2678527': SO('1', '10', '11'),
    'C404024': SO('1', '8', '9'),
    'C57928': SO('1', '4', '5'),
    'C79988': SO('1', '4', '5'),
    'C477943': SO('1', '4', '5'),
    'C10429': SO('1', '3', '4'),
    'C13738': SO('1', '2', '3'),
    'C67274': SOT,
    'C74127': SOT,
    'C6186': {'1': (3, -2.3), '3': (3, 2.3), '4': (-3, 0)},
    'C2862873': {'1': (-1.5, 1), '5': (-1.5, -1), '6': (1.5, -1)},
    'C7471742': {'1': (0, 0)},  # one round pin, no direction
    'C7500633': {'1': (-1, 7), '2': (1, 7), '16': (1, -7)},  # no footprint at JLCPCB, as in the KiCad library, like C7500615
    'C46628628': {'1': (-4.4, 3.75), '17': (-3.75, -4.4), '33': (4.4, -3.75)},  # the same
    'C3025063': {'A1': (-3.35, 2.37), 'B1': (3.05, 2.37), 'S3': (-4.32, -2.37), 'S4': (4.32, -2.37)},
}


def turn(q, pads, c):
    """Degrees counter-clockwise from the footprint of JLCPCB to ours, seen from the side of the part."""
    m = -1 if q['side'] == 'B' else 1
    x, y = middle(pads)
    P = {str(i + 1): (m * (p[3] - x), p[4] - y) for i, p in enumerate(pads)} if q['fp'] == 'PICO_SOCKET' else {p[0]: (m * (p[3] - x), p[4] - y) for p in pads}  # each socket of the Pico counts its own 20 pins
    P |= {p[1]: P[p[0]] for p in pads if p[1] in ('K', 'A') and len(pads) == 2}
    if c not in ZERO and not q['fp'].startswith(EVEN):
        raise ValueError(f'{q["ref"]}: {c} has no verified JLCPCB orientation')
    if len(pads) == 2 and 'K' in P and 'K' not in ZERO.get(c, {}):
        raise ValueError(f'{q["ref"]}: missing diode polarity for {c}')
    Z, fit = ZERO.get(c) or ROW('2', -1), []
    ref = {k: math.degrees(math.atan2(P[k][1], P[k][0]) - math.atan2(v[1], v[0])) for k, v in Z.items()}
    for a in (0, 90, 180, 270):
        if all(abs((r - a + 180) % 360 - 180) < 45 for r in ref.values()):
            fit.append(a)
    if len(fit) != 1:
        raise ValueError(f'{q["ref"]}: pins do not meet the pads at one angle: {ref}')
    return fit[0]


def middle(pads):
    return tuple((min(p[i] for p in pads) + max(p[i] for p in pads)) / 2 for i in (3, 4))


FIELDS = 'Reference,Value,Footprint,Assembly,LCSC,Manufacturer,MPN,Package,Datasheet,Cathode'
BOM = ['Comment', 'Designator', 'Footprint', 'JLCPCB Part #']
CPL = ['Designator', 'Mid X', 'Mid Y', 'Layer', 'Rotation']


def keyed(path, key):
    rows = {}
    with path.open(encoding='utf-8-sig', newline='') as stream:
        for row in csv.DictReader(stream):
            ref = row[key]
            if not ref or ref in rows:
                raise ValueError(f'{path}: duplicate or empty reference {ref}')
            rows[ref] = row
    if not rows:
        raise ValueError(f'{path}: empty KiCad export')
    return rows


def check_paste(board, fitted):
    # Standard open drills, including slots and thermal vias. A mask over the
    # other end of a via does not close a hole in the solderable land.
    holes = [(p[3], p[4], *(p[5][3][:2] if len(p[5]) > 3 else p[5][1:2] * 2))
             for q in board.parts for p in q['pads'] if p[5][0] == 't']
    holes += [(x, y, d, d) for x, y, d in board.vias]
    for q in fitted:
        for number, name, _, u, v, kind in q['pads']:
            if kind[0] != 's':
                continue
            for x, y, w, h in holes:
                d = min(w, h)
                dx, dy = abs(x - u), abs(y - v)
                gap = math.hypot(max(dx - (kind[1] + w - d) / 2, 0), max(dy - (kind[2] + h - d) / 2, 0)) - d / 2
                if gap <= 0.2 + 1e-9:
                    raise ValueError(f'{board.name} {q["ref"]}.{number}: hole at {x:.2f}, {y:.2f} in or beside paste')


def placements(q):
    pads = q['pads']
    if q['fp'] != 'PICO_SOCKET':
        return [(q['ref'], pads)]
    # KiCad may reorder pads on save. The Pico carrier represents two 20-pin sockets.
    ordered = sorted(pads, key=lambda p: int(p[0]))
    if [p[0] for p in ordered] != list(map(str, range(1, 41))):
        raise ValueError('Expected Pico socket pads 1 through 40')
    return [(q['ref'] + 'A', ordered[:20]), (q['ref'] + 'B', ordered[20:])]


def catalogue(directory):
    lib = sexpr((directory / 'JLCPCB.kicad_sym').read_text())
    rows = {}
    for symbol in every(lib, 'symbol'):
        code = field(symbol, 'LCSC')
        if not re.fullmatch(r'C[1-9][0-9]*', code) or code in rows:
            raise ValueError(f'Invalid or duplicate catalogue number: {code}')
        rows[code] = {key: field(symbol, key) for key in ('MPN', 'Manufacturer', 'Package', 'Datasheet')}
    return rows


def stock_report(name, bom, database, report_dir):
    """Report the catalogue snapshot separately from the two JLCPCB uploads."""
    if not database.is_file():
        print(f'{name}: stock unknown. Run parts.py to populate the optional local catalogue.')
        return
    report_dir.mkdir(exist_ok=True, parents=True)
    results = []
    with closing(sqlite3.connect(database.resolve().as_uri() + '?mode=ro', uri=True)) as db:
        for mpn, refs, _, code in bom[1:]:
            found = db.execute('SELECT mfr, stock, present, fetched_at FROM jlc_components WHERE lcsc=?', (int(code[1:]),)).fetchone()
            count = len(refs.split(','))
            stock, as_of, status = '', '', 'Unknown'
            if found:
                actual, stock, present, stamp = found
                if actual.strip() != mpn:
                    raise ValueError(f'{name}: {code} catalogue MPN {actual!r} differs from {mpn!r}')
                as_of = datetime.fromtimestamp(stamp, timezone.utc).date().isoformat()
                status = 'Not listed' if not present else 'Shortage' if stock < count else 'In snapshot'
            if status != 'In snapshot':
                print(f'{name}: {code} {mpn}: {status}')
            results.append([code, mpn, refs, count, stock, as_of, status])
    report = report_dir / f'desk-{name}-stock.csv'
    with report.open('w', newline='') as stream:
        writer = csv.writer(stream, lineterminator='\n')
        writer.writerow(['LCSC', 'MPN', 'References', 'Qty per board', 'Cached stock', 'Fetched UTC', 'Status'])
        writer.writerows(results)
    dates = [r[5] for r in results if r[5]]
    print(f'{name}: {len(dates)}/{len(results)} catalogue matches. Oldest record {min(dates, default="unknown")}. Verify current stock at JLCPCB. {report}')


def coordinate(value):
    # Keep the actual centre even when it falls between hundredths of a millimetre.
    whole, fraction = f'{value:.5f}'.split('.')
    return whole + '.' + fraction.rstrip('0').ljust(2, '0') + 'mm'


def assemble(board, symbols, positions, library):
    if set(symbols) != set(positions):
        raise ValueError(f'{board.name}: BOM/CPL mismatch {sorted(symbols.keys() ^ positions.keys())}')
    parts = {q['ref']: q for q in board.parts}
    groups, rows, fitted, seen = {}, [], [], set()
    for ref, item in symbols.items():
        q, pos = parts[ref], positions[ref]
        if q['footprint'] != item['Footprint'] or q['val'] != item['Value'] or pos['Val'] != item['Value']:
            raise ValueError(f'{board.name} {ref}: value or footprint mismatch')
        if not math.isclose((float(pos['Rot']) - q['rotation']) % 360, 0, abs_tol=0.00001):
            raise ValueError(f'{board.name} {ref}: rotation mismatch')
        if pos['Side'] != {'F': 'top', 'B': 'bottom'}[q['side']]:
            raise ValueError(f'{board.name} {ref}: side mismatch')
        for field in FIELDS.split(',')[3:]:
            if item[field] != q['fields'].get(field, ''):
                raise ValueError(f'{board.name} {ref}: schematic and PCB disagree on {field}')
        if item['Assembly'] == 'Manual':
            continue
        code, mpn, package = item['LCSC'], item['MPN'], item['Package']
        if (item['Assembly'] != 'JLCPCB' or not re.fullmatch(r'C[1-9][0-9]*', code)
                or not mpn.strip() or not item['Manufacturer'].strip() or not item['Datasheet'].startswith('https://')
                or package != q['fp']):
            raise ValueError(f'{board.name} {ref}: missing or invalid assembly data for {code}')
        if code not in library or any(item[key] != value for key, value in library[code].items()):
            raise ValueError(f'{board.name} {ref}: {code} does not match the project JLCPCB library')
        fitted.append(q)
        if item['Cathode'] and not any(p[0] == item['Cathode'] and p[1] == 'K' for p in q['pads']):
            raise ValueError(f'{board.name} {ref}: cathode pin mismatch')
        for label, pads in placements(q):
            if label.upper() in seen:
                raise ValueError(f'{board.name}: duplicate placement {label}')
            seen.add(label.upper())
            groups.setdefault((mpn, package, code), []).append(label)
            # Absolute KiCad POS origin (same as Gerber). JLC uses the centre of the
            # pad pattern, not necessarily the KiCad footprint anchor.
            x, y = middle(pads)
            x = float(pos['PosX']) + (x - q['x'])
            y = float(pos['PosY']) + (y - q['y'])
            rows.append([label, coordinate(x), coordinate(y), pos['Side'].title(), turn(q, pads, code)])
    check_paste(board, fitted)
    if not rows:
        raise ValueError(f'{board.name}: no JLCPCB parts found')
    return [BOM] + [[m, ','.join(refs), p, c] for (m, p, c), refs in groups.items()], [CPL] + rows


def tray_bom(bom):
    """Same 64-pin TMC9660, different packing. Private inventory has no public reel code."""
    reel = ['TMC9660ATB+T', 'U1', 'QFN64_9x9', 'C46628628']
    if [row for row in bom[1:] if 'U1' in row[1].split(',')] != [reel]:
        raise ValueError('Check the lever U1 package before generating the tray BOM')
    return [['TMC9660ATB+', 'U1', 'QFN64_9x9', ''] if row == reel else row for row in bom]


def export(name, directory):
    project = directory / f'desk-{name}'
    check_project(project.with_suffix('.kicad_pro'))
    with tempfile.TemporaryDirectory() as work:
        bom, pos = Path(work, 'bom.csv'), Path(work, 'pos.csv')
        cli('sch', 'export', 'bom', '--fields', FIELDS, '--labels', FIELDS, '--exclude-dnp',
            '-o', bom, project.with_suffix('.kicad_sch'))
        cli('pcb', 'export', 'pos', '--format', 'csv', '--units', 'mm', '--exclude-dnp', '--exclude-bom',
            '-o', pos, project.with_suffix('.kicad_pcb'))
        return assemble(Board(name, directory), keyed(bom, 'Reference'), keyed(pos, 'Ref'), catalogue(directory))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('boards', nargs='*', help='Board names, default all five')
    parser.add_argument('--project-dir', type=Path, default=KICAD)
    parser.add_argument('--output', type=Path, default=KICAD.parent / 'assembly')
    parser.add_argument('--catalogue', type=Path, default=Path(__file__).resolve().parent / 'p/jlc-db/parts.sqlite3')
    parser.add_argument('--check', action='store_true', help='Compare the saved assembly files without replacing them')
    args = parser.parse_args()
    files = {}
    for requested in args.boards or B:
        name = requested.removeprefix('desk-')
        if name not in B:
            parser.error(f'Unknown board: {name}')
        bom, cpl = export(name, args.project_dir)
        stock_report(name, bom, args.catalogue, Path(__file__).resolve().parent / 'p')
        outputs = [('parts', bom), ('placement', cpl)]
        if name == 'lever':
            outputs.append(('tray-bom', tray_bom(bom)))
        for suffix, rows in outputs:
            data = io.StringIO()
            csv.writer(data, lineterminator='\n').writerows(rows)
            files[args.output / f'desk-{name}-{suffix}.csv'] = data.getvalue().encode()
        print(f'{name}: {len(cpl)-1} placements, {len(bom)-1} BOM rows')
    if args.check:
        stale = [p.name for p, data in files.items() if not p.exists() or p.read_bytes() != data]
        if stale:
            raise SystemExit(f'Stale assembly files: {stale}')
        return
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=args.output) as work:
        for path, data in files.items():
            Path(work, path.name).write_bytes(data)
        for path in files:
            Path(work, path.name).replace(path)


if __name__ == '__main__':
    main()
