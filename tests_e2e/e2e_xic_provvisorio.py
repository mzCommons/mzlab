# e2e_xic_provvisorio: an XIC asked while the first file of a loading is still waiting for its index (docs/agenti/xic-before-index.md). The «XIC m/z» field in the header of
# the provisional TIC panel (xic-provvisorio.js) opens an XIC panel read straight from the scans of the maker's file (worker op natxic); the index is HELD BACK by the test
# (the page's lr_index rpc waits for a gate), so the trace must appear, fill and be whole with no index at all. When the gate opens and the file opens, the same panel
# (same object, same canvas) becomes a plain XIC panel of the file and the trace the index gives (api/xicbin, same window) equals the one read from the scans number by number.
# Several ions (m/z, formula) typed with «;» are one panel read in one pass; a click on a peak of the early spectrum (#scanprov) adds its ion.
# Synthetic Thermo .raw (crates/mzlab-lettori/examples/thermo_synthetic), no laboratory data. Needs the site with the .wasm and the readers modules (python3 tools/prepara_sito.py).
import os, subprocess, sys, tempfile, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
d = tempfile.mkdtemp(prefix="xicprov_"); f = os.path.join(d, "xic_first.raw")
subprocess.run(["cargo", "run", "--release", "--locked", "-q", "-p", "mzlab-lettori", "--example", "thermo_synthetic", "--", f, "--scans", "1500", "--peaks", "400"], cwd=ROOT, check=True, capture_output=True)
# the index waits for `__go`; at the first frame with the field shown the m/z is typed and Enter pressed; every frame after that notes how far the XIC panel is
WATCH = """async () => { const rb = await window.MZLAB_RUST_READY, rpc = rb.rpc; window.__gate = new Promise(r => { window.__go = r; }); window.__held = false; window.__fr = []; window.__asked = false;
  rb.rpc = async (m, onp) => { if (m && m.op === 'lr_index') { window.__held = true; await window.__gate; } return rpc.call(rb, m, onp); };
  const look = () => { const inp = document.querySelector('.pre-xic:not([hidden]) input'), x = E.panels.find(q => q.type === 'xic');
    if (inp && !window.__asked) { window.__asked = true; inp.value = '100.5'; inp.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); window.__bad = inp.classList.contains('bad'); }
    if (x && x._pre) { const s = x._a && x._a.sr && x._a.sr[0], ix = x.el.querySelector('.pre-ix');
      window.__x = x; window.__xcv = x.cv; window.__fr.push({ n: s ? s.x.length : 0, ix: ix ? ix.textContent : '', sess: !!S.sess, held: window.__held, tab: x.tab, busy: x.el.getAttribute('aria-busy') });
      if (s && x.el.dataset.traceComplete === 'true' && window.__held) window.__whole = { rt: Array.from(s.x), y: Array.from(s.y), ion: s.ion, mz: x.traces[0].mz, w: x.traces[0].w, win: xicWin(100.5, false), pre: E.panels.filter(q => q._pre).map(q => q.type),
        all: x._a.sr.map(q => ({ rt: Array.from(q.x), y: Array.from(q.y) })), tr: x.traces.map(t => [t.mz, t.w]), labels: x.traces.map(t => t.label) }; }
    if (!S.sess) requestAnimationFrame(look); };
  requestAnimationFrame(look); }"""
