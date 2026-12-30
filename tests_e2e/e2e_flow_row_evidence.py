"""The page of one row of the Flow results (flow/lazy/flow-button-compound.js, flow-button-traces.js, worker-flow-mirror.js): the XIC of every file with the edges of the peak, the MS2 spectrum and the library spectrum of a candidate. The library is made
here from the MS2 spectra that the page saves, with invented names, so each candidate must share peaks. Then a unit-resolution and an MRM run, a result without its library and one without its raw files, and the same library installed.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_row_evidence.py"""
# covers: flow/lazy/flow-button-compound.js, flow/lazy/flow-button-figures.js, flow/lazy/flow-button-traces.js, flow/lazy/flow-button-libraries.js, mzlab/web/libreria-flow.js, flow/lazy/worker-flow-mirror.js, flow/lazy/flow-button-result.js, flow/lazy/flow-button-dialog.js, TP_Mine/files/feat-worker.js
import os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib_flow import add_library  # noqa: E402

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_row_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

DEMO = ROOT / "mzlab" / "web" / "esempi"
HR = [DEMO / n for n in ("HRMS-0min.mzML", "HRMS-10min.mzML")]

def library(mgf):
    """Two invented compounds for each spectrum of the MGF: one with all its peaks, one with every second peak."""
    out = []
    for k, ion in enumerate(re.findall(r"BEGIN IONS(.*?)END IONS", mgf, re.S)):
        prec, peaks = re.search(r"PEPMASS=([0-9.]+)", ion)[1], [line.split()[:2] for line in ion.splitlines() if re.match(r"[0-9]", line)]
        if len(peaks) < 6: continue
        for name, kept in ((f"Invented {k} all", peaks), (f"Invented {k} half", peaks[::2])):
            smiles = "CCO" if name.endswith(" all") else "CCN"
            out.append(f"NAME: {name}\nSMILES: {smiles}\nPRECURSORMZ: {prec}\nPRECURSORTYPE: [M+H]+\nIONMODE: Positive\nNum Peaks: {len(kept)}\n" + "\n".join(" ".join(x) for x in kept) + "\n")
    return "\n".join(out).encode()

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
            if files: pg.get_by_label("All signals").check()   # the example files propose their molecule
            return pg
        def start(pg, lib_bytes=None):
            go = pg.locator("#flow-review").get_by_role("button", name="Start", exact=True); expect(go).to_be_enabled(timeout=120000)
            if lib_bytes:
                pg.get_by_role("tab", name="Identify").click()
                add_library(pg, lib_bytes)
                expect(pg.get_by_role("tab", name="Identify")).to_contain_text("1 librar"); expect(go).to_be_enabled(timeout=120000)
            go.click(); expect(pg.locator("#flow-review tbody tr").first).to_be_visible(timeout=120000)
        def leave(pg):
            """Back to the table, if the page of a row is open."""
            place = pg.locator("#flow-review .flow-one")
            if place.count(): pg.keyboard.press("Escape"); expect(place).to_have_count(0)
            return place
        def open_row(pg, k=0, name=None):
            """Opens the page of row `k`, or of the one called `name`, with the keyboard and waits for its evidence: the numbers of the row in the table and the page."""
            place = leave(pg)
            tr = pg.locator("#flow-review tbody tr[data-uid]"); tr = tr.filter(has=pg.get_by_role("button", name=name, exact=True)) if name else tr.nth(k); cells = tr.locator("td:first-child, td[data-col=mz], td[data-col=rt]").all_inner_texts()   # name, m/z, retention time
            tr.locator("button").focus(); pg.keyboard.press("Enter"); pg.locator("#flow-review .flow-inspector").get_by_role("button", name="All details").click()
            expect(place.get_by_role("heading", level=2)).to_be_focused(timeout=60000); expect(place.get_by_text("Reading the signal")).to_have_count(0, timeout=60000)
            return cells, place
        def edges(place):
            """Apex and edges of the peak, as the description of the XIC says them."""
            # the figure is drawn one frame after its text goes: until then the first drawing of the page is the one of the areas
            fig = place.locator(".flow-figure svg[aria-label^='Chromatogram of each sample']")
            expect(fig, "no signal: " + " / ".join(place.get_by_role("status").all_inner_texts())).to_have_count(1, timeout=30000)
            said = fig.get_attribute("aria-label"); m = re.search(r"top at ([0-9.]+) min, peak from ([0-9.]+) to ([0-9.]+) min", said); assert m, said[:600]
            return [float(x) for x in m.groups()]
        ran, made = page(HR), {}

        def alone():
            facts = ran.locator("#flow-review .flow-files .flow-kind").first; expect(facts).to_contain_text("with MS2", timeout=120000)
            start(ran); more = ran.locator("#flow-review").get_by_role("button", name="Show more", exact=True)
            while more.is_visible(): more.click()   # the first rows of the table can stand below: the best ones come first
            ran.locator("#flow-review .flow-sort[data-key=mz]").click(); ran.locator("#flow-review .flow-sort[data-key=mz]").click()   # smallest m/z first
            for k in range(6):
                cells, place = open_row(ran, k); apex, lo, hi = edges(place)
                assert abs(apex - float(cells[2])) < 0.02 and lo - 0.01 <= apex <= hi + 0.01, f"row {k}: the XIC is not the one of the row: {cells} {apex, lo, hi}"
                assert place.locator("svg rect.window").count() >= 1 and place.locator("svg .band").count() == 0 and place.locator(".flow-mirror").count() == 0
            leave(ran); ran.get_by_role("tab", name="Identify").click()
            with ran.expect_download() as d: ran.get_by_role("button", name=re.compile("Save MS2 spectra")).click()
            made["lib"] = library(Path(d.value.path()).read_text()); assert made["lib"].count(b"NAME") > 6
        step("without a library: the XIC of each row has its apex between its edges", alone)

        def against():
            pg = made["pg"] = page(HR); start(pg, made["lib"]); pg.get_by_role("button", name=re.compile("^With a name")).click()
            for k in range(3):
                cells, place = open_row(pg, k); name = cells[0].strip(); canvas = place.locator("canvas.flow-mirror"); expect(canvas).to_be_visible(timeout=60000)
                picks = place.get_by_role("group", name="Library spectrum to compare with").get_by_role("button"); names = picks.all_inner_texts()
                assert name in names and picks.nth(names.index(name)).get_attribute("aria-pressed") == "true", (name, names)
                lines = canvas.evaluate("c => JSON.parse(c.dataset.lines).length"); assert lines >= 6, lines
                card = place.locator(".flow-match-card")
                expect(card.locator('[role="img"] svg').first).to_be_visible(timeout=15000)
                expect(card.locator("h4")).to_have_text(name)
                other = names.index(name.replace(" all", " half")); picks.nth(other).click()   # the same spectrum with half of its peaks
                expect(card.locator("h4")).to_have_text(names[other])
                expect(card.locator('[role="img"] svg')).to_be_visible()
                card.get_by_role("button", name="Inspect match").click()
                expect(pg.locator("#lw-detail h4")).to_have_text(names[other], timeout=15000)
                expect(pg.locator("#lw-mol svg")).to_be_visible()
                pg.locator("#lw-x").click()
                if k == 0:
                    inspect = card.get_by_role("button", name="Inspect match")
                    dialog = pg.locator("#libwhat")
                    for width, height in ((1440, 900), (768, 1024), (390, 844)):
                        pg.set_viewport_size({"width": width, "height": height})
                        for theme in ("light", "dark"):
                            pg.evaluate("t => { document.documentElement.dataset.theme = t; document.body.style.zoom = '125%' }", theme)
                            inspect.press("Enter")
                            expect(dialog).to_be_visible()
                            expect(dialog.locator("#lw-detail h4")).to_have_text(names[other])
                            for item in (dialog, dialog.locator("#lw-x")):
                                bounds = item.bounding_box()
                                assert bounds and bounds["x"] >= 0 and bounds["y"] >= 0, bounds
                                assert bounds["x"] + bounds["width"] <= width + 1, bounds
                                assert bounds["y"] + bounds["height"] <= height + 1, bounds
                            pg.keyboard.press("Escape")
                            expect(inspect).to_be_focused()
                    pg.evaluate("document.body.style.zoom = ''; document.documentElement.dataset.theme = 'light'")
                    pg.set_viewport_size({"width": 1280, "height": 800})
                fewer = place.locator("canvas.flow-mirror").evaluate("c => JSON.parse(c.dataset.lines).length"); assert 0 < fewer < lines, (lines, fewer)
                expect(place.locator(".flow-ms2")).to_have_count(0)   # the same spectrum is not drawn twice
        step("with a library: the spectrum of the row against its name and against the next candidate", against)

        def installed():
            pg = made["inst"] = page(HR); go = pg.locator("#flow-review").get_by_role("button", name="Start", exact=True); pg.get_by_role("tab", name="Identify").click()
            box = pg.get_by_role("group", name="Installed libraries"); expect(box).to_contain_text("No library for these files", timeout=120000)
            box.get_by_role("button", name="Libraries").click(); expect(pg.locator("#libdlg")).to_be_visible(); pg.keyboard.press("Escape"); expect(pg.locator("#libdlg")).to_be_hidden()
            add = """async ([name, text]) => { await LIB.call("add", { file: new File([text], name) }); }"""; text = made["lib"].decode()
            pg.evaluate(add, ["positive.msp", text]); pg.evaluate(add, ["negative.msp", text.replace("[M+H]+", "[M-H]-").replace("Positive", "Negative")])
            tick = box.get_by_role("checkbox"); expect(tick).to_have_count(1, timeout=60000); expect(tick).to_be_checked(); expect(box).to_contain_text(re.compile(r"positive.*[0-9.]+ MB", re.S)); expect(box).not_to_contain_text("negative")
            card = pg.get_by_role("tab", name="Identify"); expect(card).to_contain_text("1 library", timeout=60000)
            tick.focus(); pg.keyboard.press("Space"); expect(card).to_contain_text("No library", timeout=60000); expect(tick).to_be_focused(); pg.keyboard.press("Space"); expect(card).to_contain_text("1 library", timeout=60000)
            expect(go).to_be_enabled(timeout=120000); go.click(); expect(pg.locator("#flow-review tbody tr").first).to_be_visible(timeout=120000)
            names = lambda p: p.locator("#flow-review tbody tr[data-uid]").evaluate_all("rows => rows.map(r => r.innerText)")
            pg.get_by_role("button", name=re.compile("^With a name")).click(); leave(made["pg"]); made["pg"].locator("#flow-review tbody tr[data-uid] button").first.wait_for(); assert names(pg) == names(made["pg"]), "the installed library names other rows than its file"
            _, place = open_row(pg); expect(place.locator("canvas.flow-mirror")).to_be_visible(timeout=60000); pg.context.close(); open_row(made["pg"])
        step("an installed library of the ion mode is on, with its size, and gives the names of its file", installed)

        def narrow():
            pg = made["pg"]; place = pg.locator("#flow-review .flow-one")
            for w, h in ((1440, 900), (1024, 768), (768, 1024)):
                pg.set_viewport_size({"width": w, "height": h}); pg.evaluate("() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))")
                box = place.evaluate("e => { const b = e.getBoundingClientRect(), c = e.querySelector('canvas'); return [b.right, innerWidth, c.width / devicePixelRatio, c.clientWidth]; }")
                assert box[0] <= box[1] and abs(box[2] - box[3]) <= 1, (w, box)
        step("1440 px and tablet in both orientations: nothing is cut, the drawing follows the width", narrow)

        def again():
            pg = made["pg"]; leave(pg); pg.get_by_role("tab", name="Export").click()
            with pg.expect_download() as d: pg.get_by_role("button", name="Save result").click()
            made["pkg"] = Path(d.value.path()).read_bytes()
            pg.reload(); pg.wait_for_selector("#drop", state="attached"); pg.locator("#flow-start").click(); pg.locator("#flow-last").click()
            expect(pg.locator("#flow-review tbody tr").first).to_be_visible(timeout=120000); pg.get_by_role("button", name=re.compile("^With a name")).click(); _, place = open_row(pg)
            expect(place.locator(".flow-figure svg").first).to_be_visible(); expect(place.locator(".flow-ms2 svg[aria-label]")).to_have_count(1)   # the indexes that the browser keeps
            expect(place).to_contain_text("Run Flow again with the library to see its spectrum here."); pg.context.close()
            pg = page(); pg.locator("#flow-open-file").set_input_files({"name": "a.flowpkg", "mimeType": "application/octet-stream", "buffer": made["pkg"]})
            expect(pg.locator("#flow-review tbody tr").first).to_be_visible(timeout=120000); _, place = open_row(pg)
            expect(place).to_contain_text("Open them in Data to see it: HRMS-0min.mzML, HRMS-10min.mzML"); pg.context.close()
        step("a result opened again: its spectra without the library; without the raw files it says which to open", again)

        def others():
            for names, text in ((("FullScan-0min.mzML", "FullScan-10min.mzML"), re.compile("^Chromatogram of each sample: top at .*peak from")), (("MRM-Sample-0min.mzML", "MRM-Sample-10min.mzML"), "This row is a transition")):
                pg = page([DEMO / n for n in names]); start(pg); pg.locator("#flow-review tbody tr button").first.click(); pg.locator("#flow-review .flow-inspector").get_by_role("button", name="All details").click()
                one = pg.locator("#flow-review .flow-one")
                if isinstance(text, str): expect(one).to_contain_text(text, timeout=60000)
                else: expect(one.locator(".flow-figure svg").first).to_have_attribute("aria-label", text, timeout=60000)
                pg.context.close()
        step("a unit-resolution run shows the signal, a transition says where it is", others)
        b.close()
finally: srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for name, state in steps: print(f"{state:4} {name}")
print("page errors:", errs or "none")
sys.exit(1 if errs or any(s != "ok" for _, s in steps) else 0)
