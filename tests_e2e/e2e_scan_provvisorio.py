# e2e_scan_provvisorio: the scan under the provisional TIC of a Thermo .raw while its index is HELD BACK (the page's lr_index rpc waits for a gate). The
# scan at the apex of the TIC comes with the TIC from one reading of the file's head (idx-worker.js `early`, `early_first` of the thermo module): it is
# shown with no index, it is the scan of the TIC's first highest point, and the cursor put elsewhere on the panel reads the scan nearest to that time
# (worker op earlyscan, the same module). Synthetic Thermo .raw (crates/mzlab-lettori/examples/thermo_synthetic), no laboratory data. Needs the site
# with the .wasm and the readers modules (python3 tools/prepara_sito.py).
import json, os, subprocess, sys, tempfile, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
d = tempfile.mkdtemp(prefix="scanprov_"); f = os.path.join(d, "scan_first.raw")
subprocess.run(["cargo", "run", "--release", "--locked", "-q", "-p", "mzlab-lettori", "--example", "thermo_synthetic", "--", f, "--scans", "1500", "--peaks", "400"], cwd=ROOT, check=True)
HOLD = """async () => { const rb = await window.MZLAB_RUST_READY, rpc = rb.rpc; window.__gate = new Promise(r => { window.__go = r; }); window.__held = false;
  rb.rpc = async (m, onp) => { if (m && m.op === 'lr_index') { window.__held = true; await window.__gate; } return rpc.call(rb, m, onp); }; }"""
# the TIC of the panel, its first highest point, and the scan shown
STATE = """() => { const p = TICPROV.panel(), s = p && p._a && p._a.sr && p._a.sr[0], h = TICPROV.scan(); if (!s || !h) return null;
  let b = 0; for (let i = 1; i < s.y.length; i++) if (s.y[i] > s.y[b]) b = i;
  return { rt: Array.from(s.x), apex: s.x[b], h, sess: !!S.sess, held: window.__held, box: TICPROV.panels()[1]._a?.data?.[0]?.d.mz.length }; }"""
