"""«Reopen last session» brings the work back (reset.js, shim/session-last.js, session_work.rs), in Chromium without Tauri, against the native engine: a run with files, integrations,
notes and choices is closed, the next one starts empty, one click gives everything back; the user's own lists stay in every run; a drawing of the new run wins. Example files only.
Run from the repository root:
  python3 tools/build_site.py && python3 crates/mzlab-desktop/prepare.py && python3 crates/mzlab-desktop/tests/e2e_shim_reopen.py"""
import json, os, re, subprocess, sys, tempfile, threading, urllib.error, urllib.request
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests_e2e"))
import lib  # noqa: F401,E402  (its wait_for_function polls: the page CSP forbids eval)
DIST = ROOT / "crates" / "mzlab-desktop" / "dist"
FILES = [ROOT / "mzlab" / "web" / "esempi" / n for n in ("FullScan-10min.mzML", "FullScan-30min.mzML")]
ENGINE_PORT = lib.free_port()
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + (str(e) or repr(e))[:900]))
if not (DIST / "index.html").exists():
    print("  ", ("dist", "FAIL run tools/build_site.py and crates/mzlab-desktop/prepare.py first")); sys.exit(1)
subprocess.run(["cargo", "build", "-q", "-p", "mzlab-desktop", "--example", "serve"], cwd=ROOT, check=True)
DATA = Path(tempfile.mkdtemp(prefix="mzlab-reopen-"))
eng = subprocess.Popen([str(ROOT / "target" / "debug" / "examples" / "serve"), str(ENGINE_PORT), *map(str, FILES)], stdout=subprocess.PIPE, text=True, env={**os.environ, "MZLAB_APP_DIR": str(DATA)})
pick = []
for line in eng.stdout:
    if line.startswith("FILE "): _, i, name, size = line.split(); pick.append({"id": int(i), "name": name, "size": int(size)})
    if line.startswith("READY"): break
class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
page = ThreadingHTTPServer(("127.0.0.1", 0), partial(Quiet, directory=str(DIST)))
PAGE_PORT = page.server_address[1]
threading.Thread(target=page.serve_forever, daemon=True).start()
def native(route):
    u = route.request.url.replace("http://mzlab.localhost", f"http://127.0.0.1:{ENGINE_PORT}")
    try:
        data = route.request.post_data_buffer if route.request.method == "POST" else None
        with urllib.request.urlopen(urllib.request.Request(u, data=data, method=route.request.method)) as r: status, body, ctype = r.status, r.read(), r.headers["Content-Type"]
    except urllib.error.HTTPError as e: status, body, ctype = e.code, e.read(), e.headers["Content-Type"]
    route.fulfill(status=status, body=body, headers={"Content-Type": ctype, "Access-Control-Allow-Origin": "*"})
