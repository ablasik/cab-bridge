# Slices a mesh with Bambu Studio for the Bambu Lab P1S and reads weight, time and warnings. Used by print_step.py check.
import glob, json, os, re, subprocess, zipfile
from xml.sax.saxutils import quoteattr
import numpy as np, trimesh

APP = '/Applications/BambuStudio.app/Contents/'
VER = '02.09.02.65'
BLACK = '#161616'
COLOUR = dict(white='#E9ECF0', red='#C8352B', blue='#1D4F9C', yellow='#B8A000')


def flat(kind, name):  # a system profile with everything it inherits
    d = json.load(open(f'{APP}Resources/profiles/BBL/{kind}/{name}.json'))
    up = flat(kind, d['inherits']) if d.get('inherits') else {}
    up.update(d)
    up.pop('inherits', None)
    return up


def write(path, name, parts, **o):  # a Bambu Studio project: one object, its parts as (name, mesh, colour), o changes the print settings
    col = list(dict.fromkeys(c for _, _, c in parts))
    k = len(col)
    names = ('0.20mm Strength @BBL X1C', 'Bambu PETG HF @BBL P1S 0.4 nozzle', 'Bambu Lab P1S 0.4 nozzle')
    proc = dict(brim_type='no_brim', brim_width='0', enable_support='0', wall_generator='classic', counterbore_hole_bridging='none')
    proc.update(o)
    d = flat('process', names[0])
    d.update(flat('machine', names[2]))
    d.update({x: v * k if isinstance(v, list) else v for x, v in flat('filament', names[1]).items()})
    d.update(proc)
    for x in ('type', 'name', 'instantiation', 'setting_id', 'filament_id', 'compatible_printers', 'compatible_printers_condition'):
        d.pop(x, None)
    d.update(
        {
            'name': 'project_settings',
            'from': 'project',
            'version': VER,
            'print_settings_id': names[0],
            'filament_settings_id': [names[1]] * k,
            'printer_settings_id': names[2],
            'curr_bed_type': 'Textured PEI Plate',
            'filament_colour': col,
            'filament_self_index': [str(i + 1) for i in range(k)],
            'flush_volumes_matrix': ['0' if i == j else '280' for i in range(k) for j in range(k)],
            'flush_volumes_vector': ['140'] * 2 * k,
            'different_settings_to_system': [';'.join(sorted(proc))] + [''] * (k + 1),
        }
    )  # without this list the window puts the system profile back
    obj = ''
    cfg = ''
    for i, (pn, m, c) in enumerate(parts, 1):
        obj += (
            f'<object id="{i}" type="model"><mesh><vertices>'
            + ''.join('<vertex x="%.5f" y="%.5f" z="%.5f"/>' % tuple(v) for v in m.vertices)
            + '</vertices><triangles>'
            + ''.join('<triangle v1="%d" v2="%d" v3="%d"/>' % tuple(f) for f in m.faces)
            + '</triangles></mesh></object>'
        )
        cfg += f'<part id="{i}" subtype="normal_part"><metadata key="name" value={quoteattr(pn)}/><metadata key="extruder" value="{col.index(c) + 1}"/></part>'
    top = len(parts) + 1
    obj += f'<object id="{top}" type="model"><components>' + ''.join(f'<component objectid="{i}"/>' for i in range(1, top)) + '</components></object>'
    X = '<?xml version="1.0" encoding="UTF-8"?>'
    R = 'http://schemas.openxmlformats.org/package/2006/'
    T = 'http://schemas.microsoft.com/3dmanufacturing/'
    files = {
        '[Content_Types].xml': f'{X}<Types xmlns="{R}content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>',
        '_rels/.rels': f'{X}<Relationships xmlns="{R}relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="{T}2013/01/3dmodel"/></Relationships>',
        '3D/3dmodel.model': f'{X}<model unit="millimeter" xmlns="{T}core/2015/02"><metadata name="Application">BambuStudio-{VER}</metadata><resources>{obj}</resources><build><item objectid="{top}"/></build></model>',
        'Metadata/model_settings.config': f'{X}<config><object id="{top}"><metadata key="name" value={quoteattr(name)}/><metadata key="extruder" value="1"/>{cfg}</object></config>',
        'Metadata/project_settings.config': json.dumps(d, indent=1),
    }
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with zipfile.ZipFile(path, 'w') as z:
        for f, t in files.items():
            z.writestr(zipfile.ZipInfo(f), t, zipfile.ZIP_DEFLATED)  # no date: the same part gives the same file


def slice3mf(path, name, W):  # slices the file a builder opens, with the settings inside it
    os.makedirs(W, exist_ok=True)
    for f in glob.glob(W + '/*.gcode'):
        os.remove(f)
    q = subprocess.run(
        [
            APP + 'MacOS/BambuStudio',
            '--arrange',
            '0',
            '--orient',
            '0',
            '--slice',
            '0',
            '--debug',
            '2',
            '--outputdir',
            os.path.abspath(W),
            os.path.abspath(path),
        ],
        capture_output=True,
        text=True,
        cwd=W,
    )  # it leaves a result.json where it runs
    g = W + '/plate_1.gcode'
    t = open(g).read() if os.path.exists(g) else ''
    w = re.search(r'total filament weight \[g\] : ([\d.,]+)', t)
    h = re.search(r'model printing time: ([^;\n]+)', t)
    s = sum(int(x) * k for x, k in zip([(re.search(rf'(\d+){u}', h[1]) or [0, 0])[1] for u in 'dhms'], (1440, 60, 1, 1 / 60))) if h else 0
    warn = sorted(
        {x.replace(f'It seems object {name} has ', '') for x in re.findall(r'found NON_CRITICAL slicing warnings: ([^\n]+)', q.stdout + q.stderr)}
    )  # proved by slicing the frame lying on its back
    return dict(
        g=round(sum(map(float, w[1].split(','))), 1) if w else None, min=round(s), warn=warn, exit=q.returncode, log='' if t else (q.stdout + q.stderr)[-500:]
    )
