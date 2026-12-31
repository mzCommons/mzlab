"""The filters and the download above the table of the results of Flow (flow/lazy/flow-button-find.js), with the real engine: a filter narrows the rows and says how many of how many, one click
clears it, and the CSV and the workbook hold the shown rows or all of them, with area and height of every file. The bar fits the desktop and the tablet in both orientations.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_find.py"""
# covers: mzlab/web/app-flow-grid.css, mzlab/web/app-side-panels.css, flow/lazy/flow-button-find.js, flow/lazy/flow-button-result.js, flow/lazy/worker-flow-package.js
import base64, csv, io, os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

from cli_cmd import cli_command

FOLDER = """async () => {
  let d = await navigator.storage.getDirectory(); for (const n of ["mzlab", "flow", "batch", "g1"]) d = await d.getDirectoryHandle(n);
  const out = {}, b64 = b => { let s = ""; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192)); return btoa(s); };
  const read = async (at, dir) => { for await (const [n, h] of at.entries()) if (h.kind === "file") out[dir + n] = b64(new Uint8Array(await (await h.getFile()).arrayBuffer())); else await read(h, dir + n + "/"); };
  await read(d, ""); return out;
}"""

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:1500]))

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_find_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

DEMO = ROOT / "mzlab" / "web" / "esempi"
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
        pg = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce", accept_downloads=True).new_page(); pg.set_default_timeout(120000)
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(e){}")
        pg.on("pageerror", lambda e: errs.append(str(e)))
        names = ["HRMS-0min.mzML", "HRMS-10min.mzML"]
        pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); pg.set_input_files("#pick", [str(DEMO / n) for n in names])
        pg.wait_for_function(f"typeof E !== 'undefined' && E.files && E.files.length >= {len(names)}"); pg.locator("#flow-start").click()
        review = pg.locator("#flow-review"); start = review.get_by_role("button", name="Start", exact=True); expect(start).to_be_enabled(); start.click()
        bar = review.locator(".flow-find"); expect(bar).to_be_visible(timeout=120000)
        def toolbar():
            controls = bar.locator("form > input[type=text], form > select, summary")
            heights = controls.evaluate_all("els => els.map(el => el.getBoundingClientRect().height)")
            assert len(heights) == 5 and len(set(heights)) == 1 and heights[0] >= 34, heights
            icon = review.locator(".flow-sort").first
            expect(icon).to_be_visible()
            assert icon.evaluate("""el => {
                const style = getComputedStyle(el, "::after");
                return style.content === '""' && style.maskImage.includes("image/svg+xml")
                    && style.backgroundColor === style.color;
            }""")
        step("five equal toolbar controls and a text-coloured SVG sort icon", toolbar)
        rows = review.locator(".flow-table tbody tr")
        count = bar.locator("[role=status]")
        before = rows.count()

        def keyboard_download():
            menu = bar.locator(".flow-download")
            summary = menu.locator("summary")
            search = bar.get_by_role("textbox", name="Search")
            for moved in (False, True):
                summary.press("Enter")
                if menu.locator("fieldset").is_visible():
                    pg.keyboard.press("Tab")
                    expect(menu.get_by_role("radio", checked=True)).to_be_focused()
                pg.keyboard.press("Tab")
                expect(menu.get_by_role("button", name="CSV", exact=True)).to_be_focused()
                if moved:
                    # Move after the button starts writing, before the asynchronous result arrives.
                    search.evaluate("input => document.addEventListener('click', () => input.focus(), {once:true})")
                with pg.expect_download() as got:
                    pg.keyboard.press("Enter")
                assert got.value.suggested_filename.endswith("-results.csv")
                assert len(Path(got.value.path()).read_bytes().splitlines()) > 1
                expect(menu).to_have_js_property("open", False)
                expect(search if moved else summary).to_be_focused()
        step("CSV returns focus to Download unless the user has moved on", keyboard_download)

        def filters():
            assert before > 3, before
            bar.get_by_role("textbox", name="Search").fill("no such compound")
            expect(rows).to_have_count(0); expect(count).to_have_text(f"0 of {before} compounds")
            bar.get_by_role("button", name="Reset").click()
            expect(rows).to_have_count(before); expect(count).to_have_text("")
            first = rows.first.locator("td.num").first.inner_text()
            bar.locator("summary", has_text="More filters").click()
            bar.get_by_label("m/z from").fill(str(float(first) - 0.01)); bar.get_by_label("m/z to").fill(str(float(first) + 0.01))
            expect(count).to_contain_text(f" of {before}")
            assert 1 <= rows.count() < before, rows.count()
            bar.locator("summary", has_text="More filters").click()
        step("a filter narrows the rows and says how many, one click clears", filters)

        def take(label, scope=None):
            menu = bar.locator(".flow-download")
            if menu.get_attribute("open") is None: menu.locator("summary").click()
            if scope: menu.get_by_label(scope).check()
            with pg.expect_download() as got: menu.get_by_role("button", name=label, exact=True).click()
            return got.value.suggested_filename, Path(got.value.path()).read_bytes()

        def downloads():
            shown = rows.count()
            name, data = take("CSV", "shown")
            table = list(csv.reader(io.StringIO(data.decode())))
            assert name.endswith("-results.csv") and len(table) == shown + 1, (name, len(table), shown)
            head = table[0]
            for n in ("mz", "rt", "formula", "delta_mz_parent", "evidence", "datafile:HRMS-0min:area", "datafile:HRMS-10min:height"):
                assert n in head, head
            _, every = take("CSV", "all")
            assert len(every.decode().splitlines()) > shown + 1
            name, book = take("Excel", "shown")
            assert name.endswith(".xlsx") and book.startswith(b"PK"), name
        step("CSV and workbook of the shown rows and of all of them", downloads)

        def command():
            """The files of the page and of `flow results` on the folder of the same run."""
            made = {kind: take(label, "all")[1] for label, kind in (("CSV", "csv"), ("Excel", "xlsx"))}   # first: the command can take minutes to start
            for path, text in pg.evaluate(FOLDER).items():
                to = tmp / "cli" / path; to.parent.mkdir(parents=True, exist_ok=True); to.write_bytes(base64.b64decode(text))
            for kind, data in made.items():
                out = tmp / f"cli.{kind}"
                o = subprocess.run([*cli_command(), "flow", "results", str(tmp / "cli" / "run"), "--out", str(out)], cwd=ROOT, capture_output=True, encoding="utf-8")
                assert o.returncode == 0, o.stderr[-900:]
                assert data == out.read_bytes(), f"the {kind} of the page is not the one of flow results"
        step("the page saves the bytes of the command", command)

        def sizes():
            bar.get_by_role("button", name="Reset").click()
            for w, h in ((1280, 800), (1440, 900), (820, 1180), (1180, 820)):
                pg.set_viewport_size({"width": w, "height": h})
                pg.wait_for_function("() => document.documentElement.scrollWidth <= innerWidth && [...document.querySelectorAll('.flow-find')].every(t => t.scrollWidth <= t.clientWidth + 1)")
                if os.environ.get("SHOTS"): pg.screenshot(path=f"{os.environ['SHOTS']}/find-{w}.png")
                for part in (".flow-download",):
                    menu = review.locator(part)
                    menu.locator("summary").press("Enter")
                    box = menu.locator("summary + div").bounding_box()
                    assert box["x"] >= 0 and box["x"] + box["width"] <= w, (part, w, box)
                    if os.environ.get("SHOTS"): pg.screenshot(path=f"{os.environ['SHOTS']}/find-{w}-dl.png")
                    menu.locator("summary").press("Enter")
        step("the bar and its menus fit the four sizes", sizes)
        def nothing_shown():
            menu, search = bar.locator(".flow-download"), bar.get_by_role("textbox", name="Search")
            every = take("CSV", "all")[1]
            first = rows.first.locator("td.num").first.inner_text()
            menu.locator("summary").click()
            if menu.locator("fieldset").is_hidden():   # every row is on screen: a filter first, so there is a choice
                search.fill(first[:5]); expect(menu.locator("fieldset")).to_be_visible()
            menu.get_by_label("shown").check(); menu.evaluate("e => e.open = false")
            search.fill("no such compound"); expect(rows).to_have_count(0); expect(count).to_have_text(f"0 of {before} compounds")
            menu.locator("summary").click()
            expect(menu.get_by_label("shown (0)")).to_be_disabled()
            for label in ("CSV", "Excel"):
                expect(menu.get_by_role("button", name=label, exact=True)).to_be_disabled()
            menu.get_by_label("all").check()
            assert take("CSV")[1] == every   # every row only because «all» was picked
            menu.evaluate("e => e.open = false")
            search.fill(first[:5]); expect(count).to_contain_text(f" of {before}"); expect(rows).not_to_have_count(0)
            kept = rows.count()
            assert len(take("CSV", "shown")[1].decode().splitlines()) == kept + 1
            bar.get_by_role("button", name="Reset").click(); expect(rows).to_have_count(before)
            assert take("CSV", "all")[1] == every
        step("with no row shown, the shown rows cannot be saved", nothing_shown)
        step("no error in the page", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
        b.close()
finally:
    srv.terminate(); srv.wait()
for name, result in steps: print((name, result))
sys.exit(any(r != "ok" for _, r in steps))
