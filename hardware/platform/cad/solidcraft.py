# Talks to SolidCraft through its own MCP server, to the running app or, with a file, without its window. `python3 solidcraft.py` writes bodies.json, the list of all bodies the documents are made from.
import json, os, re, subprocess

HW = os.path.realpath(os.path.join(os.path.dirname(__file__), '../..'))
MODEL = HW + '/platform/dragonbridge-desk.sc'


class SC:
    def __init__(s, file=None, empty=False):  # file: work on it without the window of the app; empty: the same with a new design
        s.doc = {} if file or empty else {'document': MODEL}
        x = ['--headless', '--in', os.path.abspath(file)] if file else ['--headless'] if empty else []
        s.p = subprocess.Popen(
            ['/Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli', 'mcp', '--allow-path', HW, *x],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
        )
        s.i = 0
        s.rq('initialize', protocolVersion='2024-11-05', capabilities={}, clientInfo={'name': 'desk', 'version': '1'})
        s.p.stdin.write(json.dumps({'jsonrpc': '2.0', 'method': 'notifications/initialized'}) + '\n')
        s.p.stdin.flush()

    def rq(s, m, **p):
        s.i += 1
        s.p.stdin.write(json.dumps({'jsonrpc': '2.0', 'id': s.i, 'method': m, 'params': p}) + '\n')
        s.p.stdin.flush()
        while 1:
            r = json.loads(s.p.stdout.readline())
            if r.get('id') == s.i:
                return r

    def tool(s, n, **a):
        r = s.rq('tools/call', name=n, arguments=dict(a, **s.doc))
        return '\n'.join(c.get('text', '') for c in r.get('result', {}).get('content', [])) or json.dumps(r)

    def cmd(s, i, **p):
        return s.tool('call_command', id=i, params=p)

    def bodies(s):
        t = s.tool('measure', summary=True)
        return {b['name']: b for b in json.loads(t[: t.rfind('}') + 1])['bodies']}


if __name__ == '__main__':
    s = SC(MODEL)
    b = s.bodies()
    bad = [n for n in b if not b[n]['closed']]
    r = lambda v: [round(x, 1) + 0.0 for x in v]
    t = s.cmd('component.list', compact=True, bodies=True)
    C = {c['id']: c for c in json.loads(t[: t.rfind('}') + 1])['components']}
    home = {}
    for c in C.values():
        p = []
        k = c['id']
        while k:
            p.insert(0, C[k]['name'])
            k = C[k]['parent'] if 'parent' in C[k] else 0
        for n in c['bodies']:
            home[n if isinstance(n, str) else n['name']] = '/'.join(p)
    path = lambda n: re.search(r'\(([^()]*:[^()]*)\)$', n)
    where = lambda n: home.get(n) or (re.sub(r':\d+(?=/|$)', lambda m: m[0] if m[0] != ':1' else '', path(n)[1]) if path(n) else 'no component')
    last = lambda n: re.sub(r':\d+$', '', path(n)[1].split('/')[-1])
    kin = {n.split(' (')[0]: last(n) for n in b if re.match(r'Body\d+ \(', n) and path(n)}

    def name(
        n,
    ):  # a part of the fastener module without a name of its own ("Body168") goes by the name of its component; inside a linked part only its copies still say that name
        q = re.fullmatch(r'(Body\d+)( \(.*\))?', n)
        return (kin.get(q[1]) or where(n).split('/')[-1]) + (q[2] or '') if q else n

    json.dump(
        {
            name(n): {
                'in': where(n),
                'size': r([v['bbox']['max'][i] - v['bbox']['min'][i] for i in range(3)]),
                'at': r([(v['bbox']['max'][i] + v['bbox']['min'][i]) / 2 for i in range(3)]),
                'mm3': round(v['volume_mm3'] or 0, 1),
            }
            for n, v in sorted(b.items())
        },
        open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'bodies.json'), 'w'),
        indent=0,
        ensure_ascii=False,
    )
    print(len(b), 'bodies, open:', bad)
