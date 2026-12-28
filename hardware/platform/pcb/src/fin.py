import base64, json, os, re, shutil, subprocess, sys
from boards import B
from mcp import S, CLI

n, sd = sys.argv[1:3]
src = f'p/desk-{n}.pc'
W = os.getcwd()


def rm(p):
    shutil.rmtree(p) if os.path.isdir(p) else os.path.exists(p) and os.remove(p)


for p in (src, f'p/fin-{n}.pc', f'p/{n}.json'):
    rm(p)
subprocess.run(['uv', 'run', '-q', '--no-project', '--with', 'shapely', 'python', 'kicad.py', n, sd, f'k/{n}'], check=True)
r = subprocess.run([CLI, 'import-kicad', '--board', f'k/{n}/desk-{n}.kicad_pcb', f'k/{n}/desk-{n}.kicad_sch', src], capture_output=True, text=True)
print('==', n, 'import', r.returncode, [x for x in r.stderr.split('\n') if x.startswith('- ')][:3])
s = S('--project', src)
info = lambda: json.loads(s.call('inspect_project'))


def ex(c, **p):
    t = s.call('execute', command=c, params=dict(p, expected_revision=info()['revision']))
    print('  ', c, t[:160].replace('\n', ' '))
    return t


ex('pcb.initialize_update_baseline')
# the rule of all boards, see boards.py: JLCPCB, two layers, up to 2 oz copper
b = B[n]
mm = lambda v: int(v * 1e6)
r = ex(
    'pcb.set_rules',
    board=re.search(r'"source_board":\s*"([0-9a-f-]+)"', s.call('execute', command='rules.export_set', params={}))[1],
    rules=dict(
        clearance_nm=mm(b.limit),
        edge_clearance_nm=mm(0.3),
        min_track_width_nm=mm(b.limit),
        min_annular_ring_nm=mm(b.ring),
        min_via_diameter_nm=mm(b.via),
        max_via_diameter_nm=mm(1),
        min_via_drill_nm=mm(0.3),
        max_via_drill_nm=mm(0.6),
        min_plated_drill_nm=mm(0.35),
        max_plated_drill_nm=mm(6.3),
        min_non_plated_drill_nm=mm(0.5),
        max_non_plated_drill_nm=mm(6.3),
        min_plated_slot_width_nm=mm(0.5),
        max_plated_slot_width_nm=mm(6),
        min_non_plated_slot_width_nm=mm(1),
        max_non_plated_slot_width_nm=mm(6),
        preferred_track_width_nm=mm(b.ws),
        preferred_via_diameter_nm=mm(b.via),
        preferred_via_drill_nm=mm(b.drill),
    ),
    hole_spacing=dict(hole_to_hole_nm=mm(0.2), hole_to_copper_nm=mm(0.28)),
)
if 'revision' not in r[:4000]:
    print('error: rules not set', r[:900])
i = s.call('inspect_project')
fp = sorted(set(re.findall(r'"(footprint-\d+)"', i)))
print('   footprints', len(fp))
if 0:
    ex('pcb.tidy_footprint_references', footprints=fp, include_moved=True)
print('  ', s.call('execute', command='file.save_as', params={'path': f'{W}/p/fin-{n}.pc', 'format': 'archive'})[:200])
d = json.loads(s.call('execute', command='schematic.export_pdf', params={'style': 'color'}))
open(f'p/{n}.pdf', 'wb').write(base64.b64decode(d['file']['contents']))
s.close()
r = subprocess.run([CLI, 'check', f'p/fin-{n}.pc', '--json', f'p/{n}.json'], capture_output=True, text=True, timeout=90)  # PCBCraft 0.3.0 never ends on some shapes of copper: take another seed
print(r.stdout[-1500:], r.stderr[-300:])
