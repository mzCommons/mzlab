"""Rounded accents on panels, the shared toolbar and the current file leave
header geometry and pointer interaction intact in both themes."""
import os, sys, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
sys.path.insert(0, str(ROOT / "tools"))
import numpy as np
import dati_sintetici as ds
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:400]))
ARC = """e=>{
 const a=getComputedStyle(e,'::after');
 const face=getComputedStyle(e,'::before');
 const framed=e.id==='pbar' && face.content!=='none';
 return {shown:a.content!=='none'&&a.content!=='normal'&&a.display!=='none',
         w:a.borderLeftWidth,radius:(framed?face:getComputedStyle(e)).borderTopLeftRadius,events:a.pointerEvents,col:a.borderLeftColor,
         extent:a.width,curve:[a.borderTopLeftRadius,a.borderBottomLeftRadius,a.borderTopWidth,a.borderBottomWidth,a.top,a.bottom]}
}"""
# A panel draws its bar with its own border (app-side-panels.css): the 1px left border in the bar colour plus a 1px inset shadow, so the bar follows the rounded corners.
PANELS = ("""()=>E.panels.map(p=>{const e=p.el,cs=getComputedStyle(e),h=e.querySelector('.hd').getBoundingClientRect(),r=e.getBoundingClientRect(),a=getComputedStyle(e,'::after');
 const on=/inset/.test(cs.boxShadow)&&cs.borderLeftColor!==cs.borderTopColor;
 return {shown:on,w:(cs.boxShadow.match(/(-?[0-9.]+)px (-?[0-9.]+)px/)||[]).slice(1,3).join(' '),radius:cs.borderTopLeftRadius,bc:cs.borderLeftColor,col:cs.borderLeftColor,after:a.content,
 act:e.classList.contains('act'),pair:e.hasAttribute('data-pair'),bw:cs.borderLeftWidth,
 x:Math.round((h.left-r.left)*10)/10,out:cs.outlineStyle}})""")

def check_bar(q):
    # 3px bar = 1px left border in the bar colour + 1px inset shadow (2px bar in all, as before), following the 6px outer radius: no ::after, the 1px card border stays on the other sides
    assert q["shown"] and q["w"] == "1 0" and q["radius"] == "6px", q
    assert q["bc"] != "rgba(0, 0, 0, 0)" and q["bw"] == "1px" and q["after"] in ("none", "normal"), q

def check_arc(q, width="2px", inset="0px"):
    assert q["shown"] and q["w"] == width and q["radius"] == "6px", q
    r = "6px" if width == "3px" else "5px"
    assert q["extent"] == ("7px" if width == "3px" else "6px"), q
    assert q["curve"] == [r, r, "0px", "0px", inset, inset], q
    assert q["events"] == "none" and q["col"] != "rgba(0, 0, 0, 0)", q

