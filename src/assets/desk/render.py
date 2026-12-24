import bpy,glob,json,math,os,re,sys
from mathutils import Vector,Matrix
from bpy_extras.object_utils import world_to_camera_view as w2c
A=sys.argv[sys.argv.index('--')+1:]; SRC,what=A[0],A[1]; HERE=os.path.dirname(os.path.abspath(__file__)); OUT=os.path.abspath('out'); os.makedirs(OUT,exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
for f in sorted(glob.glob(SRC+'/*.obj')): bpy.ops.wm.obj_import(filepath=os.path.abspath(f),forward_axis='Y',up_axis='Z')
O=[o for o in bpy.data.objects if o.type=='MESH']; IN=json.load(open(SRC+'/in.json'))
KD={}
for f in glob.glob(SRC+'/*.mtl'):
    for l in open(f):
        if l.startswith('newmtl'): n=l.split()[1]
        elif l.startswith('Kd'): KD[n]=tuple(float(x) for x in l.split()[1:4])
# Blender cuts long names, so every object goes by the name of its material, which is the name of the body
full=lambda o:o.data.materials[0].name if o.data.materials and o.data.materials[0] else o.name
NAME={o:full(o) for o in O}
key=lambda n:re.sub(r'[^A-Za-z0-9]','_',n)
HOME={key(k):v for k,v in IN.items()}
def mat(n,c,r,m=0,e=0,coat=0):
    x=bpy.data.materials.new(n); x.use_nodes=True; b=x.node_tree.nodes['Principled BSDF']; b.inputs['Base Color'].default_value=(*c,1); b.inputs['Roughness'].default_value=r; b.inputs['Metallic'].default_value=m; b.inputs['Coat Weight'].default_value=coat
    if e: b.inputs['Emission Color'].default_value=(*c,1); b.inputs['Emission Strength'].default_value=e
    return x
navy=mat('navy',(.062,.092,.17),.5); black=mat('black',(.012,.013,.016),.42,coat=.15); dark=mat('dark',(.02,.022,.027),.55); ink=mat('ink',(.75,.77,.8),.6); red=mat('red',(.6,.03,.02),.5); alu=mat('alu',(.5,.52,.55),.28,1); steel=mat('steel',(.09,.095,.105),.4,.6)
white=mat('white',(1,.97,.9),.4,e=3); yel=mat('yel',(1,.5,.03),.4,e=3); grn=mat('grn',(.06,.75,.16),.4,e=2.5); glass=mat('glass',(.004,.006,.012),.12,coat=1); gold=mat('gold',(.75,.33,.01),.5)
LIT={'GQ16_ring__7_':yel,'GQ16_ring__3_':grn,'GQ16_ring__15_':white}
def look_of(n):
    if n in LIT and what=='hero': return LIT[n]
    if re.search('ring',n) and re.match('GQ16|Button',n): return alu
    if re.search('legend_red',n): return red
    if re.search('legend',n): return ink
    if re.match('GQ16|Button|Knob|Stem|Grip_G3_T|Grip_G2|Start_plate|Direction_plate|Display_plate',n) and 'cap' not in n[:12]: return black
    if n=='Grip_G3_cap': return gold
    if n=='Grip_G2_cap': return black
    if re.match('End_cheek|Rotor|Guide|Segment|Rubber',n): return dark
    if re.match('LCD',n): return glass
    if re.match('Housing|Side_cover|Control|Panel',n): return navy
    if re.match('Screw|Body|Washer|Lock|Encoder|Nut',n): return steel
    return dark
for o in O:
    m=look_of(NAME[o]); o.data.materials.clear(); o.data.materials.append(m)
bpy.context.view_layer.update()
def box(o): P=[o.matrix_world@Vector(b) for b in o.bound_box]; return [min(p[i] for p in P) for i in range(3)],[max(p[i] for p in P) for i in range(3)]
BOX={o:box(o) for o in O}; mid=lambda o:Vector([(a+b)/2 for a,b in zip(*BOX[o])]); by=lambda n:next(o for o in O if NAME[o]==n)
# nothing inside the closed housings is ever seen
for o in O:
    if re.match('W_|Main|Node|Power|PCB|Symbols|Insert|Disc|623|608|Pico|Detent|Frame|Knobs_J|Start_J|Direction_J|Ballast|USB',NAME[o]) or BOX[o][1][2]<-62.5: o.hide_render=True
PTS={}
B=dict(zip((60,61,62,63,11,3,4,5,6,8,10,7),[(x,y) for y in(24,-12,-48) for x in(72,108,144,180)]))
for k,(x,y) in B.items(): PTS[k]=(x,y,36)
RINGS={2:'GQ16_ring__13_',1:'GQ16_ring__14_',0:'GQ16_ring__15_',38:'Button_panto_up_ring',37:'Button_main_switch_ring',36:'Button_panto_down_ring'}
for k,n in RINGS.items(): PTS[k]=tuple(mid(by(n)))
# the screen shows what the firmware draws, screen.png
im=by('LCD_3_5_image'); V=[im.matrix_world@v.co for v in im.data.vertices]; 
low=min(V,key=lambda p:p.z).z; high=max(V,key=lambda p:p.z).z; bottom=[p for p in V if p.z<low+1.5]; top=[p for p in V if p.z>high-1.5]
front=min(bottom,key=lambda p:p.y); rear=min(top,key=lambda p:p.y); x0=min(p.x for p in V); x1=max(p.x for p in V); up=(rear-front); N=Vector((1,0,0)).cross(up).normalized()
q=[Vector((x0,front.y,front.z)),Vector((x1,front.y,front.z)),Vector((x1,rear.y,rear.z)),Vector((x0,rear.y,rear.z))]
gl=by('LCD_3_5_glass'); out=max((gl.matrix_world@v.co-front).dot(N) for v in gl.data.vertices)+.15
me=bpy.data.meshes.new('picture'); me.from_pydata([p+N*max(out,.15) for p in q],[],[(0,1,2,3)]); uv=me.uv_layers.new(); [setattr(uv.data[i],'uv',c) for i,c in enumerate(((0,0),(1,0),(1,1),(0,1)))]
pic=bpy.data.objects.new('picture',me); bpy.context.collection.objects.link(pic); s_=mat('screen',(0,0,0),.25); t=s_.node_tree.nodes.new('ShaderNodeTexImage'); t.image=bpy.data.images.load(HERE+'/screen.png'); b=s_.node_tree.nodes['Principled BSDF']; s_.node_tree.links.new(t.outputs[0],b.inputs['Emission Color']); b.inputs['Emission Strength'].default_value=1.1; me.materials.append(s_)
PTS['screen']=tuple(sum(q,Vector())/4); PTS['drive']=(0,-17,140); PTS['brake']=(251,-17,130); PTS['panel']=(126,-90,30)
moves=lambda o:(lambda h:'Lever arm' in h or re.search('Drive kit|Brake kit',h) and re.match('Grip|Segment',NAME[o]) or re.match('Grip|Segment|Rotor|Stem',NAME[o]) or 'Lever_arm' in NAME[o])(HOME.get(NAME[o],''))
ARM=[o for o in O if moves(o)]; BASE={o:o.matrix_world.copy() for o in ARM}
def arm(right,a):
    for o in ARM:
        if (mid(o).x>200)==right: o.matrix_world=Matrix.Rotation(math.radians(a),4,'X')@BASE[o]
arm(False,-20); arm(True,-8)
s=bpy.context.scene; s.render.engine='CYCLES'; s.cycles.samples=96; s.cycles.use_denoising=True; s.render.film_transparent=True; s.view_settings.view_transform='AgX'; s.view_settings.look='AgX - Medium High Contrast'
try:
    p=bpy.context.preferences.addons['cycles'].preferences; p.compute_device_type='METAL'; p.get_devices(); [setattr(d,'use',True) for d in p.devices]; s.cycles.device='GPU'
except Exception as e: print('cpu',e)
w=bpy.data.worlds.new('w'); s.world=w; w.use_nodes=True; w.node_tree.nodes['Background'].inputs[0].default_value=(.8,.87,1,1); w.node_tree.nodes['Background'].inputs[1].default_value=.3
def area(p,to,size,e,c=(1,1,1)):
    l=bpy.data.lights.new('a','AREA'); l.size=size; l.energy=e; l.color=c; o=bpy.data.objects.new('a',l); o.location=p; o.rotation_euler=(Vector(to)-Vector(p)).to_track_quat('-Z','Y').to_euler(); bpy.context.collection.objects.link(o)
K=(126,0,20); area((-220,-280,560),K,340,4.4e6); area((600,120,440),K,280,2.6e6,(.85,.92,1)); area((126,540,260),K,460,3.8e6)
cam=bpy.data.objects.new('c',bpy.data.cameras.new('c')); bpy.context.collection.objects.link(cam); s.camera=cam; cam.data.clip_end=9999
def look(p,t,lens=None,ortho=None):
    cam.location=p; cam.rotation_euler=(Vector(t)-Vector(p)).to_track_quat('-Z','Y').to_euler()
    if ortho: cam.data.type='ORTHO'; cam.data.ortho_scale=ortho
    else: cam.data.type='PERSP'; cam.data.lens=lens
def shoot(n,wx,h):
    s.render.resolution_x=wx; s.render.resolution_y=h; s.render.image_settings.file_format='WEBP'; s.render.image_settings.color_mode='RGBA'; s.render.image_settings.quality=88; s.render.filepath=f'{OUT}/{n}.webp'; bpy.ops.render.render(write_still=True)
    bpy.context.view_layer.update(); json.dump({k:[round(100*c.x,2),round(100-100*c.y,2)] for k,v in PTS.items() for c in [w2c(s,cam,Vector(v))]},open(f'{OUT}/{n}.json','w'))
def floor(): bpy.ops.mesh.primitive_plane_add(size=4000,location=(126,0,-62.4)); bpy.context.object.is_shadow_catcher=True
def keep(x0,x1):
    for o in O:
        if not x0<mid(o).x<x1: o.hide_render=True
if what=='hero': floor(); look((-260,-760,560),(126,-22,-2),62); shoot('hero',1500,1050)
if what=='panel': arm(False,34); arm(True,34); look((126,-139,620),(126,19,40),ortho=366); shoot('panel',1600,1000)
if what=='lever':
    keep(-60,50.2); pic.hide_render=True; floor(); look((-490,-420,400),(0,-12,14),84); s.cycles.samples=48
    for i in [int(x) for x in A[2].split(',')]: arm(False,38-i*76/16); shoot(f'lever{i:02d}',560,560)
if what=='brake':
    keep(201,310); c=by('End_cheek_L'); c.hide_render=False; c.location.x+=251.2; pic.hide_render=True; floor(); look((-239,-420,400),(251,-12,14),84); s.cycles.samples=48
    for i,a in enumerate((-40,-24,-9.4,5,19.7,38)): arm(True,a); shoot(f'brake{i}',560,560)
