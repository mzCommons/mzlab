"""The assistant finds, downloads and searches a spectral library (`library_list`, `library_download`, `library_use`; flow/lazy/flow-llm-libraries.js). One request on files with MS2 ends with a
matched table and one question in all; a download that is stopped or fails leaves no library in the list; files without MS2 get a message and no package is asked for; then the evidence of the rows and the shortlist (`row_evidence`, `row_shortlist`). The catalogue and the
package are made here from a synthetic series, served with faults on purpose (lib_faults.py); a fake client answers with scripted turns and sends nothing.
Run from the repo root: python3 tests_e2e/e2e_llm_libraries.py [SCREENSHOT.png]"""
# covers: flow/lazy/flow-llm-libraries.js, flow/lazy/flow-llm-evidence.js, mzlab/web/libreria-prendi.js
import json, os, shutil, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
import librerie_pacchetti as lp
from lib import wait_for_js, stage, Steps
from lib_faults import FaultyServer
TAB = '#nav button[data-v="flow"]'
step = steps = Steps(); errs = []

try: import numpy  # noqa: F401
except ImportError: print("SKIP numpy is needed for the synthetic series"); sys.exit(0)
if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build the .wasm"); sys.exit(0)

NAMES = ["SIN_t0", "SIN_t10min"]
tmp = Path(tempfile.mkdtemp(prefix="llm_libraries_")); site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True, stdout=subprocess.DEVNULL)
from lib_sito import add_lib, add_wasm; add_wasm(site); add_lib(site)
from lib import build_feat; build_feat(site / "static")
subprocess.run([sys.executable, "tools/feat_synthetic.py", str(tmp / "ser"), "--only", "identita"], cwd=ROOT, check=True, capture_output=True)
subprocess.run([sys.executable, str(ROOT / "tools" / "dati_sintetici.py"), str(tmp / "data")], check=True, stdout=subprocess.DEVNULL)
FILES = [tmp / "ser" / "identita" / (n + ".mzML") for n in NAMES]; NO_MS2 = tmp / "data" / "B_FullMass-t0.mzML"

# the package: the first MS2 of the series under an invented name, cut into pieces of 512 bytes
run = tmp / "run"; run.mkdir(); shutil.copy2(FILES[1], run)
PLAN = {"format": "mzflow/2", "inputs": [{"name": FILES[1].name, "sha256": "", "type": "mzml"}], "steps": [{"id": "s", "step": "spectra.ms2@1", "in": {"source": ["file:" + FILES[1].name]}}]}
(run / "p.json").write_text(json.dumps(PLAN))
CARGO = ["cargo", "run", "--release", "-q", "-p"]
subprocess.run([*CARGO, "mzlab-cli", "--", "flow", "run", str(run / "p.json"), "--in", str(run), "--out", str(run / "out")], cwd=ROOT, check=True, capture_output=True)
block = (run / "out" / "s.mgf").read_text().split("BEGIN IONS")[1].split("END IONS")[0].strip().splitlines()
prec = next(x for x in block if x.startswith("PEPMASS=")).split("=")[1].split()[0]; peaks = [x.split()[:2] for x in block if "=" not in x]
(run / "x.msp").write_text(f"Name: Quillfeather acid\nPrecursorMZ: {prec}\nPrecursor_type: [M+H]+\nIon_mode: Positive\nInChIKey: AAAAAAAAAAAAAA-UHFFFAOYSA-N\nNum Peaks: {len(peaks)}\n" + "\n".join("\t".join(p) for p in peaks) + "\n\n")
subprocess.run([*CARGO, "mzlab-lib", "--example", "build", "--", str(run / "x.msp"), str(run / "x.mzlib")], cwd=ROOT, check=True, capture_output=True)
OUT = site / "static" / "librerie"; shutil.rmtree(OUT, ignore_errors=True); OUT.mkdir(); lp.PIECE = 512
def package(ident, name, pol, **more):
    return {**lp.entry(ident, name, pol, "1", "Test", "https://example.org", "CC0", {"CC0": 1}, {"Test": 1}, run / "x.mzlib", OUT, "Test"), "description": "Invented spectra.", **more}
