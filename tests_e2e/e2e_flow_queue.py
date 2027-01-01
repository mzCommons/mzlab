"""Add study on the Flow page (flow/lazy/flow-button-queue.js), on two demo files: studies added while a run goes on keep their own parameters and run after it, one state each; a study that
fails or is cancelled does not stop the next; the tables are the bytes of `mzlab-cli flow queue`; the queue is there after a reload; Cancel stops all of it; a plain run takes its place.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_queue.py"""
# covers: flow/lazy/flow-button-queue.js, flow/lazy/flow-button.js, flow/lazy/flow-button-dialog.js, mzlab/web/tpmine-loader.js
import json, os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from cli_cmd import cli_command

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-flowplan-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_queue_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

RAW = [ROOT / "mzlab" / "web" / "esempi" / n for n in ("HRMS-0min.mzML", "HRMS-10min.mzML")]
HEIGHT = "det.min_height=1e7"
# the first run is held after its work until `release()`, so the studies are added at the pace of the test; the second added study fails
HOLD = """() => { const start = FLOW.batch.start, gate = new Promise(done => window.release = done);
  FLOW.batch.start = async (q, o) => {
    if (o.run === "queue-2") throw Object.assign(Error("err.flow.run"), { key: "err.flow.run" });
    const made = await start(q, o); if (!o.run) { window.first = true; await gate; } return made; }; }"""
TABLE = """async run => { FLOW.batch.use(run); try { const read = async path => new TextDecoder().decode(await FLOW.batch.read(path)); const doc = JSON.parse(await read("batch.json"));
  const path = doc.groups[0].table.csv; return { path, text: await read(path) }; } finally { FLOW.batch.use(""); } }"""
PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
errs = []
URL = f"http://127.0.0.1:{PORT}/"
for _ in range(100):
    try: urllib.request.urlopen(URL, timeout=2); break
    except OSError: threading.Event().wait(0.2)

