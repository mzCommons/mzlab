"""PAGES-REVIEW-23: a click beside the tall peak of a high-resolution spectrum reaches it, not a centroid too low to be seen; its XIC opens in view and the XIC window starts with
its ion selected; New session stops a loading under way, after it the next file shows itself and an example given again while its removal can be undone comes back; the Drawing menus end inside the canvas."""
# covers: mzlab/web/picchi.js, mzlab/web/pannelli.js, mzlab/web/open-now.js, mzlab/web/shell.js, mzlab/web/reset.js, mzlab/web/disegno-tavolozza.js, mzlab/web/disegno-riquadri.js, mzlab/web/disegno-cerca.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
S1 = "E.panels.find(p=>p.type==='spec'&&p.duo!=null)"
# every pixel of the survey scan near a peak that is seen: `unseen` = the nearest centroid there is lower than one pixel, `wrong` = the answer is one of those
SNAP = """()=>{const a=%s._a,d=a.data[0].d,px=[...d.mz].map(m=>a.X(m)),seen=[...d.y].map(v=>Math.abs(a.Y(v)-a.Y(0))>=1);let unseen=0,wrong=0,top=0;
  d.y.forEach((v,i)=>{if(v>d.y[top])top=i});
  for(let x=Math.ceil(a.X(a.x0));x<a.X(a.x1);x++){let near=-1,vis=Infinity;px.forEach((q,i)=>{const e=Math.abs(q-x);if(near<0||e<Math.abs(px[near]-x))near=i;if(seen[i])vis=Math.min(vis,e)});
    if(vis>12)continue;if(!seen[near])unseen++;const b=a.snap(x);if(!b||!seen[b.j])wrong++}
  return {unseen,wrong,top:d.mz[top]}}""" % S1
SHOWN = "E.files.some(f=>!f.gone&&f.vis)&&E.panels.length>0"
def demo(pg, kind):
    if not pg.is_visible("#demochoice"): pg.click("#demobtn")
    pg.click(f"#demochoice [data-demo={kind}]")
def files_only(pg):
    pg.click("#newrun"); pg.click("#resetdlg .rs-big >> nth=0"); wait_for_js(pg, "!E.files.some(f=>!f.gone)")
D = synth("pagesreview")
r = Run(port=8967, wd="/tmp/wd_pages_review")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2)
        wait_for_js(pg, f"(()=>{{const p={S1};return p&&p._a&&p._a.snap&&DDA.ready(p.k)}})()", 60000); ready(pg)
        def peak():
            t = pg.evaluate(SNAP)
            assert t["unseen"] > 0, ("the case: centroids too low to be seen, beside a peak", t)
            assert t["wrong"] == 0, ("a visible peak answers", t)
        step("beside the tall peak: a peak that is seen answers, never an unseen centroid", peak)
        def xic():
            m = pg.evaluate(SNAP)["top"]; pg.evaluate(f"xicDirect({m},{S1})"); ready(pg)
            q = "E.panels.filter(p=>p.type==='xic').pop()"
            wait_for_js(pg, f"(()=>{{const b={q}.el.getBoundingClientRect();return b.top>=0&&b.bottom<=innerHeight+1}})()", 5000)
            assert pg.evaluate(f"{q}.el.querySelector('.xlab')") is None
            pg.evaluate("openXic()"); s = pg.evaluate("(()=>{const i=document.querySelector('#xic-mz');return [i===document.activeElement,i.value.length,i.selectionEnd-i.selectionStart]})()")
            assert s[0] and s[1] > 0 and s[1] == s[2], s
            pg.click("#xic-no")
        step("the XIC of a peak opens in view; the XIC window starts with its ion selected", xic)
        r.b.close(); pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900}); ready(pg)      # a first visit: nothing kept from the files above
        def early():
            # «New session, Files» the moment the first file of the set is open, with the others still on their way
            pg.evaluate("""()=>{const t=setInterval(()=>{if(UPBUSY&&E.files.length){clearInterval(t);document.querySelector('#newrun').click();document.querySelector('#resetdlg [data-reset=files]').click();window.__early=true}},5)}""")
            demo(pg, "full"); wait_for_js(pg, "window.__early===true&&!UPBUSY", 60000)
            wait_for_js(pg, "!ST.files.length&&!E.files.length", 20000)
        step("New session while a set is loading: none of its files stays", early)
        def next_file():
            demo(pg, "mrm"); wait_for_js(pg, "E.files.some(f=>!f.gone&&/MRM/.test(f.file))", 60000); ready(pg); wait_for_js(pg, SHOWN, 10000)
        step("New session, Files: the next file shows itself", next_file)
        def again():
            wait_for_js(pg, "E.files.filter(f=>!f.gone).length===9", 60000); ready(pg)
            files_only(pg); demo(pg, "mrm"); wait_for_js(pg, "E.files.filter(f=>!f.gone).length===9&&" + SHOWN, 10000)
        step("an example set given again while its removal can be undone comes back", again)
        def drawing():
            pg.click("#nav [data-v=draw]"); wait_for_js(pg, "!!window.TPDraw && TPDraw.ready()", 60000)
            pg.click("#draw-editor"); frames(pg, 3)
            low = pg.evaluate("document.querySelector('#draw-editor-body').getBoundingClientRect().bottom-innerHeight"); assert low <= 1, ("Editor menu", low)
            pg.click("#draw-editor"); fr = pg.query_selector("#kframe").content_frame()
            keys = fr.evaluate("[...document.querySelectorAll('[data-palette]')].map(b=>b.dataset.palette)"); assert len(keys) == 4, keys
            for k in keys:
                fr.locator(f"[data-palette='{k}']").focus(); pg.keyboard.press("Alt+ArrowDown")
                b = fr.evaluate("k=>{const b=document.querySelector(`[data-palette='${k}']`),m=document.getElementById(b.getAttribute('aria-controls')).getBoundingClientRect();return [m.height,m.top,innerHeight-m.bottom,m.left-b.getBoundingClientRect().right]}", k)
                assert b[0] > 50 and b[1] >= 0 and b[2] >= -1 and 0 <= b[3] < 12, (k, b)
                pg.keyboard.press("Escape")
        step("Drawing: the Editor menu and the four tool menus end inside the window", drawing)
        def note():
            pg.fill("#ex-smi", "zzqqxx"); pg.press("#ex-smi", "Enter"); wait_for_js(pg, "!document.querySelector('#smi-warn').hidden")
            pg.press("#ex-smi", "End"); pg.keyboard.type("a"); assert pg.is_hidden("#smi-warn")
        step("Drawing: the message on a name goes when the name changes", note)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
