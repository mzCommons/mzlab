"""The «Contaminants» tab of the Library window (mzlab/web/libreria-contaminanti.js) on the shipped contaminanti.json: it draws the Contaminants panel in place
(no button to another window, no per-list switch here), the link-only tables, keyboard and axe-core clean. No site build, no cargo.
A screenshot goes to $MZLAB_SHOTS when set."""
# covers: mzlab/web/liste.js, mzlab/web/libreria-contaminanti.js, mzlab/web/lang/en/libraries.js, mzlab/web/contaminanti.json
import sys, os, json, tempfile, shutil, threading; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

ROOT = Path(__file__).resolve().parents[1]
step = steps = Steps()

tmp = Path(tempfile.mkdtemp(prefix="lc_"))
shutil.copy(ROOT / "mzlab/web/libreria-contaminanti.js", tmp / "libreria-contaminanti.js"); shutil.copy(ROOT / "mzlab/web/contaminanti.json", tmp / "contaminanti.json")
(tmp / "lang").mkdir()
for f in ("libraries.js", "user-list.js", "normative.js"): shutil.copy(ROOT / "mzlab/web/lang/en" / f, tmp / "lang" / f)
HOST = """<!doctype html><html lang="en"><head><meta charset="utf-8"><link rel="icon" href="data:,"><title>host</title>
<style>:root{--ink:#1a1a1a;--line:#999}body{background:#fff;color:var(--ink);margin:8px;font:14px sans-serif}.sm{font-size:12px}.muted{color:#555}input{min-width:24px;min-height:24px}</style></head>
<body><main><fieldset id="lib-cont" aria-label="Contaminant lists"></fieldset></main>
<script>window.NOMI = { KEY: k => "mzlab." + k }; window.I18N = { d: {}, add(l, o) { Object.assign(this.d, o); }, t(k, p) { let s = this.d[k] ?? k; for (const [a, b] of Object.entries(p || {})) s = s.split("{" + a + "}").join(String(b)); return s; } };</script>
<script src="lang/libraries.js"></script><script src="lang/normative.js"></script><script src="lang/user-list.js"></script>
<script type="module">import * as m from "./libreria-contaminanti.js"; window.LC = m; Promise.all([m.prepare(), m.mount(document.getElementById("lib-cont"))]).then(() => { window.LC_READY = 1; });</script></body></html>"""
(tmp / "index.html").write_text(HOST)
shutil.copy(ROOT / "mzlab/web/liste.js", tmp / "liste.js")
(tmp / "idle.html").write_text(HOST.split('<script type="module">')[0] + """
<script>
window.MZLAB_DESKTOP = true;
window.qqReady = location.search !== "?engine";
window.requestIdleCallback = fn => { window.task = fn; return 17; };
window.cancelIdleCallback = id => { window.cancelled = id; };
const read = window.fetch;
window.reads = 0;
window.fetch = (...a) => { window.reads++; return window.reads === 1 ? Promise.reject(new Error("offline")) : read(...a); };
</script><script src="liste.js"></script></body></html>""")
DOC = json.loads((ROOT / "mzlab/web/contaminanti.json").read_text(encoding="utf-8"))
port = free_port()
srv = subprocess.Popen([sys.executable, str(Path(__file__).with_name("servi.py")), str(port), str(tmp)], cwd=str(ROOT), stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)
try:
    import urllib.request
    for _ in range(100):
        try: urllib.request.urlopen(f"http://127.0.0.1:{port}/", timeout=1).read(); break
        except Exception: threading.Event().wait(0.1)
    errs = []
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_page(viewport={"width": 900, "height": 600}, device_scale_factor=1)
        pg.on("pageerror", lambda e: errs.append(str(e))); pg.on("console", lambda m: errs.append(m.text) if m.type == "error" else None)
        pg.goto(f"http://127.0.0.1:{port}/"); pg.wait_for_function("window.LC_READY === 1")
        def idle():
            q = b.new_page()
            errors, modules = [], []
            q.on("pageerror", lambda e: errors.append(str(e)))
            q.on("request", lambda r: modules.append(r.url) if "libreria-" in r.url else None)
            for guard in ("offline", "save", "light", "cancel", "failure"):
                q.goto(f"http://127.0.0.1:{port}/idle.html")
                q.wait_for_function("typeof window.task === 'function'")
                q.evaluate("""guard => {
                  if (guard === "offline") Object.defineProperty(navigator, "onLine", {value:false});
                  if (guard === "save") Object.defineProperty(navigator, "connection", {value:{saveData:true}});
                  if (guard === "light") window.LEGGERA = {on: () => true};
                  if (guard === "cancel") window.dispatchEvent(new Event("pagehide"));
                  window.task();
                }""", guard)
                if guard == "cancel": assert q.evaluate("window.cancelled") == 17
                if guard != "failure":
                    assert q.evaluate("window.reads") == 0 and not modules, (guard, modules)
                    continue
                q.wait_for_function("window.reads === 1")
                q.evaluate("async () => { window.LISTE.mount = c => { c.textContent = 'panel'; }; await (await import('./libreria-contaminanti.js')).mount(document.querySelector('#lib-cont')); }")
                assert q.locator("#lib-cont details a").count() == len(DOC["links"])
                assert q.evaluate("window.reads") == 2
                assert len(modules) == 1 and not errors, (modules, errors)
            q.goto(f"http://127.0.0.1:{port}/idle.html?engine"); frames(q, 60)
            assert q.evaluate("typeof window.task") == "undefined", "the lists wait for the engine"
            q.evaluate("window.qqReady = true"); q.wait_for_function("typeof window.task === 'function'")
            q.close()
        step("idle respects connection, light mode and navigation, failed read retries on open", idle)
        def shared():
            assert pg.evaluate("performance.getEntriesByType('resource').filter(r => r.name.endsWith('/contaminanti.json')).length") == 1
            assert pg.locator("#lib-cont input[data-cont]").count() == 0, "the sources are filters of the Contaminants window, no switch here"
        step("idle and open share the request; the tab holds no per-list switch", shared)
        def draws():
            pg.evaluate("window.LISTE = { mount: c => { window.DRAWN = c.parentElement.id; c.innerHTML = '<p>panel</p>'; } }")
            pg.evaluate("window.LC.mount(document.getElementById('lib-cont'))")
            assert pg.evaluate("window.DRAWN") == "lib-cont" and pg.locator("#lib-cont button").count() == 0
        step("the tab draws the Contaminants panel itself, with no button to open it", draws)
        def links():
            a = pg.eval_on_selector_all("#lib-cont a", "e => e.map(x => [x.href, x.rel])")
            assert len(a) == len(DOC["links"]) and all(h.startswith("https://") and "noopener" in r for h, r in a), a
            pg.get_by_text("Published reference tables", exact=True).click()
            t = pg.inner_text("#lib-cont")
            assert "cannot be copied here" in t, t
        step("the tables that cannot be copied are links", links)
        shots = os.environ.get("MZLAB_SHOTS")
        if shots: pg.screenshot(path=str(Path(shots) / "contaminant-lists.png"))
        AXE = axe_path()
        def axe():
            pg.add_script_tag(path=AXE)
            v = pg.evaluate("axe.run('#lib-cont', {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.map(v => [v.id, v.impact, v.nodes.length]))")
            assert not v, v
        if AXE: step("axe-core: no violation", axe)
        else: print("SKIP axe-core not available")
        b.close()
    assert not errs, errs
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
