"""Suggested roles in the sample metadata table: the fold asks the `role_suggest` op (lazy .wasm `search`), lists the blank, QC and wash
words of the names with the word marked, writes nothing until a row is accepted, never replaces a role set by hand with «Accept all», and
one undo step restores the roles. Synthetic files with invented names."""
# covers: mzlab/web/samples-words.js, mzlab/web/samples-table.js, mzlab/web/rust-rolewords.js
import sys, os, shutil, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import synth
steps = []
base = {}
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_role_suggest_ui.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
# words the automatic rules of the table do not read (they are the ones the lexicon adds): German, Italian and French names
NAMES = ["Leerprobe_1", "controllo_qualita_2", "QC_blank_3", "Sample_4", "blanc_de_solvant_5"]
tmp = Path(tempfile.mkdtemp(prefix="rs_"))
paths = []
for k, n in enumerate(NAMES):
    p = tmp / f"{n}.mzML"; synth.write_full(p, 5 * k, seed=k); paths.append(str(p))
KINDS = "Object.fromEntries(E.files.filter(f=>!f.gone).map(f=>[f.file, SAMPLES.kindOf(f)]))"
r = Run(port=8988, wd="/tmp/wd_role_suggest_ui")
try:
    with sync_playwright() as p:
        pg = r.page(p, qaqc=True)
        pg.wait_for_selector("#start:not([hidden])", timeout=60000)
        stage(pg, paths)
        pg.click("#opbtn"); ready(pg)
        def editor():
            drawer(pg, "stat"); pg.wait_for_selector("#cmp-words summary")
            if not pg.evaluate("document.querySelector('#cmp-words').open"): pg.click("#cmp-words summary")
            pg.wait_for_selector("#cmp-s-run", state="visible")
        def ask():
            editor()
            k0 = pg.evaluate(KINDS); base.update(k0)
            assert all(k0[n + ".mzML"] == "sample" for n in ("Leerprobe_1", "controllo_qualita_2", "blanc_de_solvant_5")), k0
            pg.click("#cmp-s-run")
            wait_for_js(pg, "document.querySelectorAll('#cmp-s-list li').length === 4")
            marks = pg.evaluate("[...document.querySelectorAll('#cmp-s-list mark')].map(m=>m.textContent)")
            assert len(marks) == 4 and [m.lower().split("_")[0] for m in marks] == ["leerprobe", "controllo", "qc", "blanc"], marks
            assert pg.evaluate(KINDS) == base, "asking changes nothing"
            # the mixed name is a review line with no button
            assert pg.locator("#cmp-s-list li", has_text="QC_blank_3").locator("button").count() == 0, pg.inner_text("#cmp-s-list")
        step("the suggestions mark the word and change nothing", ask)
        def one():
            pg.locator("#cmp-s-list li", has_text="blanc_de_solvant_5").locator("button[data-sg]").click()
            wait_for_js(pg, "SAMPLES.kindOf(E.files.find(f=>f.file==='blanc_de_solvant_5.mzML')) === 'blank'")
            assert pg.evaluate(KINDS)["controllo_qualita_2.mzML"] == "sample"
        step("a row accepted takes the role", one)
        def all_but_manual():
            # a role set by hand stays
            pg.evaluate("samplesEdit([{file:'Leerprobe_1.mzML', role:'std'}])")
            editor(); pg.click("#cmp-s-run")
            wait_for_js(pg, "document.querySelector('#cmp-s-all')")
            pg.click("#cmp-s-all")
            wait_for_js(pg, "SAMPLES.kindOf(E.files.find(f=>f.file==='controllo_qualita_2.mzML')) === 'qc'")
            k = pg.evaluate(KINDS)
            assert k["Leerprobe_1.mzML"] == "std", k
            assert k["Sample_4.mzML"] == "sample" and k["QC_blank_3.mzML"] == base["QC_blank_3.mzML"], k
        step("Accept all never replaces a role set by hand", all_but_manual)
        def undo():
            pg.keyboard.press("Control+z")
            wait_for_js(pg, "SAMPLES.kindOf(E.files.find(f=>f.file==='controllo_qualita_2.mzML')) === 'sample'")
        step("one undo restores the accepted roles", undo)
finally:
    r.close(); shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK   " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else "  -> " + s))
errs = [e for e in r.errs if e[0] in ("pageerror",)]
print("page errors:", errs)
sys.exit(1 if bad or errs else 0)
