# ../part-files/pico-2-w.sc from what pico.py wrote, the way of board_files.py (plain python3). In the desk it is inserted in Main electronics, moved by -50 mm along x.
# "Update links" does not notice a new print alone: then delete the part in the desk and insert it again.
import json, os, re, sys; sys.dont_write_bytecode=True; sys.path.insert(0,'.')
from collections import defaultdict
from solidcraft import SC
src=open('board_files.py').read(); ns={}; exec(src[src.index('LOOK = dict'):src.index('J = lambda')],ns); LOOK=ns['LOOK']
s=SC(); s.doc={}; J=lambda r:json.loads(r[:r.rfind('}')+1])
def do(i,**p):
    r=s.cmd(i,**p)
    if r.lstrip()[:1]!='{': sys.exit(f'{i}: {r[:500]}')
    return J(r)
s.doc={'document':do('file.new',name='pico-2-w',new_tab=True)['document_id']}
r=do('file.insert_step',path=os.path.abspath('build/pico-2-w.step'),name='parts',flatten=True)
c=next(c['id'] for c in do('component.list',compact=True)['components'] if c['name']=='parts')
do('component.move_features',features=[r['feature']],component=0); do('component.delete',component=c)
for n,z,x in (('top',-38.9,[0,-1,0]),('bottom',-39.9,[0,1,0])):
    do('canvas.insert',path=os.path.abspath(f'build/pico-2-w-{n}.png'),plane=dict(origin=[117.6,49.7,z],x_dir=x,y_dir=[1,0,0]),center=[0,0],width=21,opacity=1,name=f'Pico 2 W {n} print')
look=json.load(open('build/pico-2-w.json')); g=defaultdict(list); b=s.bodies()
for k in b: g[look[re.sub(r' \(\d+\)$','',k)]].append(k)
have={m['name'] for m in do('material.list')['materials']}
for k,names in g.items():
    m,dens,col,metal,rough=LOOK[k]
    if m not in have: do('material.create',name=m,density_g_cm3=dens,color=col,opacity=1,pbr=dict(metallic=metal,roughness=rough,dielectric_ior=1.5))
    do('material.assign',bodies=names,material=m)
do('document.metadata.set',values=dict(author='Andrzej Błasik <andrzej.blasik@icloud.com>',license='CC BY-NC-SA 4.0',project='DragonBridge'))
p=os.path.abspath('../part-files/pico-2-w.sc'); r=do('file.save_as',path=p)
print(len(b),'bodies, open:',[k for k in b if not b[k]['closed']],r['bytes']//1000,'kB',{k:len(v) for k,v in g.items()})
do('document.close',document_id=s.doc['document'])
