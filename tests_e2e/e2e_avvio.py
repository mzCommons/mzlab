"""Start-up of the site: static title, ONE status line with a progress bar, and a saved-files database that is blocked by another tab
or never answers (message, «start from scratch» button = same clean slate as «New session»). Build first: python tools/build_site.py"""
# covers: mzlab/web/qqq-db.js, mzlab/web/browser, mzlab/web/qqq-db, mzlab/web/sw.js
from pathlib import Path
import re, subprocess, sys, time
from playwright.sync_api import sync_playwright
from lib import ROOT, free_port

PORT = free_port()
errs = []
def step(name, fn):
    try: fn(); print("  ", (name, "ok"))
    except Exception as e: print("  ", (name, "FAIL " + str(e)[:300])); errs.append(name)

# a v1 database (as an older version of the program left it) kept open by a page that never closes it: the upgrade to v2 is blocked
HOLD = """() => new Promise((res, rej) => {
  const r = indexedDB.open("mzlab_lab", 1);
  r.onupgradeneeded = () => { const db = r.result; db.createObjectStore("files"); db.createObjectStore("kv"); };
  r.onsuccess = () => { window.__held = r.result; res(true); }; r.onerror = () => rej(String(r.error));
})"""
GONE = "() => new Promise(res => { if (window.__held) { window.__held.close(); window.__held = null; } const r = indexedDB.deleteDatabase('mzlab_lab'); r.onsuccess = r.onerror = r.onblocked = () => res(true); })"

def title_static():
    html = (ROOT / "mzlab/web/index.html").read_text(encoding="utf-8")
    assert "<title>Mass spectrometry · {APP}</title>" in html
    built = (ROOT / "site/index.html").read_text(encoding="utf-8")
    assert re.search(r"<title>Mass spectrometry · mzLab</title>", built) and 'og:title" content="' in built and "mass spectrometry" in re.search(r'og:title" content="([^"]*)"', built).group(1).lower() and "{APP}" not in built

srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(ROOT / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(1)
URL = f"http://127.0.0.1:{PORT}/"
try:
    step("static title and Open Graph", title_static)
    with sync_playwright() as p:
        b = p.chromium.launch(); ctx = b.new_context(viewport={"width": 1300, "height": 900})
        holder = ctx.new_page(); holder.goto(URL + "static/appname.js")       # a same-origin page without engine
        holder.evaluate(GONE)
        def blocked():
            holder.evaluate(HOLD)
            pg = ctx.new_page(); pg.on("pageerror", lambda e: errs.append(str(e)))
            # the message stands for less than 4 seconds before the banner, and goto() can come back later than that: the page itself writes down what it shows with it
            pg.add_init_script("""addEventListener("DOMContentLoaded", () => new MutationObserver(() => { if (/another [^ ]+ tab/.test(document.getElementById("avvio-fase")?.textContent || "")) {
              const seen = s => { const e = document.querySelector(s); return !!e && e.getClientRects().length > 0; }; sessionStorage.setItem("blocked", JSON.stringify([seen("#avvio-fase"), seen("#loading"), seen("header")])); } }).observe(document.body, { childList: true, subtree: true, characterData: true, attributes: true }))""")
            pg.goto(URL + "?ripresa=4000")
            pg.wait_for_function("sessionStorage.getItem('blocked')", timeout=90000)
            assert pg.evaluate("JSON.parse(sessionStorage.getItem('blocked'))") == [True, False, True], "the message is on screen, no veil: the page stays visible"
            # Chrome tells only the first open that waits: a page loaded again (here by the test, on a first visit by itself) must find out without the event (#8588)
            pg.wait_for_function("window.crossOriginIsolated", timeout=60000)
            pg.reload()
            pg.wait_for_selector("#avvio-errore #avvio-reset", timeout=60000)
            assert pg.get_attribute("#avvio-errore", "role") == "alert"
            assert "is not answering" in pg.inner_text("#avvio-errore-msg") and "Delete everything" in pg.inner_text("#avvio-errore"), pg.inner_text("#avvio-errore")
            pg.click("#avvio-reset")
            pg.wait_for_selector("#drop", timeout=120000)
            pg.wait_for_function("!location.href.includes('riparti')", timeout=120000)      # the shell is drawn before the engine, which does the clean slate and then takes it from the address
            pg.close()
        step("upgrade blocked by another tab: message, then «start from scratch» works", blocked)
        def keeps_notebook():
            holder.evaluate(GONE)
            holder.evaluate("""() => new Promise((res, rej) => {
              const r = indexedDB.open("mzlab_lab", 2);
              r.onupgradeneeded = () => { const db = r.result; db.createObjectStore("files"); db.createObjectStore("kv"); db.createObjectStore("user_lists", { keyPath: "id" }); };
              r.onsuccess = () => { const db = r.result, t = db.transaction(["files", "kv"], "readwrite"); t.objectStore("files").put(new ArrayBuffer(8), "old.mzML"); t.objectStore("kv").put('{"k":1}', "notebook"); t.oncomplete = () => { db.close(); res(true); }; };
              r.onerror = () => rej(String(r.error));
            })""")
            pg = ctx.new_page(); pg.goto(URL + "?riparti=1")
            pg.wait_for_selector("#drop", timeout=120000)
            pg.wait_for_function("window.qqReady === true", timeout=120000)     # the shell is drawn before the engine; the clean slate is done by the engine
            left = pg.evaluate("""() => new Promise(res => { const r = indexedDB.open("mzlab_lab"); r.onsuccess = () => { const db = r.result, t = db.transaction(["files", "kv"]);
              const a = t.objectStore("files").count(), n = t.objectStore("kv").get("notebook"); t.oncomplete = () => { db.close(); res([a.result, n.result]); }; }; })""")
            assert left[0] == 0 and left[1] is None, left
            pg.close()
        step("«start from scratch» deletes the saved files and the notebook", keeps_notebook)
        def status_while_loading():
            holder.evaluate(GONE)
            pg = ctx.new_page(); pg.goto(URL)
            pg.wait_for_selector("#start")
            assert pg.locator("#loading").is_hidden(), "loading veil must be hidden on boot"
            assert pg.locator("#drop").is_visible(), "drop zone must be visible immediately"
            assert pg.locator("#opening").is_hidden(), "restoring box must be hidden without session"
            assert pg.get_attribute("#avvio-fase", "role") == "status"
            pg.wait_for_function("window.qqReady === true", timeout=120000)
            assert pg.locator("#avvio-fase").is_hidden(), "avvio-fase must be hidden once ready"
            assert pg.locator("#avvio-errore").count() == 0, "engine OK: no banner"
            pg.close()
        step("app shell immediate, drop visible, and discrete status line role=status", status_while_loading)
        def session_skeleton_when_clue_present():
            holder.evaluate(GONE)
            c = b.new_context(viewport={"width": 1300, "height": 900})
            c.add_init_script("try { localStorage.setItem('mzlab.session', '1'); } catch (e) {}")
            # a first visit reloads itself once for the isolation, at any moment: each load writes down what it shows at DOMContentLoaded, and a question asked from here could fall on the reload
            c.add_init_script("""addEventListener("DOMContentLoaded", () => { const o = document.getElementById("opening"), l = JSON.parse(sessionStorage.getItem("seen") || "[]");
              l.push([!o.hidden && o.classList.contains("restoring"), document.getElementById("wdata").hidden]); sessionStorage.setItem("seen", JSON.stringify(l)); })""")
            pg = c.new_page(); pg.goto(URL, wait_until="domcontentloaded")
            pg.wait_for_function("(crossOriginIsolated || !NOMI.ISOLATES) && window.qqReady === true && document.getElementById('drop') && !document.getElementById('wdata').hidden", timeout=120000)
            seen = pg.evaluate("JSON.parse(sessionStorage.getItem('seen'))")
            assert seen and all(x == [True, True] for x in seen), f"every load, with a session clue: restoring box visible, landing hidden: {seen}"
            assert pg.locator("#opening").is_hidden()
            c.close()
        step("session clue shows the restoring box on boot and clears when ready", session_skeleton_when_clue_present)
        def wasm_fails():
            holder.evaluate(GONE)
            c = b.new_context(viewport={"width": 1300, "height": 900}, service_workers="block")
            c.grant_permissions(["clipboard-read", "clipboard-write"], origin=URL.rstrip("/"))
            c.route("**/*.wasm", lambda r: r.abort())
            pg = c.new_page(); perr = []; pg.on("pageerror", lambda e: perr.append(str(e)))
            pg.goto(URL, wait_until="domcontentloaded")
            pg.wait_for_selector("#avvio-errore #avvio-copia", timeout=120000)
            assert pg.get_attribute("#avvio-errore", "role") == "alert"
            assert pg.locator("header").is_visible() and pg.locator("#loading").is_hidden() and pg.locator("#drop").is_visible()
            pg.click("#avvio-copia")
            txt = pg.evaluate("navigator.clipboard.readText()")
            assert "mzLab" in txt and "error:" in txt and ".wasm" not in txt and "/static/" not in txt, txt
            c.unroute("**/*.wasm")
            pg.click("#avvio-reset")
            pg.wait_for_function("window.qqReady === true", timeout=180000)
            assert pg.locator("#avvio-errore").count() == 0
            c.close()
        step("WASM aborted: banner role=alert, page visible, details copied without file names, «Delete everything» brings the site back", wasm_fails)
        def wasm_fails_with_session():
            holder.evaluate(GONE)
            c = b.new_context(viewport={"width": 1300, "height": 900}, service_workers="block")
            c.add_init_script("try { localStorage.setItem('mzlab.session', '1'); } catch (e) {}")
            c.route("**/*.wasm", lambda r: r.abort())
            pg = c.new_page(); perr = []; pg.on("pageerror", lambda e: perr.append(str(e)))
            pg.goto(URL, wait_until="domcontentloaded")
            pg.wait_for_selector("#avvio-errore", timeout=120000)
            assert pg.locator("#drop").is_visible() and pg.locator("#opening").is_hidden(), "restoring box must go away after a failure"
            Path("/tmp/avvio_f3.mzML").write_text("<mzML></mzML>")
            n0 = len(perr)
            pg.set_input_files("#pick", ["/tmp/avvio_f3.mzML"])
            pg.wait_for_function("typeof ST !== 'undefined'")
            assert pg.evaluate("ST.files.length") == 0 and pg.locator("#avvio-errore").count() == 1 and len(perr) == n0, perr
            c.close()
        step("failed engine with a saved session: drop visible, restoring box gone; a dropped file gives no error and no load", wasm_fails_with_session)
        b.close()
finally:
    srv.terminate()
sys.exit(1 if errs else 0)
