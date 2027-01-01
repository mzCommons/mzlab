"""Flow «This browser» with tp.fragscan (flow/lazy/flow-web-fragscan.js): on the synthetic Orbitrap DDA file open in Data, the step asks `api/rawms2?op=parent` (the .wasm raw) with the parent ion
m/z of `tp_parent_mz` (the hr .wasm), finds the groups of scans that hold the ions of the scan of another precursor, with the chance control at 0; the card «Parent ions in MS2» under the node
lists them at 1600, 1024 and 820 px without a horizontal scroll of the page, and a `reference` run (`api/rawms2?op=seen`) takes its own scans out of the search. Needs the site and the .wasm of mzFinder (tools/prepara_sito.py,
tools/build_feat_wasm.sh). Run from the repo root: python3 tests_e2e/e2e_flow_fragscan.py"""
import json, os, shutil, subprocess, sys, tempfile
from pathlib import Path
sys.path.insert(0, __import__("os").path.dirname(__import__("os").path.abspath(__file__)))
from lib import *
from lib_flow import template
from lib_hr import synth, load

step = steps = Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)
# the site with the .wasm of mzFinder (the engine of this step is in them): a copy of its own, as the other tests of the Flow page that need them
tmp = Path(tempfile.mkdtemp(prefix="flow_fragscan_")); site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
build_feat(site / "static", env)

D = synth("flowfragscan")
NAME = "HR_DDA-Exploris-t30.mzML"
# the same run read twice under another name: every product is in both files
NAME2 = "HR_DDA-Exploris-t60.mzML"
shutil.copy(D / NAME, D / NAME2)
# five ions of the MS2 scan of the precursor 305.0699 of the synthetic file (invented numbers): the parent is the invented C14H13F4N3O2S, so that precursor is a product that keeps them all
IONS = "127.276,173.2541,202.823,239.137,269.2857"
PARENT = json.dumps({"formula": "C14H13F4N3O2S", "adduct": "[M+H]+"})
def plan(extra=None, ions=IONS):
    ins = {"source": ["file:" + NAME], "parent": "file:parent.json", **(extra or {})}
    inputs = [{"name": NAME, "sha256": "", "type": "mzml"}, {"name": "parent.json", "sha256": "", "type": "structure"}]
    if extra and "reference" in extra: inputs.append({"name": "before.mzML", "sha256": "", "type": "mzml"})
    if extra and "table" in extra: inputs.append({"name": "infusion.mzfeat", "sha256": "", "type": "table"})
    return {"format": "mzflow/2", "inputs": inputs, "steps": [{"id": "fs", "step": "tp.fragscan@1", "in": ins, "params": {"ions": ions}}]}
