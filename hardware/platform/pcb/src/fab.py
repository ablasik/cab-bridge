"""Create checked fabrication files, schematic PDF and 3D previews from one staged KiCad project."""
from pathlib import Path
import sys
import tempfile

from boards import B
from board_checks import check_project, cli, read_back
from gerber import pack


def export(name, directory, output):
    root = Path(directory, f'desk-{name}')
    board = root.with_suffix('.kicad_pcb')
    output = Path(output)
    output.mkdir(parents=True, exist_ok=True)
    check_project(root.with_suffix('.kicad_pro'), save=True)
    archive = output / f'gerber-{name}.zip'
    with tempfile.TemporaryDirectory() as work:
        cli('pcb', 'export', 'gerbers', '-o', work + '/', board)
        cli('pcb', 'export', 'drill', '--excellon-separate-th', '--excellon-oval-format', 'alternate', '-o', work + '/', board)
        pack(B[name], work, archive)
    read_back(name, archive)
    cli('sch', 'export', 'pdf', '-o', output / f'{name}.pdf', root.with_suffix('.kicad_sch'))
    for side in ('top', 'bottom'):
        cli('pcb', 'render', '--side', side, '--width', '1400', '--height', '1100',
            '--use-board-stackup-colors', '-o', output / f'{name}-{side}.png', board)


if __name__ == '__main__':
    export(*sys.argv[1:])
