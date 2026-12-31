"""Loading screen: each file row loads that file and «Load all» in the folder header loads the remaining files; the same file
(name and size) chosen again, by click on the folder row, by the file picker or by drop, is not loaded twice: a short notice and its row lights up."""
# covers: mzlab/web/cartella-carica.js, mzlab/web/upload-helpers.js
import sys, os, base64, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pathlib import Path
from lib import *
import synth
step = steps = Steps()
D = Path(tempfile.mkdtemp(prefix="cartgo_e2e_")); synth.write_full(D / "a.mzML", 5, seed=1); synth.write_full(D / "b.mzML", 15, seed=3)
A = base64.b64encode((D / "a.mzML").read_bytes()).decode(); B = base64.b64encode((D / "b.mzML").read_bytes()).decode()
# Both custom browser contexts need the same first-visit guard as Run.page:
# a service worker navigation during the OPFS write destroys the page context.
PREFS = """try {
  sessionStorage.setItem('mzlab.coiReload', new URLSearchParams(location.search).get('ripn') || '1');
  localStorage.setItem('mzlab.tour.lr', JSON.stringify({state:'skipped'}));
  localStorage.setItem('mzlab.bar.hint', '1');
  localStorage.setItem('mzlab.panels.side_by_side.hint', '1');
} catch (_) {}"""
INIT = """(() => { window.showDirectoryPicker = async () => { const r = await navigator.storage.getDirectory(); return r.getDirectoryHandle('provago', { create: true }); }; })()"""
PUT = """async ([path, b64]) => { const d = await (await navigator.storage.getDirectory()).getDirectoryHandle('provago', { create: true });
  const w = await (await d.getFileHandle(path, { create: true })).createWritable(); await w.write(Uint8Array.from(atob(b64), c => c.charCodeAt(0))); await w.close(); }"""
