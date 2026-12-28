"""Validate the KiCad project and independently read its manufacturing files."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def cli(*args):
    executable = os.environ.get('KICAD_CLI') or shutil.which('kicad-cli') or '/Applications/KiCad/KiCad.app/Contents/MacOS/kicad-cli'
    subprocess.run([executable, *args], check=True, timeout=180)


def check_rules(erc, drc):
    # Fail closed on missing reports, schematic parity, disconnected items and warnings.
    if not erc.get('sheets') or any(sheet.get('violations') != [] for sheet in erc['sheets']):
        raise ValueError('Missing or failed ERC results')
    for key in ('violations', 'unconnected_items', 'schematic_parity'):
        if drc.get(key) != []:
            raise ValueError(f'Missing or failed DRC results: {key}')


def check_connections(missing, nets, shorts, antenna):
    if missing or any(len(groups) > 1 for groups in nets.values()) or shorts or any(antenna):
        raise ValueError('Gerber connectivity or antenna clearance failed')


def check_project(project, save=False):
    project = Path(project)
    if project.suffix != '.kicad_pro' or not project.is_file():
        raise ValueError(f'Expected a KiCad project: {project}')
    with tempfile.TemporaryDirectory() as work:
        erc, drc = [Path(work) / name for name in ('erc.json', 'drc.json')]
        cli('sch', 'erc', '--format', 'json', '-o', erc, project.with_suffix('.kicad_sch'))
        cli('pcb', 'drc', '--format', 'json', '--refill-zones', '--schematic-parity',
            *(['--save-board'] if save else []), '-o', drc, project.with_suffix('.kicad_pcb'))
        reports = [json.loads(path.read_text()) for path in (erc, drc)]
        try:
            check_rules(*reports)
        except ValueError:
            for report in reports:
                for group in report.get('sheets', [report]):
                    for key in ('violations', 'unconnected_items', 'schematic_parity'):
                        for fault in group.get(key, []):
                            print(fault['type'], fault['description'], fault['items'], file=sys.stderr)
            raise


def read_back(name, archive):
    for script in ('gread.py', 'copper.py'):
        subprocess.run([sys.executable, '-W', 'ignore', script, name, archive], check=True)


if __name__ == '__main__':
    name, project, archive = sys.argv[1:]
    check_project(project)
    read_back(name, archive)
