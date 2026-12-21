"""Spectrum cards: an MSn spectrum (level >= 2) opens with the y axis in % of the base peak, MS1 stays absolute, and a card the user switched
to the other scale keeps it across redraws, zoom and a change of level."""
# covers: mzlab/web/spettro.js, mzlab/web/pannelli.js, mzlab/web/picchi.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_msn_relative.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
S1 = "E.panels.find(p=>p.type==='spec'&&p.tab==='full')"
S2 = "E.panels.find(p=>p.type==='spec'&&p.tab==='ms2')"
def rel_btn(pg, S):
    """JS expression of the % button of the spectrum card S: it lives in the shared bar, which shows the selected card."""
    pg.evaluate(f"setActive({S})"); wait_for_js(pg, f"!!AZIONI.btn({S}, 'rel')")
    return f"AZIONI.btn({S}, 'rel')"
r = Run(port=8880, wd="/tmp/wd80")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [mz("B_FullMass-t0"), mz("B_FullMass-t15"), mz("B_MS2-t15")])
        pg.click("text=Load data"); ready(pg); pg.evaluate("setTab('full')"); ready(pg)
        def ms1_abs():
            assert pg.evaluate(f"{S1}.level") == 1 and pg.evaluate(f"{S1}.rel") is None
            assert pg.evaluate(f"!{rel_btn(pg, S1)}.classList.contains('on')"), "MS1: % button off"
            assert pg.evaluate(f"{S1}._a.yticks.some(v=>v>100)"), "MS1 axis is absolute"
        step("MS1 opens in absolute intensity", ms1_abs)
        open_kind(pg, "ms2")
        wait_for_js(pg, f"(()=>{{const p={S2};return !!p&&!!p._a&&p._a.data[0].d.mz.length>0}})()")
        def ms2_rel():
            assert pg.evaluate(f"{S2}.level") == 2 and pg.evaluate(f"{S2}.rel") is None, "no explicit choice stored"
            assert pg.evaluate(f"{rel_btn(pg, S2)}.classList.contains('on')"), "MS2: % button on"
            t = pg.evaluate(f"{S2}._a.yticks"); assert t and max(t) == 100, t
        step("MS2 opens in % of the base peak (0-100)", ms2_rel)
        def top_room():
            a = pg.evaluate(f"(()=>{{const a={S2}._a;return {{ymax:a.ymax,ymin:a.ymin,base:Math.max(...a.data[0].d.y),yf:a.yfull,t:a.yticks}}}})()")
            assert a["ymin"] == 0 and a["base"] == 100 and a["ymax"] > 105 and a["yf"][1] == a["ymax"] and max(a["t"]) == 100, a      # the same headroom as the cps axis; the numbers stop at 100
            pg.evaluate(f"(()=>{{const p={S2};p.zoom=[p._a.x0+5,p._a.x1-5];draw(p)}})()"); frames(pg, 3)
            assert pg.evaluate(f"{S2}._a.ymax") > 100 and max(pg.evaluate(f"{S2}._a.yticks")) == 100, "zoom keeps the headroom and the 0-100 numbers"
            pg.evaluate(f"(()=>{{const p={S2};p.zoom=null;draw(p)}})()"); frames(pg, 3)
            assert pg.evaluate(f"{S2}._a.ymax") == a["ymax"], "reset returns to the same axis"
        step("in %: the axis has the same headroom as in cps and its numbers stop at 100 (also after zoom and reset)", top_room)
        SNAP = """(() => { const p = PANEL, a = p._a, cv = p.cv, s = cv.width / a.W, d0 = a.data[0].d;
          const x0 = Math.ceil((M.l + 2) * s), y0 = Math.floor(M.t * s), w = Math.floor((a.W - M.l - M.r - 2) * s), h = Math.floor((a.H - M.t - M.b) * s), oc = document.createElement('canvas'); oc.width = w; oc.height = h; const og = oc.getContext('2d', { willReadFrequently: true }); og.drawImage(cv, x0, y0, w, h, 0, 0, w, h); const px = og.getImageData(0, 0, w, h).data;      // a copy of the plot area: reading the panel's own canvas warns in the console
          let hs = 2166136261; for (let i = 0; i < px.length; i++) hs = Math.imul(hs ^ px[i], 16777619) >>> 0;
          const bars = []; for (let j = 0; j < d0.mz.length; j++) if (d0.mz[j] >= a.x0 && d0.mz[j] <= a.x1) bars.push(a.Y(0) - a.Y(d0.y[j]));
          return { hs, bars, ymax: a.ymax, n: bars.length }; })()""".replace("PANEL", S2)
        def same_pixels(label):
            """The unit of the y axis changes only its numbers: every peak keeps its height in pixels and the plot area is the same picture."""
            before = pg.evaluate(SNAP); pg.evaluate(f"{rel_btn(pg, S2)}.click()"); frames(pg, 3); after = pg.evaluate(SNAP)
            assert before["n"] > 3 and before["n"] == after["n"], (label, before["n"], after["n"])
            worst = max(abs(u - v) for u, v in zip(before["bars"], after["bars"]))
            assert worst <= 0.5, (label, "peak height differs by", worst, "px")
            assert before["hs"] == after["hs"], (label, "the plot area is not the same picture")
        def parity():
            assert pg.evaluate(f"specRel({S2})") is True
            same_pixels("full range, % -> cps"); same_pixels("full range, cps -> %")
            pg.evaluate(f"(()=>{{const p={S2};p.zoom=[p._a.x0+5,p._a.x1-5];draw(p)}})()"); frames(pg, 3)
            same_pixels("x zoom, % -> cps"); same_pixels("x zoom, cps -> %")
        step("% and cps draw the same peaks at the same pixel heights (full range and x zoom, both directions)", parity)
        def parity_zoom_y():
            pg.evaluate(f"(()=>{{const p={S2};p.zoom=null;p.zoomY=[0,60];draw(p)}})()"); frames(pg, 3)
            same_pixels("y zoom 0-60 %, % -> cps"); assert abs(pg.evaluate(f"{S2}.zoomY[1]") - 60) > 1e-6, "the y zoom was converted to cps"
            same_pixels("y zoom, cps -> %"); assert abs(pg.evaluate(f"{S2}.zoomY[1]") - 60) < 1e-6, "the y zoom came back to 60 %"
            pg.evaluate(f"(()=>{{const p={S2};p.zoomY=null;p.ymaxFix=70;draw(p)}})()"); frames(pg, 3)
            same_pixels("typed top 70 %, % -> cps"); same_pixels("typed top, cps -> %")
            pg.evaluate(f"(()=>{{const p={S2};p.ymaxFix=null;draw(p)}})()"); frames(pg, 3)
        step("a y zoom and a typed top follow the unit switch: the peaks stay where they were", parity_zoom_y)
        def stays_abs():
            pg.evaluate(f"{rel_btn(pg, S2)}.click()"); frames(pg, 3)
            assert pg.evaluate(f"{S2}.rel") is False and pg.evaluate(f"!{rel_btn(pg, S2)}.classList.contains('on')")
            assert pg.evaluate(f"{S2}._a.yticks.some(v=>v>100)"), "axis absolute after the toggle"
            pg.evaluate(f"(()=>{{const p={S2};p.zoom=[p._a.x0+5,p._a.x1-5];draw(p)}})()"); frames(pg, 3)
            assert pg.evaluate(f"{S2}.rel") is False and pg.evaluate(f"{S2}._a.yticks.some(v=>v>100)"), "zoom keeps absolute"
            pg.evaluate(f"(()=>{{const p={S2};p.zoom=null;draw(p)}})()"); frames(pg, 3)
            assert pg.evaluate(f"{S2}.rel") is False, "a redraw keeps the user's choice"
        step("MS2 switched to absolute stays absolute through zoom and redraw", stays_abs)
        def back():
            pg.evaluate(f"{rel_btn(pg, S2)}.click()"); frames(pg, 3)
            assert pg.evaluate(f"{S2}.rel") is True and max(pg.evaluate(f"{S2}._a.yticks")) == 100
        step("toggling again returns to %", back)
        errs = [e for e in r.errs if "iframe" not in str(e)]
        print("--- BROWSER ERRORS", len(errs)); [print(e) for e in errs[:5]]
finally: r.close()
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK  " if s == "ok" else "FAIL"), n, "" if s == "ok" else s)
sys.exit(1 if bad else 0)
