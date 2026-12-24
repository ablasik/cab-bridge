# tiny MCP stdio client: python mcp.py calls.json [cli args...]; calls = [{"tool":..,"args":{..}}] or "list"
import json, subprocess, sys

CLI = '/Applications/PCBCraft.app/Contents/MacOS/pcbcraft-cli'


class S:
    def __init__(s, *a):
        s.p = subprocess.Popen([CLI, 'mcp', *a], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=open('err.log', 'w'), text=True)
        s.i = 0
        s.info = s.rq('initialize', {'protocolVersion': '2025-06-18', 'capabilities': {}, 'clientInfo': {'name': 'cli', 'version': '1'}})
        s.w({'jsonrpc': '2.0', 'method': 'notifications/initialized'})

    def w(s, o):
        s.p.stdin.write(json.dumps(o) + '\n')
        s.p.stdin.flush()

    def rq(s, m, p):
        s.i += 1
        s.w({'jsonrpc': '2.0', 'id': s.i, 'method': m, 'params': p})
        while True:
            l = s.p.stdout.readline()
            if not l:
                raise SystemExit('server closed: ' + open('err.log').read()[-800:])
            d = json.loads(l)
            if d.get('id') == s.i:
                return d.get('result', d.get('error'))

    def call(s, t, **a):
        r = s.rq('tools/call', {'name': t, 'arguments': a})
        return '\n'.join(c.get('text', '<' + c['type'] + '>') for c in r.get('content', [])) if 'content' in r else json.dumps(r)

    def close(s):
        s.p.stdin.close()
        s.p.wait(20)
