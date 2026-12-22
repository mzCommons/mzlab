"""Smartphone, the read-only table viewer (mzlab/web/telefono-tabelle.js, button «View tables» of the phone card; row PHONE-VIEWER of docs/studies/MZFLOW_STUDY.md).
At 390 px: the card gets a second button; it opens the list of tables (empty in a browser that never ran a Flow, with «Open .mzfeat…»); a real `.mzfeat` of the synthetic series
(tools/feat_mirato.py, aligned by the native example) chosen from disk opens one feature at a time with its slots behind tabs, one slot shown, previous / next and «Go» by id;
nothing runs: only the viewer scripts and the two table .wasm are fetched, never the engine, the drawing modules or the detection .wasm. The charts of the filled XIC, isotopes and MS2 slots come from the `.mztraces`
file (`mzlab-cli table row --id all --traces`, PHONE-TRACES) chosen beside the table, matched to it by the SHA-256 in its header; without it, or with the file of another table, the slot says so. No horizontal scroll, dark theme, axe.
Needs cargo (the native example) and numpy; the site needs the table and slots .wasm (CI builds them). Run from the repo root: python3 tests_e2e/e2e_telefono_tabelle.py"""
# covers: mzlab/web/telefono-tabelle.js, mzlab/web/telefono-scheda.js, mzlab/web/lang/en/phone.js
import shutil, subprocess, sys, tempfile, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401,E402  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js  # noqa: E402
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + type(e).__name__ + " " + " ".join(str(e).split())[:700]))
IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1"
if not shutil.which("cargo"):
    print("  ", ("table", "SKIP cargo is needed to build the synthetic .mzfeat")); sys.exit(0)
