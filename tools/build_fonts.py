# Maintainer tool. Rebuilds the bundled fonts from upstream releases.
#   uv run --with fonttools --with brotli tools/build_fonts.py <upstream-dir> <fonts-dir>
# Upstream dir layout: ar/Archivo.ttf ar/Archivo-Italic.ttf cm/ChivoMono.ttf
#   xc/x/xcharter/opentype/*.otf  xm/x/xcharter-math/XCharter-Math.otf
import sys, os, shutil
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools import subset

src, out = sys.argv[1], sys.argv[2]
web = os.path.join(out, "web")
os.makedirs(web, exist_ok=True)

def rename(f, family, style, weight, italic):
    n = f["name"]
    ribbi = style in ("Regular", "Bold", "Italic", "Bold Italic")
    fam1 = family if ribbi else f"{family} {style}".replace(" Italic", "")
    sub1 = style if ribbi else ("Italic" if italic else "Regular")
    ps = family.replace(" ", "") + "-" + style.replace(" ", "")
    for i in list(n.names):
        if i.nameID in (25,): n.removeNames(nameID=25)
    for nid, v in [(1, fam1), (2, sub1), (3, ps), (4, f"{family} {style}"), (6, ps), (16, family), (17, style)]:
        n.setName(v, nid, 3, 1, 0x409)
    os2 = f["OS/2"]; os2.usWeightClass = weight
    fs = os2.fsSelection & ~0b1100001
    if italic: fs |= 1
    if style in ("Bold", "Bold Italic"): fs |= 0x20
    if style == "Regular": fs |= 0x40
    os2.fsSelection = fs
    f["head"].macStyle = (1 if style.startswith("Bold") else 0) | (2 if italic else 0)
    if "STAT" in f: del f["STAT"]

def inst(path, dest, family, style, weight, italic, **axes):
    f = instancer.instantiateVariableFont(TTFont(path), axes, inplace=False)
    rename(f, family, style, weight, italic)
    f.save(os.path.join(out, dest)); print(dest)

A, AI, M = f"{src}/ar/Archivo.ttf", f"{src}/ar/Archivo-Italic.ttf", f"{src}/cm/ChivoMono.ttf"
inst(A, "Archivo-Regular.ttf", "Archivo", "Regular", 400, False, wght=400, wdth=100)
inst(A, "Archivo-SemiBold.ttf", "Archivo", "SemiBold", 600, False, wght=600, wdth=100)
inst(A, "Archivo-Bold.ttf", "Archivo", "Bold", 700, False, wght=700, wdth=100)
inst(AI, "Archivo-Italic.ttf", "Archivo", "Italic", 400, True, wght=400, wdth=100)
inst(A, "ArchivoSemiExpanded-SemiBold.ttf", "Archivo SemiExpanded", "SemiBold", 600, False, wght=600, wdth=112)
inst(M, "ChivoMono-Regular.ttf", "Chivo Mono", "Regular", 400, False, wght=400)
for s in ("Roman", "Italic", "Bold", "BoldItalic"):
    shutil.copy(f"{src}/xc/x/xcharter/opentype/XCharter-{s}.otf", out)
shutil.copy(f"{src}/xm/x/xcharter-math/XCharter-Math.otf", out)

TEXT = [(0x20,0x7e),(0xa0,0x24f),(0x259,0x259),(0x2b0,0x2ff),(0x300,0x36f),(0x370,0x3ff),(0x400,0x45f),
        (0x1e00,0x1eff),(0x2000,0x206f),(0x2070,0x209f),(0x20a0,0x20bf),(0x2100,0x214f),(0x2150,0x218f),
        (0x2190,0x21ff),(0x2200,0x22ff),(0x25a0,0x25ff),(0x2713,0x2717),(0xa78b,0xa78c),(0xfb00,0xfb06)]
def websub(name, ranges, feats, hint=False):
    o = subset.Options(); o.flavor = "woff2"; o.layout_features = feats; o.name_IDs = [0,1,2,4,6,13,14]
    o.hinting = hint; o.notdef_outline = True; o.drop_tables += ["DSIG"]
    f = subset.load_font(os.path.join(out, name), o)
    s = subset.Subsetter(o); s.populate(unicodes=[u for a,b in ranges for u in range(a,b+1)]); s.subset(f)
    d = os.path.join(web, os.path.splitext(name)[0] + ".woff2"); subset.save_font(f, d, o)
    print(d, os.path.getsize(d))
F = ["kern","liga","clig","calt","ccmp","locl","mark","mkmk","lnum","onum","tnum","pnum","smcp","c2sc","sups","subs","frac","zero"]
for n in sorted(os.listdir(out)):
    if not n.endswith((".otf",".ttf")): continue
    if "Math" in n:
        websub(n, TEXT + [(0x2300,0x23ff),(0x27c0,0x27ef),(0x2900,0x2aff),(0x27f0,0x27ff),(0x1d400,0x1d7ff),(0x24c8,0x24c8),(0x2605,0x2606),(0x2660,0x266f),(0x2720,0x2720)], ["*"])
    else:
        websub(n, TEXT, F)