def apex_then_cursor():
    r = Run(port=8859, wd="/tmp/wd_scan_provvisorio")
    try:
        with sync_playwright() as p:
            pg = r.page(p)
            wait_for_js(pg, """() => {
              const start = document.querySelector('#start:not([hidden])');
              return window.qqReady === true && !!document.querySelector('#pick')?.onchange &&
                !!start?.clientWidth && !!start.clientHeight && getComputedStyle(start).visibility === 'visible';
            }""", 60000)
            pg.evaluate(HOLD)
            pg.set_input_files("#pick", [f])
            # The worker may deliver the apex before the provisional panel has painted its first series.
            wait_for_js(pg, """() => {
              const canvas = window.TICPROV && TICPROV.panels()[1]?.cv;
              return !!canvas && !!TICPROV.scan() && !!TICPROV.panel()?._a?.sr?.[0]?.x.length && !!TICPROV.panels()[1]._a?.data &&
                !!canvas?.clientWidth && !!canvas.clientHeight && getComputedStyle(canvas).visibility === 'visible';
            }""", 120000)
            # The early scan can arrive while lr_put is still copying. Observe the
            # actual blocked index request before testing either scan at the gate.
            wait_for_js(pg, "window.__held === true")
            st = pg.evaluate(STATE)
            assert st and st["box"] and st["held"] and not st["sess"], f"the scan must show under the provisional TIC before the file opens: {st}"
            h = st["h"]
            assert h["schema"] == "early_scan/1" and h["level"] == 1 and h["n"] > 0 and h["scans"] > len(st["rt"]) - 1, f"a survey scan with points: {h}"
            assert h["rt"] == st["apex"], f"the first scan shown is the one at the apex of the TIC: {h['rt']} vs {st['apex']}"
            # Rebuilding the loading list can move the drawn cursor without a gesture.
            # A replacement panel must still start at the apex, not inherit that drift.
            pg.evaluate("""() => {
              const old = TICPROV.panel(), xs = old._a.sr[0].x;
              old.cur = xs[0] === old.cur ? xs[xs.length - 1] : xs[0];
              TICPROV.drop();
              TICPROV.sync();
              window.__old = old;
            }""")
            wait_for_js(pg, "!!TICPROV.scan() && TICPROV.panel() !== window.__old && !!TICPROV.panel()?._a?.sr?.[0]?.x.length")
            rebuilt = pg.evaluate("TICPROV.panel().cur")
            assert rebuilt == st["apex"], (rebuilt, st["apex"])
            # the cursor at another time of the trace: the scan nearest to it, still with no index
            far = st["rt"][len(st["rt"]) // 5] + 1e-4
            at = pg.evaluate(f"() => {{ const p = TICPROV.panel(), r = p.cv.getBoundingClientRect(); return [r.left + p._a.X({far}), r.top + r.height / 2]; }}")
            pg.mouse.click(*at)
            wait_for_js(pg, f"!!TICPROV.scan() && TICPROV.scan().rt !== {st['apex']}", 60000)
            h2 = pg.evaluate("TICPROV.scan()")
            near = min(st["rt"], key=lambda t: abs(t - pg.evaluate("TICPROV.panel().cur")))
            assert h2["rt"] == near and h2["level"] == 1 and h2["n"] > 0, f"the cursor reads the survey scan nearest to its time: {h2} vs {near}"
            assert not pg.evaluate("!!S.sess") and pg.evaluate("window.__held"), "the file opened although its index was held back"
            rect = pg.evaluate("(() => { const r = TICPROV.panels()[1].cv.getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height }; })()")
            y = rect["y"] + rect["height"] * 0.4
            pg.mouse.move(rect["x"] + rect["width"] * 0.3, y)
            pg.mouse.down()
            pg.mouse.move(rect["x"] + rect["width"] * 0.7, y, steps=4)
            pg.mouse.up()
            pg.evaluate("window.__tic = TICPROV.panel().cv; window.__survey = TICPROV.panels()[1].cv; window.__go()")
            open_first(pg); ready(pg)
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && !!S.sess")
            assert pg.evaluate("E.panels.some(p => p.type === 'spec' && p.cv === window.__survey)"), "the indexed survey must reuse the preview canvas"
            wait_for_js(pg, "E.panels.some(p => p.cv === window.__survey && p.si != null && p._a?.data?.[0]?.d?.sid != null)", 30000)
            result = pg.evaluate("""async h => {
              const sp = E.panels.find(p => p.cv === window.__survey), c = E.panels.find(p => p.id === sp.link);
              if (!window.__tic || c.cv !== window.__tic) throw Error('The linked TIC canvas changed during indexing');
              const exact = await J('api/nearest_scan?k='+sp.k+'&level=1&exact=1&rt='+h.rt+'&scank='+h.k+'&polarity='+h.polarity);
              const data = sp._a.data[0].d;
              return {sid:data.sid, si:sp.si, scans:data.scans, rt:c.cur, exact};
            }""", h2)
            assert result["scans"] == 1 and result["exact"]["sid"] is not None, result
            assert result["exact"] == {k:result[k] for k in ("si","sid","rt")}, result
            zoom = pg.evaluate("E.panels.find(p => p.cv === window.__survey).zoom")
            assert zoom and zoom[0] < zoom[1], "the survey lost its horizontal zoom"
            assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
    finally:
        r.close()
step("the scan at the apex comes with the provisional TIC and the cursor reads another scan, all with the index held back", apex_then_cursor)
def range_then_index():
    r = Run(port=8859, wd="/tmp/wd_scan_provvisorio_range")
    try:
        with sync_playwright() as p:
            pg = r.page(p)
            wait_for_js(pg, "window.qqReady === true && !!document.querySelector('#pick')?.onchange", 60000)
            pg.evaluate(HOLD); pg.set_input_files("#pick", [f])
            wait_for_js(pg, "window.__held === true && !!window.TICPROV?.scan() && !!TICPROV.panel()?._a?.sr?.[0]?.x.length && !!TICPROV.panels()[1]._a?.data", 120000)
            # a click whose window holds two scans (a run with many scans a second) reads the nearest one, it does not wait for the index
            two = pg.evaluate("""() => { const p = TICPROV.panel(), x = p._a.sr[0].x, i = Math.floor(x.length / 3); p.cur = x[i];
              pushLinked(p, x[i] - 1e-6, x[i + 1] + 1e-6, 0); return [x[i], x[i + 1]]; }""")
            wait_for_js(pg, f"{json.dumps(two)}.includes(TICPROV.scan()?.rt) && !TICPROV.panels()[1]._waits", 20000)
            assert pg.evaluate("TICPROV.panel().cur === TICPROV.scan().rt && window.__held && !S.sess"), "the cursor stands on the scan shown"
            box = pg.evaluate("(() => { const r = TICPROV.panel().cv.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; })()")
            y = box[1] + box[3] * 0.5
            pg.mouse.move(box[0] + box[2] * 0.5, y); pg.mouse.down(); pg.mouse.move(box[0] + box[2] * 0.7, y, steps=5); pg.mouse.up()
            sel = pg.evaluate("TICPROV.panel().sel"); assert sel and sel[1] > sel[0], sel
            wait_for_js(pg, "!!TICPROV.panels()[1]._waits")
            pg.evaluate("window.__survey = TICPROV.panels()[1].cv; window.__go()")
            open_first(pg); ready(pg)
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && !!S.sess")
            wait_for_js(pg, "E.panels.find(p => p.cv === window.__survey)?._a?.data?.[0]?.d?.scans > 1", 30000)
            got = pg.evaluate("(() => { const s = E.panels.find(p => p.cv === window.__survey), c = E.panels.find(p => p.id === s.link); return { sel: c.sel, at: [s.r0, s.r1], avg: s.averageWindow }; })()")
            assert got == {"sel": sel, "at": sel, "avg": sel}, (got, sel)
            assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
    finally:
        r.close()
step("a range dragged before the index is the averaged spectrum of the open file, and a click between two close scans reads one", range_then_index)
shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
