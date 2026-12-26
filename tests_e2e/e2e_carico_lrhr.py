"""Low- and high-resolution files together in the loading table: the world of the first file read opens, the files of the other world stay unticked in the list and a gentle note
(no error) offers «Switch»; the switch closes one world and opens the other; ticking a file of the other world leaves it aside."""
# covers: mzlab/web/open-now.js, mzlab/web/open-now-raro.js, mzlab/web/session-away.js, mzlab/web/pannelli.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import pathlib
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:240]))
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds, numpy as np
D = pathlib.Path(__file__).resolve().parent / "shots" / "lrhr_tmp"; D.mkdir(parents=True, exist_ok=True)
rng = np.random.default_rng
ds.full_scan(D / "B_FullMass-t0.mzML", 0, rng(1)); ds.full_scan(D / "B_FullMass-t5.mzML", 5, rng(2)); ds.full_scan(D / "B_FullMass-t9.mzML", 9, rng(4)); ds.full_scan(D / "B_FullMass-t12.mzML", 12, rng(5)); ds.hr_dda(D / "HR_DDA-Exploris-t0.mzML", rng(3))
r = Run(port=8885, wd="/tmp/wd85")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [D / "B_FullMass-t0.mzML", D / "B_FullMass-t5.mzML", D / "HR_DDA-Exploris-t0.mzML"])
        ticked = lambda: pg.evaluate("[...document.querySelectorAll('#flist input[data-k=use]')].map(x=>x.checked)")
        world = lambda: pg.evaluate("OPENNOW.world()")
        def note():
            wait_for_js(pg, "OPENNOW.busy() === 0 && UPBUSY === 0 && document.querySelector('#hrmix') && !document.querySelector('#hrmix').hidden")
            wait_for_js(pg, "!document.querySelector('#fl-note').hidden && /«(Switch|Passa)/.test(document.querySelector('#fl-note').textContent)")      # the side list says where the other world is
            show_table(pg)
            w = world(); assert w is not None
            assert pg.get_attribute("#hrmix", "role") == "status" and pg.locator("#flist input[data-k=use]").count() == 3, "nothing lost from the list"
            assert ticked().count(True) == (1 if w else 2), ticked()           # the world of the first file read is open, the other is set aside
            assert pg.is_visible("#hrmix-lr" if w else "#hrmix-hr") and pg.is_hidden("#hrmix-hr" if w else "#hrmix-lr"), "one «Switch» button, to the other world"
            assert pg.evaluate("E.files.filter(f => !f.gone).length") >= (1 if w else 2)
            assert not pg.evaluate("window.MZLAB_LR_MISS && window.MZLAB_LR_MISS.length"), pg.evaluate("JSON.stringify(window.MZLAB_LR_MISS)")
        step("mixed files: the first world read opens, the other is set aside with «Switch»", note)
        def switch():
            w = world(); pg.click("#hrmix-lr" if w else "#hrmix-hr")
            wait_for_js(pg, f"OPENNOW.busy() === 0 && OPENNOW.world() === {'false' if w else 'true'}", 60000)
            assert ticked().count(True) == (2 if w else 1), ticked()
            assert not pg.evaluate("window.MZLAB_LR_MISS && window.MZLAB_LR_MISS.length"), pg.evaluate("JSON.stringify(window.MZLAB_LR_MISS)")
        step("«Switch» closes the open world and opens the other one", switch)
        def again():
            """each world keeps its own panels, however often it is left (the chromatogram of one world also opened in the other, one more at each return), even with a slow engine"""
            kinds = lambda: pg.evaluate("E.panels.map(q => [q.type, q.type === 'spec' ? E.files[q.k].file : ''])")
            pg.evaluate("""() => { const f = window.fetch; window.fetch = async (u, o) => { if (String(u).includes('api/new')) await new Promise(k => setTimeout(k, 1200)); return f(u, o); }; }""")      # longer than the delay of the save
            seen = {}
            for _ in range(5):
                w = world(); wait_for_js(pg, "E.panels.length > 1"); now = kinds(); assert seen.setdefault(w, now) == now, f"{seen[w]} -> {now}"
                n = pg.evaluate("HISTORY.stack.v.length"); show_table(pg); pg.click("#hrmix-lr" if w else "#hrmix-hr")
                wait_for_js(pg, f"OPENNOW.busy() === 0 && OPENNOW.world() === {'false' if w else 'true'}", 60000); hold(pg, 400)
                assert pg.evaluate("HISTORY.stack.v.length") == n + 1, "one step to undo"
        step("switching again and again gives each world its panels back, once", again)
        def retick():
            show_table(pg); w = world(); i = ticked().index(False)
            pg.locator("#flist input[data-k=use]").nth(i).click()
            wait_for_js(pg, f"!document.querySelectorAll('#flist input[data-k=use]')[{i}].checked")
            assert world() == w, "a file of the other world does not join the open one"
            assert not pg.evaluate("window.MZLAB_LR_MISS && window.MZLAB_LR_MISS.length"), pg.evaluate("JSON.stringify(window.MZLAB_LR_MISS)")
        step("ticking a file of the other world leaves it aside", retick)
        def more():
            """one drop can come in several batches: the note counts what the sample table has set aside, not the last batch"""
            if not world(): pg.click("#hrmix-hr"); wait_for_js(pg, "OPENNOW.busy() === 0 && OPENNOW.world() === true", 60000)
            pg.evaluate("window.__notes = []; const n0 = directNote; window.directNote = (k, o) => { window.__notes.push([k, o && o.m]); return n0(k, o); }")
            pg.set_input_files("#pick", [str(D / "B_FullMass-t9.mzML")])
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && ST.files.length === 4 && window.__notes.length > 0")
            assert pg.evaluate("window.__notes.at(-1)") == ["files.drop.mixed", 3], pg.evaluate("window.__notes")
        step("the note counts every file set aside", more)
        def load():
            open_first(pg); ready(pg)
            assert pg.locator("#gomsg .fail").count() == 0, pg.inner_text("#gomsg")
            assert not pg.evaluate("window.MZLAB_LR_MISS && window.MZLAB_LR_MISS.length"), pg.evaluate("JSON.stringify(window.MZLAB_LR_MISS)")
        step("the open world gives no error", load)
        LOW = "E.files.filter(f => !f.gone && /^B_FullMass/.test(f.file)).length"
        def reloaded():
            """after a reload the files of the other world are in the table: nothing says that they are missing"""
            pg.evaluate("uiSave(true)"); wait_for_js(pg, "nbLast === JSON.stringify(NB) && NB.ui.aside?.length === 3")
            pg.reload(); wait_for_js(pg, "window.qqReady && OPENNOW.busy() === 0 && OPENNOW.world() === true && ST.files.length === 4", 60000); hold(pg, 500)
            assert not pg.query_selector("#session-away"), pg.inner_text("#session-away")
        step("a reload does not call missing the files set aside", reloaded)
        def last_removed():
            """the last file of the open world is removed: «LR only» opens the files that wait"""
            pg.evaluate("removeAllFiles(E.files.filter(f => !f.gone), 'x')"); wait_for_js(pg, "OPENNOW.world() === null && !document.querySelector('#hrmix').hidden")
            show_table(pg); pg.click("#hrmix-lr"); wait_for_js(pg, f"OPENNOW.busy() === 0 && {LOW} === 3", 60000)
            assert ticked().count(True) == 3, ticked()
        step("«LR only» in an empty list opens the files of that resolution", last_removed)
        def new_one():
            """the same, but a new file of the other resolution is given: it is a switch, so the files that wait come with it"""
            wait_for_js(pg, "ST.files.length === 3", 30000); pg.set_input_files("#pick", [str(D / "HR_DDA-Exploris-t0.mzML")])
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && ST.files.length === 4", 60000)
            pg.evaluate("OPENNOW.toWorld(true)"); wait_for_js(pg, "OPENNOW.busy() === 0 && OPENNOW.world() === true", 60000)
            pg.evaluate("removeAllFiles(E.files.filter(f => !f.gone), 'x')"); wait_for_js(pg, "OPENNOW.world() === null")
            pg.set_input_files("#pick", [str(D / "B_FullMass-t12.mzML")])
            wait_for_js(pg, f"UPBUSY === 0 && OPENNOW.busy() === 0 && {LOW} === 4", 60000)
        step("a new file of the other resolution brings the ones set aside", new_one)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
