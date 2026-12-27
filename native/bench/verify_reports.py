"""Compare normalized parts independently of zip metadata. Run after the report example."""
import csv
import hashlib
import json
import sys
from pathlib import Path
from zipfile import ZipFile
import fitz
from lxml import etree as xml
base = Path(__file__).resolve().parent.parent
samples = base / 'tests' / 'reference'
reports = base / 'target' / 'reports'

def fingerprint(folder):
    result = {}
    for file in sorted(folder.glob('*.*x')):
        if file.suffix not in ('.xlsx', '.docx'):
            continue
        with ZipFile(file) as z:
            assert z.testzip() is None
            for key in sorted(z.namelist()):
                part = xml.tostring(xml.fromstring(z.read(key)), method='c14n')
                result[f'{file.name}/{key}'] = hashlib.sha256(part).hexdigest()
    return result

if len(sys.argv) == 3 and sys.argv[1] == '--record':
    # Only call this with the demo exported by the independent Flutter reference.
    root = Path(sys.argv[2]).resolve()
    assert root != reports.resolve()
    ref = fingerprint(root)
    assert len(ref) == 72
    (base/'bench'/'office-reference.json').write_text(json.dumps(ref, indent=2))
expected = json.loads((base/'bench'/'office-reference.json').read_text())
actual = fingerprint(reports)
assert actual == expected, [k for k in set(actual) | set(expected) if actual.get(k) != expected.get(k)]
print('Verified',len(expected),'canonical XML parts across 16 Office files.')
for file in sorted(samples.glob('*.json')):
    name = file.stem
    grid = json.loads(file.read_text())
    with (reports / (name+'.csv')).open(encoding='utf-8-sig',newline='') as rows:
        assert list(csv.reader(rows)) == grid
    with fitz.open(reports / (name+'.pdf')) as doc:
        assert not doc.is_repaired and len(doc)==(4 if name=='needs' else 1)
        for page in doc:
            assert abs(page.rect.width - (1190.55 if name.startswith('all') else 841.89))<0.01
            assert len(page.get_text())>180 and page.get_fonts()
            rendered=page.get_pixmap(matrix=fitz.Matrix(.5,.5))
            assert not rendered.is_unicolor
        if name=='matrix':
            assert 'النصاب لكل صف ومادة' in doc[0].get_text()
            assert doc[0].search_for('الرياضيات') and doc[0].search_for('180')
        print(name,len(grid),'CSV rows,',len(doc),'searchable PDF pages')

trial=reports/'trial'
for model in range(4,7):
    basefile=trial/f'all{model}'
    raw=json.loads(basefile.with_suffix('.json').read_text())
    with basefile.with_suffix('.csv').open(encoding='utf-8-sig',newline='') as file:
        saved=list(csv.reader(file))
    if model==4:
        labels=raw[0][:2]+[f'{raw[0][i-i%2]} · {raw[1][i]}' for i in range(2,len(raw[0]))]
        assert saved==[labels,*raw[2:]]
    else:
        assert saved==raw
    for suffix in ['.docx','.xlsx']:
        with ZipFile(basefile.with_suffix(suffix)) as z:
            assert z.testzip() is None
            parts={key:xml.fromstring(z.read(key)) for key in z.namelist()}
            if suffix=='.xlsx':
                rows=parts['xl/worksheets/sheet1.xml'].findall('.//{*}row')[2:2+len(raw)]
                assert [[cell.findtext('.//{*}t','') for cell in row] for row in rows]==raw
            else:
                words=' '.join(parts['word/document.xml'].itertext())
                assert 'الرياضيات' in words and 'علي حسن' in words
    with fitz.open(basefile.with_suffix('.pdf')) as doc:
        assert not doc.is_repaired and len(doc)>0
        text=''.join(page.get_text() for page in doc)
        assert 'الرياضيات' in text and 'علي حسن' in text
        for page in doc:
            assert page.get_fonts() and not page.get_pixmap(matrix=fitz.Matrix(.5,.5)).is_unicolor
        print('Trial',model,len(saved),'CSV rows,',len(doc),'PDF pages and both Office documents')
