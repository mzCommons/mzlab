"""Flow, the view of an ms2links/1 (features.ms2_link; flow/lazy/flow-views-ms2links.js): on the synthetic fixtures of crates/mzlab-feat/tests/data/ms2links the result of `mzlab-cli flow run`
opens through the run report view as tables (files, links, automatic choices); the Unlink button of one link and the link form for another row each append one decision with `ms2_decide`
of the `hr` .wasm, the decisions file is wired to the step as a plan input (S.samplesJson) and is the text `mzlab-cli spectrum link` writes for the same two decisions; `ms2_link` of the .wasm with
those decisions gives the bytes of `flow run` with the same decisions file, and the view of that result shows the link made by the user. No axe violation, targets of 24 px.
Builds the site and the .wasm of mzFinder (needs cargo, wasm-bindgen and python3: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_ms2links_ui.py"""

import json, os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

DATA = ROOT / "crates" / "mzlab-feat" / "tests" / "data" / "ms2links"
DEFAULTS = {"default_half_window": 0.6, "tol_ppm": 6, "rt_window": 0.2, "weak": 0.5, "margin_s": 0}
NAMES = ["dda.mzML", "ms2.mzML"]
def plan(decisions):
    inputs = [{"name": n, "sha256": "", "type": "mzml"} for n in NAMES] + [{"name": "table.mzfeat", "sha256": "", "type": "table"}]
    port = {"index": ["idx.index"], "table": "file:table.mzfeat"}
    if decisions:
        inputs.append({"name": "m-decisions.json", "sha256": "", "type": "report"}); port["decisions"] = "file:m-decisions.json"
    return {"format": "mzflow/2", "inputs": inputs, "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n for n in NAMES]}},
                                                               {"id": "m", "step": "features.ms2_link@1", "in": port, "params": {}}]}
def cli(*a):
    p = subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", *map(str, a)], cwd=ROOT, capture_output=True, text=True)
    assert p.returncode == 0, p.stderr
    return p.stdout
def flow_run(d, decisions=None):
    d.mkdir(); shutil.copytree(DATA, d / "in")
    if decisions is not None: (d / "in" / "m-decisions.json").write_text(decisions, encoding="utf-8")
    (d / "plan.json").write_text(json.dumps(plan(decisions is not None)))
    cli("flow", "run", d / "plan.json", "--in", d / "in", "--out", d / "out")
    return d / "out"

tmp = Path(tempfile.mkdtemp(prefix="flow_ms2links_ui_"))
site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", env)
first = flow_run(tmp / "a")
BASE_TEXT = (first / "m.json").read_text(encoding="utf-8")
data = site / "static" / "dati_flow_ms2links"; data.mkdir()
for n in NAMES: shutil.copy2(first / ("idx-" + n.replace(".mzML", "") + ".mzidx"), data / (n.replace(".mzML", "") + ".mzidx"))
shutil.copy2(DATA / "table.mzfeat", data / "table.mzfeat")

PUT = """async () => {
  let d = await navigator.storage.getDirectory();
  for (const p of ["mzlab", "idx"]) d = await d.getDirectoryHandle(p, { create: true });
  for (const n of ["dda", "ms2"]) { const w = await (await d.getFileHandle(n + ".mzidx", { create: true })).createWritable(); await (await fetch("static/dati_flow_ms2links/" + n + ".mzidx")).body.pipeTo(w); }
}"""
SET = """(plan) => { const S = document.querySelector('.flx-list').__flow; S.plan.inputs = plan.inputs; S.plan.steps = plan.steps; S.samplesJson = {}; }"""
VIEW = """async (text) => {
  document.getElementById('lkview')?.remove();
  const host = document.createElement('div'); host.id = 'lkview'; host.className = 'flx'; document.body.append(host);
  await FLOW.VIEWS.find(v => v.id === 'corsa').open(host, { type: 'report', label: 'm.json', text: async () => text });
}"""
STATE = """() => { const S = document.querySelector('.flx-list').__flow, m = S.plan.steps.find(s => s.id === 'm'), i = S.plan.inputs.find(x => x.name === 'm-decisions.json');
  return { port: m.in.decisions || null, text: (S.samplesJson || {})['m-decisions.json'] || null, sha: i ? i.sha256 : null }; }"""
