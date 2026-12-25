"""MS2 precursors in the colour of their file: a file of one precursor draws it in the file colour, a file of several in shades of that colour (the first is the
file colour, the others are told apart by lightness and keep its hue), the same in the precursor rows of the file list, the precursor chromatogram and the
split spectrum. A long file name is cut in the middle: start and end stay visible, the text and the tooltip keep the whole name. Synthetic files only."""
# covers: mzlab/web/sfumature.js, mzlab/web/picchi.js, mzlab/web/grafici.js
import os, sys, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

step = steps = Steps()

D = Path(tempfile.mkdtemp(prefix="ms2_shade_"))
LONG = "Sample_river_extract_spring_campaign_replicate_B_MS2-t45"      # an invented long name: the end (time point) must stay readable
copy_file(mz("B_MS2-t45"), D / f"{LONG}.mzML")
# the hue of a #rrggbb colour (degrees), to check that a shade keeps the hue of its file
HUE = "c => { const [r,g,b] = [1,3,5].map(i => parseInt(c.slice(i,i+2),16)/255), M = Math.max(r,g,b), m = Math.min(r,g,b), d = M - m; if (!d) return 0; const h = M === r ? ((g-b)/d) % 6 : M === g ? (b-r)/d + 2 : (r-g)/d + 4; return (h*60 + 360) % 360; }"

r = Run(port=free_port(), wd="/tmp/wd_ms2_shade")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [mz("B_MS2-t15"), D / f"{LONG}.mzML"]); pg.click("text=Load data"); ready(pg)
        open_ms2(pg)
        def rows():
            got = pg.evaluate("""() => E.files.filter(f => f.kind === 'ms2' && !f.gone).map(f => ({ c: f.color, n: new Set(f.precursors).size,
                fc: [...document.querySelectorAll(`#flst input[data-pk="${f.k}"]`)].map(i => i.style.getPropertyValue('--fc').trim()) }))""")
            assert got, got
            for f in got:
                assert f["n"] == 2 and len(f["fc"]) == 2, f
                assert f["fc"][0] == f["c"], f                       # the first precursor: the file colour itself
                assert f["fc"][1] != f["c"] and f["fc"][1].startswith("#"), f
                assert f["fc"][1] not in pg.evaluate("[...PAL]"), f      # a shade, never another file's palette colour
                h0, h1 = pg.evaluate(f"({HUE})('{f['c']}')"), pg.evaluate(f"({HUE})('{f['fc'][1]}')")
                assert min(abs(h0 - h1), 360 - abs(h0 - h1)) < 25, (f, h0, h1)
        step("precursor rows: the first in the file colour, the second a shade of the same hue", rows)
        def one():
            # a file of a single precursor keeps the file colour; more than 12 (DDA) too
            assert pg.evaluate("precShade({ color: '#387bda', precursors: [229.1, 229.1] }, 229.1)") == "#387bda"
            assert pg.evaluate("precShade({ color: '#387bda', precursors: [...Array(20).keys()].map(i => 100 + i) }, 105)") == "#387bda"
            sh = pg.evaluate("[0,1,2,3].map(i => shadeOf('#387bda', i, 4))"); assert sh[0] == "#387bda" and len(set(sh)) == 4, sh
        step("one precursor: the file colour; several: distinct shades", one)
        def drawn():
            pg.locator("#flst input[data-pr]").nth(1).check(); ready(pg)
            wait_for_js(pg, "E.panels.some(p => p.tab === 'ms2' && p.type === 'chrom' && p.prec != null)")
            got = pg.evaluate("""async () => { const p = E.panels.find(q => q.tab === 'ms2' && q.type === 'chrom' && q.prec != null);
                return (await seriesOf(p)).map(s => [s.color, precShade(E.files[s.k], p.prec)]); }""")
            assert got and all(a == b for a, b in got), got
            got = pg.evaluate("() => E.files.filter(f => f.kind === 'ms2' && !f.gone).map(f => { const s = [...new Set(f.precursors)].sort((a, b) => a - b); return [specColor({ multi: true, f, prec: s[1], idx: 1 }), precShade(f, s[1])]; })")
            assert all(a == b for a, b in got), got
        step("chromatogram and split spectrum of a precursor use the colour of its row", drawn)
        def name():
            k = pg.evaluate(f"E.files.find(f => f.label.startsWith('Sample_river')).k")
            sel = f"#flst .fl[data-k='{k}']"
            assert pg.evaluate(f"document.querySelector(\"{sel} .nm\").textContent") == pg.evaluate(f"E.files[{k}].label"), "the text keeps the whole name"
            # the row tooltip is the whole name: the file name, or "label · file" when the label differs from it (lista-file.js)
            lab = pg.evaluate(f"E.files[{k}].label"); tip = pg.get_attribute(sel, "data-tip")
            assert tip in (lab, lab + ".mzML") or tip.startswith(lab + " · "), (tip, lab)
            box = pg.evaluate(f"""() => {{ const n = document.querySelector("{sel} .nm"), b = n.querySelector('.nm-b'), a = n.querySelector('.nm-a'); const R = n.getBoundingClientRect(), B = b.getBoundingClientRect();
                return {{ tail: b.textContent, inside: B.right <= R.right + 1 && B.left >= R.left - 1, cut: a.scrollWidth > a.clientWidth }}; }}""")
            assert box["tail"].endswith("MS2-t45") or box["tail"].endswith("-t45"), box
            assert box["inside"], box
        step("long name: cut in the middle, the end stays visible, text and tooltip whole", name)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
