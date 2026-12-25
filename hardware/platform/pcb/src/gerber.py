# Names of the files in ../gerber/desk-NAME.zip as JLCPCB lists them (help article "How to generate Gerber files in different software") and slots in the form it asks for ("alternate drill mode": G85)
import re

ENDING = {'Top': 'GTL', 'Bottom': 'GBL', 'Mask_Top': 'GTS', 'Mask_Bottom': 'GBS', 'Silkscreen_Top': 'GTO', 'Silkscreen_Bottom': 'GBO', 'Paste_Top': 'GTP', 'Paste_Bottom': 'GBP', 'Outline': 'GKO'}
MOVE = re.compile(r'G00(X\S+Y\S+)\nM15\nG01(X\S+Y\S+)\nM1[67]\nG05\n')


def named(b, name):  # PCBCraft's name of a file -> ours. Holes keep theirs: PTH.drl, NPTH.drl
    part = name.rsplit('.', 1)[0].removeprefix(f'desk-{b.name}-')
    if part.startswith('Inner_'):
        return f'desk-{b.name}.{[*b.inner.values()][int(part[6]) - 1]}'
    return f'desk-{b.name}.{ENDING[part]}' if part in ENDING else name


def slots(text):  # a routed slot -> G85 between its two ends
    out = MOVE.sub(r'\1G85\2\n', text)
    assert not re.search(r'^(G0[01]X|M15)', out, re.M), 'a routed move is left'
    return out
