# e2e_valida_mzml: the menu of an mzML file in Dati has «Validate mzML»; it opens a dialog with the findings of `mzlab-cli file validate` (severity, message, location), loads only the
# `valida` module (never the readers), misses no engine route and has no accessibility violation. Needs the site and the module: tools/prepara_sito.py, tools/build_lettori_wasm.sh site/static
import os, re, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
# the public example passes validation (#4390): a copy that lost its index list gives the findings to show
import tempfile
fixture = tempfile.TemporaryDirectory(prefix="valida_")
EXAMPLE = Path(fixture.name) / "FullScan-10min.mzML"
_src = (ROOT / "mzlab" / "web" / "esempi" / "FullScan-10min.mzML").read_text(encoding="utf-8")
EXAMPLE.write_text(_src[:_src.index("<indexList")] + "</indexedmzML>\n", encoding="utf-8")
r = Run(port=8846, wd="/tmp/wd_valida")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori/" in q.url else None)
        stage(pg, [EXAMPLE]); pg.click("text=Load data"); ready(pg)
        def menu_entry():
            if not pg.is_visible("#flst"): pg.click("#stbar [data-cmd=file]")
            pg.wait_for_selector("#flst .fl", state="visible"); pg.click("#flst .fl .nm", button="right")
            try: pg.wait_for_selector("#ctx div:has-text('Validate mzML')", state="visible", timeout=10000)
            except Exception: raise AssertionError("no «Validate mzML» entry; menu: " + pg.evaluate("JSON.stringify({hidden: document.querySelector('#ctx').hidden, items: [...document.querySelectorAll('#ctx [role^=menuitem]')].map(d => d.textContent), files: E.files.map(f => f.file)})"))
        step("the menu of the mzML file has «Validate mzML»", menu_entry)
        def report():
            pg.click("#ctx div:has-text('Validate mzML')")
            pg.wait_for_selector("#bigdlg[open] #bigbody table, #bigdlg[open] #bigbody p:text-matches('No problem')", timeout=60000)
            t = pg.inner_text("#bigbody")
            assert re.search(r"Spectra 1110", t), t[:300]
            assert re.search(r"Error", t) and pg.locator("#bigbody th[scope=col]").count() == 3, t[:300]
            rows = pg.locator("#bigbody tbody tr").count()
            n = pg.evaluate("fetch('api/mzml_valida?name=FullScan-10min.mzML').then(r=>r.json()).then(j=>j.files[0].problems.length)")
            assert rows == n and rows > 0, (rows, n)
        step("the dialog lists the findings of the report", report)
        def only_validate_module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0] for u in asked}
            assert fams == {"manifest.json", "valida"} or fams == {"valida"} or fams <= {"manifest.json", "valida"}, fams
            assert "valida" in fams
            assert pg.evaluate("(window.MZLAB_LR_MISS||[]).length") == 0
        step("only the module valida was loaded and no route missed", only_validate_module)
        def a11y():
            assert pg.locator("#bigbody [role=region][tabindex='0']").count() == 1
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#bigdlg[open]')")
        step("the findings are reachable by keyboard and Esc closes the dialog", a11y)
finally:
    fixture.cleanup()
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
