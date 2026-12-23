"""Flow canvas with files that hold full scan and MS2 (#7521, FLOW-CANVAS-DDA-SAMPLES and FLOW-CANVAS-RAW-KEYS): Data lists such a file as two parts, the sample list of a plan has it once, with the
role set in Data, so «Keep reliable rows» runs on it; an error of the engine is a sentence on the canvas, not its key. The files are the anonymous high-resolution examples of the site.
Needs the site (python3 tools/prepara_sito.py). Run from the repo root: python3 tests_e2e/e2e_flow_dda_samples.py"""
import sys
sys.path.insert(0, __import__("os").path.dirname(__import__("os").path.abspath(__file__)))
from lib import *

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:400]))

NAMES = ["HRMS-0min.mzML", "HRMS-10min.mzML"]
# the template «Blank-corrected table» (it ends with «Keep reliable rows», blank ratio 3), and its sample list added by the button of the canvas («Add sample list from Data»)
PLAN = """async () => {
  const S = document.querySelector('.flx-list').__flow, p = FLOW.templatePlan(S.reg, FLOW.TEMPLATES.find(t => t.id === 'blankfree'));
  S.plan.inputs = p.inputs; S.plan.steps = p.steps; S.samples = {};
  const f = FLOW.findStep(S.plan, 'table.filter');
  for (const i of S.plan.inputs.filter(i => i.type === 'samples')) FLOW.removeInput(S.plan, i.name);
  const fix = FLOW.friendly(S, { key: 'err.flow.port.missing', instance: f.id, port: 'samples', params: { port: 'samples' } }).fix; fix.run();
  while (!S.plan.inputs.some(i => i.type === 'samples' && i.sha256)) await new Promise(r => setTimeout(r, 50));
  return { label: fix.label, samples: Object.values(S.samples)[0].samples.map(s => [s.file, s.kind]) };
}"""
RUN = """async () => {
  const S = document.querySelector('.flx-list').__flow;
  try { await FLOW.runners.web.run(S); return null; } catch (e) { return { key: e.key, text: FLOW.message({ key: e.key, params: e.params }) }; }
}"""

r = Run(port=8984, wd="/tmp/wd_flowdda")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.wait_for_selector("#drop", timeout=120000)
        pg.set_input_files("#pick", [str(ROOT / "mzlab/web/esempi" / n) for n in NAMES])
        wait_for_js(pg, "typeof E !== 'undefined' && E.files.filter(f => !f._pre).length === 4 && !E.pending.length", 180000)
        parts = pg.evaluate("E.files.map(f => f.file)")
        assert all("#MS" in x for x in parts), parts
        pg.click('#nav button[data-v="flow"]'); wait_for_js(pg, "window.FLOW && FLOW.runners && FLOW.runners.web && document.querySelector('.flx-list')?.__flow", 120000)
        wait_for_js(pg, "document.querySelector('.flx-list').__flow.plan.steps.some(s => s.step.startsWith('tp.'))", 120000)      # the canvas has taken the plan of the page

        def sentences():
            said = pg.evaluate("['error.filterNoBlank', 'error.badSamples'].map(key => FLOW.message({ key })).concat(FLOW.message({ key: 'error.qc.tooFew', params: { have: 1 } }))")
            assert "at least one blank" in said[0] and "sample table" in said[1] and "more QC injections than the 1" in said[2], said
        step("an error of the engine is the sentence of the catalogue", sentences)

        def once():
            a = pg.evaluate(PLAN)
            assert a == {"label": "Add sample list from Data", "samples": [[n, "sample"] for n in NAMES]}, a
            grid = pg.evaluate("FLOW.openFiles().map(f => [f.file, f.ms1 > 0 && f.ms2 > 0])")
            assert grid == [[n, True] for n in NAMES], grid
        step("«Add sample list from Data» has each file once, with the scans of both parts", once)

        def no_blank():
            a = pg.evaluate(RUN)
            assert a and a["key"] == "error.filterNoBlank" and "blank" in a["text"], a
            pg.click("#flx-run"); pg.click('.fl-cli button:has-text("this browser")')
            wait_for_js(pg, "document.querySelector('.fl-cli').innerText.includes('at least one blank')", 120000)
            assert "error.filterNoBlank" not in pg.inner_text("body")
        step("with no blank the filter stops and the canvas says it in words", no_blank)

        def with_blank():
            # the role is set on one part, as the user does in Data
            pg.evaluate("n => { E.files.find(f => f.file === n + '#MS2').role = 'blank'; }", NAMES[0])
            a = pg.evaluate(PLAN)
            assert a["samples"] == [[NAMES[0], "blank"], [NAMES[1], "sample"]], a
            assert (e := pg.evaluate(RUN)) is None, e
        step("with a blank the filter runs on the two files (it stopped on error.badSamples)", with_blank)
        step("no errors in the page", lambda: [][:0] if not [e for e in r.errs if e[0] == "pageerror"] else (_ for _ in ()).throw(AssertionError(r.errs[:4])))
finally:
    r.close()
print("\n--- STEPS"); [print("  ", s) for s in steps]
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
