"""«Propose structures» in the Structure slot of a feature (TP_Mine/lazy/struct-ai.js, llm/llm-one.js, docs/agenti/llm-structures.md). The panel is mounted by hand in #tp-right of the
built site (administrator mode, assistant on with a consent) with the synthetic card of tests/dati/structure_proposal.json and the real molkit .wasm. The answer comes from the
recording crates/mzlab-llm/tests/data/structures.jsonl played STRICT, so the request of the page is the byte-for-byte request of the Rust test `one_call`. Checks: no button with the
assistant off; the card shown before anything is sent is the task's card; one call per click (a second click finds the recording empty); the checked proposals (formula, ions,
check, the dropped `level` in the notes); Accept never sets a level and never replaces the chemist's structure without a second explicit click; Discard; the log `llmlog/1`;
no request outside the site; axe. Run from the repo root: python3 tests_e2e/e2e_struct_ai.py"""
# covers: TP_Mine/lazy/struct-ai, mzlab/web/llm/llm-one, TP_Mine/js/45_tabui_decisioni, crates/mzlab-llm/tests/data/structures
import json, os, socket, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(HERE)); import lib  # noqa: F401,E402  (patches wait_for_function for the CSP)
from lib import open_mzfinder, one_load, free_port, axe_path  # noqa: E402

steps = []; errs = []; reqs = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:700]))