try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        pg = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce").new_page(); pg.set_default_timeout(120000)
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
        pg.on("pageerror", lambda e: errs.append(str(e) + " " + str(getattr(e, "stack", ""))[:400]))
        review = pg.locator("#flow-review"); start = review.get_by_role("button", name="Start", exact=True); join = review.get_by_role("button", name="Add to queue")
        panel = pg.locator(".flow-queue"); add = panel.get_by_role("button", name="Add study")
        table = pg.locator(".flow-queue-table"); rows = table.locator("tbody tr"); states = table.locator("tbody td:nth-child(2)")
        def ready(button): expect(button).to_be_enabled(timeout=120000)
        def files():
            pg.goto(URL); pg.wait_for_selector("#drop", state="attached")
            pg.set_input_files("#pick", [str(f) for f in RAW])
            pg.wait_for_function("typeof E !== 'undefined' && E.files && E.files.length >= 2")
            pg.locator("#flow-start").click(); review.get_by_label("All signals").check(); ready(start)
        def another(overrides):
            add.click(); expect(review.get_by_role("heading", name="Add study")).to_be_visible(); ready(join)
            expect(review.get_by_role("button", name="Start", exact=True)).to_have_count(0)
            expect(pg.locator("#flow-compare")).to_have_count(0)
            review.get_by_role("tab", name="Export").click(); review.get_by_text("Plan settings", exact=True).click()
            review.get_by_label("Plan overrides, one per line").fill(overrides); review.get_by_label("Plan overrides, one per line").press("Tab"); ready(join)
            join.click()

        def queued():
            files(); pg.evaluate(HOLD); start.click(); expect(add).to_be_visible(); expect(table).to_have_count(0)      # one study is no queue
            add.click(); ready(join); review.get_by_role("button", name="Do not add").click()
            expect(add).to_be_focused(); expect(table).to_have_count(0)
            another(""); expect(add).to_be_focused(); another(HEIGHT); another("")
            expect(rows).to_have_count(4); expect(states).to_have_text(["running", "waiting", "waiting", "waiting"])
            expect(rows.nth(2).locator("th")).to_contain_text(HEIGHT); expect(rows.nth(1).locator("th")).not_to_contain_text("=")
            for w, h in ((1440, 900), (1024, 768), (768, 1024)):
                pg.set_viewport_size({"width": w, "height": h})
                assert pg.evaluate("document.documentElement.scrollWidth <= innerWidth"), ("the page scrolls sideways", w)
            pg.set_viewport_size({"width": 1280, "height": 800})
            rows.nth(3).get_by_role("button").click(); expect(states.nth(3)).to_have_text("cancelled")
            pg.evaluate("() => release()")
            expect(review.get_by_role("button", name="Open the results of 1.", exact=False)).to_be_visible(timeout=240000)
            for k, text in enumerate(("complete", "failed", "complete", "cancelled")): expect(states.nth(k)).to_contain_text(text)
            expect(rows.nth(1).get_by_role("button")).to_be_disabled(); expect(rows.nth(3).get_by_role("button")).to_be_disabled()
        step("studies added while a run goes on run after it, and one that fails or is cancelled does not stop the others", queued)

        def same_bytes():
            out = tmp / "cli"
            jobs = [("first", []), ("higher", ["--set", HEIGHT])]
            args = [a for name, more in jobs for a in ("--job", json.dumps({"name": name, "args": [*map(str, RAW), *more]}))]
            r = subprocess.run([*cli_command(), "flow", "queue", *args, "--out", str(out), "--json"], cwd=ROOT, capture_output=True, encoding="utf-8")
            assert r.returncode == 0, r.stderr[-600:]
            made = [pg.evaluate(TABLE, run) for run in ("", "queue-3")]
            for (name, _), m in zip(jobs, made): assert m["text"] == (out / name / m["path"]).read_text(encoding="utf-8"), ("not the bytes of the command", name, m["path"])
            assert made[0]["text"] != made[1]["text"], "the added study did not keep its parameters"
        step("the tables of the queue are byte for byte the ones of `mzlab-cli flow queue`", same_bytes)

        def opened():
            go = rows.nth(2).get_by_role("button"); go.click()
            expect(review.get_by_role("tab", name="Find peaks")).to_contain_text("peaks"); expect(table).to_be_hidden()
            review.get_by_role("button", name="Back to the queue").click(); expect(table).to_be_visible(); expect(go).to_be_focused()
            pg.reload(); pg.wait_for_selector("#drop", state="attached"); pg.locator("#flow-start").click(); pg.locator("#flow-last").click()
            expect(rows).to_have_count(2); expect(states).to_have_text(["complete", "complete"])      # the failed one of this test never started
        step("a study opens from the list and closes again, and Last results has the queue after a reload", opened)

        def stopped():
            files(); pg.evaluate(HOLD); start.click(); another("")
            expect(rows).to_have_count(2); pg.wait_for_function("() => window.first === true")
            pg.locator("#flow-running").get_by_role("button", name="Cancel").click(); pg.evaluate("() => release()")
            expect(review.get_by_role("button", name="Open the results of 1.", exact=False)).to_be_visible()
            expect(states).to_have_text(["complete", "cancelled"])
        step("Cancel on the bar of the run cancels the waiting studies too", stopped)

        def plain():
            files(); start.click(); review.get_by_role("tab", name="Find peaks").wait_for()
            assert pg.evaluate("async () => (await FLOW.batch.runs()).length") == 0, "the old queue is still the last result"
        step("a plain run takes the place of the queue", plain)
        def interrupted():
            files(); pg.evaluate(HOLD.replace("queue-2", "none")); start.click(); another(HEIGHT)
            pg.wait_for_function("() => window.first === true"); pg.evaluate("() => release()")
            expect(states).to_have_text(["complete", "complete"], timeout=240000)
            files(); review.locator('.flow-file input[aria-label*="HRMS-0min"]').first.uncheck(); ready(start)
            pg.evaluate(HOLD); start.click(); another("")
            pg.wait_for_function("() => window.first === true")
            expect(states).to_have_text(["running", "waiting"])
            # The first batch is on disk but its caller has not advanced to the next study.
            context = pg.context
            pg.close()
            reopened = context.new_page()
            reopened.on("pageerror", lambda e: errs.append(str(e)))
            reopened.goto(URL); reopened.wait_for_selector("#drop", state="attached")
            reopened.locator("#flow-start").click(); reopened.locator("#flow-last").click()
            result = reopened.locator("#flow-review")
            result.locator(".flow-queue-table").or_(result.get_by_role("tab", name="Find peaks")).first.wait_for()
            expect(result.locator(".flow-queue-table")).to_have_count(0)
            expect(result.get_by_role("tab", name="Find peaks")).to_be_visible()
        step("closing the tab after a new first batch cannot attach studies from an earlier queue", interrupted)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
