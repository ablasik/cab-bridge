# Pictures of the desk for the documents: ../review/desk-front.png, desk-back.png, desk-inside.png. Works on the file, without the window of SolidCraft.
import base64, json, os
from solidcraft import SC, MODEL

s = SC(MODEL)
J = lambda t: json.loads(t[: t.rfind('}') + 1])
os.makedirs('../review', exist_ok=True)


def shot(name, **c):
    r = s.rq('tools/call', name='screenshot', arguments=dict(source='model', camera=c, grid=False, axes=False, width=1400, height=950))
    for x in r['result']['content']:
        if x['type'] == 'image':
            open(f'../review/{name}.png', 'wb').write(base64.b64decode(x['data']))
            print(name)
        else:
            print(x.get('text', '')[:200])


# parts that are hidden in the open window are shown here, the levers that are not in this desk stay hidden
B = json.load(open('bodies.json'))
s.cmd(
    'browser.visibility',
    visible=True,
    items=[n for n in s.bodies() if n in B and not B[n]['in'].startswith('Other levers') and not n.startswith('Print strip')],
)
shot('desk-front', target=[125, -15, 15], yaw=0.35, pitch=0.33, distance=640)
shot('desk-back', target=[125, 0, 10], yaw=2.6, pitch=0.3, distance=640)
hide = [n for n in s.bodies() if n.split(' (')[0] in ('Side cover', 'Control side cover', 'End cheek R') or ' cheek R' in n or 'Insert M3 J' in n]
s.cmd('browser.visibility', visible=False, items=hide)
shot('desk-inside', target=[140, -10, 5], yaw=-1.0, pitch=0.25, distance=600)
