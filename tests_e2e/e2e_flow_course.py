"""The course and the link of each signal in the results of Flow (#8267), with the real engine: with a molecule and confirmed times the products have the columns Course and Evidence, whose words are those of
`table.kinetic_class` and `tp.pillars`; without the confirmation there is no such column. The two ticks of Identify (trend, values to check) give tabs. One m/z tolerance writes a line for each step that finds,
aligns and fills, and leaves a value typed in Advanced. The table fits the desktop and the tablet in both orientations. The run folder has the bytes of `mzlab-cli flow batch`.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_course.py"""
# covers: flow/lazy/flow-button-course.js, flow/lazy/flow-button-tolerance.js, flow/lazy/flow-button-rows.js, flow/lazy/flow-button-result.js, flow/lazy/flow-button-compound.js, flow/lazy/flow-web-prov.js
import json, os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:1500]))

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_course_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from cli_cmd import cli_command
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

DEMO = ROOT / "mzlab" / "web" / "esempi"
SHOTS = os.environ.get("FLOW_COURSE_SHOTS")      # a folder for the pictures of the four sizes
PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
errs = []
URL = f"http://127.0.0.1:{PORT}/"
for _ in range(100):
    try: urllib.request.urlopen(URL, timeout=2); break
    except OSError: threading.Event().wait(0.2)
def same(name, got, want):
    at = next((i for i, (x, y) in enumerate(zip(got, want)) if x != y), min(len(got), len(want)))
    assert got == want, (name, "first difference at", at, got[max(0, at - 120):at + 120], want[max(0, at - 120):at + 120])
WORDS = {"rising": "rises", "bell": "rises, falls", "decreasing": "falls"}

