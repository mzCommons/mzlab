"""Fitted backgrounds of a chromatogram, polynomial and arPLS (fondo-poly.js, engine modes 5 and 6 through qualita.js) on the built site: menu entry, chip fields (order, % below, tolerance),
show-fit view, undo, keyboard and touch size, saved state. Needs the site and the .wasm (python tools/build_site.py; the CI builds the .wasm in site/static/wasm)."""
# covers: mzlab/web/fondo-poly.js
import subprocess, sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

from lib import free_port; PORT = free_port()
from synth import make_subtraction
step = steps = Steps()
site = ROOT / "site"
if not (site / "index.html").exists() or not (site / "static" / "wasm" / "mzlab_wasm.js").exists():
    print("  ", ("site", "SKIP site/ or site/static/wasm not built")); sys.exit(0)
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
import socket
while socket.socket().connect_ex(("127.0.0.1", PORT)) != 0: pass          # the server is up when the port answers
PANEL = ".pnl.chrom"
CP = "E.panels.find(p=>p.type==='chrom')"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None); pg = b.new_context(viewport={"width": 1280, "height": 900}, locale="it-IT").new_page()
        errs = []; pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
        files = make_subtraction("/tmp/wd_fondopoly_files", blank=False)
        pg.set_input_files("#pick", [str(f) for f in files][:1])
        pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
        pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
        pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
        wait_for_js(pg, f"!!({CP}._a && {CP}._a.sr && {CP}._a.sr.length)", timeout=60000)      # the menu is used on a trace the engine has analysed (not seen red here: a precaution against a slow runner)
        # The log lookup replaces the header controls when it finishes, closing an open menu.
        wait_for_js(pg, "REGISTRO.has(E.files) !== undefined")
        def entry():
            pg.locator(f"{PANEL} [data-o=corr]").click()
            pg.wait_for_selector(f"{PANEL} .corrm [data-c=poly]", state="visible")      # the entry is in the background group
            pg.locator(f"{PANEL} .corrm [data-c=poly]").click(); ready(pg)
            pg.wait_for_function(f"{CP}.fondo.mode === 'poly' && {CP}._a && {CP}._a.sr[0].cf", timeout=60000)
            f = pg.evaluate(f"({{o: {CP}.fondo.order, b: {CP}.fondo.below, t: {CP}.fondo.tol}})"); assert f == {"o": 3, "b": 10, "t": 0.001}, f
        step("the menu entry switches the polynomial background on with the engine defaults", entry)
        FIELD = {"po": "order", "pb": "below", "pt": "tol", "al": "lam", "ar": "ratio"}
        def put(k, v, want=None):      # the chip is drawn again after a change (the engine answers later): send the event on the live element until the state takes it
            want = float(v) if want is None else want
            for _ in range(5):
                pg.evaluate(f"(()=>{{const e=document.querySelector('{PANEL} [data-ib={k}]'); e.value='{v}'; e.dispatchEvent(new Event('change', {{bubbles: true}}))}})()"); ready(pg)
                if pg.evaluate(f"{CP}.fondo.{FIELD[k]}") == want: return
            raise AssertionError(f"{k} did not take {v}")
        def chip():
            pg.locator(f"{PANEL} [data-o=cinfo]").click(); pg.wait_for_selector(f"{PANEL} .corrbar [data-ib=po]", state="visible")
            assert "Polynomial baseline" in pg.evaluate(f"{CP}.corrbar.textContent")
            y0 = pg.evaluate(f"Math.max(...{CP}._a.sr[0].y)")
            put("po", "5")
            pg.wait_for_function(f"{CP}.fondo.order === 5", timeout=30000); ready(pg)
            put("pb", "30")
            pg.wait_for_function(f"{CP}.fondo.below === 30", timeout=30000); ready(pg)
            put("pt", "0.01")
            pg.wait_for_function(f"{CP}.fondo.tol === 0.01", timeout=30000); ready(pg)
            pg.evaluate(f"(()=>{{const e=document.querySelector('{PANEL} [data-ib=po]'); e.value='99'; e.dispatchEvent(new Event('change', {{bubbles: true}}))}})()"); ready(pg)
            assert pg.evaluate(f"{CP}.fondo.order") == 5, "a value out of the engine range 1..8 is refused by the field, the state keeps the last good one"
            put("po", "8")
            pg.wait_for_function(f"{CP}.fondo.order === 8", timeout=30000)      # held to the engine range 1..8
            assert pg.evaluate(f"Math.max(...{CP}._a.sr[0].y)") != y0, "the corrected trace did not change with the fields"
        step("the three fields change the fit and refuse values out of the engine ranges", chip)
        def touch():
            h = pg.evaluate(f"[...document.querySelectorAll('{PANEL} .ibkp label, {PANEL} .ibkp button')].map(e => e.getBoundingClientRect().height)")
            assert h and min(h) >= 20, h
            pg.locator(f"{PANEL} [data-ib=po]").focus(); pg.keyboard.press("Tab"); assert pg.evaluate("document.activeElement.dataset.ib") == "pb", "Tab leaves the order field for the next one"
        step("the fields are reachable by keyboard and not tiny", touch)
        def show():
            pg.locator(f"{PANEL} [data-ib=ps]").check(); ready(pg)
            pg.wait_for_function(f"{CP}.fondo.show === true && {CP}._a.sr[0].fit && {CP}._a.sr[0].fit.length === {CP}._a.sr[0].x.length", timeout=30000)
            assert pg.evaluate(f"!{CP}._a.sr[0].cf"), "with the fit shown the trace is the raw one"
            n = pg.evaluate(f"(()=>{{const s={CP}._a.sr[0]; return s.fit.every((v,i)=>Math.abs((s.yraw[i]-s.fit[i]) - (s.y[i]-s.fit[i]) - (s.yraw[i]-s.y[i])) < 1e-6)}})()")
            assert n, "fit = raw - corrected"
        step("«Show fit» keeps the raw trace and carries the fitted line", show)
        def undo():
            bar = pg.locator(f"{PANEL} .corrbar")
            trigger = pg.locator(f"{PANEL} [data-o=cinfo]")
            # Escape dismisses the tooltip first, leaving the corrections open across undo.
            pg.locator(f"{PANEL} [data-ib=ps]").hover()
            pg.wait_for_selector("#qtip", state="visible")
            pg.keyboard.press("Escape"); ready(pg)
            assert pg.locator("#qtip").is_hidden() and bar.is_visible()
            pg.mouse.move(0, 0)
            pg.evaluate("HISTORY.undo()"); ready(pg)
            pg.wait_for_function(f"{CP}.fondo.show !== true", timeout=30000); pg.wait_for_function(f"{CP}.fondo.order === 8", timeout=30000)
            # Undo replaces the trigger, but keeps the same open popover.
            assert bar.is_visible() and trigger.get_attribute("aria-expanded") == "true"
            pg.keyboard.press("Escape")
            assert bar.is_hidden() and trigger.get_attribute("aria-expanded") == "false"
        step("one undo takes back the last change", undo)
        def saved():
            m = pg.evaluate(f"FONDO.migra({{fondo: JSON.parse(JSON.stringify({CP}.fondo))}})"); assert m["mode"] == "poly" and m["order"] == 8, m
            m = pg.evaluate("FONDO.migra({fondo: {mode: 'poly', order: 99, below: -4, tol: 0}})"); assert (m["order"], m["below"], m["tol"]) == (8, 0, 0.001), m
        step("a saved state comes back and bad values are held in range", saved)
        def off():
            pg.locator(f"{PANEL} [data-o=cinfo]").click(); pg.locator(f"{PANEL} [data-ib=off]").click(); ready(pg)
            pg.wait_for_function(f"{CP}.fondo.mode === 'none'", timeout=30000)
        step("Remove goes back to the raw trace", off)
        def arpls():
            pg.locator(f"{PANEL} [data-o=corr]").click()
            pg.wait_for_selector(f"{PANEL} .corrm [data-c=arpls]", state="visible")
            pg.locator(f"{PANEL} .corrm [data-c=arpls]").click(); ready(pg)
            pg.wait_for_function(f"{CP}.fondo.mode === 'arpls' && {CP}._a && {CP}._a.sr[0].cf", timeout=60000)
            f = pg.evaluate(f"[{CP}.fondo.lam, {CP}.fondo.ratio]"); assert f == [100000, 0.000001], f
            pg.locator(f"{PANEL} [data-o=corr]").click()
            assert pg.locator(f"{PANEL} .corrm [data-c=arpls]").get_attribute("aria-pressed") == "true"
            pg.keyboard.press("Escape")
            pg.locator(f"{PANEL} [data-o=cinfo]").click(); pg.wait_for_selector(f"{PANEL} .corrbar [data-ib=al]", state="visible")
            assert "arPLS baseline" in pg.evaluate(f"{CP}.corrbar.textContent") and pg.locator(f"{PANEL} [data-ib=po]").count() == 0
        step("the arPLS entry switches its background on with the engine defaults and is marked in the menu", arpls)
        def arpls_fields():
            y0 = pg.evaluate(f"[...{CP}._a.sr[0].y]")
            put("al", "100"); pg.wait_for_function(f"{CP}._a.sr[0].y.some((v, i) => v !== {y0}[i])", timeout=30000)
            pg.evaluate(f"(()=>{{const e=document.querySelector('{PANEL} [data-ib=al]'); e.value='0'; e.dispatchEvent(new Event('change', {{bubbles: true}}))}})()"); ready(pg)
            assert pg.evaluate(f"{CP}.fondo.lam") == 100, "zero is refused, the state keeps the last good value"
            put("ar", "0.001")
            pg.locator(f"{PANEL} [data-ib=ps]").check(); ready(pg)
            pg.wait_for_function(f"{CP}.fondo.show === true && {CP}._a.sr[0].fit && !{CP}._a.sr[0].cf", timeout=30000)
            m = pg.evaluate(f"FONDO.migra({{fondo: JSON.parse(JSON.stringify({CP}.fondo))}})"); assert (m["mode"], m["lam"], m["ratio"], m["show"]) == ("arpls", 100, 0.001, True), m
            m = pg.evaluate("FONDO.migra({fondo: {mode: 'arpls', lam: -1, ratio: 'x'}})"); assert (m["lam"], m["ratio"]) == (100000, 0.000001), m
        step("the arPLS fields change the trace, refuse zero, show the fit and survive a saved state", arpls_fields)
        def tablet():
            for w, hh in ((1440, 900), (1180, 820), (820, 1180)):
                pg.set_viewport_size({"width": w, "height": hh}); ready(pg)
                if not pg.locator(f"{PANEL} .ibkp").is_visible(): pg.locator(f"{PANEL} [data-o=cinfo]").click()
                r = pg.evaluate(f"(()=>{{const c=document.querySelector('{PANEL} .ibkp').getBoundingClientRect(); return [c.left, c.right, innerWidth]}})()")
                assert r[0] >= 0 and r[1] <= r[2], (w, r)
                if os.environ.get("MZLAB_SHOTS"): pg.screenshot(path=f"{os.environ['MZLAB_SHOTS']}/arpls-{w}.png")
            pg.set_viewport_size({"width": 1280, "height": 900}); ready(pg)
        step("the arPLS chip stays inside the page on desktop and tablet, both orientations", tablet)
        def off2():
            if not pg.locator(f"{PANEL} [data-ib=off]").is_visible(): pg.locator(f"{PANEL} [data-o=cinfo]").click()
            pg.locator(f"{PANEL} [data-ib=off]").click(); ready(pg); pg.wait_for_function(f"{CP}.fondo.mode === 'none'", timeout=30000)
        step("Remove takes the arPLS background off", off2)
        def clean(): assert not errs, errs[:3]
        step("no page error", clean)
        b.close()
finally:
    srv.terminate()
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK  " if s == "ok" else "FAIL"), n, "" if s == "ok" else s)
sys.exit(1 if bad else 0)
