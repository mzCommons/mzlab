"""What the Flow page says to a person who uses it for the first time (#7352), with the real engine: an empty page explains itself and opens the example files; a file left out has its reason in words
and Start is off with a reason; a file that declares no polarity runs as positive if it says electron ionization, else with the answer of the user, and gives the bytes of the CLI (#7355); a run without a library says so before and after, with the way to choose one; the table has its own button and the files of the single steps wait in a closed list.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_plain_words.py"""
# covers: flow/lazy/flow-button-dialog.js, flow/lazy/flow-button-steps.js, flow/lazy/flow-button-result.js, mzlab/web/tpmine-loader.js
import json, os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from cli_cmd import cli_command

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_plain_words_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

RAW = [ROOT / "mzlab" / "web" / "esempi" / n for n in ("HRMS-0min.mzML", "HRMS-10min.mzML")]
GC = ROOT / "mzlab" / "web" / "esempi" / "GC-EI.mzML"
# the same run without its ionisation: nothing says the polarity
MUTE = tmp / "mute.mzML"
MUTE.write_text(re.sub(r'<cvParam[^>]*MS:1000389[^>]*/>', "", GC.read_text()).replace('value="EI scan"', 'value="scan"').replace("GC-EI", "mute"))
# every reason of `flow auto` and `flow batch`, read in the source: a new one needs its words
CODES = sorted({c for f in ("auto.rs", "batch_own.rs") for c in re.findall(r'(?:skip\(\s*&f\.name,\s*|reason: |Err\(\(\s*|^ +)"([a-z]+_[a-z_]+|duplicate)"', (ROOT / "crates/mzlab-core/src/flow" / f).read_text(), re.M)} - {"preset_unknown"})
assert {"unknown_polarity", "duplicate", "duplicate_name", "not_in_plan", "preset_mismatch", "no_preset", "not_lc_ms"} <= set(CODES), CODES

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
        def page(files=(), **more):
            """A browser with a storage of its own, on the Flow page, with `files` open in Data."""
            pg = b.new_context(**{"viewport": {"width": 1280, "height": 800}, "reduced_motion": "reduce", **more}).new_page(); pg.set_default_timeout(120000)
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
            pg.on("pageerror", lambda e: errs.append(str(e) + " " + str(getattr(e, "stack", ""))[:400]))
            pg.goto(URL); pg.wait_for_selector("#drop", state="attached")
            if files:
                pg.set_input_files("#pick", [str(f) for f in files])
                pg.wait_for_function("(n) => typeof E !== 'undefined' && E.files && E.files.length >= n", arg=len(files))
            pg.locator("#flow-start").click()
            return pg
        def empty():
            pg = page(); none = pg.locator("#flow-page .fp-none"); expect(none.locator("p:visible")).to_have_count(1); expect(none).to_contain_text("Open data files to build a table of compounds.")
            expect(none.locator("svg")).to_have_attribute("aria-hidden", "true")
            load = pg.locator("#flow-open")
            expect(load).to_have_accessible_name("Import results, plans or tables…")
            expect(none.get_by_role("button", name="Open files", exact=True)).to_have_class("fp-files")
            expect(load).to_have_accessible_description(re.compile("saved result.*plan.*table"))
            with pg.expect_file_chooser() as saved:
                load.press("Enter")
            assert saved.value.element.get_attribute("id") == "flow-open-file" and saved.value.is_multiple()
            with pg.expect_file_chooser() as raw:
                none.get_by_role("button", name="Open files", exact=True).press("Enter")
            assert raw.value.element.get_attribute("id") == "pick" and raw.value.is_multiple()
            none.get_by_role("button", name="Try example files").press("Enter")
            expect(pg.locator("#demochoice")).to_be_visible(); expect(pg.locator("#demobtn")).to_be_focused(); expect(pg.locator("#demobtn")).to_have_attribute("aria-expanded", "true")
            pg.set_input_files("#pick", [str(RAW[0])]); pg.wait_for_function("typeof E !== 'undefined' && E.files && E.files.length"); pg.context.close()
        step("an empty page says what Flow makes and opens the example files", empty)

        def opening():
            pg = page(); pg.evaluate("E.files = [{file:'big.mzML', k:0, vis:true, _pre:true}]; document.dispatchEvent(new CustomEvent('filelist'))")
            none = pg.locator("#flow-page .fp-none"); expect(none).to_contain_text("still opening"); expect(pg.locator("#flow-page")).not_to_contain_text("cannot be read")
            pg.evaluate("E.files = []"); expect(none).to_contain_text("Open data files to build a table of compounds.")          # the loading failed: no event says it
            pg.set_input_files("#pick", [str(RAW[0])]); expect(pg.locator("#flow-review").get_by_role("button", name="Start", exact=True)).to_be_enabled(); pg.context.close()
        step("a file still opening is not a file that cannot be read", opening)

        def many_opening():
            """Ten files dropped, Flow opened at once: the page counts them, and the settings neither start again at each file nor lose what was typed (#7774)."""
            pg = page(); say = "document.dispatchEvent(new CustomEvent('filelist'))"; none = pg.locator("#flow-page .fp-none"); review = pg.locator("#flow-review")
            pg.evaluate("UPBUSY++; window.was = OPENNOW.incoming; OPENNOW.incoming = () => [...window.was(), 'later.mzML']")          # a large file that is still read
            pg.set_input_files("#pick", [str(RAW[0])]); expect(none).to_contain_text("1 of 2 files are ready"); expect(review).to_have_count(0)
            none.get_by_role("button", name="Go on with the ready file").click()
            start = review.get_by_role("button", name="Start", exact=True); expect(start).to_be_enabled(); expect(review).to_contain_text("Start leaves out 1 file still opening")
            review.get_by_text("One molecule").click(); preset = review.get_by_label("Preset").first; preset.select_option("hrms")
            box = review.locator(".flow-molecule [role=combobox]"); box.fill("C6H"); pg.evaluate("window.box = document.querySelector('#flow-review')")
            pg.set_input_files("#pick", [str(RAW[1])]); pg.wait_for_function("E.files.length >= 2"); expect(review).to_contain_text("leaves out 2 files")
            assert pg.evaluate("window.box === document.querySelector('#flow-review')"), "the settings started again at a new file"
            expect(box).to_have_value("C6H"); expect(box).to_be_focused()
            pg.evaluate("OPENNOW.incoming = window.was; UPBUSY--; " + say)          # all open: one new page of settings, with the same answers
            expect(review.locator(".flow-files summary")).to_have_text("All 2 open files"); expect(start).to_be_enabled(); expect(review).not_to_contain_text("still opening")
            expect(box).to_have_value("C6H"); expect(box).to_be_focused(); expect(preset).to_have_value("hrms"); pg.context.close()
        step("many files opening: one wait with a count, one page of settings, nothing typed is lost", many_opening)

        def fault():
            """A fault of the program reaches the user in words, its own text only the console."""
            pg = page(); logs = []; pg.on("console", lambda m: logs.append(m.text) if m.type == "error" else None)
            pg.evaluate("Object.defineProperty(window.QTOOLS, 'guidedFlow', { get: () => () => window.gone.away(), set() {} })"); pg.set_input_files("#pick", [str(RAW[0])])
            expect(pg.locator("#flow-guided")).to_contain_text("Reload the page"); expect(pg.locator("#flow-page")).not_to_contain_text("undefined"); assert any("away" in t for t in logs), logs; pg.context.close()
        step("a fault of the program is said in words", fault)

        def roles():
            """A role set in the sample table reaches the run, also with the page open; without one the name says it."""
            pg = page([ROOT / "mzlab" / "web" / "esempi" / f"FullScan-{t}min.mzML" for t in (0, 5)]); review = pg.locator("#flow-review"); card = review.get_by_role("tab", name=re.compile("^Files"))
            expect(card).to_contain_text("1 time zero, 1 sample")
            for role, said in (("blank", "1 time zero, 1 blank"), ("qc", "1 time zero, 1 QC")):
                pg.evaluate("role => SAMPLES.apply([{ file: E.files.find(f => f.file.includes('5min')).file, role }])", role); expect(card).to_contain_text(said)
            review.get_by_label("All signals").check(); start = review.get_by_role("button", name="Start", exact=True); expect(start).to_be_enabled(); start.click()
            expect(review.locator("tbody tr").first).to_be_visible(timeout=120000); review.get_by_role("tab", name=re.compile("^Export")).click()
            with pg.expect_download() as d: review.get_by_role("button", name="Save batch report").click()
            seen = review.locator(".flow-table tbody tr").evaluate_all("rows => rows.map(r => +[...r.cells].find(c => /^[0-9]+\\/[0-9]+$/.test(c.textContent)).textContent.split('/')[0])")
            assert len(seen) > 20 and seen == sorted(seen, reverse=True), "the rows found in both files are not the first"
            assert [f["role"] for f in json.loads(Path(d.value.path()).read_bytes())["groups"][0]["files"]] == ["t0", "qc"]; pg.context.close()
        step("a role of the sample table is the one of the run", roles)

        def in_da():
            pg = page([ROOT / "mzlab" / "web" / "esempi" / "FullScan-0min.mzML"]); review = pg.locator("#flow-review"); panel = review.get_by_role("tabpanel")
            for name in ("Find peaks", "Align"):
                review.get_by_role("tab", name=re.compile("^" + name)).click(); expect(panel.locator(".fl-form:visible").first).to_be_visible(); expect(panel.locator("label:visible", has_text="(ppm)")).to_have_count(0)
            review.get_by_role("tab", name=re.compile("^Find peaks")).click(); one = panel.get_by_label("m/z tolerance", exact=True); expect(one).to_have_attribute("placeholder", "0.5"); expect(one).to_have_accessible_description("Da"); pg.context.close()
        step("unit-resolution files have their tolerance in Da: the engine refuses one in ppm", in_da)

        def trend():
            """The table of a series: a curve for each row in the place of an empty Level and of a column that repeats the names."""
            pg = page([ROOT / "mzlab" / "web" / "esempi" / f"FullScan-{t}min.mzML" for t in (0, 5, 30)]); review = pg.locator("#flow-review")
            review.get_by_role("button", name="Start", exact=True).click(); expect(review.get_by_role("button", name=re.compile(r"^TP \("))).to_be_visible(timeout=120000)
            heads = review.locator(".flow-table thead th").all_inner_texts(); assert heads == ["Signal", "m/z", "Δm/z", "Formula", "RT (min)", "Highest sample", "Trend, 0 to 30 min", "Detected"], heads
            first = review.locator(".flow-table tbody tr").first; expect(first).to_contain_text("flufenacet"); expect(first.locator("td[data-col=formula]")).to_have_text("C14H13F4N3O2S"); expect(first).not_to_contain_text("Parent")
            curve = first.get_by_role("img", name="Largest at 0 min"); expect(curve.locator("circle")).to_have_count(3); expect(review.locator(".flow-table td small", has_text="Possible product").first).to_be_visible()
            ys = curve.locator("circle").evaluate_all("c => c.map(x => +x.getAttribute('cy'))"); assert ys[0] == min(ys) and ys[0] < ys[2], ys
            assert first.bounding_box()["height"] < 56, first.bounding_box(); pg.context.close()
        step("a series shows the trend of each row, and no column is empty or repeats the names", trend)

        def left_out():
            pg = page([MUTE]); review = pg.locator("#flow-review")
            expect(review).to_contain_text("mute.mzML is left out: the file does not say if it is in positive or negative mode."); expect(review).to_contain_text("so Start is off")
            expect(review.get_by_role("button", name="Start", exact=True)).to_be_disabled(); expect(review).not_to_contain_text("unknown_polarity")
            review.locator(".flow-files").get_by_role("checkbox").first.uncheck(); expect(review).to_contain_text("Select at least one file."); pg.context.close()
        step("a file left out has its reason in words", left_out)

        def same_as_cli(pg, file, *option):
            """Start on the page and `flow batch` on the same file: the table and the notes."""
            review = pg.locator("#flow-review"); review.get_by_role("button", name="Start", exact=True).click(); expect(review.locator("tbody tr").first).to_be_visible(timeout=120000)
            review.get_by_role("tab", name=re.compile("^Export")).click(); got = {}
            for name, label in (("csv.csv", "Save the table (CSV)"), ("batch.json", "Save batch report")):
                with pg.expect_download() as d: review.get_by_role("button", name=label).click()
                got[name] = Path(d.value.path()).read_bytes()
            out = tmp / ("cli" + "".join(option)); done = subprocess.run([*cli_command(), "flow", "batch", str(file), "--out", str(out), *option], cwd=ROOT, capture_output=True, encoding="utf-8"); assert done.returncode == 0, done.stderr[-600:]
            assert got["csv.csv"] == (out / "g1" / "run" / "csv.csv").read_bytes(), "another table than the CLI"
            page_notes, cli_notes = (json.loads(b)["groups"][0]["notes"] for b in (got["batch.json"], (out / "batch.json").read_bytes())); assert page_notes == cli_notes, (page_notes, cli_notes)
            return page_notes

        def electron_ionization():
            pg = page([GC]); review = pg.locator("#flow-review"); expect(review.locator(".flow-files").get_by_role("checkbox").first).to_have_accessible_name(re.compile("positive \\(electron ionization\\)"))
            expect(review.get_by_label("Some files do not say their ion mode")).to_be_hidden(); assert any("deduced from electron ionization" in n for n in same_as_cli(pg, GC)); pg.context.close()
        step("a file that says electron ionization runs as positive, and the record says it is deduced", electron_ionization)

        def answered():
            pg = page([MUTE]); review = pg.locator("#flow-review"); ask = review.get_by_label("Some files do not say their ion mode"); expect(ask).to_be_visible(); expect(review).to_contain_text("mute.mzML is left out")
            ask.select_option(label="negative"); expect(review).not_to_contain_text("is left out"); expect(review.get_by_role("button", name="Start", exact=True)).to_be_enabled()
            review.get_by_role("button", name="Reset").click(); expect(review).to_contain_text("mute.mzML is left out"); expect(ask).to_have_value(""); pg.context.close()
            pg = page([MUTE]); pg.get_by_label("Some files do not say their ion mode").select_option(label="negative"); expect(pg.get_by_role("button", name="Start", exact=True)).to_be_enabled()
            assert any("negative is the answer of the user" in n for n in same_as_cli(pg, MUTE, "--polarity", "neg"))
            pg.get_by_role("button", name="New run").click(); expect(pg.get_by_label("Some files do not say their ion mode")).to_have_value("-1"); pg.context.close()
        step("a file that says nothing asks for the polarity, and the answer is the one of --polarity", answered)

        def codes():
            pg = page([MUTE]); expect(pg.locator("#flow-review")).to_contain_text("is left out")
            said = pg.evaluate("codes => codes.map(reason => QTOOLS.guided.words.left({ file: 'a.mzML', reason, detail: 'uv' }))", CODES)
            for code, text in zip(CODES, said): assert code not in text and "flow." not in text and "{" not in text and text.startswith("a.mzML is left out: "), (code, text)
            assert pg.evaluate("QTOOLS.guided.words.left({ file: 'a.mzML', reason: 'new_code' })") == "a.mzML is left out: new_code"; pg.context.close()
        step("every reason of the engine has its words", codes)

        def no_library(size):
            pg = page(RAW, viewport=size); review = pg.locator("#flow-review"); tab = lambda name: review.get_by_role("tab", name=re.compile("^" + name))
            expect(tab("Files")).to_contain_text("1 time zero, 1 sample"); kind = review.get_by_role("heading", name="High resolution, MS1 and DDA"); expect(kind).to_be_visible(); expect(kind).to_have_attribute("title", re.compile("^The files are"))
            for raw in ("hrms", "hr resolution", "Budget", "no library given"): expect(review).not_to_contain_text(raw)
            review.get_by_role("button", name="Choose a library").click(); expect(tab("Identify")).to_have_attribute("aria-selected", "true"); expect(tab("Identify")).to_be_focused()
            review.get_by_role("button", name="Start", exact=True).click(); expect(review.locator("tbody tr").first).to_be_visible(timeout=120000)
            expect(tab("Identify")).to_contain_text("No library"); expect(tab("Files")).to_contain_text("2 files")
            tab("Files").click(); expect(review.get_by_role("tabpanel")).to_contain_text(re.compile(r"High resolution, MS1 and DDA\s*HRMS-")); expect(review.get_by_role("tabpanel")).not_to_contain_text("g1")
            tab("Export").click(); steps_of = review.locator("details", has_text="Files of the single steps"); assert not steps_of.evaluate("d => d.open")
            with pg.expect_download() as d: review.get_by_role("button", name="Save the table (CSV)").click()
            assert d.value.suggested_filename == "flow-g1.csv"      # the example files have a molecule: the table with its products (#7858)
            steps_of.locator("summary").press("Enter")
            with pg.expect_download() as d: steps_of.get_by_role("button", name="Save grp.json").click()
            assert d.value.suggested_filename == "grp.json", d.value.suggested_filename
            wide = review.evaluate("d => d.scrollWidth <= d.clientWidth ? null : [d.scrollWidth, d.clientWidth, [...d.querySelectorAll('*')].filter(e => e.getBoundingClientRect().right > d.getBoundingClientRect().right).slice(0, 4).map(e => e.tagName + '.' + e.className + ' ' + e.textContent.slice(0, 60))]"); assert wide is None, wide
            tab("Identify").click(); review.get_by_role("button", name="Choose a library").click()
            expect(pg.locator("#flow-review-title")).to_have_text("Files and settings"); expect(tab("Identify")).to_have_attribute("aria-selected", "true"); pg.context.close()
        def gone():
            """A file moved between the settings and Start: the results name it, they do not only count one file less (FLOW-MOVED-FILE)."""
            pg = page(RAW); review = pg.locator("#flow-review"); start = review.get_by_role("button", name="Start", exact=True); expect(start).to_be_enabled()
            pg.evaluate("(run => { FLOW.batch.start = (q, o) => run({ ...q, unreadable: [{ file: 'gone.mzML', detail: 'moved or deleted since it was opened' }] }, o); })(FLOW.batch.start)")
            start.click(); expect(review.locator("tbody tr").first).to_be_visible(timeout=120000)
            expect(review.locator(".flow-problem")).to_have_text("gone.mzML is left out: the file cannot be read (moved or deleted since it was opened)."); pg.context.close()
        step("a file that is gone at the start of the run is named beside the results", gone)

        for size in ({"width": 1280, "height": 800}, {"width": 768, "height": 1024}):
            step(f"a run without a library says so and shows the way, {size['width']} px", lambda: no_library(size))
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