SET = """([plan, parent]) => { const S = document.querySelector('.flx-list').__flow; S.plan.inputs = plan.inputs; S.plan.steps = plan.steps; S.parents = Object.assign(S.parents || {}, { 'parent.json': parent }); S.redraw(); }"""
RUN = """async () => {
  const S = document.querySelector('.flx-list').__flow, ev = [];
  try { const r = await FLOW.runners.web.run(S, { onEvent: e => ev.push([e.passo, e.stato]) }); return { ev, files: r.files.map(f => [f.name, f.text]) }; } catch (e) { return { ev, err: e.key || String(e) }; }
}"""
r = Run(port=8992, wd="/tmp/wd_flowfragscan", site=site)
try:
    with sync_playwright() as p:
        pg = r.page(p); errs = []; pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.evaluate("localStorage.setItem('mzlab.admin','1')"); pg.reload(); pg.wait_for_selector("#drop", timeout=120000)
        wait_for_js(pg, "document.getElementById('pick').onchange !== null", 120000)
        load(pg, [D / NAME, D / NAME2], 6000, 2)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
        pg.wait_for_function("window.FLOW && FLOW.runners && FLOW.runners.web", timeout=120000)
        template(pg, "msn")
        wait_for_js(pg, "document.querySelector('.flx-list') && document.querySelector('.flx-list').__flow && document.querySelector('.flx-list').__flow.plan.steps.length === 3")
        got = {}
        def runs():
            pg.evaluate(SET, [plan(), PARENT])
            got["r"] = x = pg.evaluate(RUN)
            assert x.get("err") is None, x
            assert [e[1] for e in x["ev"]][0] == "waiting" and x["ev"][-1][1] == "done", x["ev"]
            got["doc"] = json.loads(dict(x["files"])["fs.json"])
        step("the step runs in the browser on the open file and writes the document of the route", runs)
        def groups():
            d = got["doc"]
            assert d["schema"] == "raw-ms2/1" and d["query"]["parent"] == 364.073737, d["query"]
            assert len(d["rows"]) >= 1 and all(abs(r["precursor_mz"] - 305.07) < 0.01 and r["n_kept"] >= 3 for r in d["rows"]), d["rows"]
            c = d["files"][0]["control"]
            assert len(c["groups_found"]) == 15 and c["max"] == 0, c
        step("it finds the groups of the product and the control gives no group by chance", groups)
        def card():
            pg.click('.fln:has-text("Parent ions in MS")'); pg.wait_for_selector(".fl-fragscan-box:not([hidden])", timeout=30000)
            t = pg.inner_text(".fl-fragscan")
            assert "Evidence only" in t and "chance gives 0 on average and 0 at most" in t, t
            # the first table is the groups (a plan with two files open reads both: the second table is the groups they share)
            assert pg.locator(".fl-fragscan table").first.locator("tbody tr").count() == len(got["doc"]["rows"])
        step("the card lists the groups with the chance level beside them", card)
        def widths():
            for w, h in [(1600, 1000), (1024, 900), (820, 1000)]:
                pg.set_viewport_size({"width": w, "height": h}); wait_for_js(pg, f"window.innerWidth === {w}")
                m = pg.evaluate("""() => { const b = document.querySelector('.fl-fragscan-box'), r = b.getBoundingClientRect(); return { doc: document.documentElement.scrollWidth, inner: innerWidth, right: r.right, left: r.left }; }""")
                assert m["doc"] <= m["inner"] and m["left"] >= 0 and m["right"] <= m["inner"], (w, m)
        step("the card stays inside the window at 1600, 1024 and 820 px", widths)
        def reference():
            # the run before the treatment is the same file here: every scan it fragmented is known, so nothing is left to find
            pg.evaluate(SET, [plan({"reference": "file:" + NAME}), PARENT])
            x = pg.evaluate(RUN)
            assert x.get("err") is None and x["ev"][-1][1] == "done", x
            d = json.loads(dict(x["files"])["fs.json"])
            s = d["summary"][0]
            assert d["rows"] == [] and s["n_skipped_reference"] >= 100 and s["n_searched"] == 0, s
        step("the scans of the run before the treatment are taken out of the search", reference)
        def together():
            # two files: the groups they share, with the chance level of that count (the route `op=union`, the .wasm raw)
            # a chance limit a little higher than the default: another job, not the one of the first step that the scheduler reuses (the found groups are far under both)
            p2 = plan(); p2["steps"][0]["params"]["alpha"] = 2e-6; p2["inputs"].append({"name": NAME2, "sha256": "", "type": "mzml"}); p2["steps"][0]["in"]["source"].append("file:" + NAME2)
            pg.evaluate(SET, [p2, PARENT])
            x = pg.evaluate(RUN)
            assert x.get("err") is None and x["ev"][-1][1] == "done", x
            d = json.loads(dict(x["files"])["fs.json"])
            u = d["union"]
            assert u["n_files"] == 2 and len(u["control"]["in_files"]) == 15, u
            n = len(d["rows"]) // 2
            assert n >= 1 and u["summary"]["n_groups"] == n and u["summary"]["n_in_files"] == n, (n, u["summary"])
            assert all(r["n_files"] == 2 and r["files"] == [0, 1] for r in u["rows"]), u["rows"]
            pg.wait_for_function("document.querySelector('.fl-fragscan') && /groups are in 2 files or more/.test(document.querySelector('.fl-fragscan').innerText)", timeout=30000)
        step("two files put their groups together and the card gives the chance level of that count", together)
        def infusion():
            # no ions written and a table wired: the ions are the peaks of the MS2 of the parent in an invented infusion (the table of a tp.link is stood in for by a file with that block; the .wasm reads it for real)
            import base64
            b64 = base64.b64encode((ROOT / "tests" / "data" / "fragscan" / "infusion.mzfeat").read_bytes()).decode()
            pg.evaluate("b64 => { FLOW.webTp.tableOf = async () => ({ bytes: Uint8Array.from(atob(b64), c => c.charCodeAt(0)), key: 'infusion-table' }); }", b64)
            pg.evaluate(SET, [plan({"table": "file:infusion.mzfeat"}, ""), PARENT])
            x = pg.evaluate(RUN)
            assert x.get("err") is None and x["ev"][-1][1] == "done", x
            d = json.loads(dict(x["files"])["fs.json"])
            assert d["query"]["ions"] == IONS, d["query"]
            assert len(d["rows"]) == len(got["doc"]["rows"]) >= 1, d["rows"]
            pg.wait_for_function("document.querySelector('.fl-fragscan') && /Ions taken from the MS2 of the parent in its infusion/.test(document.querySelector('.fl-fragscan').innerText)", timeout=30000)
            # the plan with the ions written does not say it
            pg.evaluate(SET, [plan(), PARENT]); pg.evaluate(RUN)
            pg.wait_for_function("document.querySelector('.fl-fragscan') && !/in its infusion/.test(document.querySelector('.fl-fragscan').innerText)", timeout=30000)
        step("with no ions written the step takes them from the infusion and the card says so", infusion)
        def where():
            # the drawing of a group: the parent with the zones its ions place (a SMILES whose pieces the ions below are; the engine of the Structure column)
            doc = {"rows": [{"rt": 8.8, "precursor_mz": 150.1, "delta": -14.0157, "ions": [{"ion": 58.0651, "kind": "shifted"}, {"ion": 77.0386, "kind": "kept"}, {"ion": 91.0542, "kind": "kept"}, {"ion": 105.0699, "kind": "kept"}]}]}
            n = pg.evaluate("""async doc => { const host = document.createElement('div'); host.dataset.key = 'k'; document.body.append(host);
                await FLOW.webFragscan.parts(doc, host, { smiles: 'CN(C)CCc1ccccc1', positive: true }, 'k');
                return { figures: host.querySelectorAll('.fl-fragscan-part svg').length, marks: host.querySelectorAll('.fl-fragscan-part .tp-piece, .fl-fragscan-part .tp-site').length, key: host.querySelectorAll('.tp-key').length }; }""", doc)
            assert n["figures"] == 1 and n["marks"] >= 1 and n["key"] == 1, n
        step("the parent is drawn with the zones the ions of a group place", where)
        step("no page errors", lambda: (_ for _ in ()).throw(AssertionError(errs[:3])) if errs else None)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
shutil.rmtree(tmp, ignore_errors=True)
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
