"""One plan for the Flow page and its canvas (flow/lazy/flow-button-canvas.js), on two demo files. Advanced shows the plan of the page. A value changed there comes back as a setting of the page.
A second table (from the alignment, before the gaps are filled) added there makes a custom plan: the page says so, its cards do too, the run gives the bytes of `mzlab-cli flow batch --plan`, a new visit still has it, and one button goes back to the automatic plan. With two groups each has its own.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_one_plan.py"""
# covers: flow/lazy/flow-button-canvas.js, flow/lazy/flow-button-dialog.js, flow/lazy/flow-button-steps.js, flow/lazy/flow-web-batch.js
import json, os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from cli_cmd import cli_command

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-flowplan-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_one_plan_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

RAW = [ROOT / "mzlab" / "web" / "esempi" / n for n in ("HRMS-0min.mzML", "HRMS-10min.mzML")]
CANVAS = "() => FLOW.current && FLOW.current.plan.steps.length > 3 && FLOW.current.plan.inputs.some(i => i.name === 'HRMS-0min.mzML')"
STORED = """async name => { let d = await navigator.storage.getDirectory(); for (const n of ["mzlab", "flow", "batch", "g1", "run"]) d = await d.getDirectoryHandle(n);
  return (await (await d.getFileHandle(name)).getFile()).text(); }"""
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
        pg.goto(URL); pg.wait_for_selector("#drop", state="attached")
        pg.set_input_files("#pick", [str(f) for f in RAW])
        pg.wait_for_function("typeof E !== 'undefined' && E.files && E.files.length >= 2")
        pg.locator("#flow-start").click()
        review = pg.locator("#flow-review"); start = review.get_by_role("button", name="Start", exact=True)
        find = pg.get_by_role("tab", name="Find peaks"); custom = review.get_by_text("custom plan; the settings below")
        def ready(): expect(start).to_be_enabled(timeout=120000)
        def advanced():
            pg.locator("#flow-advanced").click(); pg.wait_for_function(CANVAS)
        def back():
            pg.locator("#flow-back").click(); expect(pg.locator("#flow-page")).to_be_visible(); ready()
        def edit(js): pg.evaluate("js => { const S = FLOW.current; (0, eval)('(S => {' + js + '})')(S); S.refresh(null); }", js)

        def seen():
            ready(); expect(find).to_contain_text("Automatic")
            advanced(); expect(pg.locator("#flow-group")).to_be_hidden()          # one group: nothing to choose
            assert pg.evaluate("FLOW.current.problems.length") == 0, pg.evaluate("FLOW.current.problems")
            back(); expect(find).to_contain_text("Automatic"); expect(custom).to_have_count(0)
        step("Advanced shows the plan of the page, and going back without a change leaves it automatic", seen)

        def early():
            page_plan = pg.evaluate("FLOW.current.plan.steps.map(s => s.id)"); assert len(page_plan) > 5, page_plan
            q = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce").new_page(); q.set_default_timeout(120000); q.goto(URL)   # a browser of its own: a second tab opens the files of the first again
            q.wait_for_selector("#drop", state="attached")
            q.locator("#flow-start").click(); q.locator("#flow-open-file").set_input_files({"name": "early.json", "mimeType": "application/json", "buffer": pg.evaluate("FLOW.exportText(FLOW.current.plan)").encode()})
            expect(q.locator("#flow-page")).to_contain_text("Open the files for early.json in Data."); q.evaluate("setView('data')"); q.set_input_files("#pick", [str(f) for f in RAW])
            q.wait_for_function("typeof E !== 'undefined' && E.files && E.files.length >= 2")
            q.evaluate("() => { UPBUSY++; document.querySelector('#flow-start').click(); document.querySelector('#flow-advanced').click(); }")      # a file is still opening: the page has no plan yet
            q.wait_for_function("!!window.FLOW?.current?.refresh"); assert q.locator("#flow-review").count() == 0, "the settings did not wait for the files"
            q.evaluate("UPBUSY--")      # no event tells that a loading ended: the page goes on by itself under Advanced
            q.wait_for_function("ids => FLOW.current && JSON.stringify(FLOW.current.plan.steps.map(s => s.id)) === JSON.stringify(ids)", arg=page_plan)
            expect(q.locator("#flow-review")).to_contain_text("The settings of early.json are in the steps below.")      # opened before its files
            # a DDA file is open as two parts, and it is one sample
            assert q.evaluate("FLOW.samplesFromData().samples.map(s => s.file)") == [f.name for f in RAW]
            assert q.evaluate("FLOW.message({ key: 'error.filterNoBlank', params: {} })") == q.evaluate("I18N.t('error.filterNoBlank')")
            q.close()
        step("Advanced opened before the page has its plan takes the plan of the page; its samples are the files; its errors are sentences", early)

        def late():
            """The plan of the page takes long: what was opened or edited before it is still there."""
            text = pg.evaluate("FLOW.exportText(FLOW.current.plan)").encode()
            q = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce", service_workers="block").new_page(); q.on("pageerror", lambda e: errs.append(str(e)))      # nothing kept from before: the engine is fetched
            held, shut = [], [True]      # every held request is answered in the end: one left open ended in a traceback when the browser closed
            q.route("**/wasm-feat/flowplan/*.wasm", lambda r: held.append(r) if shut else r.continue_())
            def there(): q.set_input_files("#pick", [str(f) for f in RAW]); q.wait_for_function("typeof E !== 'undefined' && E.files && E.files.filter(f => !f.gone).length >= 2")
            q.goto(URL); q.wait_for_selector("#drop", state="attached"); there(); q.locator("#flow-start").click()
            q.wait_for_function("document.querySelector('#flow-review') && !!window.FLOW?.planWasm")
            # the module of the plans is held until its `batch` waits for `go()`: the files are read, no plan is made
            q.evaluate("() => { const w = FLOW.planWasm, make = w.batch, gate = new Promise(done => { window.go = done; }); window.asked = 0; w.batch = async (...a) => { window.asked++; await gate; return make(...a); }; }")
            shut.clear(); [r.continue_() for r in held]      # goes on
            q.locator("#flow-open-file").set_input_files({"name": "kept.json", "mimeType": "application/json", "buffer": text})
            q.wait_for_function("QTOOLS.guidedPlan === null && window.asked > 0")      # the settings read it and wait for their plan
            q.evaluate("removeAllFiles()"); expect(q.locator("#flow-page")).to_contain_text("Open the files for kept.json in Data.")
            there(); q.locator("#flow-start").click(); q.locator("#flow-advanced").click(); q.wait_for_function("!!FLOW.current?.refresh")
            q.evaluate("() => { const S = FLOW.current; FLOW.addStep(S.plan, S.reg, 'table.filter'); S.refresh(null); }")
            mine = q.evaluate("JSON.stringify(FLOW.current.plan)")
            q.wait_for_function("window.asked > 1"); q.evaluate("go()")      # asked again for the files opened again
            expect(q.locator("#flow-review")).to_contain_text("The settings of kept.json are in the steps below.", timeout=60000)
            q.wait_for_function("[...document.querySelectorAll('#flow-review button')].some(b => b.textContent === 'Start' && !b.disabled)")
            assert q.evaluate("JSON.stringify(FLOW.current.plan)") == mine, "the plan of the page took the place of an edited one"
            q.locator("#flow-back").click(); expect(q.locator("#flow-review").get_by_role("button", name="Start", exact=True)).to_be_enabled(timeout=60000)
            q.locator("#flow-advanced").click(); q.wait_for_function(CANVAS)      # opened again: the plan of the page
            assert q.evaluate("names => FLOW.samplesFor(FLOW.current, names).cs?.length", [f.name for f in RAW]) == 2, "the tables of Advanced know the roles of the files"
            q.close()
        step("the plan of the page comes late: an opened plan is not lost with its files, an edited canvas stays, and Advanced has the sample list", late)

        def names():
            """The page, the cards and the panel hold the form of the same step together: no id repeats, and a label of the panel names and focuses the field beside it."""
            advanced(); pg.evaluate("FLOW.current.reveal('det', 'min_height')"); panel = pg.locator(".flx-insp .fl-form"); expect(panel.locator("[data-fk=fl-alg-det]")).to_be_visible()
            assert pg.locator("[data-fk=fl-alg-det]").count() == 3, "the three places"
            twice = pg.evaluate("() => { const n = {}; for (const e of document.querySelectorAll('[id^=\"fl-\"]')) n[e.id] = (n[e.id] || 0) + 1; return Object.keys(n).filter(k => n[k] > 1); }")
            assert not twice, twice
            lost = pg.evaluate("""() => [...document.querySelectorAll(':is(.fl-form, .fl-ports) :is([for], [aria-describedby], [aria-controls])')].filter(e => { const f = e.closest('.fl-form, .fl-ports');
              return ['for', 'aria-describedby', 'aria-controls'].some(a => e.hasAttribute(a) && !f.contains(document.getElementById(e.getAttribute(a)))); }).map(e => e.outerHTML.slice(0, 160))""")
            assert not lost, lost
            field = panel.get_by_label("Algorithm", exact=True); expect(field).to_have_attribute("data-fk", "fl-alg-det")
            panel.locator("label", has_text="Algorithm").first.click(); expect(field).to_be_focused(); back()
        step("the fields of a step have their own name in each of the places that show them", names)

        def value():
            advanced(); edit("const d = S.plan.steps.find(s => s.id === 'det'); d.params = { ...d.params, min_height: 12345 };"); back()
            expect(find).to_contain_text("1 setting changed"); expect(custom).to_have_count(0)
            advanced(); assert pg.evaluate("FLOW.current.plan.steps.find(s => s.id === 'det').params.min_height") == 12345
            back(); expect(find).to_contain_text("1 setting changed")
            review.get_by_role("button", name="Reset").click(); expect(find).to_contain_text("Automatic"); ready()
        step("a value changed on the canvas is a setting of the page, and Reset takes it away", value)

        def aimed():
            """A search that finds no row says why; the button of the setting that decided opens the next run in Advanced, on that field, by mouse and by keyboard. The value typed there is the one of the next answer."""
            review.get_by_label("All signals").check(); ready()
            for limit, press in ((None, "click"), ("2000000", "Enter")):
                start.click(); expect(review.locator("tbody tr").first).to_be_visible(timeout=240000)
                review.locator(".flow-ion-search summary").first.click()
                review.get_by_text(re.compile(r"^All \(")).click(); mz = review.get_by_label("Ion m/z")
                mz.fill("365.106"); mz.press("Enter")      # in the example files, under the minimum height
                change = review.get_by_role("button", name="Change det.min_height"); expect(change).to_be_enabled()
                if limit: expect(review).to_contain_text("under the minimum height " + limit)
                change.click() if press == "click" else change.press(press)
                field = pg.locator(".flx-insp [data-fk=fl-p-det-min_height]"); expect(field).to_be_focused(timeout=60000)
                assert pg.evaluate("FLOW.current.plan.inputs.some(i => i.name === 'HRMS-0min.mzML')"), "the plan of the run"
                field.fill("2000000"); field.press("Tab"); back(); expect(find).to_contain_text("1 setting changed")
            review.get_by_role("button", name="Reset").click(); expect(find).to_contain_text("Automatic"); ready()
        step("the setting named by a search that finds nothing opens Advanced on its field", aimed)

        def own():
            review.locator("#flow-step-files").click(); review.get_by_label("All signals").check(); ready()   # the example files propose their molecule; the `flow batch --plan` below has none
            advanced(); edit("FLOW.addStep(S.plan, S.reg, 'export.table_csv').in.table = 'ali.table';"); back()
            expect(custom).to_have_count(1); expect(find).to_contain_text("Custom plan"); find.click()
            expect(pg.locator("#flow-panel-find")).to_contain_text("The plan of the canvas decides this step")
            expect(pg.locator("#flow-panel-find .flow-forms section")).to_have_count(0)
            plan = pg.evaluate("FLOW.exportText(FLOW.current.plan)"); (tmp / "mine").mkdir(); (tmp / "mine" / "mzflow.json").write_text(plan, encoding="utf-8")
            start.click(); expect(review.locator("tbody tr").first).to_be_visible(timeout=240000)
            mine = json.loads(plan)["steps"][-1]["id"]; assert mine in [s["id"] for s in json.loads(pg.evaluate(STORED, "plan.json"))["steps"]]
            o = subprocess.run([*cli_command(), "flow", "batch", *map(str, RAW), "--plan", f"g1={tmp / 'mine' / 'mzflow.json'}", "--out", str(tmp / "cli"), "--json"], cwd=ROOT, capture_output=True, encoding="utf-8")
            assert o.returncode == 0, (o.stdout[-600:], o.stderr[-900:])
            run = tmp / "cli" / "g1" / "run"; csv = [f.name for f in run.glob("*.csv")]; assert len(csv) == 2, list(run.iterdir())
            for name in csv: assert pg.evaluate(STORED, name).encode() == (run / name).read_bytes(), name
            assert json.loads(o.stdout)["groups"][0]["own_plan"] is True
        step("a step added on the canvas makes a custom plan, and its run gives the files of `flow batch --plan`", own)

        def again():
            review.get_by_role("button", name="New run").click(); ready(); expect(custom).to_have_count(1)
            for w, h in ((1440, 900), (1024, 768), (768, 1024)):
                pg.set_viewport_size({"width": w, "height": h}); assert pg.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth"), w
            review.get_by_role("button", name="Use the automatic plan").press("Enter")
            expect(custom).to_have_count(0); ready(); expect(find).to_contain_text("Automatic")
        step("a new run starts from the custom plan, and one button goes back to the automatic one", again)

        def opened():
            """A saved plan (Open…): of these files, as settings or as a custom plan; of other files, only its settings; and a file that is no plan."""
            def give(name, plan): pg.locator("#flow-open-file").set_input_files({"name": name, "mimeType": "application/json", "buffer": (plan if isinstance(plan, str) else json.dumps(plan)).encode()})
            advanced(); auto = json.loads(pg.evaluate("FLOW.exportText(FLOW.current.plan)")); back()
            mine = json.loads(json.dumps(auto)); next(s for s in mine["steps"] if s["id"] == "det").setdefault("params", {})["min_height"] = 23456
            give("mine.json", mine); expect(review).to_contain_text("The settings of mine.json are in the steps below."); expect(find).to_contain_text("1 setting changed"); expect(custom).to_have_count(0); ready()
            review.get_by_role("button", name="Reset").click(); expect(find).to_contain_text("Automatic"); expect(review).not_to_contain_text("mine.json"); ready()
            other = json.loads(json.dumps(mine).replace("HRMS-", "Other-")); other["steps"][-1]["id"] = "last"
            give("other.json", other); expect(review).to_contain_text("other.json was made for other files. Its settings are in the steps below. Steps not used here: last."); expect(find).to_contain_text("1 setting changed"); ready()
            give("built.json", (tmp / "mine" / "mzflow.json").read_text(encoding="utf-8")); expect(custom).to_have_count(1); expect(find).to_contain_text("Custom plan"); ready()
            review.get_by_role("button", name="Reset").click(); expect(custom).to_have_count(0); ready()
            give("list.json", '{"format":"mzflow/1"}'); expect(review).to_contain_text("list.json: "); ready()
            review.get_by_role("button", name="Reset").click(); ready()
        step("a saved plan opens on the page: its settings, or a custom plan", opened)

        def groups():
            """Two groups (the second file of the series with its scans marked negative): each has its plan on the canvas, and a sample list changed there stays with its group."""
            other = tmp / "HRMS-neg.mzML"; other.write_bytes(RAW[1].read_bytes().replace(b"MS:1000130", b"MS:1000129").replace(b"positive scan", b"negative scan"))
            pg.evaluate("setView('data')"); pg.set_input_files("#pick", str(other)); pg.wait_for_function("E.files.some(f => f.file.startsWith('HRMS-neg'))"); pg.locator("#flow-start").click()
            expect(pg.locator("#flow-step-files")).to_contain_text("3 files", timeout=120000); ready(); advanced()
            pick = pg.locator("#flow-group"); expect(pick.locator("option")).to_have_text(["dda at hr resolution, HRMS-0min.mzML +1", "dda at hr resolution, HRMS-neg.mzML"])
            edit("const t = JSON.parse(S.samplesJson['samples.json']); Object.assign(t.samples[0], { kind: 'blank', time: null }); S.samplesJson['samples.json'] = JSON.stringify(t);")
            pick.select_option(index=1); pg.wait_for_function("FLOW.current.plan.inputs.some(i => i.name === 'HRMS-neg.mzML')")
            back(); expect(custom).to_have_count(1); expect(review).to_contain_text("HRMS-0min.mzML +1: custom plan"); expect(pg.locator("#flow-step-files")).to_contain_text("1 blank, 2 sample")
            expect(find).to_contain_text("Automatic"); expect(find).to_contain_text("Custom plan")
            review.get_by_role("button", name="Reset").click(); expect(custom).to_have_count(0); expect(pg.locator("#flow-step-files")).not_to_contain_text("blank")
        step("two groups: each has its plan on the canvas, and a changed sample list stays with its group", groups)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)

for s in steps: print(s)
print("page errors:", errs[:5])
sys.exit(1 if errs or any(not r.startswith("ok") for _, r in steps) else 0)