LINK = """async ([text, params]) => {
  const p = await FLOW.runners.web.kit.getPool(), table = new Uint8Array(await (await fetch('static/dati_flow_ms2links/table.mzfeat')).arrayBuffer());
  return (await p.ident('proofs', 'ms2_link', { paths: ['mzlab/idx/dda.mzidx', 'mzlab/idx/ms2.mzidx'], names: JSON.stringify(['dda.mzML', 'ms2.mzML']), table, decisions: new TextEncoder().encode(text), params }, true)).text;
}"""
AXE = lib.axe_path()
PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
errs = []
URL = f"http://127.0.0.1:{PORT}/"
for _ in range(100):
    try: urllib.request.urlopen(URL, timeout=2); break
    except OSError: threading.Event().wait(0.2)
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page()
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.on("pageerror", lambda e: errs.append(str(e) + " " + str(getattr(e, "stack", ""))[:400]))
        pg.on("console", lambda m: errs.append(m.text) if m.type == "error" and "GL Driver" not in m.text else None)
        pg.goto(URL); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_function("window.QTOOLS", timeout=120000)
        pg.evaluate(PUT)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
        pg.wait_for_function("window.FLOW && FLOW.openMs2Links && FLOW.runners && FLOW.runners.web && document.querySelector('.flx-list') && document.querySelector('.flx-list').__flow", timeout=120000)
        pg.evaluate(SET, plan(False))

        def view():
            pg.evaluate(VIEW, BASE_TEXT)
            pg.wait_for_selector('#lkview [data-ms2links="links"] tbody tr', timeout=20000)
            n = pg.locator('#lkview [data-ms2links="links"] tbody tr').count(); assert n == len(json.loads(BASE_TEXT)["links"]), n
            for t in ("files", "log", "form"): assert pg.locator(f'#lkview [data-ms2links="{t}"]').count() == 1, t
            small = pg.evaluate("[...document.querySelectorAll('#lkview button, #lkview input, #lkview select')].filter(b => { const r = b.getBoundingClientRect(); return r.width < 24 || r.height < 24; }).map(b => (b.getAttribute('aria-label') || b.outerHTML.slice(0, 60)) + ' ' + Math.round(b.getBoundingClientRect().width) + 'x' + Math.round(b.getBoundingClientRect().height))"); assert not small, small
            if AXE:
                pg.add_script_tag(path=AXE)
                v = pg.evaluate("axe.run('#lkview', {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.impact]))"); assert not v, v
        step("the ms2links/1 of flow run opens as tables of files, links and automatic choices with a link form; targets of 24 px; no serious axe violation", view)

        got = {}
        def decide():
            link = next(l for l in json.loads(BASE_TEXT)["links"] if l["by"] == "auto")
            pg.click(f'#lkview [data-unlink="{link["row"]}|{link["file"]}|{link["ce"]}"]')
            pg.wait_for_function("() => (document.querySelector('.flx-list').__flow.samplesJson || {})['m-decisions.json']", timeout=20000)
            s = pg.evaluate(STATE); assert s["port"] == "file:m-decisions.json" and len(s["sha"]) == 64, s
            one = s["text"]
            pg.fill('#lkview [data-link="row"]', "3"); pg.select_option('#lkview [data-link="file"]', "ms2.mzML"); pg.fill('#lkview [data-link="precursor"]', "400.4")
            pg.fill('#lkview [data-link="ce"]', "15"); pg.fill('#lkview [data-link="note"]', "checked by eye"); pg.click('#lkview [data-link="go"]')
            pg.wait_for_function("((document.querySelector('.flx-list').__flow.samplesJson || {})['m-decisions.json'] || '').includes('checked by eye')", timeout=20000)
            s = pg.evaluate(STATE)
            (tmp / "base.json").write_text(BASE_TEXT, encoding="utf-8")
            ce = [] if link["ce"] is None else ["--ce", str(link["ce"])]
            cli("spectrum", "link", tmp / "base.json", "--unlink", "--row", link["row"], "--file", link["file"], "--precursor", repr(link["precursor"]), *ce, "--out", tmp / "d1.json")
            cli("spectrum", "link", tmp / "d1.json", "--row", "3", "--file", "ms2.mzML", "--precursor", "400.4", "--ce", "15", "--note", "checked by eye", "--out", tmp / "d2.json")
            assert (tmp / "d1.json").read_text(encoding="utf-8") == one, (one, (tmp / "d1.json").read_text())
            assert (tmp / "d2.json").read_text(encoding="utf-8") == s["text"], (s["text"], (tmp / "d2.json").read_text())
            got["dec"] = s["text"]
        step("Unlink and the link form each append one decision (ms2_decide), wired to the step as a plan input: the text of mzlab-cli spectrum link", decide)

        def rerun():
            assert "dec" in got, "no decisions"
            nat = (flow_run(tmp / "b", got["dec"]) / "m.json").read_text(encoding="utf-8")
            web = pg.evaluate(LINK, [got["dec"], json.dumps(DEFAULTS)])
            assert web == nat and len(nat) > 100, ("first difference at", next((i for i, (x, y) in enumerate(zip(nat, web)) if x != y), None), nat[:300], web[:300])
            doc = json.loads(nat); assert any(l["by"] == "user" for l in doc["links"]) and len(doc["decisions"]) == 2, doc["decisions"]
            pg.evaluate(VIEW, web)
            pg.wait_for_selector('#lkview [data-ms2links="decisions"] tbody tr', timeout=20000)
            assert pg.locator('#lkview [data-ms2links="decisions"] tbody tr').count() == 2
        step("ms2_link of the .wasm with those decisions gives the bytes of flow run with the same decisions file; the view lists the user link and both decisions", rerun)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
