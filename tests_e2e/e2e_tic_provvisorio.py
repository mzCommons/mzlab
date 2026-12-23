# e2e_tic_provvisorio: while the first file of a loading is still being indexed, the chromatogram panel it will open in is already drawn from its provisional TIC
# (tic-provvisorio.js: the MS1 rt/tic of the scan table, event mzlab-index with early_tic), marked «Indexing»; when the file opens the same panel (same canvas, same zoom)
# becomes the real one and its trace from the engine equals the provisional one point by point. The file is a DDA run: its MS² panel is there from the first draw, and a click on the
# trace reads another survey scan and its first MS² from the file (idx-worker.js op "table") while the index is still being built. «Cancel» of the loading takes it away with no panel left behind.
# Synthetic file (tools/mzml_msconvert_synthetic.py), no laboratory data. Needs the site and the .wasm: python3 tools/build_site.py, then python3 tests_e2e/e2e_tic_provvisorio.py
import os, sys, tempfile, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
sys.path.insert(0, str(ROOT / "tools"))
import mzml_msconvert_synthetic as gen
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
# at the first draw of the provisional panel: its state, a Ctrl+wheel zoom on it, and the early TIC as the event brought it; `cancel` clicks «Cancel» of the loading then
WATCH = """(cancel) => { window.__tp = null; window.__early = null;
  addEventListener('mzlab-index', e => { const d = e.detail; if (d && d.early_tic && !window.__early) window.__early = { rt: Array.from(d.early_tic.rt), y: Array.from(d.early_tic.y || d.early_tic.tic) }; });
  const look = () => { if (window.__tp) return; const p = E.panels.find(q => q._pre && q.type === 'chrom' && q._a); if (!p) return requestAnimationFrame(look);
    const cv = p.cv, r = cv.getBoundingClientRect(), ix = p.el.querySelector('.pre-ix');
    window.__tp = { sess: !!S.sess, pre: p.el.classList.contains('pre'), busy: p.el.getAttribute('aria-busy'), ix: ix ? ix.textContent : '', work: document.getElementById('v-workspace').dataset.work,
      tbs: !!p.el.querySelector('.tbs').inert, err: p.rd.textContent, line: !!p._a.sr && p._a.sr.length === 1, unit: !p.norm100, n: E.panels.length, tab: p.tab, x: document.getElementById('dpanels').getBoundingClientRect().x, w: cv.width, start: document.getElementById('start').hidden };
    window.__p = p; window.__cv = cv; window.__sp = E.panels.find(q => q.link === p.id);
    if (cancel) { document.querySelector('[data-up-all]').click(); return; }
    cv.dispatchEvent(new WheelEvent('wheel', { deltaY: -600, ctrlKey: true, clientX: r.left + r.width / 2, clientY: r.top + r.height / 2, bubbles: true, cancelable: true }));
    window.__tp.zoom = p.zoom ? [...p.zoom] : null; };
  requestAnimationFrame(look); }"""
