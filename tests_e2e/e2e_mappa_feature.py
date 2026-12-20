"""Feature-table markers on the RT x m/z map (mappa-feat.js, bridge window.FEATMAP of TP_Mine/js/37_feature_table.js): a switch in the map bar (off by default, remembered)
draws one marker per row that is detected or filled in the file shown; a click on a marker chooses the row in the table and opens «How it is extracted» on it; the arrows
between files update the markers; thousands of rows are capped and the map says how many are not drawn. With class columns (table.kinetic_class) the shape follows the trend against time 0 and «Options» filters the markers. Synthetic rows on the public LR example files.
Run from the repo root: python3 tests_e2e/e2e_mappa_feature.py"""
# covers: mzlab/web/mappa-feat.js, mzlab/web/mappa.js, mzlab/web/mappa-estrai.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_mappa_feature.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
r = Run(port=8897, wd="/tmp/wd_mappa_feature")
M = "E.panels.find(q=>q.type==='map')"
# a stub of the table the Pipeline publishes: rows 1 and 2 sit on the map of the first file (1 detected, 2 filled), 3 is absent there, 4 is present only in the second file
STUB = """(names) => {
  const p = %s, a = p._a; const at = (fx, fy) => [a.x0 + (a.x1 - a.x0) * fx, a.y0 + (a.y1 - a.y0) * fy];
  const mk = (id, f, st) => { const [rt, mz] = at(f[0], f[1]); return { id, rt, mz, lo: rt - .05, hi: rt + .05, states: st }; };
  window.__rows = [mk(1, [.3, .4], ["detected", "absent"]), mk(2, [.6, .6], ["filled", "absent"]), mk(3, [.8, .3], ["absent", "absent"]), mk(4, [.5, .8], ["absent", "detected"])];
  window.__opened = [];
  window.FEATMAP = { names, rows: () => window.__rows, open: id => { window.__opened.push(id); return true; }, openId: () => window.__opened.at(-1) ?? null, alive: () => true };
  window.dispatchEvent(new Event("featmap"));
}""" % M
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); r.b = b
        ctx = b.new_context(locale="en-US", viewport={"width": 1440, "height": 950}, has_touch=False)
        pg = ctx.new_page()
        pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.goto(f"http://127.0.0.1:{r.port}/"); ready(pg)
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML"), str(EX / "FullScan-30min.mzML")]); wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length>=2")
        pg.click("#opbtn"); ready(pg)
        pg.click("#np-map"); ready(pg)
        pg.evaluate("document.querySelectorAll('#tour-invito button').forEach(b => b.textContent.trim() === 'Not now' && b.click())")
        pg.evaluate(M + ".el.scrollIntoView({block:'center'})"); frames(pg, 3)
        BTN = ".pnl.map [data-mz=feat]"
        def hidden_without_table():
            assert pg.evaluate(f"document.querySelector('{BTN}').hidden"), "no table on the page: no switch"
        step("without a feature table the switch is hidden", hidden_without_table)
        def off_by_default():
            pg.evaluate(STUB, ["FullScan-0min", "FullScan-30min"]); frames(pg, 2)
            assert pg.evaluate(f"!document.querySelector('{BTN}').hidden")
            assert pg.get_attribute(BTN, "aria-pressed") == "false"
            assert pg.evaluate(f"!window.MAPFEAT || !{M}._mz.fmc || {M}._mz.fmc.dots.length === 0"), "off: nothing drawn"
        step("with a table the switch appears and is off", off_by_default)
        dots = lambda: pg.evaluate(f"(MAPFEAT.overlay, {M}._mz.fmc.dots.map(d => d.row.id))")
        def on():
            pg.click(BTN); wait_for_js(pg, "!!window.MAPFEAT"); frames(pg, 3)
            assert pg.get_attribute(BTN, "aria-pressed") == "true"
            assert dots() == [1, 2], dots()
            assert "2 features" in pg.evaluate(f"{M}._mz.fmn"), pg.evaluate(f"{M}._mz.fmn")
        step("on: one marker per row detected or filled in the shown file", on)
        def remembered():
            assert pg.evaluate("JSON.stringify(localStorage)").count("feat") >= 1
        step("the switch is remembered", remembered)
        pos = lambda i: pg.evaluate(f"(() => {{ const p = {M}, d = p._mz.fmc.dots[{i}], c = p.cv.getBoundingClientRect(); return [c.left + d.x, c.top + d.y]; }})()")
        def click_marker():
            for _ in range(4):      # the markers are redrawn while the layout settles: read the position again before each click
                frames(pg, 3); x, y = pos(0); pg.mouse.click(x, y)
                try: wait_for_js(pg, "window.__opened.length > 0", timeout=4000); break
                except Exception: pass
            wait_for_js(pg, "window.__opened.length > 0"); wait_for_js(pg, "window.MAPEX && MAPEX.numbers(" + M + ")")
            assert pg.evaluate("window.__opened.at(-1)") == 1
            n = pg.evaluate("MAPEX.numbers(" + M + ")"); row = pg.evaluate("window.__rows[0]"); w = n["win"]
            assert w["rt0"] <= row["rt"] <= w["rt1"] and w["mz0"] <= row["mz"] <= w["mz1"], (w, row)
        step("a click on a marker chooses the row and opens «How it is extracted» on it", click_marker)
        def other_file():
            pg.evaluate(M + ".cv.focus()")
            pg.evaluate(f"document.querySelector('.pnl.map [data-a=mapnav][data-d=\"1\"]').click()"); frames(pg, 4)
            wait_for_js(pg, f"{M}._a.f.label.includes('30')"); frames(pg, 3)
            assert dots() == [4], dots()
        step("another file: the markers follow the file shown", other_file)
        def cap():
            pg.evaluate("""() => { const p = %s, a = p._a; window.__rows = Array.from({ length: 2000 }, (_, i) => ({ id: 100 + i, rt: a.x0 + (a.x1 - a.x0) * ((i %% 50) + .5) / 50, mz: a.y0 + (a.y1 - a.y0) * (Math.floor(i / 50) + .5) / 40, lo: null, hi: null, states: ["absent", "detected"] }));
              window.dispatchEvent(new Event("featmap")); }""" % M); frames(pg, 3)
            assert pg.evaluate(f"({M}._mz.fmc.dots.length, {M}._mz.fmc.dots.length)") == 1500
            assert "500 more not drawn" in pg.evaluate(f"{M}._mz.fmn"), pg.evaluate(f"{M}._mz.fmn")
        step("thousands of rows: a cap, and the map says how many are not drawn", cap)
        def chosen_in_table():
            # a zoomed map centres on the row chosen in the table (id 1025 sits in the middle of the grid)
            pg.evaluate("""() => { const p = %s, a = p._a, w = (a.x1 - a.x0) / 5, h = (a.y1 - a.y0) / 5; p.zoom = [a.x1 - w, a.x1]; p.zoomY = [a.y1 - h, a.y1]; draw(p); }""" % M); frames(pg, 3)
            pg.evaluate("window.dispatchEvent(new CustomEvent('featmap:open', { detail: 1025 }))"); frames(pg, 3)
            c = pg.evaluate("(() => { const a = %s._a, r = window.__rows[925]; return [(a.x0 + a.x1) / 2 - r.rt, (a.x1 - a.x0), (a.y0 + a.y1) / 2 - r.mz, (a.y1 - a.y0)]; })()" % M)
            assert abs(c[0]) < 0.35 * c[1] and abs(c[2]) < 0.35 * c[3], c
        step("a row chosen in the table centres the zoomed map on it", chosen_in_table)
        FF = lambda k: pg.evaluate(f"(e => e ? {{ dis: e.disabled, title: e.title || (e.closest('label') || {{}}).title || '' }} : null)(document.querySelector('.pnl.map [data-mzff={k}]'))")
        def no_class():
            wait_for_js(pg, "!!document.querySelector('.pnl.map [data-mzff=kin]')")
            k = FF("kin"); assert k["dis"] and "feature table" in k["title"], k
            assert FF("bg")["dis"] and FF("t0")["dis"], (FF("bg"), FF("t0"))
            assert FF("blank") is None and FF("dark") is None, "no blank or dark control in the list: no filter for them"
            assert set(pg.evaluate(f"{M}._mz.fmc.dots.map(d => d.k)")) == {"plain"}
        step("without class columns: plain markers, filters grey with the reason, the offer to compute them", no_class)
        KIN = """() => { const p = %s, a = p._a; const at = (fx, fy) => [a.x0 + (a.x1 - a.x0) * fx, a.y0 + (a.y1 - a.y0) * fy];
          const mk = (id, f, st, cls) => { const [rt, mz] = at(f[0], f[1]); return { id, rt, mz, lo: null, hi: null, states: st, cls }; };
          window.__rows = [mk(1, [.2, .2], ["absent", "detected"], "rising"), mk(2, [.4, .4], ["detected", "detected"], "decreasing"), mk(3, [.6, .6], ["detected", "filled"], "background"), mk(4, [.8, .8], ["absent", "detected"], "bell")];
          FEATMAP.roles = ["t0", "sample"]; FEATMAP.kin = { ref: "FullScan-0min" }; window.dispatchEvent(new Event("featmap")); }""" % M
        kinds = lambda: pg.evaluate(f"{M}._mz.fmc.dots.map(d => [d.row.id, d.k])")
        def classes():
            pg.evaluate(KIN); frames(pg, 3)
            assert kinds() == [[1, "up"], [2, "down"], [3, "bg"], [4, "up"]], kinds()
            assert "vs FullScan-0min" in pg.evaluate(f"{M}._mz.fml"), pg.evaluate(f"{M}._mz.fml")
            assert FF("kin") is None, "the table has classes: no offer"
            assert not FF("bg")["dis"] and not FF("t0")["dis"]
        step("class columns: triangle up, down, a dot for background, and the legend names the reference", classes)
        tick = lambda k, on: pg.evaluate(f"(e => {{ e.checked = {str(on).lower()}; e.dispatchEvent(new Event('change')); }})(document.querySelector('.pnl.map [data-mzff={k}]'))")
        ids = lambda: [d[0] for d in kinds()]
        def filters():
            tick("bg", True); frames(pg, 2); assert ids() == [1, 2, 4], ids()
            tick("t0", True); frames(pg, 2); assert ids() == [1, 4], ids()
            assert pg.evaluate("MAPPA.prefs.featF.t0 === true"), "remembered"
            tick("bg", False); tick("t0", False); frames(pg, 2); assert ids() == [1, 2, 3, 4], ids()
            pg.evaluate("FEATMAP.roles = ['blank', 'sample']; window.dispatchEvent(new Event('featmap'))"); frames(pg, 2)
            assert FF("blank") is not None and FF("dark") is None, "a blank in the list: its filter appears"
            tick("blank", True); frames(pg, 2); assert ids() == [2, 3], ids()
            tick("blank", False); frames(pg, 2)
        step("filters: hide background, not at time 0, in the blank only when a blank is listed", filters)
        def off_again():
            pg.click(BTN); frames(pg, 2)
            assert pg.get_attribute(BTN, "aria-pressed") == "false"
        step("the switch turns the markers off", off_again)
        step("no page error", lambda: (_ for _ in ()).throw(AssertionError(r.errs[:3])) if r.errs else None)
        r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s_ in steps: print(" ", s_)
r.report()
