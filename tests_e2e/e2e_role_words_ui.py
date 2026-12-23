"""Role words of a lab in the sample metadata table: the words typed per role are posted as `roles` of the samples `model` op (the lazy .wasm
`search`), the matched files take the role, the evidence marks the word in each name, a bad word shows the engine's error, and the words are
kept in the notebook across a reload. Synthetic files with invented names."""
# covers: mzlab/web/samples-table.js, mzlab/web/samples-words.js, mzlab/web/rust-rolewords.js
import sys, os, shutil, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import synth
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_role_words_ui.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
NAMES = ["S_dc_t30min", "S_t30min", "S_DK_t60min", "S_ref"]
tmp = Path(tempfile.mkdtemp(prefix="rw_"))
paths = []
for k, n in enumerate(NAMES):
    p = tmp / f"{n}.mzML"; synth.write_full(p, 5 * k, seed=k); paths.append(str(p))
KINDS = "Object.fromEntries(E.files.filter(f=>!f.gone).map(f=>[f.file, SAMPLES.kindOf(f)]))"
r = Run(port=8987, wd="/tmp/wd_role_words_ui")
try:
    with sync_playwright() as p:
        pg = r.page(p, qaqc=True)
        pg.wait_for_selector("#start:not([hidden])", timeout=60000)
        stage(pg, paths)
        pg.click("#opbtn"); ready(pg)
        def editor():
            drawer(pg, "stat"); pg.wait_for_selector("#cmp-words summary")
            if not pg.evaluate("document.querySelector('#cmp-words').open"): pg.click("#cmp-words summary")
            pg.wait_for_selector("#cmp-words input[data-w=dark]", state="visible")
        def apply_words():
            editor()
            before = pg.evaluate(KINDS)
            assert before["S_dc_t30min.mzML"] == "sample" and before["S_ref.mzML"] == "sample", before
            # the site answers api/ in the page (engine worker), not on the network: the request bodies are read at fetch
            pg.evaluate("(() => { window.__rw = []; const f = window.fetch; window.fetch = (u, o) => { if (String(u).endsWith('api/samples/model')) window.__rw.push(o && o.body); return f(u, o); }; })()")
            pg.fill("#cmp-words input[data-w=dark]", "dc, dk"); pg.fill("#cmp-words input[data-w=std]", "ref")
            pg.click("#cmp-w-apply")
            wait_for_js(pg, "document.querySelectorAll('#cmp-w-log li').length === 3")
            bodies = pg.evaluate("window.__rw")
            assert any(b and '"roles":{"dark":["dc","dk"],"std":["ref"]}' in b for b in bodies), bodies
            k = pg.evaluate(KINDS)
            assert k == {"S_dc_t30min.mzML": "dark", "S_t30min.mzML": "sample", "S_DK_t60min.mzML": "dark", "S_ref.mzML": "std"}, k
            # the table shows the new roles, the dark keeps its time (negative: before the time zero)
            assert pg.input_value("#cmp-tab [data-f='S_dc_t30min.mzML'][data-m=type]") == "dark"
            assert pg.evaluate("E.files.find(f=>f.file==='S_dc_t30min.mzML').time") == -30
            assert pg.evaluate("E.files.find(f=>f.file==='S_ref.mzML').time") is None
            marks = pg.evaluate("[...document.querySelectorAll('#cmp-w-log mark')].map(m=>m.textContent)")
            assert marks == ["dc", "DK", "ref"], marks
            assert "S_dc_t30min" in pg.inner_text("#cmp-w-log li:first-child") and "Dark" in pg.inner_text("#cmp-w-log li:first-child")
            assert "3 files" in pg.inner_text("#cmp-w-msg")
            assert pg.evaluate("NB.roleWords") == {"dark": ["dc", "dk"], "std": ["ref"]}
        step("the words are posted as roles; the files take the role; the evidence marks the word", apply_words)
        def bad_word():
            pg.fill("#cmp-words input[data-w=qc]", "q-c"); pg.click("#cmp-w-apply")
            wait_for_js(pg, "document.querySelector('#cmp-w-msg').classList.contains('bad')")
            assert "q-c" in pg.inner_text("#cmp-w-msg") and "letters and digits" in pg.inner_text("#cmp-w-msg"), pg.inner_text("#cmp-w-msg")
            assert pg.evaluate(KINDS)["S_dc_t30min.mzML"] == "dark", "a refused request changes nothing"
            pg.fill("#cmp-words input[data-w=qc]", ""); pg.click("#cmp-w-apply")
            wait_for_js(pg, "!document.querySelector('#cmp-w-msg').classList.contains('bad')")
        step("a word that is not letters and digits shows the engine's error", bad_word)
        def kept():
            pg.evaluate("uiSave(true)"); pg.evaluate("nbSave(true)")
            wait_for_js(pg, "fetch('api/notebook').then(r => r.json()).then(j => j.roleWords && (j.roleWords.dark || []).join() === 'dc,dk')")
            pg.reload(); pg.wait_for_function("typeof E !== 'undefined' && E.files.length === 4", timeout=90000); ready(pg)
            editor()
            assert pg.input_value("#cmp-words input[data-w=dark]") == "dc, dk" and pg.input_value("#cmp-words input[data-w=std]") == "ref"
            assert pg.evaluate(KINDS)["S_DK_t60min.mzML"] == "dark"
        step("the words are kept with the project", kept)
finally:
    r.close(); shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK   " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else "  -> " + s))
errs = [e for e in r.errs if e[0] in ("pageerror",)]
print("page errors:", errs)
sys.exit(1 if bad or errs else 0)