d = tempfile.mkdtemp(prefix="ticprov_"); f = os.path.join(d, "tic_lento_with_a_name_much_longer_than_the_list_of_the_files_beside_the_plots.mzML")
gen.scrivi(f, scans=2400, peaks1=1500, peaks2=150)
def same_panel_same_trace():
    r = Run(port=8853, wd="/tmp/wd_tic_provvisorio")
    try:
        with sync_playwright() as p:
            pg = r.page(p)
            pg.wait_for_selector("#start:not([hidden])", timeout=60000)
            pg.evaluate(WATCH, False)
            pg.set_input_files("#pick", [f])
            wait_for_js(pg, "window.__tp !== null", 120000)
            tp = pg.evaluate("window.__tp")
            assert not tp["sess"] and tp["n"] == 3 and tp["tab"] == "pre", f"the panel must be drawn before the session opens: {tp}"
            assert tp["pre"] and tp["busy"] == "true" and not tp["ix"] and tp["tbs"], f"the panel must stay busy without duplicating progress and keep its tools for later: {tp}"
            assert not tp["err"] and tp["line"] and tp["unit"], f"the provisional trace was not drawn: {tp}"
            assert tp["work"] == "panels" and tp["start"] and tp["w"] > 0, f"the panel takes the place of the landing: {tp}"
            assert tp["zoom"] and tp["zoom"][1] > tp["zoom"][0], f"Ctrl+wheel did not zoom the provisional panel: {tp}"
            open_first(pg)
            ready(pg)
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && !!S.sess")
            got = pg.evaluate("""() => { const c = E.panels.find(q => q.type === 'chrom'); return { same: c === window.__p, cv: !!c && c.cv === window.__cv && c.el.contains(window.__cv),
              pre: !!c && (!!c._pre || c.el.classList.contains('pre') || !!c.el.querySelector('.pre-ix')), tab: c && c.tab, zoom: c && c.zoom, spec: E.panels.some(q => q === window.__sp && q.link === c.id && !q._keep),
              x: document.getElementById('dpanels').getBoundingClientRect().x, chroms: E.panels.filter(q => q.type === 'chrom').length, inert: !!c.el.querySelector('.tbs').inert || !!document.getElementById('pbar').inert }; }""")
            assert got["same"] and got["cv"], f"the chromatogram panel or its canvas was made again: {got}"
            assert not got["pre"] and got["tab"] == "full" and got["spec"] and got["chroms"] == 1 and not got["inert"], f"the panel did not become the real one: {got}"
            assert got["x"] == tp["x"], f"the name of the file moved the plots: {tp} {got}"
            z = tp["zoom"]; assert got["zoom"] and abs(got["zoom"][0] - z[0]) < 1e-9 and abs(got["zoom"][1] - z[1]) < 1e-9, f"the zoom chosen while indexing was lost: {z} {got}"
            eq = pg.evaluate("""async () => { const e = window.__early, j = await (await fetch('api/chrom?k=0&kind=tic&level=1')).json(), s = E.panels.find(q => q.type === 'chrom')._a.sr[0];
              const same = (a, b) => a.length === b.length && a.every((v, i) => v === b[i]), close = (a, b) => a.length === b.length && a.every((v, i) => Math.abs(v - b[i]) <= 1e-6 * Math.abs(b[i]));
              return { n: e.rt.length, rt: same(e.rt, j.rt), y: close(e.y, j.y), drawn: same(j.rt, Array.from(s.x)) && same(j.y, Array.from(s.y)), prov: !!s.provvisorio }; }""")
            # the early trace is the TIC each scan declares (the writer's float32 sum), the engine's is the sum of the peaks: same scans, same values within 1 ppm
            assert eq["n"] > 100 and eq["rt"] and eq["y"], f"the engine's TIC differs from the provisional one: {eq}"
            assert eq["drawn"] and not eq["prov"], f"the panel does not show the engine's TIC: {eq}"
            assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
    finally:
        r.close()
step("the chromatogram panel opens on the provisional TIC and becomes the real one: same canvas, same zoom, same scans and TIC within 1 ppm", same_panel_same_trace)
# as soon as the MS² is drawn, what is shown (`a`); then a click on the trace at once, and what is shown with its MS² (`b`): from the page, the index does not wait
CLICK = """() => { window.__a = window.__b = window.__s2 = null;
  const shown = () => { const t = window.TICPROV, h = t?.scan(), c = t?.child(), s2 = h && t.panels()[2], d = s2?._a?.data?.[0]?.d;
    return c && d && d.sid === c.k && c.parent === h.k && t.panel()._a?.sr ? { sess: !!S.sess, n: E.panels.length, h, c, sid: s2.sid, mz: Array.from(d.mz) } : null; };
  const look = () => { const s = shown();
    if (s && !window.__a) { window.__a = s; window.__s2 = TICPROV.panels()[2];
      const p = TICPROV.panel(), r = p.cv.getBoundingClientRect(), xs = p._a.sr[0].x, at = { bubbles: true, cancelable: true, button: 0, clientX: r.left + p._a.X(xs[xs.length >> 2]), clientY: r.top + r.height / 2 };
      for (const e of ['mousemove', 'mousedown', 'mouseup', 'click']) p.cv.dispatchEvent(new MouseEvent(e, { ...at, buttons: e === 'mousedown' ? 1 : 0 })); }
    else if (s && s.h.k !== window.__a.h.k) { window.__b = s; return; }
    requestAnimationFrame(look); };
  requestAnimationFrame(look); }"""
