# Gerbers + drill from the checked project, then read back: do the files connect the same pads as the netlist?
import json, sys, zipfile, io, base64, os
from boards import B
from mcp import S

n = sys.argv[1]
s = S('--project', f'p/fin-{n}.pc')
rev = json.loads(s.call('inspect_project'))['revision']
r_ = s.call('execute', command='pcb.refill_zones', params={})
print(n, 'pour', r_[-200:] if 'error' in r_[:20] else 'ok')
t = s.call('execute', command='pcb.export_fabrication', params={})
try:
    d = json.loads(t)
except Exception:
    print(n, 'export:', t[:700])
    sys.exit()


def files(o):
    if isinstance(o, dict):
        if 'name' in o and 'contents' in o:
            yield o
        for v in o.values():
            yield from files(v)
    elif isinstance(o, list):
        for v in o:
            yield from files(v)


F = [{'name': f['name'], 'contents': f['contents']} for f in files(d)]
print(n, 'files', [f['name'] for f in F] or t[:600])
if F:
    print('   read back:', s.call('execute', command='pcb.check_fabrication_connectivity', params={'files': F})[:500])
    with zipfile.ZipFile(f'p/gerber-{n}.zip', 'w', zipfile.ZIP_DEFLATED) as z:
        for f in F:
            i = f['name'].partition('-Inner_')[2][:1]
            z.writestr(f'desk-{n}.{[*B[n].inner.values()][int(i) - 1]}' if i else f['name'], f['contents'])
s.close()
