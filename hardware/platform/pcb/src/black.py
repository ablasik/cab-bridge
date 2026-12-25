# Shows the boards black in "3D render" of PCBCraft on this computer. PCBCraft 0.3.0 keeps the colour outside the file, so run it once per computer and after a board was built anew. Opens its own window and closes it
# python3 black.py [PICTURE_FOLDER]
import base64, json, os, subprocess, sys, tempfile, time
from mcp import S

T = tempfile.mkdtemp()
C, F = f'{T}/conn.json', [os.path.abspath(f'../desk-{n}.pc') for n in ('main', 'node', 'power', 'knobs', 'lid', 'sensor', 'haptic', 'haptic-sensor')]
app = subprocess.Popen(['/Applications/PCBCraft.app/Contents/MacOS/PCBCraft', '--live-mcp-connection-file', C, F[0]], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    for _ in range(60):
        if os.path.exists(C):
            break
        time.sleep(0.5)
    s = S('--connection-file', C, '--wait', '30')
    do = lambda c, **p: s.call('execute', command=c, params=p)
    view = lambda: next(v for v in json.loads(s.call('inspect_editor'))['views'] if v.get('focused'))['id']

    def layers(o):
        if isinstance(o, dict):
            if o.get('purpose') in ('mask', 'silkscreen') and 'id' in o:
                yield o['id'], o['purpose']
            o = o.values()
        if not isinstance(o, str) and hasattr(o, '__iter__'):
            for x in o:
                yield from layers(x)

    for f in F:
        do('file.open', path=f)
        time.sleep(3)
        do('app.set_workspace', workspace='board')
        time.sleep(1)
        v, L = view(), set(layers(json.loads(s.call('inspect_project'))))
        r = [do('view.set_layer_color', view=v, layer=i, color='#15171a' if k == 'mask' else '#ecece8') for i, k in L]
        print(os.path.basename(f), len(L), 'layers', [x[:200] for x in r if '"error":{' in x])
        if len(sys.argv) > 1:
            do('app.set_workspace', workspace='render')
            time.sleep(3)
            do('view.set_render_orientation', view=view(), orientation='bottom' if 'main' in f else 'isometric')
            do('view.fit', view=view())
            for _ in range(12):
                time.sleep(1)
                x = s.rq('tools/call', {'name': 'execute', 'arguments': {'command': 'ui.screenshot', 'params': {'window': 0, 'max_side': 2000}}})
                b = [c['data'] for c in x.get('content', []) if c['type'] == 'image']
                if b:
                    open(f'{sys.argv[1]}/{os.path.basename(f)[5:-3]}.png', 'wb').write(base64.b64decode(b[0]))
                    break
finally:
    app.terminate()