def products_before_the_index():
    big = os.path.join(d, "dda.mzML"); gen.scrivi(big, scans=2400, peaks1=6000, peaks2=600)      # long enough to be clicked while it is indexed
    r = Run(port=8855, wd="/tmp/wd_tic_provvisorio3")
    try:
        with sync_playwright() as p:
            pg = r.page(p)
            pg.wait_for_selector("#start:not([hidden])", timeout=60000)
            pg.evaluate(CLICK)
            pg.set_input_files("#pick", [big])
            wait_for_js(pg, "!!window.__b || !!S.sess", 120000)
            a, b = pg.evaluate("[window.__a, window.__b]")
            assert a and b, f"the MS² or the click waited for the index: {a} {b}"
            assert not a["sess"] and a["n"] == 3 and a["mz"], f"the MS² must be drawn with the TIC: {a}"
            assert a["c"]["parent"] == a["h"]["k"] and a["c"]["k"] == a["h"]["k"] + 1 and a["sid"] == a["c"]["k"], f"not the first MS² of the scan shown: {a}"
            assert not b["sess"] and b["mz"] and b["c"]["k"] == b["h"]["k"] + 1 and b["sid"] == b["c"]["k"], f"the click did not bring its scan and MS² before the index: {b}"
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && !!S.sess", 120000)
            wait_for_js(pg, "!E.panels.some(q => q._keep)")
            got = pg.evaluate("""async sid => { const s2 = E.panels.find(q => q.dda != null), j = await (await fetch(`api/scan?k=${s2.k}&sid=${sid}`)).json(), t = await (await fetch('api/dda?k=0')).json();
              return { same: s2 === window.__s2, sid: s2.sid, parent: t.parent[t.sid.indexOf(sid)], n: E.panels.length, prec: j.prec, act: j.act, ce: j.ce, nce: j.nce, no: j.no, mz: j.mz }; }""", b["c"]["k"])
            assert got["same"] and got["n"] == 3 and got["sid"] == b["c"]["k"] and got["parent"] == b["h"]["k"], f"the MS² chosen before the index was not kept: {got}"
            assert all(got[k] == b["c"][k] for k in ("act", "ce", "nce", "no")) and abs(got["prec"] - b["c"]["prec"]) < 1e-3, f"the MS² was described differently before the index: {got} {b['c']}"
            assert len(got["mz"]) == len(b["mz"]) and all(abs(u - v) < 1e-4 for u, v in zip(got["mz"], b["mz"])), "the peaks of the MS² differ from the indexed ones"
            assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
    finally:
        r.close()
step("a DDA mzML shows the MS² of the scan from the first draw, a click reads another scan and its MS² before the index, and the open file keeps them", products_before_the_index)
def cancel_hides():
    r = Run(port=8854, wd="/tmp/wd_tic_provvisorio2")
    try:
        with sync_playwright() as p:
            pg = r.page(p)
            pg.wait_for_selector("#start:not([hidden])", timeout=60000)
            pg.evaluate(WATCH, True)
            pg.set_input_files("#pick", [f])
            wait_for_js(pg, "window.__tp !== null && UPBUSY === 0 && OPENNOW.busy() === 0", 120000)
            wait_for_js(pg, "E.panels.length === 0")
            assert pg.evaluate("E.files.filter(f => !f.gone).length") == 0, "a cancelled file was opened"
            assert pg.evaluate("!window.__cv.isConnected"), "the provisional panel stays after «Cancel»"
            assert pg.is_visible("#start")
            assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
    finally:
        r.close()
step("«Cancel» during the index takes the provisional panel away and opens nothing", cancel_hides)
shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