CATALOG = [package("syn-pos", "Invented ESI+", 1), package("syn-neg", "Invented ESI-", -1), package("syn-odd", "Invented names", 1, optional=True, caution="wrong_names")]
(OUT / "catalogo.json").write_text(json.dumps({"format": "libraries/2", "piece": lp.PIECE, "libraries": CATALOG, "external": []}))
LAST = CATALOG[0]["pieces"][-1]["file"]; assert len(CATALOG[0]["pieces"]) >= 2
srv = FaultyServer(site)

# a client that sends nothing; "#NAME" in the arguments is the id of the step NAME of the plan
CLIENT = """async ({ turns }) => {
  Object.assign(window, { __sent: [], __turns: turns });
  if (window.__client) return;
  const { SiteClient } = await import('/static/llm/llm-clienti.js'), real = window.__client = new SiteClient(), S = document.querySelector('.flx-list').__flow;
  const ids = t => JSON.stringify(t).replace(/#([a-z0-9.]+)/g, (_, n) => (S.plan.steps.find(s => s.step.split('@')[0] === n) || { id: 'none' }).id);
  window.MZLAB_LLM = { client: { needsKey: async () => false, providers: () => real.providers(), stop() {}, close() {},
    send: async (conv, sink) => { __sent.push(JSON.stringify(await real.request(conv)));
      const t = __turns.shift();
      if (!t) return [{ ev: 'text_delta', text: 'Done.' }, { ev: 'stop', reason: 'end' }].forEach(e => sink(e));
      const id = 'c' + __sent.length + 't' + Date.now(); [{ ev: 'tool_call_start', id, name: t[0] }, { ev: 'tool_call_delta', json: ids(t[1]) }, { ev: 'tool_call_end', id }, { ev: 'stop', reason: 'tool' }].forEach(e => sink(e)); } } };
}"""
RESULTS = """() => { const b = JSON.parse(__sent[__sent.length - 1]), body = typeof b.body === 'string' ? JSON.parse(b.body) : b.body || b;
  const from = body.messages.map((m, i) => (m.role === 'user' && m.content.some(p => p.type === 'text') ? i : -1)).filter(i => i >= 0).pop();
  return body.messages.slice(from).flatMap(m => m.content.filter(p => p.type === 'tool_result')).map(p => { const t = typeof p.content === 'string' ? p.content : p.content.map(x => x.text).join(''); return { ok: !p.is_error, v: JSON.parse(t) }; }); }"""
CARD = ".flx-llm-card[aria-label='Library download']"

