"""Samples and blank in an XIC panel («Same window in every file, blank overlay and ratio» of the bar): the window shows in every compatible file and the files left out
are named with the reason; one blank is overlaid and can be switched; the area of an integrated window and the blank's over the same bounds give the ratio (the engine's
blank-ratio/1); no blank gives no ratio and says why. Checks at 1280, 1440 and tablet in both orientations. Needs the site and the .wasm (python tools/prepara_sito.py)."""
# covers: mzlab/web/xic-bianco, mzlab/web/azioni-barra
import sys, os, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
site = ROOT / "site"
if not (site / "index.html").exists() or not (site / "static" / "wasm" / "mzlab_wasm.js").exists():
    print("  ", ("site", "FAIL site/ or site/static/wasm not built: run python tools/prepara_sito.py")); sys.exit(1)
D = HERE / "shots" / "xic_bianco_tmp"; D.mkdir(parents=True, exist_ok=True)      # synthetic files only
names = ["S-t0", "S-t30", "Blank-A", "Blank-B"]
for i, n in enumerate(names): ds.full_scan(D / (n + ".mzML"), [0, 30, 60, 90][i], np.random.default_rng(50 + i))
ds.mrm(D / "Std-mrm.mzML", 1.0, np.random.default_rng(60), 1)
SHOT = os.environ.get("MZLAB_SHOT_DIR", "")
r = Run(port=8874, wd="/tmp/wd_xic_bianco")
XP = "E.panels.find(p=>p.type==='xic')"
try:
    with sync_playwright() as p:
        pg = r.page(p); errs = r.errs
        pg.set_viewport_size({"width": 1280, "height": 900})
        pg.wait_for_selector("#drop", timeout=120000)
        pg.set_input_files("#pick", [str(D / (n + ".mzML")) for n in names] + [str(D / "Std-mrm.mzML")])
        pg.wait_for_function("E.files.length >= 5 && E.pending.length === 0", timeout=180000)
        pg.evaluate("E.files.forEach(f => { if (f.label.startsWith('Blank')) f.role = 'blank'; })")
        pg.evaluate("E.files.forEach(f => { if (f.kind === 'full') f.vis = true; }); syncBrowse()")
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})")
        try: pg.wait_for_function(f"{XP} && {XP}._a && {XP}._a.sr && {XP}._a.sr.length >= 2", timeout=30000)
        except Exception: print(pg.evaluate("JSON.stringify({tab:E.tab,files:E.files.map(f=>[f.label,f.kind,f.vis]),pn:E.panels.map(p=>[p.type,p.tab,!!p._a,p._a&&p._a.sr&&p._a.sr.length])})")); raise
        # the lines of every file but the first are hidden by hand
        pg.evaluate(f"(()=>{{const p={XP};p.hid=p.hid||{{}};E.files.forEach((f,i)=>{{if(f.kind==='full'&&i>0)p.hid['x|'+f.k+'|364.4']=true}});draw(p)}})()")
        pg.wait_for_function(f"{XP}._a.sr.length === 1", timeout=30000)
        BTN = '[data-a="xblk"]'
        pg.evaluate(f"setActive({XP})")
        def open_pop():
            pg.locator(BTN).first.click(); pg.wait_for_selector(".xbl-pop", timeout=30000)
            assert pg.locator(".xbl-pop [data-f=all]").count() == 1
            pg.wait_for_function("document.activeElement && document.activeElement.dataset.f === 'all'", timeout=10000)      # the keyboard lands in the pop-up
        step("the button opens the pop-up", open_pop)
        def all_files():
            pg.click(".xbl-pop [data-f=all]")
            pg.wait_for_function(f"(()=>{{const p={XP};return Object.keys(p.hid||{{}}).filter(k=>p.hid[k]).length===0}})()", timeout=30000)
            pg.wait_for_selector(".xbl-skip li", timeout=30000)
            t = pg.inner_text(".xbl-skip")
            assert "Std-mrm" in t and "MRM" in t, t
            assert pg.locator(".xbl-skip li").count() == 1, t
        step("every compatible file shows the window, the MRM file is named with its reason", all_files)
        pg.keyboard.press("Escape")
        pg.wait_for_function("!document.querySelector('.xbl-pop')", timeout=10000)
        pg.evaluate(f"(()=>{{const p={XP};setActive(p);p.imode=null;const s=p._a.sr.find(q=>q.k===E.files[0].k);let k=0;s.y.forEach((v,i)=>{{if(v>s.y[k])k=i}});intTargets(p,s.x[k],null).forEach(t=>autoInt(p,t,s.x[k]))}})()")
        pg.wait_for_function(f"{XP}.ints.length >= 1", timeout=60000)
        pg.locator(BTN).first.click(); pg.wait_for_selector(".xbl-pop", timeout=30000)
        blanks = pg.evaluate("E.files.filter(f=>f.role==='blank').map(f=>f.k)")
        def ratio(bk):
            pg.select_option(".xbl-pop [data-f=blk]", str(bk))
            pg.wait_for_selector(".xbl-pop .xbl-ratio", timeout=30000)
            return pg.inner_text(".xbl-pop .xbl-ratio")
        def with_a():
            t = ratio(blanks[0]); assert t.startswith("\u00d7"), t
            vis = pg.evaluate(f"{XP}._a.sr.filter(s=>E.files[s.k].role==='blank').map(s=>s.k)")
            assert vis == [blanks[0]], vis
            assert pg.locator(".xbl-pop .cl-x").count() == 1      # the X for touch survives a repaint
        step("a blank is overlaid and the ratio is shown", with_a)
        def same_as_areas():
            got = pg.evaluate(f"""(async()=>{{const p={XP},it=p.ints[0],sr=await seriesOf(p);const s=sr.find(q=>q.k===it.k&&q.key===it.key),b=sr.find(q=>q.k==={blanks[0]}&&q.tid===s.tid);
              const A=async q=>JSON.parse(await QUALITA.peakArea(q.x,q.y,Math.min(it.a,it.b),Math.max(it.a,it.b),it.bm==='zero'?1:it.bm==='line'?2:3,it.bm==='line'?it.bl:[])).area;return [await A(s),await A(b)]}})()""")
            assert abs(float(pg.inner_text(".xbl-pop .xbl-ratio").lstrip("\u00d7").replace("E", "e")) - got[0] / got[1]) / (got[0] / got[1]) < 0.01, got
        step("the ratio agrees with the two areas over the same bounds", same_as_areas)
        def other_blank():
            before = pg.inner_text(".xbl-pop .xbl-ratio"); t = ratio(blanks[1]); assert t.startswith("\u00d7") and t != before, (before, t)
            vis = pg.evaluate(f"{XP}._a.sr.filter(s=>E.files[s.k].role==='blank').map(s=>s.k)")
            assert vis == [blanks[1]], vis
        step("switching the blank changes the overlay and the ratio", other_blank)
        def none():
            pg.select_option(".xbl-pop [data-f=blk]", "")
            pg.wait_for_selector(".xbl-pop .xbl-why", timeout=30000)
            assert pg.locator(".xbl-pop .xbl-ratio").count() == 0
            assert "no blank" in pg.inner_text(".xbl-pop .xbl-why"), pg.inner_text(".xbl-pop .xbl-why")
        step("no blank: no ratio and the reason", none)
        for w, h, tag in [(1280, 900, "1280"), (1440, 900, "1440"), (1024, 768, "tablet-land"), (768, 1024, "tablet-port")]:
            def look(w=w, h=h, tag=tag):
                pg.set_viewport_size({"width": w, "height": h}); pg.select_option(".xbl-pop [data-f=blk]", str(blanks[0]))
                pg.wait_for_selector(".xbl-pop .xbl-ratio", timeout=30000)
                box = pg.evaluate("(()=>{const e=document.querySelector('.xbl-pop'),b=e.getBoundingClientRect();return [b.left>=0,b.right<=innerWidth+1,b.bottom<=innerHeight+1,document.documentElement.scrollWidth<=innerWidth+1]})()")
                assert all(box), box
                if SHOT: pg.screenshot(path=os.path.join(SHOT, f"xic-bianco-{tag}.png"))
            step(f"the pop-up fits at {tag}", look)
        def esc():
            pg.keyboard.press("Escape")
            pg.wait_for_function("!document.querySelector('.xbl-pop')", timeout=10000)
            a = pg.evaluate("document.activeElement && document.activeElement.dataset.a")
            assert a == "xblk", pg.evaluate("document.activeElement.outerHTML.slice(0,80)")
        step("Esc closes it and the button has the focus", esc)
        bad = [e for e in errs if e[0] in ("pageerror", "console.error")]
        step("no page errors", lambda: (_ for _ in ()).throw(AssertionError(bad[:3])) if bad else None)
finally:
    r.close()
for s in steps: print("  ", s)
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
