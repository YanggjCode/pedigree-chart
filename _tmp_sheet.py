from pathlib import Path

src = Path(r"D:\softwarePackage\Family_pedigree\icons\palette")
files = sorted(src.glob("*.svg"), key=lambda p: p.name)
parts = []
for f in files:
    svg = f.read_text(encoding="utf-8")
    parts.append(f'<div class="cell" data-name="{f.stem}">{svg}</div>')
html = """<!doctype html><meta charset="utf-8">
<style>
html,body{margin:0;background:#fff}
.grid{display:grid;grid-template-columns:repeat(10,96px);width:960px}
.cell{width:96px;height:96px;box-sizing:border-box;display:flex;align-items:center;justify-content:center}
.cell svg{width:80px;height:80px}
</style>
<div class="grid">""" + "".join(parts) + "</div>"
out = Path(r"D:\softwarePackage\Family_pedigree\icons\sheet.html")
out.write_text(html, encoding="utf-8")
print(len(files), out)
