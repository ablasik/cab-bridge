"""Acceptance checks for both routed candidates and saved boards."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from mcp import CLI


def check_rules(report):
    if (report.get('failed') is not False or report.get('errors') != 0
            or 'total_findings' not in report.get('erc', {}) or 'total' not in report.get('drc', {})):
        raise ValueError('Missing or failed ERC/DRC results')


def check_connections(missing, nets, shorts, antenna):
    if missing or any(len(groups) > 1 for groups in nets.values()) or shorts or any(antenna):
        raise ValueError('Gerber connectivity or antenna clearance failed')


def check_board(name, project, archive):
    with tempfile.TemporaryDirectory() as work:
        report = Path(work) / 'rules.json'
        subprocess.run([CLI, 'check', project, '--json', report], check=True, timeout=90)
        check_rules(json.loads(report.read_text()))
    for script in ('gread.py', 'copper.py'):
        subprocess.run([sys.executable, '-W', 'ignore', script, name, archive], check=True)


if __name__ == '__main__':
    check_board(*sys.argv[1:])