tmp = Path(tempfile.mkdtemp())
def sh(*a): return subprocess.run(a, cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout
data = tmp / "data"; data.mkdir()
sh(sys.executable, "tools/feat_mirato.py", "--seed", "2", "--profile", "piccolo", "--scale", "1.0", "--out", str(data))
idx = sorted(p.name for p in data.glob("*.mzidx")); nat = tmp / "nat"; nat.mkdir()
sh("cargo", "run", "--release", "-q", "-p", "mzlab-feat-wasm", "--example", "native", "--", str(nat), *[str(data / n) for n in idx], "--recipe", '{"polarity":1,"mode":"family"}')
TABLE = nat / "series.mzfeat"; assert TABLE.exists(), list(nat.iterdir())
TRACES = nat / "series.mztraces"; sh("cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "table", "row", str(TABLE), "--id", "all", "--traces", "--index", str(data), "--out", str(TRACES))
import json
with_ms2 = [d for d in map(json.loads, TRACES.read_text().splitlines()[1:]) if d["ms2"] is not None]
MS2_ID = next(d["id"] for d in with_ms2 if d["ms2"].get("own") is not False)   # a feature with an MS2 spectrum of its own ion in the file
NEAR = next(d for d in with_ms2 if d["ms2"].get("own") is False)               # one whose only MS2 isolated a neighbour: the chart says of which ion it is
OTHER = nat / "other.mztraces"; OTHER.write_text(TRACES.read_text().replace('"table_sha256":"', '"table_sha256":"00', 1))   # the traces of another table
site = tmp / "site"
import os
READY = ROOT / "site"      # the prepared site holds the table and slots .wasm; a site made here by build_site.py alone does not
if os.environ.get("MZLAB_PIPE_SITE"): site = Path(os.environ["MZLAB_PIPE_SITE"])
elif all((READY / "static" / "wasm-feat" / n / f"mzlab_feat_{n}_wasm_bg.wasm").exists() for n in ("table", "slots")): site = READY
else: sh(sys.executable, "tools/build_site.py", "--out", str(site))
PORT = free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(100):
    try: urllib.request.urlopen(f"http://127.0.0.1:{PORT}/", timeout=1).read(); break
    except Exception: __import__("threading").Event().wait(0.1)
U = f"http://127.0.0.1:{PORT}/"; errs = []
SLOTS = ["Structure", "Peak / XIC", "Kinetics", "MS2", "Isotopes / adducts", "UV-Vis", "SIM / MRM", "Link to parent", "Semi-quantitative estimate"]
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        def phone(scheme="light"):
            c = b.new_context(viewport={"width": 390, "height": 844}, device_scale_factor=2, is_mobile=True, has_touch=True, user_agent=IPHONE, color_scheme=scheme)
            q = c.new_page(); reqs = []
            q.on("pageerror", lambda e: errs.append(str(e)))
            q.on("console", lambda m: errs.append(m.text) if m.type == "error" else None)
            q.on("request", lambda r: reqs.append(r.url))
            q.goto(U + "?telefono=1"); q.wait_for_selector("#phone:not([hidden])", timeout=15000)
            return q, reqs
        def width_ok(q): assert q.evaluate("document.documentElement.scrollWidth") <= 390, q.evaluate("document.documentElement.scrollWidth")
        pg, reqs = phone()
        def button():
            assert pg.is_visible("#phtables") and pg.inner_text("#phtables") == "View tables" and pg.is_visible("#phopen")
            assert pg.evaluate("document.querySelector('#phtables').getBoundingClientRect().height") >= 44
            assert not [u for u in reqs if "telefono-tabelle" in u or "mzfinder/" in u], "the viewer is read only when the button is pressed"
        step("the card has «View tables» beside «Open anyway»; nothing of the viewer is fetched yet", button)
        def empty():
            pg.click("#phtables"); wait_for_js(pg, "document.querySelector('#phview .phv-note') && document.querySelector('#phview .phv-note').textContent.includes('No feature table')", timeout=60000)
            assert pg.is_visible("#phview") and pg.is_hidden("#phopen") and "Read only" in pg.inner_text("#phview")
            assert pg.locator("#phview .phv-item").count() == 0 and pg.locator("#phview button", has_text="Open .mzfeat…").count() == 1
            width_ok(pg)
        step("the list is empty in a browser that never ran a Flow and offers «Open .mzfeat…»", empty)
        def opens():
            pg.set_input_files("#phview input[type=file]", str(TABLE))
            wait_for_js(pg, "document.querySelectorAll('#phview .phv-tab').length === 9", timeout=60000)
            assert pg.inner_text("#phview .phv-head").startswith("Feature "), pg.inner_text("#phview .phv-head")
            assert "m/z" in pg.inner_text("#phview .phv-sub") and "series.mzfeat" in pg.inner_text("#phview .phv-sub")
            assert pg.evaluate("[...document.querySelectorAll('#phview .phv-tab')].map(b => b.textContent)") == SLOTS
        step("a .mzfeat from disk opens the first feature with its nine slots behind tabs", opens)
        def one_slot():
            shown = lambda: pg.evaluate("[...document.querySelectorAll('#phview .tpsl-card')].filter(c => !c.hidden).map(c => c.dataset.slot)")
            assert shown() == ["xic"], shown()
            pg.click("#phview .phv-tab[data-slot=kinetics]"); assert shown() == ["kinetics"] and pg.get_attribute("#phview .phv-tab[data-slot=kinetics]", "aria-selected") == "true"
            pg.focus("#phview .phv-tab[data-slot=kinetics]"); pg.keyboard.press("ArrowRight"); assert shown() == ["ms2"], shown()
            t = pg.inner_text("#phview .tpsl-card:not([hidden])"); assert "MS2" in t and ("filled" in t or "empty" in t or "not applicable" in t), t
            pg.click("#phview .phv-tab[data-slot=uv]"); assert "empty" in pg.inner_text("#phview .tpsl-card:not([hidden])")
        step("one slot at a time: the tab chooses it, arrows move between tabs, the state is a word", one_slot)
        def move():
            first = pg.inner_text("#phview .phv-head"); assert pg.is_disabled("#phview .phv-nav button >> nth=0"), "prev is not disabled on the first"
            pg.click('#phview button[aria-label="Next feature"]'); wait_for_js(pg, f"document.querySelector('#phview .phv-head').textContent !== {first!r}")
            assert "2 of" in pg.inner_text("#phview .phv-pos") and pg.get_attribute("#phview .phv-tab[aria-selected=true]", "data-slot") == "uv", ("the tab is kept", pg.inner_text("#phview .phv-pos"), pg.get_attribute("#phview .phv-tab[aria-selected=true]", "data-slot"))
            pg.click('#phview button[aria-label="Previous feature"]'); wait_for_js(pg, f"document.querySelector('#phview .phv-head').textContent === {first!r}")
            ident = first.split(" ")[1]
            pg.fill("#phview input[type=number]", "999999"); pg.click("#phview .phv-find button"); assert "No feature has the id 999999" in pg.inner_text("#phview .phv-table .phv-note"), pg.inner_text("#phview .phv-table .phv-note")
            pg.fill("#phview input[type=number]", ident); pg.click("#phview .phv-find button"); assert pg.inner_text("#phview .phv-head") == first, (first, pg.inner_text("#phview .phv-head"))
            width_ok(pg)
        step("previous and next keep the tab; «Go» finds an id and says when there is none", move)
        def nothing_ran():
            heavy = [u for u in reqs if any(k in u for k in ("pyodide", "draw.js", "openchemlib", "ketcher", "esempi/", "explore.js", "grafici.js", "hr.js", "banco.js", "rust-worker", "feat-worker", "wasm-feat/feat", "wasm-feat/proofs"))]
            assert not heavy, heavy
            wasm = sorted({u.rsplit("/", 1)[1] for u in reqs if u.endswith(".wasm")}); assert wasm == ["mzlab_feat_slots_wasm_bg.wasm", "mzlab_feat_table_wasm_bg.wasm"], wasm
            assert [u for u in reqs if "mzfinder/36_feature_qc.js" in u] and [u for u in reqs if "mzfinder/44_tp_riga.js" in u]
            assert not [u for u in reqs if u.endswith(".mzidx")], "a phone holds no .mzidx"
        step("nothing runs: only the viewer scripts and the two table .wasm are fetched", nothing_ran)
        def back():
            pg.click("#phview .phv-table > .phv-btn"); assert pg.is_visible("#phview .phv-home") and pg.locator("#phview .phv-item").count() == 1, (pg.locator("#phview .phv-item").count(), pg.inner_text("#phview"))
            assert "series" in pg.inner_text("#phview .phv-item") and "rows" in pg.inner_text("#phview .phv-item") and "files" in pg.inner_text("#phview .phv-item"), pg.inner_text("#phview .phv-item")
            pg.click("#phview .phv-item"); wait_for_js(pg, "document.querySelectorAll('#phview .phv-tab').length === 9", timeout=30000)
            pg.click("#phview .phv-table > .phv-btn"); pg.click("#phview .phv-home > .phv-btn:last-child"); assert pg.is_visible("#phopen") and pg.is_hidden("#phview"), (pg.is_visible("#phopen"), pg.is_hidden("#phview"), pg.evaluate("document.querySelector('#phone').className"))
        step("Back returns to the list (the facts of the table come from Rust) and to the card", back)
        def no_traces():
            pg.click("#phtables"); wait_for_js(pg, "document.querySelector('#phview input[type=file]')", timeout=60000)
            pg.set_input_files("#phview input[type=file]", str(TABLE)); wait_for_js(pg, "document.querySelectorAll('#phview .phv-tab').length === 9", timeout=60000)
            pg.click("#phview .phv-tab[data-slot=xic]")
            t = pg.inner_text("#phview .tpsl-card:not([hidden])"); assert "no traces file (.mztraces)" in t and "mzlab-cli table row --id all --traces" in t, t
            assert pg.locator("#phview .tpsl-card:not([hidden]) svg").count() == 0
        step("without a traces file the XIC slot says what makes one and draws nothing", no_traces)
        def other_table():
            pg.click("#phview .phv-table > .phv-btn"); pg.set_input_files("#phview input[type=file]", [str(TABLE), str(OTHER)])
            wait_for_js(pg, "document.querySelectorAll('#phview .phv-tab').length === 9", timeout=60000)
            assert "no traces file (.mztraces)" in pg.inner_text("#phview .tpsl-card:not([hidden])"), pg.inner_text("#phview .tpsl-card:not([hidden])")
        step("the traces of another table (other SHA-256 in the header) are not used", other_table)
        def charts():
            pg.click("#phview .phv-table > .phv-btn"); pg.set_input_files("#phview input[type=file]", [str(TABLE), str(TRACES)])
            wait_for_js(pg, "document.querySelectorAll('#phview .phv-tab').length === 9", timeout=60000)
            wait_for_js(pg, "document.querySelector('#phview .tpsl-card[data-slot=xic] svg')", timeout=30000)
            lab = lambda slot: pg.evaluate(f"[...document.querySelectorAll('#phview .tpsl-card[data-slot={slot}] svg')].map(s => s.getAttribute('aria-label'))")
            assert lab("xic") == ["XIC, all samples"], lab("xic")
            assert pg.evaluate("document.querySelectorAll('#phview .tpsl-card[data-slot=xic] svg path.tr').length") >= 2
            # the spectrum slots are drawn only where the table holds the evidence (a filled slot): jump to a feature whose MS2 is in the file
            for d, title in ((NEAR, f"MS2 of a co-isolated ion, m/z {NEAR['ms2']['prec']:.4f}"), (None, "MS2")):
                fid = d["id"] if d else MS2_ID
                pg.fill("#phview input[type=number]", str(fid)); pg.click("#phview .phv-find button")
                wait_for_js(pg, f"document.querySelector('#phview .phv-head').textContent.split(' ')[1] === '{fid}'", timeout=30000)
                pg.click("#phview .phv-tab[data-slot=ms2]"); wait_for_js(pg, "document.querySelector('#phview .tpsl-card[data-slot=ms2] svg')", timeout=30000)
                assert lab("ms2") == [title], (lab("ms2"), title)
            pg.focus("#phview .tpsl-card[data-slot=xic] svg"); pg.evaluate("document.querySelector('#phview .tpsl-card[data-slot=xic] svg').focus()")
            width_ok(pg)
        step("with the .mztraces chosen beside the table the XIC and MS2 slots draw their charts from it", charts)
        def data_table():
            pg.click("#phview .phv-tab[data-slot=xic]")
            wait_for_js(pg, "(() => { const s = document.querySelector('#phview .tpsl-card[data-slot=xic] svg'); return !!s && s.getBoundingClientRect().width > 0; })()", timeout=10000)      # the tab redraws its card: focus the chart only once it is drawn and visible
            wait_for_js(pg, "(() => { const s = document.querySelector('#phview .tpsl-card[data-slot=xic] svg'); s.focus(); return document.activeElement === s; })()", timeout=10000)
            pg.keyboard.press("t")
            wait_for_js(pg, "document.querySelector('dialog[open] table, .tdati table')", timeout=10000)
            assert "Intensity" in pg.inner_text("dialog[open]:has(table), .tdati:has(table)"), pg.inner_text("body")[:300]      # the export dialog of Draw shares the .tdati class (#4367): take the one with a table
            pg.keyboard.press("Escape")
        step("the T key on the chart opens its data table (TDATI)", data_table)
        AXE = lib.axe_path()
        def dark_axe(scheme):
            q, _ = phone(scheme); q.click("#phtables"); wait_for_js(q, "document.querySelector('#phview .phv-note')", timeout=60000)
            q.set_input_files("#phview input[type=file]", [str(TABLE), str(TRACES)]); wait_for_js(q, "document.querySelector('#phview .tpsl-card[data-slot=xic] svg')", timeout=60000)
            q.click("#phview .phv-tab[data-slot=isotopes]"); width_ok(q)
            tiny = q.evaluate("[...document.querySelectorAll('#phview button, #phview input')].filter(e => e.offsetParent && e.getBoundingClientRect().height < 44).map(e => e.className)"); assert not tiny, tiny
            if AXE:
                if not q.evaluate("!!window.axe"): q.add_script_tag(path=AXE)
                v = q.evaluate("axe.run(document.getElementById('phview'), {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.nodes.length]))")
                assert not v, v
        step("light theme: targets of 44 px, no horizontal scroll, axe", lambda: dark_axe("light"))
        step("dark theme: targets of 44 px, no horizontal scroll, axe", lambda: dark_axe("dark"))
        b.close()
finally:
    srv.terminate()
for n, r in steps: print(("PASS " if r == "ok" else "FAIL ") + n + ("" if r == "ok" else " :: " + r))
if errs: print("page errors:", errs[:3])
sys.exit(1 if any(r != "ok" for _, r in steps) or errs else 0)
