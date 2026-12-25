"""Block 1.3 (prompt 3): profile files (line, one peak per nominal mass, line/sticks switch), centroid merge setting, mixed-format note.
Synthetic profile files from tools/dati_sintetici.py (the real profile files are used by tests/test_peaks.py)."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici as ds
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_profilo.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = Path("/tmp/prof_e2e"); D.mkdir(exist_ok=True)
ds.full_scan_profile(D / "P_FullMass-t15.mzML", 15, np.random.default_rng(3))
ds.full_scan(D / "C_FullMass-t15.mzML", 15, np.random.default_rng(4))
SPEC = "E.panels.find(p=>p.type==='spec'&&p.tab==='full')"
r = Run(port=8884, wd="/tmp/wd84")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.wait_for_function("window.qqReady")

        def profile_note():
            # A tiny mixed-mode file can have profile MS1 and centroid MS2 scans.
            pg.evaluate("""() => {
                ST.files = [{name: "test.mzML", kind: "full", size: 1024, use: true, type: "sample",
                             hr: true, hr_profile: true, spectrum_mode: "mixed", polarity: "pos", time: 0}];
                renderFiles(); syncWork(true);
            }""")
            try:
                pg.wait_for_selector("#hrnote summary")
                assert pg.inner_text("#flist .samphead b") == "1 sample"
                assert pg.is_visible("#modenote") and not pg.is_visible("#hrnote code")
                pg.locator("#hrnote summary").press("Enter")
                assert pg.is_visible("#hrnote code")
                pg.evaluate("() => { ST.files[0].use = false; modeNote(); }")
                assert not pg.is_visible("#hrnote") and not pg.is_visible("#modenote")
                pg.evaluate("() => { ST.files[0].use = true; modeNote(); }")
                assert pg.is_visible("#hrnote") and not pg.is_visible("#hrnote code")
                pg.evaluate("""() => {
                    Object.assign(ST.files[0], {hr_profile: false, size: 500000000, spectrum_mode: 'centroid'});
                    modeNote();
                }""")
                assert not pg.is_visible("#hrnote") and not pg.is_visible("#modenote")
            finally:
                pg.evaluate("() => { ST.files = []; renderFiles(); syncWork(true); }")
        step("only selected HR profiles show optional conversion, independent of size", profile_note)
        pg.set_input_files("#pick", [str(D / "P_FullMass-t15.mzML")]); pg.wait_for_timeout(1000)
        assert pg.evaluate("document.querySelector('#modenote').hidden"), "one format only: no note"
        pg.set_input_files("#pick", [str(D / "P_FullMass-t15.mzML"), str(D / "C_FullMass-t15.mzML")]); pg.wait_for_timeout(1200)
        def note():
            assert not pg.evaluate("document.querySelector('#modenote').hidden"), "profile + centroid: the note appears"
            assert "not directly comparable" in pg.inner_text("#modenote")
        step("mixed formats: the note on the loading screen", note)
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("E.files.forEach(f=>f.vis=true); syncBrowse(); redrawAll()"); ready(pg)      # a low-resolution list opens only its first file
        pk = pg.evaluate("E.files.findIndex(f=>f.file.startsWith('P_'))"); ck = pg.evaluate("E.files.findIndex(f=>f.file.startsWith('C_'))")
        def show(k, a=14.6, b=14.8):
            pg.evaluate(f"(()=>{{const p={SPEC};p.all=false;p.k={k};p.r0={a};p.r1={b};p.zoom=null;p.si=null;draw(p)}})()"); pg.wait_for_timeout(1500)
        pg.evaluate(f"{SPEC}.el.scrollIntoView({{block:'center'}})")
        def line():
            show(pk)
            d = pg.evaluate(f"(()=>{{const d={SPEC}._a.data[0].d;return {{mode:d.mode,n:d.pmz.length,np:d.mz.length}}}})()")
            assert d["mode"] == "profile" and d["n"] > 500 and d["np"] < 200, d
            near = pg.evaluate(f"{SPEC}._a.data[0].d.mz.filter(m=>m>=304.8&&m<305.8)"); assert len(near) == 1, near
            lbl = pg.evaluate(f"{SPEC}._a.lbls.filter(l=>l.m>=304.8&&l.m<305.8).length"); assert lbl <= 1
            pg.screenshot(path=SH + "profilo_linea.png", clip=pg.evaluate(f"(()=>{{const q={SPEC}.cv.getBoundingClientRect();return {{x:q.left,y:q.top,width:q.width,height:q.height}}}})()"))
        step("profile file: continuous line, ONE peak for the flat ion", line)
        def switch():
            ink = lambda: pg.evaluate(f"{SPEC}.cv.toDataURL().length")
            a = ink()
            bar(pg, ".pnl.spec", "par"); pg.wait_for_timeout(300)
            pg.select_option(".sp-pop select[data-s=sty]", "stick"); pg.wait_for_timeout(1200)
            assert pg.evaluate(f"{SPEC}.sty") == "stick"
            b = ink(); print("ink line/sticks", a, b); assert a != b
            pg.select_option(".sp-pop select[data-s=sty]", "auto"); pg.wait_for_timeout(800)
            pg.keyboard.press("Escape")
        step("switch line / sticks in the parameters", switch)
        def labels_peaks():
            show(pk, 14.2, 14.4)
            m = pg.evaluate(f"{SPEC}._a.lbls.map(l=>l.m).filter(m=>m>360&&m<368)")
            assert sorted({round(x) for x in m}) == sorted({round(x) for x in m}) and len(m) == len(set(round(x) for x in m)), m
        step("labels: one per nominal mass", labels_peaks)
        def centroid():
            pg.evaluate("document.querySelector('#np-set').click()"); pg.wait_for_timeout(300)
            assert pg.locator("#uip-merge").count() == 0, "no merge switch any more: the engine decides"
            pg.keyboard.press("Escape")
            show(ck, 14.2, 14.4)
            on = pg.evaluate(f"{SPEC}._a.data[0].d.mz.length")
            u = f"api/spectrum?k={ck}&rt0=14.2&rt1=14.4&level=1"
            off = pg.evaluate("async u => (await (await fetch(u + '&merge=0')).json()).mz.length", u)
            print("centroids merged (auto) / opted out (merge=0)", on, off); assert on <= off
            nom = pg.evaluate(f"{SPEC}._a.data[0].d.mz.map(m=>Math.floor(m+0.2))"); assert len(nom) == len(set(nom)), "merged: one per nominal mass"
            assert "merge by nominal mass" not in pg.evaluate(f"{SPEC}.leg.textContent"), "the caption carries no merge label"
            assert pg.evaluate("async u => (await (await fetch(u)).json()).auto_merge", u) is True, "the route states it too"
        step("centroid file: merged by the engine (auto), stated, merge=0 opts out", centroid)
        pg.screenshot(path=SH + "profilo.png")
        def empty_after_removal():
            pg.click("#addf")
            pg.wait_for_selector("#wtable")
            pg.evaluate("removeAllFiles()")
            wait_for_js(pg, "E.files.every(f => f.gone) && document.querySelector('#wtable').hidden", 5000)
            assert pg.is_visible("#drop") and not pg.is_visible("#backwork")
            mod = "Meta" if pg.evaluate("/Mac/.test(navigator.platform)") else "Control"
            pg.keyboard.press(f"{mod}+z")
            wait_for_js(pg, "E.files.some(f => !f.gone) && !document.querySelector('#wtable').hidden", 5000)
            assert pg.is_visible("#modenote")
        step("remove all restores the landing during undo and undo restores the mixed table", empty_after_removal)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