try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        def fresh(files, size=(1400, 1000)):
            c = b.new_context(viewport={"width": size[0], "height": size[1]}, device_scale_factor=2 if len(sys.argv) > 1 else 1); pg = c.new_page(); pg.on("pageerror", lambda e: errs.append(str(e)))
            settings = json.dumps({"on": True, "provider": "anthropic", "model": "claude-sonnet-5-6", "level": "L1", "hideNames": False})
            pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');localStorage.setItem('mzlab.llm',%s);localStorage.setItem('mzlab.llm.consensus',%s);}catch(_){}"
                               % (json.dumps(settings), json.dumps(json.dumps({"anthropic": {"classes": ["plan", "summary", "names", "peaks"]}}))))
            pg.goto(srv.url); pg.wait_for_selector("#drop", timeout=120000); stage(pg, files)
            wait_for_js(pg, "!S.opening && E.panels.some(p => p._a)", 90000)
            pg.wait_for_selector(TAB, timeout=60000); pg.click(TAB); pg.wait_for_selector("#flx-root", timeout=30000); pg.evaluate("window.FLOW.whenLate")
            pg.wait_for_selector("#flx-assistant", timeout=30000); pg.click("#flx-assistant"); wait_for_js(pg, "!!window.MZLAB_LLM_AGENT")
            return pg
        def say(pg, *turns):
            pg.evaluate(CLIENT, {"turns": [list(t) for t in turns]}); pg.fill("#flx-llm-input", "Identify the compounds"); pg.click("#flx-llm button[aria-label='Send message']")
        def ended(pg, ms=60000): wait_for_js(pg, "document.getElementById('flx-llm-stop').hidden", ms); return pg.evaluate(RESULTS)
        def libraries(pg): return pg.evaluate("async () => (await LIB.call('list')).libs.map(l => l.name)")

        pg = fresh(FILES)
        def stopped(button):
            srv.reset(); srv.plan[LAST] = lambda n: "hold"
            say(pg, ("library_list", {}), ("library_download", {}))
            card = pg.locator(CARD).last; card.wait_for(timeout=60000); wait_for_js(pg, f"[...document.querySelectorAll({json.dumps(CARD)})].pop().textContent.includes('downloading')", 30000)
            text = card.inner_text(); assert "Invented ESI+" in text and "MB" in text and "CC0" in text, text
            if len(sys.argv) > 1: pg.screenshot(path=sys.argv[1])
            card.locator("button").click() if button else pg.click("#flx-llm-stop")
            wait_for_js(pg, f"[...document.querySelectorAll({json.dumps(CARD)})].pop().textContent.includes('No library was installed')", 30000); srv.release()
            if button:
                r = ended(pg); assert not r[1]["ok"] and r[1]["v"]["error_key"] == "err.llm.lib.download" and "cancelled" in r[1]["v"]["params"]["why"], r
            else: wait_for_js(pg, "document.getElementById('flx-llm-stop').hidden", 60000)
            assert libraries(pg) == [] and card.locator("button, progress").count() == 0, libraries(pg)
        step("«Stop download» leaves no library, and the assistant is told", lambda: stopped(True))
        step("«Stop» of the assistant stops the download too", lambda: stopped(False))

        def failed():
            srv.reset(); srv.plan[LAST] = lambda n: "corrupt"
            say(pg, ("library_download", {})); r = ended(pg)
            assert not r[0]["ok"] and r[0]["v"]["params"]["downloaded"] == [] and "Invalid piece" in r[0]["v"]["params"]["why"], r
            assert libraries(pg) == []
        step("a package with a wrong piece is not installed and the reason is said", failed)

        def whole():
            srv.reset(); before = pg.locator("#flx-llm-log button[aria-label='Allow action']").count(); assert before == 0
            pg.evaluate("() => { const S = document.querySelector('.flx-list').__flow; S.plan.steps = []; S.plan.inputs = []; S.refresh(null); window.__asked = 0; }")
            say(pg, ("library_list", {}), ("library_download", {}), ("flow_add_step", {"step": "index.mzidx@1"}), ("flow_add_step", {"step": "features.detect@3"}), ("flow_add_step", {"step": "features.align@1"}),
                ("flow_add_step", {"step": "table.match@1"}), ("library_use", {"instance": "#table.match"}), ("flow_set_param", {"step": "table.match@1", "instance": "#table.match", "name": "min_shared", "value": 1}), ("flow_run", {}), ("flow_read_result", {"instance": "#table.match", "port": "hits"}))
            allow = pg.locator("#flx-llm-log button[aria-label='Allow action']"); allow.first.wait_for(timeout=60000); allow.first.click()
            r = ended(pg, 240000)
            assert all(x["ok"] for x in r) and len(r) == 10, [(i, x["v"]) for i, x in enumerate(r) if not x["ok"]] or len(r)
            first = r[0]["v"]; assert first["reason"] == "positive_only" and [x["id"] for x in first["recommended"]] == ["syn-pos"] and [("caution" in x) for x in first["others"]] == [False, True], first
            assert r[1]["v"]["downloaded"] == ["syn-pos"] and r[6]["v"]["libraries"][0]["name"] == "syn-pos.mzlib" and not r[6]["v"]["problems"], (r[1], r[6])
            assert r[8]["v"]["steps"] and set(r[8]["v"]["steps"].values()) <= {"done", "reused"}, (r[8], pg.evaluate("JSON.stringify(document.querySelector('.flx-list').__flow.plan)"), pg.inner_text("#flx-root")[:3000])
            assert "Quillfeather acid" in json.dumps(r[9]["v"]), r[9]
            assert not [k for k in srv.hits if k.startswith(("syn-neg", "syn-odd"))], srv.hits
        step("one request, one question: the library is chosen, downloaded and searched, and the table has the name", whole)

        def evidence():
            say(pg, ("table_rows", {"limit": 50}), ("flow_read_result", {"instance": "#table.match", "port": "hits"})); r = ended(pg); ids = [x["id"] for x in r[0]["v"]["top"]]; hit = int(r[1]["v"]["top"][0]["query"])
            other = next(i for i in ids if i != hit); say(pg, ("row_evidence", {"ids": [hit, other]}), ("row_shortlist", {"ids": [hit, other]})); r = ended(pg); assert all(x["ok"] for x in r), r
            one, two = r[0]["v"]["rows"]; assert one["library"]["name"] == "Quillfeather acid" and one["agreement"] == "library_only" and one["library"]["link"].endswith("#/hits/0"), one
            assert two["library"] is None and two["product"] is None and two["agreement"] is None and one["show"]["args"]["row"] == hit, two
            assert r[1]["v"]["left_out"] == [{"reason": "no_evidence", "count": 1, "rows": [{k: two[k] for k in ("id", "mz", "rt")}]}], r[1]
            card = pg.locator(".flx-llm-card[aria-label='Shortlist']"); assert "1 of 2 rows" in card.inner_text() and "1 left out" in card.inner_text(), card.inner_text()
            group = card.locator("summary", has_text="No product"); group.focus(); pg.keyboard.press("Enter"); back = card.locator(f"button[aria-label='Put back: row {other}']"); back.wait_for()
            if len(sys.argv) > 1: card.scroll_into_view_if_needed(); pg.screenshot(path=sys.argv[1].replace(".png", "-shortlist.png"))
            assert back.bounding_box()["height"] >= 24 and card.evaluate("e => e.scrollWidth <= e.clientWidth + 1"); back.focus(); pg.keyboard.press("Enter")
            wait_for_js(pg, "document.querySelector(\".flx-llm-card[aria-label='Shortlist']\").textContent.includes('2 of 2 rows')"); assert "is back in the shortlist" in card.inner_text() and card.evaluate("e => e.contains(document.activeElement)")
            say(pg, ("row_shortlist", {"ids": [hit, other]})); r = ended(pg); assert r[0]["v"]["left_out"] == [] and r[0]["v"]["kept"][1]["put_back"] == "no_evidence", "what the user put back stays"
            card.first.locator(f"button[aria-label='Leave out: row {other}']").click(); wait_for_js(pg, "document.querySelector(\".flx-llm-card[aria-label='Shortlist']\").textContent.includes('1 of 2 rows')")
            card.first.locator(f"button[aria-label='Show: row {hit}']").click(); pg.wait_for_selector("#flx-root .flx-res", timeout=30000)
        step("the evidence of a row in one record; a row left out has its reason and comes back with one key", evidence)
        pg.context.close()

        def no_ms2():
            srv.reset(); pg = fresh([NO_MS2])
            say(pg, ("library_list", {}), ("library_download", {"ids": ["syn-pos"]})); r = ended(pg)
            assert r[0]["v"]["recommended"] == [] and "no MS2" in r[0]["v"]["no_ms2"] and r[1]["v"]["error_key"] == "err.llm.lib.ms2", r
            assert srv.pieces() == 0 and pg.locator(CARD).count() == 0 and "nothing was downloaded" in pg.inner_text("#flx-llm-log")
            pg.context.close()
        step("files without MS2: a clear message and no request for a package", no_ms2)

        def sizes():
            for w, h in ((1280, 800), (1180, 820), (820, 1180)):
                srv.reset(); srv.plan[LAST] = lambda n: "hold"; pg = fresh(FILES, (w, h))
                say(pg, ("library_download", {})); card = pg.locator(CARD); card.wait_for(timeout=60000)
                box, panel, go = card.bounding_box(), pg.locator("#flx-llm").bounding_box(), card.locator("button").bounding_box()
                assert box["x"] + box["width"] <= panel["x"] + panel["width"] + 1 and go["height"] >= 24 and card.evaluate("e => e.scrollWidth <= e.clientWidth + 1"), (w, box, panel, go)
                card.locator("button").focus(); pg.keyboard.press("Enter"); srv.release(); ended(pg)
                assert card.evaluate("e => e === document.activeElement"), "the focus stays on the card when its button goes"
                pg.context.close()
        step("the card fits on desktop and tablet, and works with the keyboard", sizes)
        step("no script error", lambda: (_ for _ in ()).throw(AssertionError(errs[:3])) if errs else None)
        b.close()
finally:
    srv.close(); shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for n, r in steps: print(("PASS " if r == "ok" else "FAIL ") + n + ("" if r == "ok" else " :: " + r))
sys.exit(1 if bad else 0)