def fills_then_same():
    r = Run(port=8857, wd="/tmp/wd_xic_provvisorio")
    try:
        with sync_playwright() as p:
            pg = r.page(p)
            pg.wait_for_selector("#start:not([hidden])", timeout=60000)
            pg.evaluate(WATCH)
            pg.set_input_files("#pick", [f])
            wait_for_js(pg, "!!window.__whole", 120000)
            w = pg.evaluate("window.__whole"); fr = pg.evaluate("window.__fr")
            assert not pg.evaluate("window.__bad"), "the typed m/z was refused"
            assert not pg.evaluate("!!S.sess") and pg.evaluate("E.files.filter(f => !f.gone).length") == 0, "the file opened although its index was held back"
            assert w["pre"] == ["chrom", "xic"], f"the XIC panel must stand under the provisional TIC: {w['pre']}"
            assert len(w["rt"]) == 1500 and len(w["y"]) == 1500 and max(w["y"]) > 0, f"the whole trace has every survey scan and a signal: {len(w['rt'])} {max(w['y'] or [0])}"
            assert all(a < b for a, b in zip(w["rt"], w["rt"][1:])), "the times of the trace do not rise"
            ns = [x["n"] for x in fr]
            assert all(a <= b for a, b in zip(ns, ns[1:])) and ns[-1] == 1500, f"the trace must only grow, up to the whole: {sorted(set(ns))}"
            assert all(x["tab"] == "pre" and x["busy"] is not None and not x["sess"] for x in fr), "the XIC panel is a provisional one until the file opens"
            assert all(not x["ix"] for x in fr), f"progress belongs in Files: {sorted(set(x['ix'] for x in fr))}"
            a, b = w["win"]; assert abs(w["mz"] - w["w"] - a) < 1e-9 and abs(w["mz"] + w["w"] - b) < 1e-9 and b - a > 0.4, f"a nominal m/z takes the unit window of every XIC (xicWin): {w['mz']} {w['w']} {w['win']} {w['ion']}"
            # another ion from the same field: one XIC panel still, on the new window (two or more decimals: +- the ppm of «Display options»)
            pg.evaluate("() => { window.__whole = null; window.__fr = []; }")
            pg.fill(".pre-xic input", "250.1234"); pg.press(".pre-xic input", "Enter")
            wait_for_js(pg, "!!window.__whole && window.__whole.mz === 250.1234", 120000)
            w = pg.evaluate("window.__whole")
            assert w["pre"] == ["chrom", "xic"] and len(w["rt"]) == 1500 and 0 < w["w"] < 0.02, f"the second ion takes the place of the first, on a ppm window: {w['pre']} {len(w['rt'])} {w['w']}"
            assert not pg.evaluate("!!S.sess"), "the file opened although its index was held back"
            # several ions in one question, an m/z, a precise m/z and a formula: one panel, one trace each, all read in one pass
            pg.evaluate("() => { window.__whole = null; window.__fr = []; }")
            pg.fill(".pre-xic input", "100.5; 250.1234; C6H12O6"); pg.press(".pre-xic input", "Enter")
            wait_for_js(pg, "!!window.__whole && window.__whole.tr.length === 3 && window.__whole.all.length === 3", 120000)
            w = pg.evaluate("window.__whole")
            assert w["pre"] == ["chrom", "xic"] and all(len(t["rt"]) == 1500 for t in w["all"]), f"three whole traces in one provisional panel: {w['pre']} {[len(t['rt']) for t in w['all']]}"
            assert abs(w["tr"][2][0] - 181.07066) < 1e-4 and "C6H12O6" in w["labels"][2], f"the formula is taken at its [M+H]+ m/z: {w['tr'][2]} {w['labels'][2]}"
            # a click on the tallest peak of the early spectrum adds its ion to the question (the drawing of drawScan: the shared margins `M`, 2 % padding)
            wait_for_js(pg, "!!document.querySelector('#scanprov canvas') && !!TICPROV.scan()", 60000)
            # the tallest stick of the drawing: the topmost painted pixel inside the plot area, past the axis line (the shared margins `M` of the plots)
            pk = pg.evaluate("""() => { const cv = document.querySelector('#scanprov canvas'), R = cv.width / cv.clientWidth, d = cv.getContext('2d').getImageData(0, 0, cv.width, cv.height).data;
              const x0 = Math.ceil((M.l + 3) * R), x1 = Math.floor(cv.width - M.r * R), y1 = Math.floor(cv.height - (M.b + 1) * R);
              for (let y = 0; y < y1; y++) for (let x = x0; x < x1; x++) if (d[(y * cv.width + x) * 4 + 3] > 0) { const r = cv.getBoundingClientRect(); return { x: r.left + x / R, y: r.top + r.height / 2 }; }
              return null; }""")
            assert pk, "no peak drawn on the early spectrum"
            pg.evaluate("() => { window.__whole = null; window.__fr = []; }")
            pg.mouse.click(pk["x"], pk["y"])
            wait_for_js(pg, "!!window.__whole && window.__whole.tr.length === 4 && window.__whole.all.length === 4", 120000)
            w = pg.evaluate("window.__whole")
            assert all(len(t["rt"]) == 1500 for t in w["all"]) and max(w["all"][3]["y"]) > 0 and w["tr"][3][1] < 0.02, f"the clicked peak is the fourth ion (ppm window), read whole: {w['tr']}"
            assert not pg.evaluate("!!S.sess"), "the file opened although its index was held back"
            pg.evaluate("window.__go()")

            open_first(pg)
            ready(pg)
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && !!S.sess")
            wait_for_js(pg, "(() => { const x = E.panels.find(q => q.type === 'xic'); return !!x && !!x._a && !!x._a.sr && x._a.sr.length === 4 && !x._a.sr.some(q => q.provvisorio); })()")
            got = pg.evaluate("""async () => { const x = E.panels.find(q => q.type === 'xic'), c = E.panels.find(q => q.type === 'chrom'), w = window.__whole;
              const same = (a, b) => a.length === b.length && a.every((v, i) => v === b[i]);
              const js = await Promise.all(w.tr.map(([mz, tol]) => xicBin(`api/xicbin?k=0&mz=${mz}&tol=${tol}&level=1`).then(j => j.traces[0])));
              return { same: x === window.__x, cv: x.cv === window.__xcv && x.el.contains(window.__xcv), pre: !!x._pre || x.el.classList.contains('pre') || !!x.el.querySelector('.pre-ix') || !!document.querySelector('.pre-xic'),
                tab: x.tab, ctab: c && c.tab, under: !!c && x.y >= c.y + c.h, inert: !!x.el.querySelector('.tbs').inert, xics: E.panels.filter(q => q.type === 'xic').length,
                rt: js.every((j, i) => same(Array.from(j.rt), w.all[i].rt)), y: js.every((j, i) => same(Array.from(j.y), w.all[i].y)),
                drawn: x._a.sr.every((q, i) => same(Array.from(q.x), w.all[i].rt) && same(Array.from(q.y), w.all[i].y)), null_after: (await (await window.MZLAB_RUST_READY).nativeXic(E.files[0].file, w.tr, 1, 0)) === null }; }""")
            assert got["same"] and got["cv"] and got["xics"] == 1, f"the XIC panel or its canvas was made again: {got}"
            assert not got["pre"] and got["tab"] == got["ctab"] and got["under"] and not got["inert"], f"the panel did not become a plain XIC panel of the file: {got}"
            assert got["rt"] and got["y"], f"the trace of the index differs from the one read from the scans: {got}"
            assert got["drawn"], f"the panel does not show the trace of the index: {got}"
            assert got["null_after"], "once the index exists natxic must answer nothing (the index answers)"
            assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
    finally:
        r.close()
step("the XICs asked from the provisional TIC (one ion, several ions and a formula, a peak of the early spectrum) fill and are whole with the index held back; with the index the same panel shows the same numbers", fills_then_same)
shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