count = lambda pg: pg.evaluate("document.querySelectorAll('#flist input[data-k=use]').length")
r = Run(port=8981, wd="/tmp/wd_cartgo")
try:
    with sync_playwright() as p:
        r.b = p.chromium.launch_persistent_context(tempfile.mkdtemp(prefix="cartgo_prof_"), viewport={"width": 1280, "height": 1400}, reduced_motion="reduce")
        pg = r.b.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.add_init_script(PREFS); pg.add_init_script(INIT)
        pg.goto(f"http://127.0.0.1:{r.port}/"); pg.wait_for_selector("#cartpick", timeout=60000)
        pg.evaluate(PUT, ["a.mzML", A]); pg.evaluate(PUT, ["b.mzML", B])
        def button():
            pg.click("#cartpick"); pg.wait_for_selector("#cartbody .cprow")
            rows = pg.locator("#cartbody .cprow")
            sizes = {name: (D / name).stat().st_size for name in ("a.mzML", "b.mzML")}
            def size(n):
                return f"{(n + 500) // 1000} kB"  # both fixtures and their sum are under 1 MB
            def file_button(name):
                return pg.locator("#cartbody").get_by_role("button", name=f"{name} {size(sizes[name])}", exact=True)
            def load_all(n):
                go = pg.locator("#cartbody .cphead #cartgo")
                label = f"Load all ({size(n)})"
                go.and_(pg.get_by_role("button", name=label, exact=True)).wait_for(state="visible")
                assert go.inner_text() == label, go.inner_text()
                b, l = go.bounding_box(), rows.first.bounding_box()
                assert b["y"] + b["height"] <= l["y"], (b, l)
                return go
            load_all(sum(sizes.values()))  # folder stats arrive after the rows
            assert rows.count() == 2
            for name in sizes:
                row = file_button(name)
                assert row.count() == 1 and row.is_visible(), name
                assert row.locator(".cpn").inner_text() == name
                assert row.locator(".cpm").inner_text() == size(sizes[name])
            assert not pg.locator("#cartbody .cpone, #cartbody .cpok").count()
            assert not pg.locator("#cartbody").get_by_text("Load", exact=True).count()
            file_button("a.mzML").click()
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length===1", timeout=90000)
            pg.wait_for_function("document.querySelectorAll('#cartbody .cprow.done .cpok[aria-label=loaded]').length===1")
            assert pg.locator("#cartbody .cprow.done .cpn").inner_text() == "a.mzML"
            assert pg.locator("#cartbody .cprow:not(.done) .cpn").inner_text() == "b.mzML"
            assert pg.locator("#flist input[data-k=use]:checked").count() == 1
            # Before a session exists, + opens the file picker instead of the Files panel.
            pg.wait_for_function("!!S.sess && !S.opening && document.querySelector('#v-workspace').dataset.work === 'panels'", timeout=90000)
            pg.click("#addf"); pg.wait_for_selector("#cartgo", state="visible")      # the file is shown: «+» brings the loading screen back
            load_all(sizes["b.mzML"]).click()
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length===2", timeout=90000)
            pg.wait_for_function("!document.querySelector('#cartgo') && document.querySelectorAll('#cartbody .cprow.done .cpok[aria-label=loaded]').length===2")
            assert rows.count() == 2 and not pg.locator("#cartbody .cprow:not(.done)").count()
            assert pg.locator("#flist input[data-k=use]:checked").count() == 2
            assert count(pg) == 2, count(pg)
        step("one row loads one file, «Load all» loads the rest once", button)
        r.b.close()  # The folder case is complete. Use a fresh browser for the duplicate checks.
        br2 = p.chromium.launch(); pg2 = br2.new_page(viewport={"width": 1280, "height": 1400}); pg2.add_init_script(PREFS)
        pg2.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg2.goto(f"http://127.0.0.1:{r.port}/"); pg2.wait_for_selector("#drop", timeout=60000); pg2.wait_for_function("window.MZLAB_LR !== undefined && window.qqReady === true && !!document.querySelector('#pick').onchange", timeout=60000)
        def twice():
            pg2.set_input_files("#pick", [str(D / "a.mzML")]); pg2.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length===1", timeout=90000)
            pg2.wait_for_function("!!S.sess && !S.opening && document.querySelector('#v-workspace').dataset.work === 'panels'", timeout=90000)
            # the row flash lasts 1.8 s: record that it happened instead of racing it on a slow runner
            pg2.evaluate("window.__dupflash = false; new MutationObserver(() => { if (document.querySelector('#flist tr.dupflash')) window.__dupflash = true; }).observe(document.body, { subtree: true, attributes: true, attributeFilter: ['class'] })")
            pg2.click("#addf"); pg2.set_input_files("#pick", [str(D / "a.mzML")]); pg2.wait_for_function("document.querySelector('#cartinfo') && /already loaded/.test(document.querySelector('#cartinfo').textContent)", timeout=30000)
            assert count(pg2) == 1, count(pg2)
            pg2.wait_for_function("window.__dupflash === true", timeout=30000)
            pg2.set_input_files("#pick", [str(D / "a.mzML"), str(D / "a.mzML")]); pg2.wait_for_timeout(1500); assert count(pg2) == 1, count(pg2)
        step("the same file chosen again is ignored: notice «already loaded», its row lights up, no duplicate", twice)
        def fast():
            pg2.evaluate("document.querySelector('#flist [data-rm]').click()"); pg2.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length===0", timeout=30000)
            pg2.evaluate("""(async () => { const f = new File([new Uint8Array(await (await fetch('static/esempi/FullScan-0min.mzML')).arrayBuffer())], 'x_t0.mzML'); window.__ups = [upload([f], 'data'), upload([f], 'data')]; await Promise.all(window.__ups); })()""")
            pg2.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length>=1", timeout=90000); pg2.wait_for_timeout(1500)
            assert count(pg2) == 1, count(pg2)
        step("two quick requests for the same file read it once", fast)
        def opening():
            # the file is in the table but the engine has not opened it yet (read, queued): choosing it again is still a duplicate, not a tick of a set-aside file
            pg2.evaluate("document.querySelector('#flist [data-rm]').click()"); pg2.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length===0", timeout=30000)
            pg2.set_input_files("#pick", [str(D / "a.mzML")]); pg2.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length===1", timeout=90000)
            pg2.evaluate("CartCarica.note('')")
            pg2.set_input_files("#pick", [str(D / "a.mzML")]); pg2.wait_for_function("document.querySelector('#cartinfo') && /already loaded/.test(document.querySelector('#cartinfo').textContent)", timeout=30000)
            pg2.evaluate("OPENNOW.idle()"); assert count(pg2) == 1, count(pg2)      # nothing is left queued to open: a duplicate row would be there by now
        step("picked again right after its row appears, before the engine has opened it: same notice, no duplicate", opening)
        br2.close()
finally:
    r.close()
for s in steps: print(s)
print("ERRORS", r.errs)
assert steps and all(s[1] == "ok" for s in steps) and not r.errs
