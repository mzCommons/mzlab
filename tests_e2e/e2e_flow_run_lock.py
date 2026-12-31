"""Flow «This browser» run folder (flow/lazy/flow-live-jobs.js `guard`): one writer at a time in mzlab/flow/, as `flow run` holds cache/run.lock. Two tabs of one browser profile:
while the first holds the folder (a Run in progress), Run in the second is refused with err.cli.run.busy and writes nothing; once the first lets go, the second runs. Builds the site only.
Run from the repo root: python3 tests_e2e/e2e_flow_run_lock.py"""
# covers: flow/lazy/flow-live-jobs.js
import shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

from lib import Steps  # noqa: E402
step = steps = Steps()

tmp = Path(tempfile.mkdtemp(prefix="flow_lock_")); site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
URL = f"http://127.0.0.1:{PORT}/"; errs = []
for _ in range(100):
    try: urllib.request.urlopen(URL, timeout=2); break
    except OSError: threading.Event().wait(0.2)
INIT = "try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');localStorage.setItem('mzlab.admin','1');}catch(_){}"
# the tab takes the folder and keeps it until window.__letGo() is called
HOLD = "async () => { let go; const held = new Promise(r => { go = r; }); window.__letGo = go; let up; const on = new Promise(r => { up = r; }); window.__done = FLOW.liveJobs.guard(async () => { up(); await held; }); await on; }"
# a guarded section in this tab: resolves with the error {key, params} or null
TRY = "async () => { try { await FLOW.liveJobs.guard(async () => {}); return null; } catch (e) { return { key: e.key, params: e.params }; } }"
OWNERS = "async () => (await navigator.locks.query()).held.map(l => l.name)"
def open_flow(ctx):
    pg = ctx.new_page()
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(URL); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.QTOOLS", timeout=120000)
    pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
    pg.wait_for_function("window.FLOW && FLOW.liveJobs && FLOW.liveJobs.guard && document.querySelector('.flx-list') && document.querySelector('.flx-list').__flow", timeout=120000)
    return pg
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); ctx = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce"); ctx.add_init_script(INIT)
        a = open_flow(ctx); c = open_flow(ctx)

        def refused_while_held():
            a.evaluate(HOLD)
            assert "mzlab-flow-run" in c.evaluate(OWNERS)
            e = c.evaluate(TRY)
            assert e and e["key"] == "err.cli.run.busy" and e["params"]["path"] == "mzlab/flow", e
        step("a second tab is refused with err.cli.run.busy while the first holds the run folder", refused_while_held)

        def same_tab_shares():
            assert a.evaluate(TRY) is None   # jobs of one tab share the lock it holds
        step("jobs of the tab that holds the folder go on", same_tab_shares)

        def free_after():
            a.evaluate("async () => { window.__letGo(); await window.__done; }")
            assert "mzlab-flow-run" not in c.evaluate(OWNERS)
            assert c.evaluate(TRY) is None
        step("the lock is released when the run ends and the second tab runs", free_after)

        def last_results():
            c.evaluate("() => { QTOOLS.guided ||= {}; }")
            c.add_script_tag(url=URL + "static/mzfinder/lazy/flow-button-package.js")
            a.evaluate(HOLD)
            try:
                busy = c.evaluate("""async () => {
                  try { await QTOOLS.guided.package.last(FLOW); }
                  catch (e) { return e.key; }
                }""")
                assert busy == "err.cli.run.busy", busy
            finally:
                a.evaluate("async () => { window.__letGo(); await window.__done; }")

            # Pause a retry between the manifest and the plan, when a second run could replace the group.
            c.evaluate("""() => new Promise((ready, reject) => {
              const batch = { async read(path) {
                if (path === "batch.json") return new TextEncoder().encode('{"groups":[{"group":"demo"}]}');
                if (path !== "demo/run/plan.json") return null;
                await new Promise(resolve => { window.__resume = resolve; ready(); });
                return new TextEncoder().encode('{"source":"original"}');
              }};
              window.__snapshot = QTOOLS.guided.package.last({liveJobs: FLOW.liveJobs, batch});
              window.__snapshot.then(() => reject(Error("No plan read")), reject);
            })""")
            try:
                error = a.evaluate(TRY)
                assert error and error["key"] == "err.cli.run.busy", error
            finally:
                plan = c.evaluate("async () => { window.__resume(); return (await window.__snapshot).plans[0].plan; }")
            assert plan == {"source": "original"}, plan
            assert a.evaluate(TRY) is None
        step("Last results refuses an active writer and protects all files on retry", last_results)

        def text_is_native():
            src = (ROOT / "mzlab/web/lang/en/errors-a-m.js").read_text()
            assert '"err.cli.run.busy": "The run folder {path} is in use by another run' in src
        step("the refusal text is the key shared with the native refusal", text_is_native)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
