"""Generate self-contained CSS assets from the same artwork as the IPS."""
from base64 import b64encode
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

from fontTools import subset
from fontTools.ttLib import TTFont

HERE = Path(__file__).parent
css = ['R"ART(']


def uri(data, mime):
    return 'url(data:' + mime + ';base64,' + b64encode(data).decode('ascii') + ')'


def face(weight, name, digest):
    source = Path(sys.argv[1]) / ('Roboto-' + name + '.ttf')
    assert sha256(source.read_bytes()).hexdigest() == digest
    font = TTFont(source, recalcTimestamp=False)
    options = subset.Options()
    options.hinting = False
    cut = subset.Subsetter(options)
    cut.populate(unicodes=range(32, 384), text='…–—„”’→✓−')
    cut.subset(font)
    font.flavor = 'woff2'
    buf = BytesIO()
    font.save(buf)
    css.append('@font-face{font-family:Roboto;src:' + uri(buf.getvalue(), 'font/woff2') +
               ' format("woff2");font-weight:' + weight + ';font-display:swap}')


face('400', 'Medium', '2879a5ecb7fbfa13a7fc3e2cdd7fecbf73aa45e91b541dfdfa2c442eed0aac21')
face('700', 'Bold', '61f89f8db49261c2f6106e8dccc35df7b2f7ed909020db40a3fc905e95f99334')

# Only a CSS custom property changes on live updates. Keep the three SVG layers in flash.
css.append(':root{--night:' + uri((HERE / 'night.svg').read_bytes(), 'image/svg+xml') + ';')
ET.register_namespace('', 'http://www.w3.org/2000/svg')
root = ET.parse(HERE / 'lever.svg').getroot()
defs = root[0]
arm = next(e for e in root if 'ANGLE' in e.get('transform', ''))
index = list(root).index(arm)
del arm.attrib['transform']
for name, shapes in [('scale', root[2:index]), ('handle', [defs, arm]), ('base', root[index+1:])]:
    layer = ET.Element(root.tag, root.attrib)
    layer.extend(shapes)
    css.append('--' + name + ':' + uri(ET.tostring(layer), 'image/svg+xml') + ';')
css.append('}\n)ART"')
(HERE.parent / 'firmware' / 'web_art.h').write_text('\n'.join(css)+'\n')
