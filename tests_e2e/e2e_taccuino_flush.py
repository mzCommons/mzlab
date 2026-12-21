"""The last change of the notebook survives a reload that comes before the debounce (800 + 500 ms) has fired: with a file open (uiSave path) and on the
start screen (no file: only nbSave has something to flush). Synthetic file, invented names."""
import sys, os, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib
from lib import *
import synth
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_taccuino_flush.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
tmp = Path(tempfile.mkdtemp(prefix="tf_"))
mzf = tmp / "X_t000min.mzML"; synth.write_full(mzf, 0, blank=False, seed=1)
r = Run(port=8830 + 160, wd="/tmp/wd_taccuino_flush")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.wait_for_selector("#start:not([hidden])", timeout=60000)
        pg.wait_for_function("typeof nbEnsure === 'function'", timeout=60000)
        def quick_reload(mark):
            # the change and the reload come within ~50 ms: far inside the debounce
            pg.evaluate("m => { NB.flushMark = m; nbSave(); }", mark)
            hold(pg, 50)
            pg.reload(); pg.wait_for_function("typeof nbEnsure === 'function'", timeout=90000)
            pg.evaluate("nbEnsure()")
            return pg.evaluate("NB.flushMark")
        def start_screen():
            pg.evaluate("nbEnsure()")
            assert quick_reload("start-screen") == "start-screen"
        step("a change on the start screen (no file) survives an immediate reload", start_screen)
        def quota():
            import json
            worker = next(w for w in pg.workers if "rust-worker.js" in w.url)
            worker.evaluate("""() => {
              const p = IDBObjectStore.prototype, old = p.put;
              p.put = function(v,k) {
                if (k === 'notebook') throw new DOMException('test', 'QuotaExceededError');
                return old.apply(this, arguments);
              };
              self.restorePut = () => { p.put = old; };
            }""")
            pg.evaluate("""() => {
              const p = Storage.prototype, old = p.setItem;
              p.setItem = function(k,v) {
                if (k === 'mzlab.nbpending') throw new DOMException('test', 'QuotaExceededError');
                return old.apply(this, arguments);
              };
              NB.ket = 'synthetic'; NB.drawName = 'edited'; nbSave();
            }""")
            pg.wait_for_selector("#nb-lost", timeout=10000)
            pg.evaluate("NB.drawName = 'latest'")
            with pg.expect_download() as download:
                pg.locator("#nb-lost button").nth(1).click()
            data = json.loads(download.value.path().read_text(encoding="utf-8"))
            assert data["ket"] == "synthetic" and data["drawName"] == "latest"
            assert pg.is_visible("#nb-lost")
            worker.evaluate("restorePut()")
            pg.locator("#nb-lost button").first.click()
            pg.wait_for_selector("#nb-lost", state="detached")
            pg.reload(); pg.wait_for_function("typeof nbEnsure === 'function'"); pg.evaluate("nbEnsure()")
            assert pg.evaluate("NB.drawName") == "latest"
        step("quota in the worker and the pending copy: export, retry and reload", quota)
        def with_file():
            stage(pg, [mzf]); pg.click("#opbtn"); ready(pg)
            assert quick_reload("with-file") == "with-file"
        step("a change with a file open survives an immediate reload", with_file)
        def ui_change():
            pg.wait_for_function("typeof E !== 'undefined' && E.files.length === 1", timeout=90000); ready(pg)
            pg.evaluate("nbEnsure()")          # the files come back from the session before the notebook is read: a change made before that is not saved (nbSave waits for the first read)
            pg.evaluate("() => { NB.flushMark = 'ui'; uiSave(); }")
            hold(pg, 50)
            pg.reload(); pg.wait_for_function("typeof E !== 'undefined' && E.files.length === 1", timeout=90000)
            pg.evaluate("nbEnsure()")          # the notebook is read after the files are back (same as quick_reload)
            assert pg.evaluate("NB.flushMark") == "ui", "the debounced uiSave was lost"
        step("a change queued in uiSave (800 ms) survives an immediate reload", ui_change)
        def legacy_drawing():
            import json
            # A fresh browser store keeps this older notebook separate from the open measurement.
            page = r.b.new_page()
            try:
                def reopen():
                    page.reload()
                    page.wait_for_function("typeof nbEnsure === 'function'", timeout=60000)
                    page.evaluate("nbEnsure()")
                    return page.evaluate("NB")

                page.goto(f"http://127.0.0.1:{r.port}/")
                page.wait_for_selector("#start:not([hidden])", timeout=60000)
                page.evaluate("nbEnsure()")
                atom = {"label": "C", "location": [0, 0, 0]}
                ket = {"root": {"nodes": [{"$ref": "mol0"}]},
                       "mol0": {"type": "molecule", "atoms": [atom], "bonds": []}}
                point = {"rt": 1, "mz": 100, "shape": "circle", "note": "α"}
                old = {"_v": 1, "_t": 123, "labels": False, "ket": json.dumps(ket),
                       "ui": {"panels": [{"type": "spec"}]}, "mappaPunti": {"A||1": [point]}}
                assert page.evaluate("""async n => (await fetch("api/notebook",
                    {method:"POST", body:JSON.stringify(n)})).ok""", old)
                initial = reopen()
                slot = initial["ui"]["panels"][0]["spectrumSlot"]
                assert slot and initial["labels"] is False
                assert json.loads(initial["ket"]) == ket and initial["mappaPunti"] == old["mappaPunti"]
                atom["label"] = "O"
                point["note"] = "β"
                page.evaluate("""k => { NB.ket = k; NB.mappaPunti["A||1"][0].note = "β"; nbSave(); }""",
                              json.dumps(ket))
                hold(page, 50)
                edited = reopen()
                assert edited["ui"]["panels"][0]["spectrumSlot"] == slot
                assert json.loads(edited["ket"]) == ket and edited["mappaPunti"] == old["mappaPunti"]
            finally:
                page.close()
        step("legacy drawing and map annotation survive edits and immediate reload", legacy_drawing)
        def interrupted_update():
            """The replacement worker loses its manifest during installation. Keep the current worker and notebook."""
            import functools, json, re, threading
            from http.server import SimpleHTTPRequestHandler
            from servi import Server

            site = ROOT / "site"
            staged, interrupted = threading.Event(), threading.Event()

            class Update(SimpleHTTPRequestHandler):
                def log_message(self, *args):
                    pass

                def do_GET(self):
                    if staged.is_set() and self.path == "/sw.js":
                        # Only change the version, so the real install handler must fill a different cache.
                        script = re.sub(rb'APPV = "\w+"', b'APPV = "interrupted"', (site / "sw.js").read_bytes())
                        self.send_response(200)
                        self.send_header("Content-Type", "text/javascript")
                        self.send_header("Content-Length", str(len(script)))
                        self.end_headers()
                        self.wfile.write(script)
                    elif staged.is_set() and self.path == "/static/sw-manifest.json":
                        interrupted.set()
                        self.send_error(503)
                    else:
                        super().do_GET()

            with Server(("127.0.0.1", 0), functools.partial(Update, directory=str(site))) as server:
                thread = threading.Thread(target=server.serve_forever, daemon=True)
                thread.start()
                ctx = r.b.new_context()
                try:
                    page = ctx.new_page()
                    url = f"http://127.0.0.1:{server.server_port}/"
                    page.goto(url)
                    page.wait_for_function("navigator.serviceWorker.controller && crossOriginIsolated", timeout=60000)
                    page.goto(url + "?nav=cache")
                    page.wait_for_selector("#start:not([hidden])", timeout=60000)
                    page.evaluate("nbEnsure()")
                    edited = {"ket": json.dumps({"root": {"nodes": [{"$ref": "mol0"}]},
                                                 "mol0": {"type": "molecule", "atoms": [{"label": "O", "location": [0, 0, 0]}], "bonds": []}}),
                              "mappaPunti": {"A||1": [{"rt": 1, "mz": 100, "shape": "circle", "note": "edited"}]}}
                    staged.set()
                    page.evaluate("""async edit => {
                      const reg = await navigator.serviceWorker.ready;
                      window.previousWorker = reg.active;
                      reg.addEventListener("updatefound", () => {
                        window.candidate = reg.installing;
                        Object.assign(NB, edit); nbSave();
                      }, {once: true});
                      await reg.update();
                    }""", edited)
                    page.wait_for_function("window.candidate?.state === 'redundant'", timeout=60000)
                    assert interrupted.is_set(), "the new worker never requested the manifest"
                    assert page.evaluate("""async () => {
                      const reg = await navigator.serviceWorker.ready;
                      return reg.active === previousWorker && navigator.serviceWorker.controller === reg.active && !reg.waiting;
                    }"""), "the incomplete update replaced the active worker"
                    staged.clear()
                    page.close()
                    page = ctx.new_page()
                    page.goto(url)
                    page.wait_for_selector("#start:not([hidden])", timeout=60000)
                    page.evaluate("nbEnsure()")
                    assert page.evaluate("({ket: NB.ket, mappaPunti: NB.mappaPunti})") == edited
                finally:
                    ctx.close()
                    server.shutdown()
                    thread.join()
        step("a drawing and annotation edited during a failed service worker install survive reopening", interrupted_update)
        pg.close()
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else " -> " + s))
if bad: r.report(); sys.exit(1)
print("OK")
