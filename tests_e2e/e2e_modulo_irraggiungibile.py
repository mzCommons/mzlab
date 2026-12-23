# e2e_modulo_irraggiungibile: a profile .D (tools/agilent_sintetico.py write_lcms) needs the readers module; when wasm-lettori/ cannot be downloaded (offline, a network failure, a file
# missing on the server) the note of the loading says that the reader of the format did not download (err.file.moduleLoad), not that the calculation engine did not load;
# nothing opens and no page error. Synthetic data. Needs the site: python3 tools/prepara_sito.py, then python3 tests_e2e/e2e_modulo_irraggiungibile.py
# covers: mzlab/web/lettori-worker
import os, sys, tempfile, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pathlib import Path
from lib import *
sys.path.insert(0, str(ROOT / "tools"))
import agilent_sintetico
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:600]))
D = Path(tempfile.mkdtemp(prefix="modirr_")); top = D / "cartella"; top.mkdir()
agilent_sintetico.write_lcms(top, "perfil.D", "profile", n=200)
NOTE = "[...document.querySelectorAll('[role=alert],[role=status],.note,.toast,.fail')].map(n => n.innerText).join(' | ')"
def note_in(want, not_want):
    r = Run(port=8866, wd="/tmp/wd_modirr_en")
    try:
        with sync_playwright() as p:
            pg = r.page(p)
            def not_here(rt):       # what a page offline or a server without the modules gives
                try: rt.fulfill(status=404, body="not here")
                except BaseException: pass      # the page closed under a request in flight: Playwright cancels the answer, and the cancel must not print a Traceback
            pg.context.route("**/wasm-lettori/**", not_here)
            try:
                pg.goto(f"http://127.0.0.1:{r.port}/")
                pg.wait_for_selector("#start:not([hidden])", timeout=60000)
                wait_for_js(pg, "window.MZLAB_LR !== undefined", 60000)
                pg.set_input_files("#pickdir", str(top))
                wait_for_js(pg, f"{NOTE}.includes('perfil')", 60000)
                t = pg.evaluate(NOTE)
                assert want in t and not_want not in t, t
                assert pg.evaluate("ST.files.length") == 0, pg.evaluate("ST.files.map(f => f.name)")
                assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
            finally:       # the route is on the context, so it is the context that must drop it, and wait for the answers in flight: a Playwright answer cancelled by the closing page prints a Traceback (verifica counts it as FAIL)
                try: pg.goto("about:blank")        # the reader workers retry the module: no new request while the handlers finish
                except Exception: pass
                pg.context.unroute_all(behavior="wait")
                pg.context.close()      # a request that no route answers any more ends with its context, not cancelled when Playwright stops
    finally:
        r.close()
step("module unreachable: the note names the reader that did not download, not the engine",
     lambda: note_in("did not download", "calculation engine did not load"))
shutil.rmtree(D, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
