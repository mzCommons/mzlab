"""The page of a product of the Flow results lists the ions the table groups under its row (`ions` of rete/1): m/z, what each ion is, its time and its largest area, the
ion that stands for the row marked, and a product with one ion has no such part. Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without).
Run from the repo root: python3 tests_e2e/e2e_flow_grouped_ions.py"""
# covers: flow/lazy/flow-button-compound.js, flow/lazy/flow-button-rows.js, mzlab/web/lang/en/flow-grouped.js
import os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_grouped_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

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
        # the example files have one ion per row: the network of the run gets three grouped ions on one product, as the engine writes them
        pg.add_init_script("""{ const parse = JSON.parse; JSON.parse = (...x) => { const v = parse(...x); if (v?.schema === 'rete/1') for (const n of v.nodes) if (n.tp_name === 'TP 333') n.ions = [
            { mz: n.mz, rt: n.rt, role: 'M', adduct: '[M+H]+', area: 2500000, main: true },
            { mz: n.mz + 1.00335, rt: n.rt, role: 'isotope', area: 1100000, main: false },
            { mz: n.mz + 21.98194, rt: n.rt, role: 'adduct', adduct: '[M+Na]+', area: 300000, main: false }]; return v; }; }""")
        pg.on("pageerror", lambda e: errs.append(str(e) + " " + str(getattr(e, "stack", ""))[:400]))
        one, table = pg.locator("#flow-review .flow-one"), pg.locator("#flow-review .flow-table")

        def open_product(name):
            table.locator("td:first-child button").filter(has_text=name).first.focus(); pg.keyboard.press("Enter")
            pg.locator(".flow-inspector").get_by_role("button", name="All details").click()
            expect(one.get_by_role("heading", level=2)).to_have_text(name)
            expect(one.get_by_text("Reading the signal")).to_have_count(0, timeout=60000)

        def listed():
            pg.goto(URL); pg.wait_for_selector("#drop", state="attached")
            pg.set_input_files("#pick", [str(ROOT / "mzlab" / "web" / "esempi" / n) for n in ("HRMS-0min.mzML", "HRMS-10min.mzML")])
            pg.wait_for_function("typeof E !== 'undefined' && E.files && E.files.length >= 2"); pg.locator("#flow-start").click()
            go = pg.locator("#flow-review").get_by_role("button", name="Start", exact=True); expect(go).to_be_enabled(timeout=120000); go.click()
            expect(table.locator("tbody tr").first).to_be_visible(timeout=120000)
            open_product("TP 333")
            part = one.locator("details", has=pg.locator("summary", has_text="Grouped ions"))
            expect(part).to_have_count(1)
            part.locator("summary").click()
            lines = part.locator("li"); expect(lines).to_have_count(3)
            expect(lines.nth(0)).to_contain_text("molecular ion"); expect(lines.nth(0)).to_contain_text("stands for the row"); expect(lines.nth(0)).to_contain_text("area 2.5")
            expect(lines.nth(1)).to_contain_text("isotopologue"); expect(lines.nth(2)).to_contain_text("[M+Na]+")
            expect(part.locator("li b")).to_have_count(1)
        step("a product lists its grouped ions with their areas and marks the one that stands for the row", listed)

        def alone():
            one.get_by_role("button", name="Results").click(); expect(one).to_have_count(0)
            names = table.locator("td:first-child button").filter(has_text=re.compile("^TP ")); other = [n for n in names.all_inner_texts() if n.strip() != "TP 333"][0].strip()
            open_product(other)
            expect(one.locator("summary", has_text="Grouped ions")).to_have_count(0)
        step("a product with one ion has no such part", alone)
        b.close()
finally: srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for name, state in steps: print(f"{state:4} {name}")
print("page errors:", errs or "none")
sys.exit(1 if errs or any(s != "ok" for _, s in steps) else 0)
