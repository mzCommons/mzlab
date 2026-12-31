"""At unit resolution a product of the Flow results keeps its label and its measured distance from the molecule in sight, and its formula waits under «Tentative formula» (flow/lazy/flow-button-result.js,
flow-button-compound.js), with the real engine on the example full scans: the molecule keeps its own formula, the copy says that the formula is tentative.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_tentative.py"""
# covers: flow/lazy/flow-button-compound.js, flow/lazy/flow-button-result.js, flow/lazy/flow-button-rows.js
import os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_tentative_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

DEMO = ROOT / "mzlab" / "web" / "esempi"
PARENT = "C14H13F4N3O2S"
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
        pg = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce", permissions=["clipboard-read", "clipboard-write"]).new_page(); pg.set_default_timeout(30000)
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(e){}")
        pg.on("pageerror", lambda e: errs.append(str(e)))
        names = [f"FullScan-{t}min.mzML" for t in (0, 5, 10, 15, 30)]
        pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); pg.set_input_files("#pick", [str(DEMO / n) for n in names])
        pg.wait_for_function(f"typeof E !== 'undefined' && E.files && E.files.length >= {len(names)}"); pg.locator("#flow-start").click()
        review = pg.locator("#flow-review"); table, one = review.locator(".flow-table"), review.locator(".flow-one")
        def run():
            box = review.get_by_role("combobox", name="Molecule to study")
            if box.input_value() != PARENT: box.fill(PARENT); box.press("Enter")
            start = review.get_by_role("button", name="Start", exact=True); expect(start).to_be_enabled(timeout=120000); start.click()
            expect(table.locator("tbody tr").first).to_be_visible(timeout=300000)
        step("the full scans run on their molecule", run)
        def rows():
            first = table.locator("tbody tr").first.locator("td[data-col=formula]"); expect(first).to_contain_text(PARENT)      # the formula the user gave stays
            tps = [(r.locator("td").first.inner_text(), r.locator("td[data-col=change]").inner_text()) for r in table.locator("tbody tr").all()[1:]]
            assert len(tps) >= 3, tps
            for said, change in tps:   # the label alone; the distance has the one decimal of the m/z, then at most the change that fits the nominal mass (one formula, or how many)
                assert re.fullmatch(r"[+\u2212]\d+\.\d(?:\s[+\u2212][A-Z][A-Za-z0-9]*|\s\d+ possible)?", change.strip()) and not re.search(r"C\d+H\d+", said), (said, change)
        step("a product shows its label and its distance in Da with the decimal of the m/z", rows)
        def details():
            table.get_by_role("button", name=re.compile("^TP 362")).first.press("Enter"); review.locator(".flow-inspector").get_by_role("button", name="All details").click()
            facts = one.locator(".flow-facts").first
            expect(facts).to_contain_text(re.compile(r"From the parent\u22121\.\d\sDa")); assert "Reaction" not in facts.inner_text() and "H2" not in facts.inner_text()
            assert not re.search(r"C\d+H\d+", one.locator(".flow-top").inner_text())
            part = one.locator("details", has=pg.locator("summary", has_text="Tentative formula")); expect(part).to_have_count(1); assert not part.evaluate("d => d.open")
            part.locator("summary").press("Enter")
            for word in ("From nominal mass only", "C14H11F4N3O2S", "\u2212H2", "Dehydrogenation"): expect(part).to_contain_text(word)
            other = one.locator("details", has=pg.locator("summary", has_text="Other formulas")); expect(other).to_have_count(1)
            other.locator("summary").press("Enter"); listed = [x.inner_text() for x in other.locator("li").all()]
            assert listed and all(re.fullmatch(r"(?:[A-Z][a-z]?\d*)+", x.strip()) for x in listed) and "C14H11F4N3O2S" not in listed, listed
            one.get_by_role("button", name="Copy", exact=True).first.click(); pg.wait_for_function("() => [...document.querySelectorAll('.flow-top [role=status]')].some(s => s.textContent === 'Copied')")
            text = pg.evaluate("navigator.clipboard.readText()"); lines = text.splitlines()
            assert "Tentative formula\tC14H11F4N3O2S" in lines and not any(x.lower().startswith("formula") for x in lines), text
        step("the page of a product: the formula, its change and its rule wait under Tentative formula, and the copy says so", details)
        def sizes():
            for w, h, theme in ((1280, 800, "light"), (1440, 900, "dark"), (820, 1180, "light"), (1180, 820, "dark")):
                pg.set_viewport_size({"width": w, "height": h}); pg.evaluate("t => { document.documentElement.dataset.theme = t; }", theme)
                pg.wait_for_function("() => document.documentElement.scrollWidth <= innerWidth")
                if os.environ.get("SHOTS"): one.screenshot(path=f"{os.environ['SHOTS']}/one-{w}.png")
            pg.keyboard.press("Escape"); expect(table).to_be_visible()
            if os.environ.get("SHOTS"): pg.screenshot(path=f"{os.environ['SHOTS']}/table.png")
        step("fits desktop and tablet in both themes; Escape goes back to the table", sizes)
        step("no error in the page", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for name, state in steps: print(f"{state:4} {name}")
print("page errors:", errs or "none")
sys.exit(1 if errs or any(s != "ok" for _, s in steps) else 0)
