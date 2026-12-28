"""Regression tests for the PCB acceptance and save paths. No CAD tools required."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from board_checks import check_connections, check_rules


class BoardChecks(unittest.TestCase):
    def test_both_rule_checks_must_finish(self):
        clean = dict(errors=0, failed=False, erc=dict(total_findings=0), drc=dict(total=0))
        check_rules(clean)
        for change in (dict(errors=1), dict(failed=True), dict(erc={}), dict(drc={})):
            with self.subTest(change=change), self.assertRaises(ValueError):
                check_rules({**clean, **change})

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
            job = src / 'p/job-main-65'
            (job / 'p').mkdir(parents=True)
            (job / 'k/main').mkdir(parents=True)
            (job / 'res').write_text('CLEAN main 165\n')
            for name in ['p/fin-main.pc', 'p/main.pdf', 'p/gerber-main.zip', 'route_main_165.json',
                         *['k/main/desk-main.kicad_' + ext for ext in ('pcb', 'sch', 'pro')]]:
                (job / name).write_text('candidate')
            saved = [root / 'desk-main.pc', src / 'route_main.json']
            for file in saved:
                file.write_text('original')
            # Stand-ins fail at each stage after the candidate has been copied to staging.
            for cmd in ('python3', 'uv'):
                tool = src / cmd
                tool.write_text('#!/bin/sh\ncase "$*" in *"$FAIL"*) exit 42;; esac\n')
                tool.chmod(0o755)
            for fail in ['populate.py', 'board_checks.py', 'jlc.py', 'parts.py']:
                env = dict(os.environ, PATH=f"{src}:{os.environ['PATH']}", FAIL=fail)
                result = subprocess.run(['bash', script, 'main', '65'], cwd=src, env=env, capture_output=True)
                self.assertEqual(result.returncode, 42, result.stderr)
                for file in saved:
                    self.assertEqual(file.read_text(), 'original')
                self.assertFalse((root / 'gerber').exists())


if __name__ == '__main__':
    unittest.main()
