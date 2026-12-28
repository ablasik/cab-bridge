"""Offline checks for KiCad library consistency and JLCPCB placement rules."""
import csv
from contextlib import closing
from pathlib import Path
import sqlite3
import tempfile
import unittest

from boards import B, KICAD, every, field, sexpr
from jlc import assemble, catalogue, coordinate, FIELDS, placements, stock_report, turn


class JlcTest(unittest.TestCase):
    def setUp(self):
        self.catalogue = catalogue(KICAD)

    def inputs(self, name):
        b = B[name]
        sheet = sexpr((KICAD / f'desk-{name}.kicad_sch').read_text())
        symbols = {field(s, 'Reference'): {key: field(s, key) for key in FIELDS.split(',')}
                   for s in every(sheet, 'symbol') if not field(s, 'Reference').startswith('#')}
        positions = {q['ref']: dict(Val=q['val'], PosX=100 + q['x'] - b.box[0], PosY=q['y'] - b.box[3] - 100,
                                    Side={'F': 'top', 'B': 'bottom'}[q['side']], Rot=q['rotation']) for q in b.parts}
        return b, symbols, positions

    def test_library_and_all_board_fields(self):
        used = set()
        for name in B:
            b, symbols, positions = self.inputs(name)
            library = sexpr((KICAD / f'dragon-{name}.kicad_sym').read_text())
            masters = {s[1]: s for s in every(library, 'symbol')}
            for ref, row in symbols.items():
                for key in FIELDS.split(',')[3:]:
                    self.assertEqual(row[key], field(masters[ref], key), (name, ref, key))
                if row['Assembly'] == 'JLCPCB':
                    used.add(row['LCSC'])
            bom, cpl = assemble(b, symbols, positions, self.catalogue)
            ordered = {ref for r in bom[1:] for ref in r[1].split(',')}
            self.assertEqual(ordered, {row[0] for row in cpl[1:]})
            self.assertFalse(any(ref.startswith('SW') for ref in ordered))
            self.assertGreater(len(ordered), 0)
        self.assertTrue(used.issubset(self.catalogue))

    def test_two_pico_sockets_use_pin_numbers(self):
        q = next(q for q in B['main'].parts if q['fp'] == 'PICO_SOCKET')
        a, b = placements({**q, 'pads': q['pads'][::-1]})
        self.assertEqual((a[0], b[0]), ('A1A', 'A1B'))
        self.assertEqual([turn(q, pads, 'C7509519') for _, pads in (a, b)], [180, 0])

    def test_bottom_centroid_and_manual_parts(self):
        b, symbols, positions = self.inputs('lid')
        _, cpl = assemble(b, symbols, positions, self.catalogue)
        self.assertEqual(cpl[1:], [['J1', '138.50mm', '-115.85mm', 'Bottom', 180]])
        self.assertEqual(coordinate(-105.015), '-105.015mm')

    def test_missing_position_or_wrong_code_is_rejected(self):
        b, symbols, positions = self.inputs('lid')
        with self.assertRaisesRegex(ValueError, 'BOM/CPL'):
            assemble(b, symbols, {}, self.catalogue)
        symbols['J1']['LCSC'] = 'C123'
        with self.assertRaisesRegex(ValueError, 'disagree'):
            assemble(b, symbols, positions, self.catalogue)
        with self.assertRaisesRegex(ValueError, 'library'):
            assemble(*self.inputs('lid'), {})

    def test_stock_snapshot_reports_shortage_and_unknown_and_rejects_wrong_mpn(self):
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            database = folder / 'cache.sqlite3'
            with closing(sqlite3.connect(database)) as db:
                db.execute('CREATE TABLE jlc_components(lcsc INTEGER, mfr TEXT, stock INTEGER, present INTEGER, fetched_at INTEGER)')
                db.execute("INSERT INTO jlc_components VALUES(1, 'TEST', 1, 1, 1700000000)")
                db.commit()
            rows = [[], ['TEST', 'R1,R2', 'R_0603', 'C1'], ['OTHER', 'R3', 'R_0603', 'C2']]
            stock_report('test', rows, database, folder)
            with (folder / 'desk-test-stock.csv').open() as stream:
                self.assertEqual([r['Status'] for r in csv.DictReader(stream)], ['Shortage', 'Unknown'])
            rows[1][0] = 'WRONG'
            with self.assertRaisesRegex(ValueError, 'catalogue MPN'):
                stock_report('test', rows, database, folder)

    def test_supplier_orientations_are_preserved(self):
        _, main = assemble(*self.inputs('main'), self.catalogue)
        coords = {row[0]: row[1:] for row in main[1:]}
        self.assertEqual(coords['J1'], ['142.65mm', '-105.015mm', 'Top', 180])
        self.assertEqual(coords['A1A'], ['137.00mm', '-151.21mm', 'Top', 180])
        self.assertEqual(coords['A1B'], ['137.00mm', '-168.99mm', 'Top', 0])
        self.assertEqual(coords['D3'][-1], 180)
        self.assertEqual(coords['D1'][-1], 0)

    def test_dnp_omitted_from_both_exports(self):
        b, symbols, positions = self.inputs('main')
        del symbols['C1'], positions['C1']
        bom, cpl = assemble(b, symbols, positions, self.catalogue)
        self.assertNotIn('C1', {ref for r in bom[1:] for ref in r[1].split(',')})
        self.assertNotIn('C1', {r[0] for r in cpl[1:]})


if __name__ == '__main__':
    unittest.main()