r = Run(port=8981, wd="/tmp/wd_pannello_barra")
tmp = Path(tempfile.mkdtemp(prefix="pbarra_"))
try:
    f0 = tmp / "B_FullMass-t0.mzML"; ds.full_scan(f0, 0, np.random.default_rng(1))
    f1 = tmp / "B_FullMass-t15.mzML"; ds.full_scan(f1, 15, np.random.default_rng(2))
    with sync_playwright() as p:
        pg = r.page(p)
        wait_for_js(pg, "window.qqReady === true"); ready(pg)
        stage(pg, [f0, f1]); ready(pg)
        pg.click("#opbtn"); ready(pg)
        # The adaptive toolbar can hide the spectrum button.
        if pg.is_visible("#np-add-panel"):
            pg.click("#np-add-panel")
            pg.click("#stmenu [data-cmd=spec]")
        else:
            pg.click("#np-spec")
        ready(pg)
        shots = get_env("BARRA_SHOTS")
        def check(theme):
            def f():
                pg.evaluate(f"document.documentElement.setAttribute('data-theme','{theme}')"); frames(pg, 3)
                ps = pg.evaluate(PANELS); assert len(ps) >= 2, ps
                act = [q for q in ps if q["act"] or q["pair"]]; ina = [q for q in ps if not q["act"] and not q["pair"]]
                assert act, ps
                for q in act: check_bar(q)
                for q in ina: assert not q["shown"] and q["bw"] == "1px", ("inactive panel: no bar, the 1px card border", q)
                assert len({q["x"] for q in ps}) == 1, ("content moved", ps)
                if shots: pg.screenshot(path=f"{shots}/barra-{theme}.png", clip={"x": 0, "y": 0, "width": 1500, "height": 900})
            return f
        step("light: active bar 2px, content does not move", check("light"))
        step("dark: active bar 2px, content does not move", check("dark"))
        def toolbar():
            bar = pg.locator("#pbar")
            size, old = pg.viewport_size, pg.evaluate("scrollY")
            pg.set_viewport_size({"width": 1440, "height": 420})
            frames(pg, 3)
            try:
                for y in (0, 80):
                    pg.evaluate("y=>scrollTo(0,y)", y)
                    wait_for_js(pg, "document.querySelector('header').classList.contains('scrolled') === " + str(y > 0).lower())
                    check_arc(bar.evaluate(ARC), inset="1px" if y else "0px")
                    if y:
                        # An opaque mask taller than the 2px gap clips the next arc.
                        shadow = bar.evaluate("e=>getComputedStyle(e).boxShadow")
                        assert shadow.endswith("0px 2px 0px 0px"), shadow
            finally:
                pg.set_viewport_size(size)
                pg.evaluate("y=>scrollTo(0,y)", old)
                frames(pg, 3)
        step("shared toolbar keeps its rounded corners and accent while scrolling", toolbar)
        def pair():
            # paired panels: the same 2px bar in the one accent colour for every pair (no per-pair colour); the hover highlight adds no outline (one indication only: the bar)
            pg.evaluate("document.querySelectorAll('.pnl').forEach((e,i)=>{e.dataset.pair=String(i+1)})"); pg.evaluate("document.querySelector('.pnl').classList.add('pair-hi')"); frames(pg, 2)
            ps = pg.evaluate(PANELS)
            for q in ps: check_bar(q)
            assert ps[0]["out"] == "none", ps[0]
            cols = {q["col"] for q in ps if not q["act"]}
            assert len(cols) == 1, ("pair bars differ in colour", ps)
            assert len({q["x"] for q in ps}) == 1, ("content moved with the pair bar", ps)
            if shots: pg.screenshot(path=f"{shots}/barra-pair.png", clip={"x": 0, "y": 0, "width": 1500, "height": 900})
        step("pair bars 2px, no outline on the hover highlight", pair)
        def nounderline():
            # file names in the list (they contain "_"): no underline in any state, the active row stays bold
            drawer(pg, "file", pin=True); frames(pg, 2)
            for theme in ("light", "dark"):
                pg.evaluate(f"document.documentElement.setAttribute('data-theme','{theme}')"); frames(pg, 2)
                if shots: pg.screenshot(path=f"{shots}/lista-{theme}.png", clip={"x": 0, "y": 0, "width": 500, "height": 500})
                rows = pg.locator("#flst .fl:not(.pr) .nm"); assert rows.count() >= 2 and "_" in rows.first.inner_text(), "rows with underscores expected"
                dec = lambda: pg.evaluate("[...document.querySelectorAll('#flst .fl .nm')].map(e=>getComputedStyle(e).textDecorationLine)")
                assert set(dec()) == {"none"}, dec()
                cur = pg.evaluate("[...document.querySelectorAll('#flst .fl.cur .nm')].map(e=>getComputedStyle(e).fontWeight)"); assert cur and all(int(w) >= 700 for w in cur), cur
                check_arc(pg.locator("#flst .fl.cur:not(.pr)").first.evaluate(ARC), "3px")
                for i in range(rows.count()):
                    rows.nth(i).hover(); assert set(dec()) == {"none"}, ("hover", i, dec())
                    rows.nth(i).focus(); assert set(dec()) == {"none"}, ("focus", i, dec())
        step("file list names: no underline (active, hover, focus), light and dark", nounderline)
        assert not pg.evaluate("window.MZLAB_LR_MISS && window.MZLAB_LR_MISS.length")
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
import shutil; shutil.rmtree(tmp, ignore_errors=True)
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