try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        def visit(names, molecule=False):
            """A page with these example files open and the Flow page on its settings, for all the signals or for the molecule of the files."""
            pg = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce").new_page(); pg.set_default_timeout(120000)
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); pg.set_input_files("#pick", [str(DEMO / n) for n in names])
            pg.wait_for_function(f"typeof E !== 'undefined' && E.files && E.files.length >= {len(names)}"); pg.locator("#flow-start").click()
            review = pg.locator("#flow-review"); molecule or review.get_by_label("All signals").check(); expect(review.get_by_role("button", name="Start", exact=True)).to_be_enabled()
            return pg, review
        read = lambda page, name: page.evaluate("n => FLOW.batch.read('g1/run/' + n).then(t => typeof t === 'string' ? t : new TextDecoder().decode(t))", name)
        tab = lambda review, name: review.get_by_role("tab", name=re.compile("^" + name))
        go = lambda review: review.get_by_role("button", name="Start", exact=True)
        head = lambda review, name: review.locator(".flow-table thead th", has_text=re.compile("^" + name + "$"))
        RUN = 120000      # the engine computes the whole run before the first table: longer than the 5 s of `expect` on a busy machine
        HR = ["HRMS-0min.mzML", "HRMS-10min.mzML"]
        def one_time():
            pg, review = visit(HR[:1]); tab(review, "Identify").click(); box = review.get_by_role("group", name="Also look for")
            tick = box.get_by_role("checkbox", name="Rising and falling signals"); expect(tick).to_be_disabled(); expect(box.locator("[title*='two times']").first).to_be_attached()
            expect(box.get_by_role("checkbox", name="Values to check")).to_be_enabled(); pg.close()
        step("the trend needs two times, and says so", one_time)
        def tolerance():
            pg, review = visit(HR); pg.locator("#flow-advanced").click(); pg.wait_for_function("() => FLOW.current && FLOW.current.plan.steps.length > 3 && FLOW.current.plan.inputs.some(i => i.name === 'HRMS-0min.mzML')")
            pg.evaluate("() => { const S = FLOW.current, gap = S.plan.steps.find(s => s.id === 'gap'); gap.params = { ...gap.params, ppm: 12 }; S.refresh(null); }"); pg.locator("#flow-back").click(); expect(go(review)).to_be_enabled()
            tab(review, "Find").click(); field = review.get_by_label("m/z tolerance", exact=True).first
            expect(field).to_have_attribute("placeholder", "from the files"); field.fill("7"); field.press("Tab"); expect(go(review)).to_be_enabled()
            expect(tab(review, "Find")).to_contain_text("1 setting changed")
            go(review).click(); expect(review.locator(".flow-table").first).to_be_visible(timeout=RUN)
            done = json.loads(read(pg, "prov.json"))["activity"]; got = {k: done[k]["params"] for k in ("det", "ali", "gap")}
            assert (got["det"]["mz_tol"], got["ali"]["ppm"], got["gap"]["ppm"]) == (7, 7, 12), got
            pg.close()
        step("one tolerance goes to the steps, but for the one with a value typed in Advanced", tolerance)
        def confirmed():
            pg, review = visit(HR, True); review.get_by_role("checkbox", name=re.compile("onfirm|roles")).last.check(); expect(go(review)).to_be_enabled(); tab(review, "Identify").click(); box = review.get_by_role("group", name="Also look for")
            box.get_by_role("checkbox", name="Rising and falling signals").check(); box.get_by_role("checkbox", name="Values to check").check(); expect(tab(review, "Identify")).to_contain_text("trend, values to check"); expect(go(review)).to_be_enabled()
            go(review).click(); expect(head(review, "Course")).to_be_visible(timeout=RUN); expect(head(review, "Evidence")).to_be_visible()
            classes = json.loads(read(pg, "tpo.json"))["rows"]; links = json.loads(read(pg, "tpe.json"))["rows"]; assert classes and links
            assert {c["class"] for c in classes} & set(WORDS), "no class in the example"
            rises = review.get_by_role("button", name=re.compile(r"^Rise \((\d+)\)")); rises.click(); rows = review.locator(".flow-table tbody tr"); expect(rows.first).to_contain_text("rises")
            for w, h in ((1280, 800), (1440, 900), (820, 1180), (1180, 820)):
                pg.set_viewport_size({"width": w, "height": h})      # the file panel closes on a narrow window: then nothing is wider than its place
                pg.wait_for_function("() => document.documentElement.scrollWidth <= innerWidth && [...document.querySelectorAll('.flow-table')].filter(t => t.offsetParent).every(t => t.offsetWidth <= t.parentElement.clientWidth + 1)", timeout=5000)
                if SHOTS: pg.screenshot(path=f"{SHOTS}/course-{w}.png")
            pg.set_viewport_size({"width": 1280, "height": 800}); rows.first.get_by_role("button").first.click(); review.locator(".flow-inspector").get_by_role("button", name="All details").click(); one = review.locator(".flow-one"); expect(one).to_contain_text("rises")
            chart = one.get_by_role("img", name=re.compile("^Area over time"))
            expect(chart).to_have_accessible_description("rises")
            expect(one.get_by_role("heading", name="Area over time", exact=True)).to_be_visible()
            chart.press("Home")
            expect(chart).to_have_attribute("aria-describedby", "flow-point-detail")
            chart.press("Escape")
            expect(chart).to_have_accessible_description("rises")
            if SHOTS: pg.screenshot(path=f"{SHOTS}/course-one.png")
            pg.close()
        step("confirmed times: the columns, their tabs, the four sizes", confirmed)
        def bytes_():
            pg, _ = visit(HR, True); formula = "C13H24N4O3S"; sets = ["trd.min_fold=2", "pls.width_max=30"]      # the molecule of the two example files
            pg.evaluate("async ([names, query, sets]) => { await FLOW.batch.start({ ...await FLOW.batch.fromData(names), sets, tp: { query, candidates: [], adduct: '', max: 0, confirmed: true } }, {}); }", [HR, formula, sets])
            subprocess.run([*cli_command(), "flow", "batch", *[str(DEMO / n) for n in HR], "--tp", formula, "--tp-confirmed", *[x for v in sets for x in ("--set", v)], "--out", str(tmp / "cli")], cwd=ROOT, check=True, capture_output=True)
            for name in ("tpo.json", "tpe.json", "trd.json", "pls.json"): same(name, read(pg, name), (tmp / "cli" / "g1" / "run" / name).read_text(encoding="utf-8"))
            pg.close()
        step("the reports are the bytes of the command", bytes_)
        def not_confirmed():
            pg, review = visit(HR, True); go(review).click(); expect(review.locator(".flow-table tbody tr").first).to_be_visible(timeout=RUN)
            expect(head(review, "Course")).to_have_count(0); expect(head(review, "Evidence")).to_have_count(0); pg.close()
        step("without the confirmation there is no such column", not_confirmed)
        step("no error in the page", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
        b.close()
finally:
    srv.terminate(); srv.wait()
for name, result in steps: print((name, result))
sys.exit(any(r != "ok" for _, r in steps))
