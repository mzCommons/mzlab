"""Compare values on the Flow page (flow/lazy/flow-button-sweep.js), on two demo files: one run for each value typed, one table of what changed, and the files of the comparison are the bytes of
`mzlab-cli flow sweep`. A wrong value stops at the settings; the results of one run open from the table and close again; the comparison is there after a reload; Cancel keeps the runs that ended.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_sweep.py"""
# covers: flow/lazy/flow-button-sweep.js, flow/lazy/flow-button.js, flow/lazy/flow-button-dialog.js, flow/lazy/flow-button-wait.js, crates/mzlab-feat/src/flow_sweep_page.rs
import json, os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from cli_cmd import cli_command

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-flowplan-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_sweep_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

RAW = [ROOT / "mzlab" / "web" / "esempi" / n for n in ("HRMS-0min.mzML", "HRMS-10min.mzML")]
KEPT = """async () => { FLOW.batch.use("compare-1"); try { return JSON.parse(new TextDecoder().decode(await FLOW.batch.read("comparison.json"))); } finally { FLOW.batch.use(""); } }"""
VALUES = "1e6,1e7,1e8"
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
        review = pg.locator("#flow-review"); start = review.get_by_role("button", name="Start", exact=True); block = pg.locator("#flow-compare"); said = pg.locator("#flow-sweep-said")
        table = pg.locator(".flow-sweep-table"); rows = table.locator("tbody tr")
        def ready(): expect(start).to_be_enabled(timeout=120000)
        def files():
            pg.goto(URL); pg.wait_for_selector("#drop", state="attached")
            pg.set_input_files("#pick", [str(f) for f in RAW])
            pg.wait_for_function("typeof E !== 'undefined' && E.files && E.files.length >= 2")
            pg.locator("#flow-start").click(); review.get_by_label("All signals").check(); ready()      # the example files propose their molecule; the command below has none
        def values(param, text):
            block.get_by_label("Parameter").last.select_option(param); at = block.get_by_label("Values").last; at.fill(text); at.press("Tab")

        def asked():
            files(); block.locator("summary").click(); block.get_by_label("Values").wait_for()
            expect(block.get_by_label("Parameter")).to_have_value("det.floor")      # the noise is the first
            values("det.min_height", "1e6,none"); expect(start).to_be_disabled(); expect(block.get_by_label("Values")).to_have_attribute("aria-invalid", "true")
            assert said.inner_text().strip(), "a wrong value has no reason"
            values("det.min_height", VALUES); expect(said).to_contain_text("3 runs."); ready()
            expect(block.get_by_label("Runs")).to_be_hidden()
            block.get_by_role("button", name="Add parameter").click(); expect(block.get_by_label("Runs")).to_be_visible()
            values("gap.rt_tol", "0.1,0.2"); expect(said).to_contain_text("6 runs.")
            block.get_by_label("Runs").select_option(label="One value at a time"); expect(said).to_contain_text("6 runs.")      # the plan as it is, three heights, two times
            block.get_by_role("button", name="Remove").last.click(); expect(said).to_contain_text("3 runs."); ready()
        step("the values make the runs, the shared steps are counted, a wrong value stops at the settings", asked)

        def compared():
            start.click(); expect(pg.locator("#flow-running")).to_contain_text("Run 1 of 3")
            table.wait_for(); expect(rows).to_have_count(3); expect(rows.nth(1).locator("th")).to_have_text("1e7")
            made = pg.evaluate(KEPT)["files"]; out = tmp / "cli"
            r = subprocess.run([*cli_command(), "flow", "sweep", *map(str, RAW), "--vary", "det.min_height=" + VALUES, "--out", str(out), "--json"], cwd=ROOT, capture_output=True, encoding="utf-8")
            assert r.returncode == 0, r.stderr[-600:]
            assert sorted(made) == ["compare/g1.csv", "sweep.csv", "sweep.json"], sorted(made)
            for name, text in made.items(): assert text == (out / name).read_text(encoding="utf-8"), ("not the bytes of the command", name, text[:1500], (out / name).read_text(encoding="utf-8")[:1500])
            n = [g["features"] for t in json.loads(made["sweep.json"])["trials"] for g in t["groups"]]
            assert n[0] > n[1] > n[2] > 0 and [int(x) for x in rows.locator("td.num:nth-child(3)").all_inner_texts()] == n, n
            with pg.expect_download() as d: review.get_by_role("button", name="Save compare-g1.csv").click()
            assert Path(d.value.path()).read_text(encoding="utf-8") == made["compare/g1.csv"]
            return n
        step("the comparison on the page is byte for byte the one of `mzlab-cli flow sweep`", compared)

        def one():
            go = rows.nth(1).get_by_role("button"); n = rows.nth(1).locator("td.num").first.inner_text()
            go.click(); expect(review.get_by_role("tab", name="Find peaks")).to_contain_text(n + " peaks"); expect(table).to_be_hidden()
            review.get_by_role("button", name="Back to the comparison").click(); expect(table).to_be_visible(); expect(go).to_be_focused()
            for w, h in ((1440, 900), (1024, 768), (768, 1024)):
                pg.set_viewport_size({"width": w, "height": h})
                assert pg.evaluate("document.documentElement.scrollWidth <= innerWidth"), ("the page scrolls sideways", w)
            pg.set_viewport_size({"width": 1280, "height": 800})
            pg.reload(); pg.wait_for_selector("#drop", state="attached"); pg.locator("#flow-start").click(); pg.locator("#flow-last").click()
            expect(rows).to_have_count(3)
        step("one run opens from the table and closes again, and Last results has the comparison after a reload", one)

        def stopped():
            files(); block.locator("summary").click(); values("det.min_height", "2e6,3e6,4e6"); expect(said).to_contain_text("3 runs."); ready()
            pg.evaluate("""() => new MutationObserver((_, o) => { const bar = document.querySelector("#flow-running"); if (bar?.textContent.includes("Run 2 of 3")) { o.disconnect(); bar.querySelector("button").click(); } })
              .observe(document.body, { subtree: true, childList: true, characterData: true })""")      # a run of the demo files can end between two looks of the test
            start.click(); table.wait_for(); doc = json.loads(pg.evaluate(KEPT)["files"]["sweep.json"]); states = [t["groups"][0]["state"] for t in doc["trials"]]
            assert doc["code"] == 9 and states[0] == "complete" and states[2] == "stopped", (doc["code"], states)
            expect(rows.nth(0).get_by_role("button")).to_be_enabled(); expect(rows.nth(2).get_by_role("button")).to_be_disabled()
        step("Cancel ends the comparison with the runs that are done", stopped)

        def plain():
            files(); start.click(); review.get_by_role("tab", name="Find peaks").wait_for()
            assert pg.evaluate("async () => (await FLOW.batch.runs()).length") == 0, "the old comparison is still the last result"
        step("a plain run takes the place of the comparison", plain)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
