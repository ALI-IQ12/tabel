from zipfile import ZipFile
from pathlib import Path
from lxml import etree as et
import sys
root=Path(sys.argv[1] if len(sys.argv)>1 else '/tmp/native-ref')
def parse(f,key):
    with ZipFile(f) as z:
        return et.fromstring(z.read(key))
def diff(a,b):
    if a.tag!=b.tag or a.attrib!=b.attrib or (a.text or '').strip()!=(b.text or '').strip() or len(a)!=len(b):
        return ('%s: %s - %s'% (a.getroottree().getpath(a), (a.tag.split('}')[-1],len(a),list(a.attrib.values()),(a.text or '').strip()[:50]), (b.tag.split('}')[-1],len(b),list(b.attrib.values()),(b.text or '').strip()[:50])))[:170]
    for x,y in zip(a,b):
        d=diff(x,y)
        if d:return d
for key in ['word/document.xml','xl/worksheets/sheet1.xml','xl/styles.xml']:
 print(key)
 for f in sorted(root.glob('*.docx' if key.startswith('word') else '*.xlsx')):
    print(f.stem,diff(parse(f,key),parse(Path('target/reports')/f.name,key)) or 'OK')