FX = json.loads((ROOT / "tests" / "dati" / "structure_proposal.json").read_text(encoding="utf-8"))
RECORDING = (ROOT / "crates" / "mzlab-llm" / "tests" / "data" / "structures.jsonl").read_text(encoding="utf-8")
tmp = Path(tempfile.mkdtemp(prefix="struct_ai_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(tmp / "site")], check=True, capture_output=True)
from lib_sito import add_wasm  # noqa: E402
add_wasm(tmp / "site")
man = tmp / "site" / "static" / "wasm-feat" / "manifest.json"
if not man.exists() or not {"llm", "molkit"} <= set(json.loads(man.read_text(encoding="utf-8"))):
    # the CI builds both modules: there a missing one is a failure, on a machine without them the test cannot run
    print("FAIL" if os.environ.get("CI") else "SKIP", "the llm and molkit modules are missing from site/static/wasm-feat (tools/build_feat_wasm.sh site/static)")
    sys.exit(1 if os.environ.get("CI") else 0)
PORT = free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(tmp / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass
AXE = axe_path()
SERIES = {"files": ["s1.mzML", "s2.mzML"], "formula": "C6H6"}; RK = "95.05@5.40"
SETTINGS = json.dumps({"on": True, "provider": "anthropic", "model": "claude-sonnet-5-5", "level": "L0", "l2max": 5})
CONSENT = json.dumps({"anthropic": {"classes": ["plan", "summary", "names"]}})
# the panel in a host of its own: the session's two functions are the real molkit .wasm and the docs of the fixture
MOUNT = """async ([req, series, rk]) => {
  const host = document.querySelector('#tp-right'); host.innerHTML = '<section id="ai-host"></section>';
  await window.TPLAZY.load('struct-ai.js');
  return window.TPSTRUCTAI.mount(document.querySelector('#ai-host'), { id: 7, parent: req.parent, docs: async () => JSON.stringify(req.docs),
    structure: async (k, r) => (await window.PIPEQC.engine(window.QTOOLS.ctx.base, 'molkit'))[k](r), series, rk });
}"""
BTN = "#ai-host [data-ai={}]"

try:
    with sync_playwright() as p:
        b = p.chromium.launch(); ctx = b.new_context(viewport={"width": 1200, "height": 900}, reduced_motion="reduce", accept_downloads=True); pg = ctx.new_page()
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.admin','1');"
                           "localStorage.setItem('mzlab.llm',%s);localStorage.setItem('mzlab.llm.consensus',%s);}catch(_){}" % (json.dumps(SETTINGS), json.dumps(CONSENT)))
        pg.on("pageerror", lambda e: errs.append(str(e))); pg.on("request", lambda r: reqs.append(r.url))
        one_load(pg); pg.goto(f"http://127.0.0.1:{PORT}/"); open_mzfinder(pg)
        pg.wait_for_function("!!window.TPDEC && !!window.PIPEQC && !!window.TPMOL", timeout=120000)
        pg.set_default_timeout(60000)
        dec = lambda: pg.evaluate("([s, k]) => ({ level: TPDEC.get(s, k), structure: TPDEC.structure(s, k) })", [SERIES, RK])

        def off():
            pg.evaluate("() => localStorage.setItem('mzlab.llm', JSON.stringify({ on: false, provider: 'anthropic' }))")
            assert pg.evaluate(MOUNT, [FX["task_request"], SERIES, RK]) is False
            assert pg.locator(BTN.format("open")).count() == 0
            pg.evaluate("s => localStorage.setItem('mzlab.llm', s)", SETTINGS)
        step("assistant off: no «Propose structures»", off)

        def card():
            pg.evaluate("rec => import('/static/llm/llm-one.js').then(() => window.MZLAB_LLM_ONE.replay(rec, true))", RECORDING)
            assert pg.evaluate(MOUNT, [FX["task_request"], SERIES, RK]) is True
            before = len(reqs)
            pg.click(BTN.format("open"))
            pg.wait_for_selector(BTN.format("card"))
            assert pg.inner_text(BTN.format("card")) == json.loads(FX["task"])["card"], pg.inner_text(BTN.format("card"))
            assert "Nothing has been sent yet." in pg.inner_text("#ai-host [role=status]")
            assert not any("/llm/" in u for u in reqs[before:]), reqs[before:]      # the card needs no assistant module: nothing of llm/ before «Send»
        step("the card is shown before anything is sent, and it is the task's card", card)

        def send():
            # the chemist's own structure and level are there before the assistant answers
            pg.evaluate("([s, k]) => { TPDEC.set(s, k, 'nottp', 'mine'); TPDEC.setStructure(s, k, { smiles: 'CCO', name: 'my guess', from: 'user' }); }", [SERIES, RK])
            pg.click(BTN.format("send"))
            pg.wait_for_function("() => !document.querySelector('#ai-host [data-ai=send]').disabled")
            assert pg.locator("#ai-host [data-ai=proposal]").count(), pg.inner_text("#ai-host [role=status]")
            ps = pg.evaluate("() => [...document.querySelectorAll('#ai-host [data-ai=proposal]')].map(e => [e.dataset.n, e.innerText, e.querySelector('[data-ai=accept]').disabled])")
            assert len(ps) == 2, ps
            assert "phenol" in ps[0][1] and "C6H6O" in ps[0][1] and "[M+H]+" in ps[0][1] and "\t-0.4" in ps[0][1] and "✓ the structure reads" in ps[0][1] and not ps[0][2], ps[0]
            assert "No formula" in ps[1][1] and ps[1][2], ps[1]
            pg.wait_for_function("() => !!document.querySelector('#ai-host [data-ai=proposal][data-n=\\'1\\'] .tpai-svg svg')")
            pic = pg.evaluate("() => { const s = document.querySelector('#ai-host [data-ai=proposal][data-n=\\'1\\'] .tpai-svg svg'); return [s.getAttribute('aria-label'), s.querySelector('title').textContent, s.querySelectorAll('.mz-parentesi').length]; }")
            assert pic[0] == pic[1] == "Proposal 1: phenol" and pic[2] == 0, f"the proposal is drawn bare and named after itself: {pic}"
            assert "level dropped" in pg.text_content("#ai-host [data-ai=choices]")
            assert "level" not in pg.evaluate("() => document.querySelector('#ai-host [data-ai=list]').innerText.toLowerCase().replace(/the level (stays|is unchanged)[^.]*/g, '').replace(/level dropped[^\\n]*/g, '')")
        step("Send: the strict recording answers, the checked proposals are shown with their evidence", send)

        def accept():
            first = BTN.format("proposal") + "[data-n='1'] [data-ai=accept]"
            pg.click(first)
            d = dec(); assert d["structure"]["smiles"] == "CCO" and d["level"] == {"level": "nottp", "note": "mine"}, d
            assert pg.inner_text(first) == "Replace mine"
            pg.click(first)
            d = dec(); assert d["structure"] == {"smiles": "Oc1ccccc1", "name": "phenol", "by": "user", "from": "assistant"} and d["level"] == {"level": "nottp", "note": "mine"}, d
            assert pg.get_attribute(BTN.format("proposal") + "[data-n='1']", "data-state") == "accepted"
        step("Accept: never a level, and the chemist's structure is replaced only by a second explicit click", accept)

        def discard():
            pg.click(BTN.format("proposal") + "[data-n='2'] [data-ai=discard]")
            assert pg.get_attribute(BTN.format("proposal") + "[data-n='2']", "data-state") == "discarded"
            assert pg.is_disabled(BTN.format("proposal") + "[data-n='2'] [data-ai=edit]")
        step("Discard sets a proposal aside", discard)

        def once():
            pg.click(BTN.format("send"))
            pg.wait_for_function("() => /recording has no more turns/.test(document.querySelector('#ai-host [role=status]').textContent)")
            with pg.expect_download() as dl: pg.click(BTN.format("log"))
            log = [json.loads(x) for x in Path(dl.value.path()).read_text(encoding="utf-8").splitlines() if x]
            subs = [x for x in log if x.get("ev") == "sub"]
            assert len(subs) == 2 and all(x["role"] == "structures" and x["schema"] == "llmlog/1" for x in subs), subs
            assert any(x.get("ev") == "text_delta" for x in log) and any(x.get("ev") == "error" and x.get("key") == "err.llm.replay.exhausted" for x in log), log
        step("one call per click, every call and event in the log llmlog/1", once)

        def offsite():
            out = [u for u in reqs if not u.startswith(f"http://127.0.0.1:{PORT}/") and not u.startswith(("blob:", "data:"))]
            assert not out, out
        step("no request leaves the site", offsite)

        def axe():
            pg.add_script_tag(path=str(AXE))
            v = pg.evaluate("axe.run('#ai-host', {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(x => ['serious','critical'].includes(x.impact)).map(x => [x.id, x.nodes.length, x.nodes.slice(0, 2).map(n => n.target.join(' ') + ' ' + (n.failureSummary || '').slice(0, 120))]))")
            assert not v, v
        step("axe: no serious or critical violation in the panel", axe)
        step("no page error", lambda: (_ for _ in ()).throw(AssertionError(errs[:3])) if errs else None)
        b.close()
finally:
    srv.terminate()
for s in steps: print(" ", s)
sys.exit(1 if not steps or any(s[1] != "ok" for s in steps) else 0)
