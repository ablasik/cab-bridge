"""Regression tests for the PCB acceptance and save paths. No CAD tools required."""
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from board_checks import check_connections, check_rules


class BoardChecks(unittest.TestCase):
    def test_both_rule_checks_must_finish(self):
        erc = {'sheets': [{'violations': []}]}
        drc = dict(violations=[], unconnected_items=[], schematic_parity=[])
        check_rules(erc, drc)
        for bad in [{}, {'sheets': []}, {'sheets': [{}]}, {'sheets': [{'violations': ['fault']}]}]:
            with self.subTest(erc=bad), self.assertRaises(ValueError):
                check_rules(bad, drc)
        for field in drc:
            for bad in [{**drc, field: ['fault']}, {k: [] for k in drc if k != field}]:
                with self.subTest(drc=bad), self.assertRaises(ValueError):
                    check_rules(erc, bad)

    def test_kicad_outline_is_independent_of_segment_order_and_direction(self):
        from gerber import outline_points
        a, b, c, d = (0, 0), (0, 85), (90, 85), (90, 0)
        edges = [(a, b), (b, c), (d, a), (d, c)]
        self.assertEqual(outline_points(edges), [a, b, c, d])
        with self.assertRaises(ValueError):
            outline_points(edges[:-1])

    def test_gerber_archive_keeps_inner_layers_and_both_drill_files(self):
        from gerber import pack
        from types import SimpleNamespace
        from zipfile import ZipFile
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            board = SimpleNamespace(name='lever', inner={'In1': 'G2L', 'In2': 'G3L'})
            for ext in 'gtl gbl gts gbs gto gbo gtp gbp gm1 g1 g2'.split():
                (root / f'desk-lever-layer.{ext}').write_text(ext)
            for kind in ('PTH', 'NPTH'):
                (root / f'desk-lever-{kind}.drl').write_text(kind)
            pack(board, root, root / 'ok.zip')
            with ZipFile(root / 'ok.zip') as archive:
                self.assertEqual(len(archive.namelist()), 13)
                self.assertEqual(archive.read('desk-lever.G2L'), b'g1')
                self.assertEqual(archive.read('desk-lever.G3L'), b'g2')
                self.assertEqual(archive.read('desk-lever.GKO'), b'gm1')
            (root / 'desk-lever-layer.g1').unlink()
            with self.assertRaises(ValueError):
                pack(board, root, root / 'invalid.zip')

    def test_gerber_faults_are_fatal_even_below_display_precision(self):
        check_connections([], {'GND': {1}}, [], [0, 0])
        for faults in [(['J1.1'], {}, [], []), ([], {'GND': {1, 2}}, [], []),
                       ([], {}, [('GND', 'VCC')], []), ([], {}, [], [0, 0.000857864])]:
            with self.subTest(faults=faults), self.assertRaises(ValueError):
                check_connections(*faults)

    def test_failed_checks_leave_saved_files_untouched(self):
        script = Path(__file__).with_name('save.sh').resolve()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            src = root / 'src'
            src.mkdir()
            (root / 'kicad').mkdir()
            (root / 'kicad/desk-main.kicad_pcb').write_text('board')
            saved = [root / 'gerber/desk-main.zip', root / 'schematics/desk-main.pdf', root / 'assembly/desk-main-parts.csv']
            for file in saved:
                file.parent.mkdir()
            for file in saved:
                file.write_text('original')
            # Stand-ins fail at each stage after the board has been copied to staging.
            for cmd in ('python3', 'uv'):
                tool = src / cmd
                tool.write_text('#!/bin/sh\ncase "$*" in *"$FAIL"*) exit 42;; esac\n')
                tool.chmod(0o755)
            for fail in ['fab.py', 'jlc.py', 'parts.py']:
                env = dict(os.environ, PATH=f"{src}:{os.environ['PATH']}", FAIL=fail)
                result = subprocess.run(['bash', script, 'main'], cwd=src, env=env, capture_output=True)
                self.assertEqual(result.returncode, 42, result.stderr)
                for file in saved:
                    self.assertEqual(file.read_text(), 'original')
                self.assertEqual((root / 'kicad/desk-main.kicad_pcb').read_text(), 'board')

    def test_a_part_turned_in_kicad_keeps_its_pads_and_its_model(self):
        import boards
        project = boards.KICAD
        before = {q['ref']: q for q in boards.B['lid'].parts}['J1']
        shape = boards.canon(before['fp'])
        text = (project / 'desk-lid.kicad_pcb').read_text()
        start = text.index('(footprint "dragon-lid:J1"')
        end = text.find('\n\t(footprint', start)
        part = text[start:end]
        # KiCad stores the angle of a pad together with that of its part.
        turned = re.sub(r'(\(pad "[^"]*"[^(]*\(at [-.\d]+ [-.\d]+)\)', r'\1 90)', part.replace('(rotate 0)', '(rotate 90)', 1))
        self.assertNotEqual(turned, part)
        with tempfile.TemporaryDirectory() as tmp:
            for ext in ('pro', 'sch'):
                (Path(tmp) / f'desk-lid.kicad_{ext}').write_bytes((project / f'desk-lid.kicad_{ext}').read_bytes())
            (Path(tmp) / 'desk-lid.kicad_pcb').write_text(text.replace(part, turned))
            with patch.object(boards, 'KICAD', Path(tmp)):
                board = boards.Board('lid')
        after = {q['ref']: q for q in board.parts}['J1']
        for old, new in zip(before['pads'], after['pads']):  # a quarter turn to the left, seen from the front
            u, v = old[3] - before['x'], old[4] - before['y']
            self.assertAlmostEqual(new[3], before['x'] - v, places=3)
            self.assertAlmostEqual(new[4], before['y'] + u, places=3)
        with patch.dict(boards.B, {'lid': board}):
            self.assertEqual({p[3]: p[1:3] for p in boards.canon(after['fp'])}, {p[3]: p[1:3] for p in shape})


if __name__ == '__main__':
    unittest.main()
