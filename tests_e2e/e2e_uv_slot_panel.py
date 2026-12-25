"""UV-Vis slot of a feature (TP_Mine/js/48_tp_slots.js) to the UV panel of the Data view: after «Show» the button «Open in the UV panel» opens a `spec` panel with
`uv: true` (uv-spettro.js `openSlot`) for the file chosen in the slot, at its UV time, with the blank overlaid, the engine's difference against it dashed, and the slot's delay in the subtitle; the panel slices the
matrix as for a double click (no new route). The engine answer of api/pdauv is stubbed in the page: feature-uv/1 has its own Rust and parity tests. Synthetic .wiff
pair (tools/wiff_riferimento.py) with a DAD peak at 260 nm and 1.0 min. Run from the repo root after tools/build_site.py: python3 tests_e2e/e2e_uv_slot_panel.py"""
# covers: mzlab/web/uv-spettro.js, TP_Mine/js/48_tp_slots.js
import sys, os, math, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from pathlib import Path
sys.path.insert(0, str(ROOT / "tools")); import wiff_riferimento as wr
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_uv_slot_panel.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = Path(tempfile.mkdtemp(prefix="uv_slot_"))
ts = [0.05 * k for k in range(40)]
def wiff(name, amp):
    w = wr.Writer(); blocks = [("scan", [(100 + k, 50 + k)], 1000.0 * k, 50.0 + k) for k in range(40)]
    rows = [[10 + amp * math.exp(-((j - 60) / 12) ** 2) * math.exp(-((t - 1.0) / 0.2) ** 2) for j in range(201)] for t in ts]
    w.sample(1, blocks, {"Experiment0/ExperimentHeader": wr.header(15, 30.0)}, dad=(ts, 200.0, 1.0, rows)); w.save(D, name)
wiff("uvs", 400); wiff("blankrun", 0)
# what the engine answers for row 7 (feature-uv/1, shortened to the fields the slot reads): MS apex 1.2 min, estimated delay 0.2 min, so UV time 1.0 min
UVDOC = {"schema": "feature-uv/1", "rt_ms": 1.2, "rt_uv": 1.0, "delay": {"min": 0.2, "source": "auto"}, "spectrum": {"nm": [200 + j for j in range(201)], "mau": [10.0] * 201},
         "diff": {"spectrum": {"nm": [200 + 2 * j for j in range(101)], "mau": [400.0 * math.exp(-((2 * j - 60) / 12) ** 2) for j in range(101)]}},
         "lambda_max": {"nm": 260, "mau": 410.0, "basis": "difference"}, "peak": None, "coeluting": []}
DOC = {"schema": "feature-slots/1", "id": 7, "mz": 268.1, "rt": 1.2, "output": "table.mzfeat", "slots": [
    {"slot": "uv", "state": "empty", "reason": None, "evidence": None, "source": None, "fill": {"step": None, "command": "mzlab-cli table uv"}}]}
UV = "E.panels.find(q=>q.type==='spec'&&q.uv&&q.uvslot)"
r = Run(port=8869, wd="/tmp/wd_uv_slot")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(D / f) for f in ("uvs.wiff", "uvs.wiff.scan", "blankrun.wiff", "blankrun.wiff.scan")])
        pg.click("text=Load data"); ready(pg)
        open_mzfinder(pg)
        pg.wait_for_function("!!window.TPSLOTS", timeout=60000)
        pg.evaluate("""([d, u]) => { const f0 = window.fetch; window.fetch = (q, o) => String(q).includes('api/pdauv') ? Promise.resolve(new Response(JSON.stringify(u))) : f0(q, o);
          TPSLOTS.fill(document.getElementById('tp-right'), d, {}, { query: async () => 'q', files: ['uvs.mzML', 'blankrun.mzML'] }); }""", [DOC, UVDOC])
        def show():
            pg.select_option("#tp-right [data-uv=blank]", "blankrun.mzML")
            pg.click("#tp-right [data-uv=go]")
            wait_for_js(pg, "!!document.querySelector('#tp-right [data-uv=panel]')")
        step("after «Show» the UV-Vis slot offers «Open in the UV panel»", show)
        def opens():
            pg.click("#tp-right [data-uv=panel]")
            wait_for_js(pg, f"!!({UV} && {UV}._a && {UV}._a.uvd)")
            a = pg.evaluate(f"(()=>{{const p={UV},u=p._a.uvd;return {{k: p.k, ks: p.ks, rt: u.rt, n: u.ser.length, mx: u.nm[u.y.indexOf(Math.max(...u.y))], link: p.link, name: E.files[p.k].file}}}})()")
            assert a["name"].startswith("uvs") and abs(a["rt"] - 1.0) < 0.06 and abs(a["mx"] - 260) <= 1 and a["link"] is None, a
            assert a["n"] == 3 and len(a["ks"]) == 2, a
            lab = pg.evaluate(f"{UV}._a.uvd.ser.map(s => s.label)"); assert lab[2] == "difference vs blank" and len(pg.evaluate(f"{UV}._a.uvd.ser[2].nm")) == 101, lab
            assert pg.evaluate("document.querySelector('#tp-right [data-uv=panel] + p').textContent") == ""
        step("the button opens the UV panel of the chosen file at the UV time (peak at 260 nm), the blank overlaid, the engine's difference dashed", opens)
        def delay():
            t = pg.evaluate(f"{UV}.leg2.textContent")
            assert "row #7" in t and "UV time 1.000 min = MS time 1.200 min − delay 0.200 min (estimated)" in t, t
        step("the subtitle shows the delay as the slot does", delay)
        def table():
            d = pg.evaluate(f"TDATI_P.data({UV})"); assert d["head"][0] == "nm" and len(d["rows"]) > 50, d["head"]
        step("the panel has the data table of a UV spectrum", table)
        def missing():
            pg.evaluate("""([d, u]) => TPSLOTS.fill(document.getElementById('tp-right'), d, {}, { query: async () => 'q', files: ['altro.mzML'] })""", [DOC, UVDOC])
            pg.click("#tp-right [data-uv=go]"); wait_for_js(pg, "!!document.querySelector('#tp-right [data-uv=panel]')")
            n = pg.evaluate("E.panels.filter(q=>q.uv).length"); pg.click("#tp-right [data-uv=panel]")
            wait_for_js(pg, "document.querySelector('#tp-right [data-uv=panel] + p').textContent.length > 0")
            t = pg.evaluate("document.querySelector('#tp-right [data-uv=panel] + p').textContent")
            assert "Open altro.mzML in the Data view first" in t and pg.evaluate("E.panels.filter(q=>q.uv).length") == n, t
        step("a file not open in the Data view: the slot says so and opens nothing", missing)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
