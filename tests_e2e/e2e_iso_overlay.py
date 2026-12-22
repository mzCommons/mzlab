"""The theoretical isotope pattern over the measured spectrum (iso-overlay.js): the same picture rules at unit resolution (centroid and profile scans) and at high
resolution. The zoom is the window of the engine's answer (iso-fit/1), each label holds the numbers of that answer, the pattern stays through a zoom and goes with
Esc, with undo and with the menu entry; the mirror view puts it under the axis. Synthetic files only."""
# covers: mzlab/web/iso-overlay.js, mzlab/web/spettro.js, mzlab/web/picchi.js, mzlab/web/hr.js, mzlab/web/banco.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_iso_overlay.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = synth("isoover")
ds.full_scan_profile(D / "P_FullMass-t15.mzML", 15, np.random.default_rng(5))
LR = "C20H13NO6"                       # invented: its [M+H]+ falls on the 364 cluster of the synthetic Full Scan (which sits about 0.3 Da high)
SPEC = "E.panels.find(p=>p.type==='spec'&&p._a)"
FIT = SPEC + "._isoFit.val[0].fit"
r = Run(port=8974, wd="/tmp/wd_isoover")
try:
    with sync_playwright() as p:
        pg = None
        def open_file(name, n):                               # a fresh browser per file: the page would reopen the files of the visit before
            global pg
            if pg: r.b.close()
            pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 1000}); pg.set_input_files("#pick", [str(D / name)])
            wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length>=1"); pg.click("text=Load data"); wait_for_js(pg, f"E.files.length>={n}"); ready(pg)
            pg.evaluate(f"(()=>{{const p={SPEC};p.si=null;p.r0=14.25;p.r1=14.35;return draw(p)}})()"); ready(pg)      # the average of the window, also when the page opened on one exact scan
        def put(formula, more=""):
            pg.evaluate(f"(async()=>{{await loadScript('iso-overlay.js');await ISOOVER.set({SPEC},{{formula:'{formula}',ad:'[M+H]+'{more}}})}})()"); ready(pg)
        def picture(hr):
            f = pg.evaluate(FIT); z = pg.evaluate(SPEC + ".zoom")
            assert z == [f["window"]["mz0"], f["window"]["mz1"]], (z, f["window"])                    # the zoom is the engine's window
            assert pg.evaluate(SPEC + ".zoomY") is None
            lb = {l["off"]: l["t"] for l in pg.evaluate(SPEC + "._a.isoLbls")}
            pc = lambda v: (f"{v:.1f}" if v < 10 else str(int(v + 0.5))) + "%"
            sg = lambda v, n: ("+" if v >= 0 else "−") + f"{abs(v):.{n}f}"
            seen = 0
            for s in f["sticks"]:
                if s["rel_theo"] < 1: continue
                t = lb[s["off"]]; assert t.startswith(("M+%d " % s["off"]) if s["off"] else "M "), t
                assert pc(s["rel_theo"]) in t, (t, s)
                if s["found"]:
                    seen += 1; assert pc(s["rel_obs"]) in t and "Δ" + sg(s["d_rel"], 1) in t, (t, s)
                    assert (sg(s["d_mz_ppm"], 1) + " ppm" in t) == hr, (t, s)
                else: assert "not found" in t, t
            assert seen >= 2, f
            boxes = pg.evaluate(SPEC + "._a.isoLbls.concat(" + SPEC + "._a.lbls)")                    # no label over another (the m/z labels of the peaks included)
            for i, a in enumerate(boxes):
                for b in boxes[i + 1:]: assert not (a["x"] < b["x"] + b["w"] and b["x"] < a["x"] + a["w"] and a["y"] < b["y"] + b["h"] and b["y"] < a["y"] + a["h"]), (a, b)
            leg = pg.evaluate(SPEC + ".leg2.innerText"); assert "theoretical" in leg and "score" in leg and ("ppm" if hr else "Da") in leg, leg
            return f
        def lr_centroid():
            open_file("B_FullMass-t0.mzML", 1); put(LR); f = picture(False)
            assert f["kind"]["value"] == "centroid" and abs(f["sticks"][0]["d_mz_da"]) > 0.1, f["sticks"][0]       # the mass shift is shown, the pattern is not moved onto the peak
            x = pg.evaluate(f"(()=>{{const a={SPEC}._a;return a.X({f['sticks'][0]['mz_theo']})}})()"); assert x > 0
        step("unit resolution, centroids: window, labels and legend from the engine's answer", lr_centroid)
        def stays():
            pg.evaluate(f"(()=>{{const p={SPEC};p.zoom=[365.5,367];return draw(p)}})()"); ready(pg)
            assert pg.evaluate(f"!!{SPEC}.iso && {SPEC}._a.isoLbls.some(l=>l.off===2)"), "a zoom on M+2 keeps the overlay"
            pg.evaluate(f"(()=>{{const p={SPEC};p.zoom=null;return draw(p)}})()"); ready(pg); assert pg.evaluate(f"!!{SPEC}.iso")
        step("the pattern stays through a zoom and at the whole spectrum", stays)
        def mirror():
            def rows():
                pg.evaluate(f"(()=>{{const p={SPEC},a=p._a;window.__c={{view:'spec',p,a,m:a.data[0].d.mz[0],has:true,pol:1,lab:'',e:{{clientX:50,clientY:50,preventDefault(){{}}}},px:50,py:50}};menu({{preventDefault(){{}},clientX:50,clientY:50}},AZIONI.forContext(__c))}})()")
                out = pg.evaluate("[...document.querySelectorAll('#ctx [data-azione]')].map(d=>[d.dataset.azione,d.textContent.trim()])"); pg.evaluate("document.querySelector('#ctx').hidden=true"); return dict(out)
            assert rows().get("spec.isoView") == "Mirror isotope pattern", rows()
            pg.evaluate("AZIONI.run('spec.isoView', __c)"); ready(pg)
            assert pg.evaluate(SPEC + ".iso.view") == "mirror" and pg.evaluate(SPEC + "._a.ymin") < 0
            labels = pg.evaluate(SPEC + "._a.isoLbls")
            expected = {s["off"] for s in pg.evaluate(FIT)["sticks"] if s["rel_theo"] >= 1}
            assert {l["off"] for l in labels} == expected, labels
            y0 = pg.evaluate(f"{SPEC}._a.Y(0)")
            assert all(l["y"] >= y0 for l in labels), "labels under the axis"
            pg.evaluate("HISTORY.undo()"); ready(pg); assert pg.evaluate(SPEC + ".iso.view") != "mirror" and pg.evaluate(SPEC + "._a.ymin") == 0
        step("mirror view from the menu: pattern under the axis, one undo step back", mirror)
        def esc_undo():
            pg.evaluate(f"setActive({SPEC})"); pg.keyboard.press("Escape"); ready(pg)
            assert pg.evaluate(SPEC + ".iso") is None, "Esc removes the pattern"
            pg.evaluate("HISTORY.undo()"); ready(pg); assert pg.evaluate(f"!!{SPEC}.iso"), "undo brings it back"
            pg.evaluate("HISTORY.undo()"); ready(pg); assert pg.evaluate(SPEC + ".iso") is None and pg.evaluate(SPEC + ".zoom") is None, "undo of the pattern also gives the zoom back"
        step("Esc removes the pattern, undo restores it and then takes it back with its zoom", esc_undo)
        def lr_profile():
            open_file("P_FullMass-t15.mzML", 1); put(LR); f = picture(False)
            assert f["kind"]["value"] == "centroid" and f["kind"]["source"] == "given", f["kind"]       # the centroids of the scan (the ones the m/z labels show) are compared
            v = pg.evaluate(SPEC + "._isoFit.val[0]"); w = v["fwhm"]
            assert v["prof"]["kind"]["value"] == "profile" and w > 0, v["prof"]["kind"]                     # the profile line, sent too, gives the width of the line drawn
            leg = pg.evaluate(SPEC + ".leg2.innerText"); assert "(width %s Da)" % format(round(w, 2), "g") in leg, leg
            # the apexes the engine finds on the profile against the m/z labels of the panel: why the comparison stays on the centroids
            d = pg.evaluate(f"(()=>{{const d={SPEC}._a.data[0].d;return Array.from(d.mz)}})()")
            gap = max(min(abs(s["mz_obs"] - m) for m in d) for s in v["prof"]["sticks"] if s["found"])
            print("INFO profile apexes vs centroid labels, largest gap Da:", round(gap, 4), "width Da:", w); assert gap < 0.5, gap
        step("unit resolution, profile scans: the centroids are compared, the line drawn at the width of the profile", lr_profile)
        def hr():
            open_file(ds.HR_NAMES["exploris"], 2); put(ds.HR_PARENT); f = picture(True)
            assert [q["value"] for q in f["params"] if q["name"] == "mode"] == ["hr"] and f["window"]["mz1"] - f["window"]["mz0"] < 4, f["window"]
            assert abs(f["sticks"][0]["d_mz_ppm"]) < 5, f["sticks"][0]
        step("high resolution: ppm in the labels, narrow window", hr)
        def old_session():
            pg.evaluate(f"(()=>{{const p={SPEC};p.iso={{formula:'{ds.HR_PARENT}',ad:'[M+H]+'}};p.zoom=null;return draw(p)}})()"); ready(pg)
            assert pg.evaluate(f"{SPEC}._a.isoLbls.length") >= 0 and "theoretical" in pg.evaluate(SPEC + ".leg2.innerText")
        step("a pattern saved before (formula and adduct only) is drawn", old_session)
        def a11y():
            ax = axe_path()
            if not ax: return
            pg.add_script_tag(path=ax); res = pg.evaluate("axe.run(document.querySelector('.pnl.spec'),{resultTypes:['violations']})")
            bad = [v["id"] for v in res["violations"] if v["impact"] in ("serious", "critical")]; assert not bad, bad
        step("axe: no serious violation in the spectrum panel with the pattern", a11y)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
