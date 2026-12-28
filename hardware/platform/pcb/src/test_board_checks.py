"""Regression tests for the PCB acceptance and save paths. No CAD tools required."""
import math
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from board_checks import check_connections, check_rules


class BoardChecks(unittest.TestCase):
    def test_main_buzzer_and_menu_wiring(self):
        from boards import B, KICAD, every, sexpr
        main = {p['ref']: p for p in B['main'].parts}
        pins = {ref: {pin: net for pin, _, net, *_ in part['pads']} for ref, part in main.items()}
        self.assertEqual(pins['A1']['1'], 'BUZZER')  # Pico GP0
        self.assertEqual(pins['A1']['15'], 'MENU_SW')  # Pico GP11
        self.assertEqual(pins['J6']['15'], 'MENU_SW')
        self.assertEqual(pins['J6']['8'], 'TFT_RST')
        self.assertEqual(set(pins['R83'].values()), {'+3V3', 'TFT_RST'})
        self.assertEqual(set(pins['C63'].values()), {'TFT_RST', 'GND'})
        self.assertEqual(set(pins['R81'].values()), {'BUZZER', 'BUZ_G'})
        self.assertEqual(set(pins['R82'].values()), {'BUZ_G', 'GND'})
        self.assertEqual(pins['Q3'], {'1': 'BUZ_G', '2': 'GND', '3': 'BUZ_N'})
        self.assertEqual(pins['BZ1'], {'1': 'BUZ_P', '2': 'BUZ_N', '3': None, '4': None})
        self.assertEqual(pins['D7'], {'1': 'BUZ_P', '2': 'BUZ_N'})  # cathode to +
        self.assertEqual(set(pins['R80'].values()), {'+5V_PICO', 'BUZ_P'})
        self.assertEqual(main['R80']['fields']['LCSC'], 'C2759213')  # 10 ohms, 500 mW
        self.assertEqual(main['R80']['fields']['MPN'], 'HP06W2F100JT5E')
        self.assertEqual(main['BZ1']['fields']['LCSC'], 'C94599')
        # Keep the clamp beside the coil. These are pad centres in the installed orientation.
        def position(ref, pin):
            return next((x, y) for n, _, _, x, y, _ in main[ref]['pads'] if n == pin)

        for pin in ('1', '2'):
            self.assertLess(math.dist(position('D7', pin), position('BZ1', pin)), 5.0)
        self.assertEqual(main['BZ1']['side'], 'F')
        self.assertEqual(main['BZ1']['angle'], 180)
        self.assertEqual(main['R83']['val'], '10k')
        self.assertEqual(main['C63']['val'].split()[0], '1u')
        self.assertEqual(pins['U2']['1'], 'V5_OK')
        self.assertEqual(pins['U8']['10'], 'V5_OK')
        self.assertEqual(set(pins['R84'].values()), {'+3V3', 'V5_OK'})
        pcb = sexpr((KICAD / 'desk-main.kicad_pcb').read_text())
        self.assertTrue(any(re.fullmatch(r'main r(9|[1-9][0-9]+)', t[1]) for t in every(pcb, 'gr_text')))

    def test_thermal_vias_surround_the_ground_lands(self):
        from boards import B, KICAD, every, first, numbers, sexpr
        # A no-via layout must not pass merely because there are no open holes.
        for name, limits in [('main', {'U1': 2, 'U4': 6}), ('lever', {'U1': 12, 'U6': 6})]:
            board = B[name]
            pcb = sexpr((KICAD / f'desk-{name}.kicad_pcb').read_text())
            ground = [board.place(*numbers(v, 'at')) for v in every(pcb, 'via')
                      if first(v, 'net')[-1] == 'GND' and numbers(v, 'drill')[0] >= 0.3]
            for ref, minimum in limits.items():
                part = next(p for p in board.parts if p['ref'] == ref)
                _, _, net, x, y, kind = next(p for p in part['pads'] if p[1] == 'EP')
                self.assertEqual(net, 'GND')
                nearby = [(u, v) for u, v in ground
                          if math.hypot(max(abs(u - x) - kind[1] / 2, 0), max(abs(v - y) - kind[2] / 2, 0)) <= 1.5]
                self.assertGreaterEqual(len(nearby), minimum, (name, ref, nearby))
                self.assertTrue(any(u < x for u, _ in nearby) and any(u > x for u, _ in nearby))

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
