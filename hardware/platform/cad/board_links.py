# board_links.py FILE...  reads part files of boards again in the desk that is open in the window of SolidCraft, and saves it if nothing else was unsaved (plain python3)
import json, os, re, sys, zipfile
from solidcraft import SC, MODEL

s = SC()


def do(command, **p):
    r = s.cmd(command, **p)
    if r.lstrip()[:1] != '{':
        sys.exit(f'{command}: {r[:400]}')
    return json.loads(r[: r.rfind('}') + 1])


s.doc = {}
desk = [d for d in do('document.list')['documents'] if os.path.realpath(d['path'] or '') == MODEL]
if '"source":"window"' not in s.tool('screenshot', source='window') or not desk:  # without the app the program works on a design of its own
    sys.exit('3D: the desk is not open in SolidCraft. The part files are new: "Update links" when it is open')
s.doc = {'document': MODEL}
paths = [f'part-files/{f}.sc' for f in sys.argv[1:]]
names = [k['component'] for k in do('component.links')['links'] if k['path'] in paths]
assert names, paths
r = do('component.update_links', components=names)
print('3D: updated', r['updated'], 'unchanged', r['unchanged'], *r['warnings'])
if r['failed']:
    sys.exit(f'3D: {r["failed"]}')
if desk[0]['dirty']:
    sys.exit('3D: the desk had unsaved changes before, so it is shown but not saved')
do('file.save')
with zipfile.ZipFile(MODEL) as z:  # the print is a picture beside the bodies
    have = {i.filename for i in z.infolist()}
for p in paths:
    with zipfile.ZipFile('../' + p) as z:
        if missing := [i.filename for i in z.infolist() if re.match(r'blobs/.*\.png$', i.filename) and i.filename not in have]:
            sys.exit(f'3D: {p}: the desk still shows an old print: {missing}')
print('3D: saved in the desk')
