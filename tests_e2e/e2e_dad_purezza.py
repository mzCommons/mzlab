"""UV peak purity on the built site with the Rust engine, on the synthetic MRM `.wiff` of tools/wiff_dad_mrm.py (no laboratory data): a range dragged over the
DAD TWC gives the right-click entry «UV peak purity»; it opens the dialog with the engine's verdict (the pure peak of compound A: no spectrum over the threshold;
a range over A and B: some over), the angle curve with its data table, and the same numbers /api/uvpurity answers. Without a range the entry is not offered.
Run from the repo root: python3 tests_e2e/e2e_dad_purezza.py"""
# covers: mzlab/web/dad-purezza.js, mzlab/web/eventi.js, crates/mzlab-core/src/wiff/dad_purity.rs
import json, subprocess, sys, os, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

D = Path(tempfile.mkdtemp(prefix="dadpur_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_dad_mrm.py"), str(D)], check=True, capture_output=True)
TRUE = json.loads((D / "dadmrm.json").read_text())
MRM = "E.panels.find(q => q.type === 'mrm')"
TWC = "E.panels.find(q => q.type === 'chrom' && q.kind === 'pda' && q.mz0 == null)"
ITEMS = "[...document.querySelectorAll('#ctx [data-azione]')].map(d => d.dataset.azione)"
r = Run(port=8947, wd="/tmp/wd_dadpur")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(D / "dadmrm.wiff"), str(D / "dadmrm.wiff.scan")])
        wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=90000); pg.click("text=Load data"); ready(pg)
        wait_for_js(pg, "E.files.length >= 1", timeout=120000)
        open_kind(pg, "mrm"); wait_for_js(pg, f"!!{MRM} && !!{MRM}.el.querySelector('[data-o=canali]')", timeout=30000)
        pg.evaluate(f"{MRM}.el.querySelector('[data-o=canali]').click()")
        wait_for_js(pg, f"!!{MRM}.el.querySelector('.can-pop:not([hidden]) [data-kind=pda]')")
        pg.evaluate(f"{MRM}.el.querySelector('.can-pop [data-kind=pda]').click()")
        wait_for_js(pg, f"!!{TWC} && !!{TWC}._a", timeout=60000)
        def menu(t):
            pg.keyboard.press("Escape")
            c = pg.evaluate(f"(t => {{ const p = {TWC}, r = p.cv.getBoundingClientRect(); return {{ x: r.left + p._a.X(t), y: r.top + r.height / 2 }}; }})({t})")
            pg.mouse.click(c["x"], c["y"], button="right"); wait_for_js(pg, "document.querySelectorAll('#ctx div').length > 0")
            return pg.evaluate(ITEMS)
        def no_range():
            pg.evaluate(f"(() => {{ const p = {TWC}; p.sel = null; p.ints = []; draw(p); }})()")
            assert "chrom.uvPurity" not in menu(TRUE["a"]["rt"])
        step("without a range or an integration the entry is not offered", no_range)
        def verdict(t0, t1):
            sh = pg.evaluate(f"DISP.pdaShift({TWC})")
            pg.evaluate(f"(([a, b]) => {{ const p = {TWC}; p.sel = [a, b]; draw(p); }})([{t0 + sh}, {t1 + sh}])")
            assert "chrom.uvPurity" in menu((t0 + t1) / 2 + sh)
            pg.click("#ctx [data-azione='chrom.uvPurity']")
            wait_for_js(pg, "!!document.querySelector('#bigdlg').open && !!document.querySelector('#uvpur-cv') && document.querySelector('#uvpur-cv').dataset.over != null", timeout=60000)
            d = pg.evaluate(f"""(async ([a, b]) => {{ const k = {TWC}.k ?? E.cur, j = await (await fetch(`api/uvpurity?k=${{k}}&rt0=${{a}}&rt1=${{b}}`)).json();
              return {{ over: +document.querySelector('#uvpur-cv').dataset.over, api: j.summary, text: document.querySelector('#uvpur-verdict').textContent,
                        table: !!document.querySelector('#bigbody .tdbtn') }}; }})([{t0}, {t1}])""")
            pg.click("#bigx")
            return d
        def pure():
            d = verdict(TRUE["a"]["rt"] - 0.15, TRUE["a"]["rt"] + 0.15)
            assert d["over"] == 0 and d["api"]["n_over"] == 0 and d["api"]["n_compared"] >= 5, d
            assert d["text"] == pg.evaluate("I18N.t('uvpur.pure')"), d
            assert d["table"], "the curve has its data table button"
        step("the pure peak of compound A: no spectrum over the threshold, the same numbers as the engine route", pure)
        def mixed():
            d = verdict(TRUE["a"]["rt"] - 0.2, TRUE["b"]["rt"] + 0.2)
            assert d["over"] > 0 and d["over"] == d["api"]["n_over"], d
            assert d["text"] == pg.evaluate(f"I18N.t('uvpur.impure', {{ n: {d['api']['n_over']}, m: {d['api']['n_compared']} }})"), d
        step("a range over A and B: spectra over the threshold, said in the verdict", mixed)
        step("the engine answered every request", lambda: (lambda m: m and (_ for _ in ()).throw(AssertionError(m)))(pg.evaluate("window.MZLAB_LR_MISS || []")))
        step("no page error", lambda: (lambda e: e and (_ for _ in ()).throw(AssertionError(e)))([x for x in r.errs if x[0] == "pageerror"]))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