FAKE = (Path(__file__).with_name("fake_tauri.js")).read_text().replace("__LR_PICK__", json.dumps(pick))
RUNNING = "window.qqReady === true && sessionStorage.getItem('mzlab.run') === '1' && !window.__before"
OPEN = f"E.files.length === {len(FILES)} && E.panels.length > 0"
WORK = """() => { const c = E.panels.find(p => p.type === 'chrom'); return [c.note, c.ints.map(i => [i.id, i.k, i.key]), E.files.map(f => [f.file, f.label]), localStorage.getItem('mzlab.map')]; }"""
KET = json.dumps({"root": {"nodes": [{"$ref": "mol0"}]}, "mol0": {"type": "molecule", "atoms": [{"label": "N", "location": [0, 0, 0]}]}})
LIST = """async put => { const { DB_NAME, DB_VER, upgrade } = await import(new URL('static/qqq-db.js', location.href).href);
  const db = await new Promise((ok, no) => { const r = indexedDB.open(DB_NAME, DB_VER); r.onupgradeneeded = () => upgrade(r.result); r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });
  const t = db.transaction('user_lists', 'readwrite'), s = t.objectStore('user_lists'), g = put ? s.put({ id: 'mine', name: 'my list' }) : s.get('mine');
  await new Promise((ok, no) => { t.oncomplete = ok; t.onerror = () => no(t.error); }); db.close(); return !!g.result; }"""
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        ctx = b.new_context(user_agent="Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36")
        ctx.add_init_script("window.__NEWRUN = true; window.__SESSION = { n: 2, missing: [], work: true };\n" + FAKE)
        ctx.route(re.compile(r"http://mzlab\.localhost/.*"), native)
        pg = ctx.new_page(); pg.on("pageerror", lambda e: steps.append(("pageerror", "FAIL " + str(e)[:200])))
        prompts = []; pg.on("dialog", lambda d: (prompts.append(d.type), d.accept()))
        def new_run():                                       # the app closed and opened again
            pg.evaluate("window.__before = 1; sessionStorage.clear()"); pg.reload(); pg.wait_for_function(RUNNING, timeout=120000)
        def reopen():
            pg.wait_for_selector("#last-session button", timeout=30000)
            pg.evaluate("window.__before = 1"); pg.click("#last-session button")
            pg.wait_for_function(f"{RUNNING} && {OPEN}", timeout=120000)
        assistant = """async action => {
          const prefs = await import('./static/llm/llm-impostazioni.js'), consent = await import('./static/llm/llm-consenso.js');
          const id = 'synthetic';
          if (action === 'grant') {
            prefs.writeSettings({ ...prefs.readSettings(), provider: id, cap: 3 }); consent.grant(id, consent.CLASSES);
          } else if (action === 'revoke') {
            // A snapshot from before device preferences were excluded from saved work.
            const key = 'mzlab.last.choices', last = JSON.parse(localStorage.getItem(key));
            for (const k of ['mzlab.llm', 'mzlab.llm.consensus']) last[k] = localStorage.getItem(k);
            localStorage.setItem(key, JSON.stringify(last));
            prefs.writeSettings({ ...prefs.readSettings(), cap: 1 }); consent.revoke(id);
          }
          return [consent.hasConsent(id), prefs.readSettings().cap];
        }"""
        work = {}
        def first():
            pg.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html"); pg.wait_for_function(RUNNING, timeout=120000)
            pg.wait_for_selector("#drop", timeout=120000); pg.click("#drop"); pg.wait_for_function(f"E.files.length === {len(FILES)} && OPENNOW.busy() === 0", timeout=120000)
            pg.evaluate("() => { E.files.forEach(f => { f.vis = true; }); ensureLayout(); redrawAll(); }"); pg.wait_for_function(OPEN, timeout=60000)
            pg.evaluate("""() => { const c = E.panels.find(p => p.type === 'chrom'); c.note = 'kept note'; E.files[1].label = 'renamed';
              c.ints = [0, 1].map(k => ({ id: 900 + k, k, key: `c|${k}|tic`, a: 1, b: 2, ion: 'tic', file: E.files[k].label })); localStorage.setItem('mzlab.map', '{"pal":"cividis"}');
              localStorage.setItem('mzlab.contaminants', '[{"mz":123.4,"name":"mine"}]'); uiSave(true); }""")
            assert pg.evaluate(assistant, "grant") == [True, 3]
            pg.evaluate(LIST, True); pg.wait_for_function("nbLast === JSON.stringify(NB)", timeout=30000); work["a"] = pg.evaluate(WORK)
        step("a run with two files, integrations, a note and choices", first)
        def empty():
            new_run()
            assert pg.evaluate(assistant, "read") == [True, 3], "device choices survive a cold start"
            assert pg.evaluate("""() => { const last = JSON.parse(localStorage.getItem('mzlab.last.choices'));
              return !('mzlab.llm' in last) && !('mzlab.llm.consensus' in last); }"""), "no assistant choices in saved work"
            assert pg.evaluate("[E.files.length, localStorage.getItem('mzlab.map')]") == [0, None], "the app starts empty"
            assert pg.evaluate(LIST, False) and "mine" in (pg.evaluate("localStorage.getItem('mzlab.contaminants')") or ""), "the lists of the user stay"
            pg.wait_for_selector("#last-session button", timeout=30000)
            assert pg.inner_text("#last-session").split() == "Reopen last session 2".split()
            assert pg.get_attribute("#last-session button", "title") is None
        step("the next run starts empty, keeps the user lists and shows the reopen button", empty)
        def back():
            new_run()                                        # a run with no file in between does not lose it
            assert pg.evaluate(assistant, "grant") == [True, 3]
            assert pg.evaluate(assistant, "revoke") == [False, 1]
            reopen(); assert pg.evaluate(WORK) == work["a"], (pg.evaluate(WORK), work["a"])
            pg.evaluate("window.__before = 1"); pg.reload(); pg.wait_for_function(f"{RUNNING} && {OPEN}", timeout=120000)
            assert pg.evaluate(WORK) == work["a"], "the same after a reload"
            assert pg.evaluate(assistant, "read") == [False, 1], "reopen must not restore consent or the old cap"
        step("one click gives back files, names, integrations, note and choices", back)
        def drawing():
            pg.evaluate("ket => { NB.ket = ket.replace('N', 'C'); return nbSave(true); }", KET); new_run()
            pg.evaluate("async ket => { await nbEnsure(); NB.ket = ket; nbSave(); }", KET)
            reopen(); assert pg.evaluate("NB.ket") == KET, "the drawing on the screen stays"
            assert pg.evaluate(WORK) == work["a"] and not prompts, prompts
        step("a drawing made before the click stays, the rest comes back", drawing)
        def wipe():                                          # «Forget everything» is the same run: no cold start replaces the full reset
            sent = []; ctx.on("request", lambda r: sent.append(r.post_data_buffer or b"") if "lr_clear" in r.url or b"lr_clear" in (r.post_data_buffer or b"")[:200] else None)
            ctx.add_init_script("(() => { const inv = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = (c, a) => { if (c === 'recent_clear' || c === 'forget_settings') window.name += c + ';'; return inv(c, a); }; })()")
            pg.evaluate("window.__before = 1"); pg.reload(); pg.wait_for_function(RUNNING, timeout=120000)
            pg.evaluate("window.__before = 1; QQRESET.run('all')"); pg.wait_for_function(RUNNING, timeout=120000)
            assert pg.evaluate("['mzlab.llm', 'mzlab.llm.consensus'].every(k => localStorage.getItem(k) === null)")
            assert sent and not any(b'"keep":true' in b for b in sent), sent
            assert sorted(filter(None, pg.evaluate("window.name").split(";"))) == ["forget_settings", "recent_clear"], "the recent files and the chosen folders are forgotten"
        def lone():                                          # a run that only draws, then stops: the next start offers the drawing
            pg.evaluate("window.__before = 1"); ctx.add_init_script("window.__SESSION = { n: 2, missing: [], work: true, drawing: true };"); new_run()
            pg.evaluate("async ket => { await nbEnsure(); NB.ket = ket; NB.drawName = 'mine'; await nbSave(true); }", KET); new_run()
            assert not pg.evaluate("NB.ket || ''"), "the app starts empty"
            pg.wait_for_selector("#last-session button >> nth=1", timeout=30000); assert pg.locator("#last-session button").first.inner_text().startswith("Reopen last session")
            pg.evaluate("window.__before = 1"); pg.click("#last-drawing"); pg.wait_for_function(f"{RUNNING} && NB.drawName === 'mine'", timeout=120000)
            got = pg.evaluate("[JSON.parse(NB.ket).mol0.atoms.map(a => a.label), location.hash, E.files.length]"); assert got == [["N"], "#/draw", 0], got      # the editor writes the same drawing in its own way
        step("the drawing of a run without files comes back", lone)
        step("Forget everything is not a cold start", wipe)
        def gone():                                          # files moved since: the button opens the others, and with none left there is no message
            def session(v): pg.evaluate("window.__before = 1; location.hash = '#/data'"); ctx.add_init_script(f"window.__SESSION = {json.dumps(v)};"); new_run()
            session({"n": 1, "missing": ["a.mzML"], "work": True}); pg.wait_for_selector("#last-session button", timeout=30000)
            assert pg.get_attribute("#last-session button", "title") == "Not found, left out: a.mzML" and "a.mzML" not in pg.inner_text("#last-session"), pg.inner_text("#last-session")
            session({"n": 1, "missing": ["a.mzML", "b.mzML", "c.mzML", "d.mzML", "e.mzML"], "work": True}); pg.wait_for_selector("#last-session button", timeout=30000)
            assert pg.get_attribute("#last-session button", "title") == "Not found, left out: a.mzML, b.mzML, c.mzML and 2 more"
            session({"n": 0, "missing": ["a.mzML"]}); pg.wait_for_timeout(4000)                # past the second question of the page (3 s)
            assert not pg.is_visible("#last-session") and not pg.inner_text("#last-session"), pg.inner_text("#last-session")
        step("files moved since the last session leave no message", gone)
        b.close()
finally:
    eng.kill(); page.shutdown()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
