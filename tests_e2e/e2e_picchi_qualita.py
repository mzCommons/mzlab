"""Peak quality (Rust engine, qualita.js) on the built site: the optional columns of the integration table (Gaussian similarity, asymmetry at 10 %,
noise score) and the Peak detection panel (one method for the limits, sections, reset button).
Needs the site and the .wasm (python tools/build_site.py; the CI builds the .wasm in site/static/wasm)."""
# covers: mzlab/web/qualita, mzlab/web/peaks-worker, mzlab/web/picchi.js
import subprocess, sys, time, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

from lib import free_port; PORT = free_port()
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
site = ROOT / "site"
if not (site / "index.html").exists() or not (site / "static" / "wasm" / "mzlab_wasm.js").exists():
    print("  ", ("site", "SKIP site/ or site/static/wasm not built")); sys.exit(0)
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(1)
XP = "E.panels.find(p=>p.type==='xic')"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None); pg = b.new_context(viewport={"width": 1500, "height": 1600}, locale="it-IT").new_page()
        errs = []; pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15")])
        pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 2", timeout=120000)
        pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
        pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})"); pg.wait_for_timeout(2500)
        pg.evaluate(f"(()=>{{const p={XP};setActive(p);p.imode=null;p.intf=p._a.sr[0].key}})()")
        def engine(): assert pg.evaluate("window.QUALITA ? QUALITA.available() : false"), "the peak engine does not answer"
        step("the Rust peak engine answers", engine)
        def apex():
            return pg.evaluate(f"(()=>{{const s={XP}._a.sr[0];let k=0;s.y.forEach((v,i)=>{{if(v>s.y[k])k=i}});return s.x[k]}})()")
        def columns():
            x = apex()
            pg.evaluate(f"(()=>{{const p={XP};autoInt(p,p._a.sr[0],{x})}})()")
            # autoInt is async (lazy module + engine round trip): wait for the integration, not a fixed 300 ms that a loaded CI runner overruns
            wait_for_js(pg, f"{XP}.ints.length >= 1", timeout=60000)
            assert pg.evaluate(f"{XP}.ints.length") == 1, "the click did not create exactly one integration"
            wait_for_js(pg, "!!document.querySelector('#manint-h')", timeout=60000)
            pg.evaluate("(h => { if (h.getAttribute('aria-expanded') !== 'true') h.click(); })(document.querySelector('#manint-h'))")
            pg.wait_for_selector("#manint input[data-opt=q]", timeout=10000); pg.evaluate("document.querySelector('#manint input[data-opt=q]').click()")
            wait_for_js(pg, "document.querySelector('#manint-x').innerText.includes('Gaussian')", timeout=60000)
            heads = pg.locator("#manint-x th").all_inner_texts()
            assert any("Gaussian" in h for h in heads) and any("Asymmetry" in h for h in heads) and any("Noise" in h for h in heads), heads
            ix = [next(j for j, h in enumerate(heads) if k in h) for k in ("Gaussian", "Asymmetry", "Noise")]
            row = pg.evaluate("[...document.querySelectorAll('#manint-x tbody tr:first-child > *')].map(c=>c.textContent)")
            cells = [row[j] for j in ix]
            g, n = float(cells[0]), float(cells[2])
            assert -1 <= g <= 1 and g > 0.8, cells         # a real chromatographic peak is bell shaped
            assert 0 <= n <= 1, cells
        step("Integrations card: quality columns with values", columns)
        def excel():
            rows = pg.locator("#manint-x tbody tr").count(); assert rows == 1
        step("one integration listed", excel)
        def one_method():
            assert pg.evaluate("typeof compareMethods") == "undefined" and pg.evaluate("PK.method") is None           # one method only, no comparison window
            labels = pg.evaluate("(() => { const p = " + XP + "; return intMenuItems(p, " + str(apex()) + ", null, 0).map(i => i === '-' ? '-' : i.label); })()")
            assert not any("Compare" in l for l in labels if l != "-"), labels
            pg.evaluate("peakParams()"); pg.wait_for_selector("#bigbody [data-pk=win]")
            assert pg.locator("#bigbody [data-pk=method]").count() == 0
            assert pg.evaluate("[...document.querySelectorAll('#bigbody fieldset.pk-sec')].pop().querySelector('[data-pk=bmode]')!==null")    # the baseline block stays last
            assert pg.locator("#bigbody fieldset.pk-sec").count() == 6 and pg.locator("#bigbody [data-pk]").count() == 17 and pg.locator("#bigbody details").count() == 0
            assert pg.inner_text("#pk-def") == "Reset to defaults"
            pg.evaluate("document.querySelector('#bigdlg').close()")
        step("one method for the limits: no method selector, no comparison, seventeen settings in six blocks (the last the baseline)", one_method)
        step("no page errors", lambda: (_ for _ in ()).throw(AssertionError(errs[:3])) if errs else None)
        b.close()
finally:
    srv.terminate()
for s in steps: print("  ", s)
