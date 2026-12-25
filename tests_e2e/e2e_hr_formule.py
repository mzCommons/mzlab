"""HR_PANNELLO 2: «Elemental composition» as a compact panel (Xcalibur style): ready defaults, the table copies a row, «Apply» writes the formula under the m/z of the peak,
right click on a peak → «Generate formula», the expanded form (FreeStyle style) with the periodic table; the panel texts are not clipped at 1280/1440/1680 px."""
# covers: mzlab/web/elementare.js, mzlab/web/elementare-pannello.js, mzlab/web/composizione.js, mzlab/chem/composition.py, mzlab/chem/isoscore.py
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_hr_formule.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:300]))
D = synth("hrformule")
r = Run(port=8994, wd="/tmp/wd_hrformule")
SHOTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "shots"); os.makedirs(SHOTS, exist_ok=True)
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1500, "height": 1400})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2); ready(pg)
        pg.evaluate("localStorage.removeItem('mzlab.comp')")
        def sp_id():
            return pg.evaluate("(()=>{const s=E.panels.find(q=>q.type==='spec'&&q._a&&q._a.hrp);return s?s.id:null})()")
        def peak_xy():
            pg.evaluate(f"E.panels.find(q=>q.id=={sp_id()}).el.scrollIntoView({{block:'center'}})"); pg.wait_for_timeout(300)
            return pg.evaluate(f"(()=>{{const s=E.panels.find(q=>q.id=={sp_id()}),a=s._a,d=a.data[0].d;let b=0;d.y.forEach((v,i)=>{{if(v>d.y[b])b=i}});const r=s.cv.getBoundingClientRect();return {{x:r.left+a.X(d.mz[b]),y:r.top+a.Y(d.y[b])+4,m:d.mz[b]}}}})()")
        def defaults():
            pg.evaluate("setActive(E.panels.find(p=>p.type==='spec'&&p._a&&p._a.hrp))")
            drawer(pg, "cmp"); pg.wait_for_selector("#cx-out table, #cx-out .muted", timeout=20000); print("top peak", pg.input_value("#cx-mz"), pg.inner_text("#cx-out")[:80].replace("\n", " | "))
            pg.fill("#cx-mz", "317.1639"); pg.wait_for_selector("#cx-out tr[data-i]", timeout=20000)
            head = pg.inner_text("#cx-out thead").lower(); assert "idx" in head and "formula" in head and "rdb" in head and "ppm" in head, head
            els = pg.inner_text(".cx-els"); assert "Isotope" in els and "DB eq." in els and "Mass" in els, els
            got = pg.evaluate("[...document.querySelectorAll('.cx-els tbody tr td:first-child')].map(r=>r.innerText.replace(/\\s/g,'')).join(',')"); assert got == "12C,1H,14N,16O,32S", got
            assert pg.evaluate("document.querySelector('#cx-els').value") == "C:0-13,H:0-25,N:0-4,O:0-3,S:0-1"
            assert not pg.is_visible("#hri-ttl")
        step("the panel calculates at once with the default elements; table Idx/Formula/RDB/Δ ppm, elements in use with isotope, min, max, DB eq., mass", defaults)
        def candidates():
            pg.fill("#cx-mz", "317.1639"); pg.wait_for_function("document.querySelector('#cx-out').innerText.replace(/\\s/g,'').includes('C13H25N4O3S')", timeout=15000)
            row = pg.inner_text("#cx-out tr[data-i='0']").replace("\t", " "); assert "C13H25N4O3S" in row.replace(" ", ""), row
        step("317.1639 gives C13H25N4O3S with the default limits", candidates)
        def copy():
            pg.context.grant_permissions(["clipboard-read", "clipboard-write"], origin=f"http://127.0.0.1:{r.port}")
            clip = lambda: pg.evaluate("navigator.clipboard.readText()")
            def clipis(v):
                ok = pg.evaluate("async v => { for (let i = 0; i < 50; i++) { try { if ((await navigator.clipboard.readText()) === v) return true; } catch (e) { /* not focused yet */ } await new Promise(r => setTimeout(r, 100)); } return false; }", v)
                assert ok, f"clipboard is {clip()!r}, wanted {v!r}"
            sel = "#cx-out tr[data-i='0']"
            cells = pg.evaluate("[...document.querySelectorAll('#cx-out tr[data-i=\"0\"] td')].map(c=>c.innerText.trim())")
            pg.click(sel + " td:nth-child(2)"); clipis("C13H25N4O3S")
            assert pg.get_attribute(sel, "aria-selected") == "true"
            pg.click(sel + " td:nth-child(3)"); clipis(cells[2])
            pg.click(sel + " td:nth-child(4)"); clipis(cells[3])
            pg.click(sel + " td:nth-child(5)"); clipis(cells[4])
            pg.click(sel + " td:nth-child(1)"); clipis("C13H25N4O3S")
            pg.wait_for_function("document.querySelector('#cx-live').innerText.includes('Copied')", timeout=5000)
            pg.evaluate("navigator.clipboard.writeText('x')"); pg.focus(sel); pg.keyboard.press("Control+c"); clipis("C13H25N4O3S")
            pg.keyboard.press("ArrowRight"); pg.keyboard.press("ArrowRight"); pg.keyboard.press("Enter"); clipis(cells[2])
        step("a click on a cell copies only its value (formula, RDBE, Δ, score; Idx and Ctrl+C the formula); the row stays selected; the copy is announced", copy)
        def layout():
            assert pg.inner_text("label[for=cx-mz]").strip() == "Mass (m/z)", pg.inner_text("label[for=cx-mz]")
            assert pg.is_hidden("#cx-help") if pg.query_selector("#cx-help") else True
            body = pg.inner_text(".cx"); assert "Click a row" not in body and "A click on a row" not in body and "Help" not in body, body[:200]
            assert pg.input_value("#cx-max") == "5", pg.input_value("#cx-max")
            assert pg.get_attribute("#cx-max", "data-num") == "1:10 i", pg.get_attribute("#cx-max", "data-num")
            for v in ("99", "0"):   # out of 1-10: refused, the old value back (campi.js)
                pg.fill("#cx-max", v); pg.press("#cx-max", "Tab"); assert pg.input_value("#cx-max") == "5", pg.input_value("#cx-max")
                assert pg.get_attribute("#cx-max", "aria-invalid") == "true"
            pg.fill("#cx-max", "5"); pg.press("#cx-max", "Tab")
            assert pg.inner_text("label[for=cx-pre]").strip() == "Element set"
            labs = pg.evaluate("[...document.querySelectorAll('#cx-pre option')].map(o=>o.textContent)"); assert labs == ["CHNO (organic)", "CHNOSP", "CHNOSP + halogens"], labs
            assert "Replace the elements below" in pg.get_attribute("#cx-load", "title") and "Save the elements below" in pg.get_attribute("#cx-save", "title")
            assert pg.get_attribute("#cx-out th.num:last-child", "title"), "the Score header explains itself"
            assert pg.get_attribute("#cx-out table", "aria-describedby") == "cx-desc" and pg.inner_text("#cx-desc").strip() != ""
        step("layout: Mass (m/z), no Help and no note, 5 results by default, outside 1-10 refused, element set with its tips, Score tooltip", layout)
        def unit_and_scroll():
            pg.select_option("#cx-unit", "mda"); pg.fill("#cx-tol", "30"); pg.press("#cx-tol", "Tab")
            pg.wait_for_function("document.querySelector('#cx-out thead').innerText.includes('mDa')", timeout=15000)
            pg.select_option("#cx-unit", "ppm"); pg.wait_for_function("document.querySelector('#cx-out thead').innerText.includes('ppm')", timeout=15000)
            pg.evaluate("document.querySelector('#cx-els').value='C:0-30,H:0-60,N:0-6,O:0-8,S:0-2'; document.querySelector('#cx-els').dispatchEvent(new Event('input'))")
            pg.fill("#cx-tol", "20"); pg.fill("#cx-max", "10"); pg.press("#cx-max", "Tab"); pg.fill("#cx-mz", "317.1639"); pg.press("#cx-mz", "Enter")
            pg.wait_for_function("document.querySelectorAll('#cx-out tr[data-i]').length > 5", timeout=15000)
            n = pg.evaluate("document.querySelectorAll('#cx-out tr[data-i]').length"); assert 5 < n <= 10, n
            assert pg.evaluate("(()=>{const o=document.querySelector('#cx-out');return o.scrollHeight>o.clientHeight})()"), "the table scrolls beyond the visible rows"
            pg.evaluate("document.querySelector('#cx-els').value='C:0-13,H:0-25,N:0-4,O:0-3,S:0-1'; document.querySelector('#cx-els').dispatchEvent(new Event('input'))")
            pg.fill("#cx-tol", "5"); pg.fill("#cx-max", "5"); pg.press("#cx-max", "Tab")
            pg.wait_for_function("document.querySelectorAll('#cx-out tr[data-i]').length === 1", timeout=15000)
        step("Δ column follows the unit of Tolerance (ppm | mDa); more than 5 rows scroll, never more than 10", unit_and_scroll)
        def speed():
            for els, mz in (("C:0-13,H:0-25,N:0-4,O:0-3,S:0-1", "317.16388"), ("C:0-60,H:0-120,N:0-10,O:0-12,S:0-3,P:0-3", "600.3")):
                pg.evaluate("e=>{const t=document.querySelector('#cx-els');t.value=e;t.dispatchEvent(new Event('input'))}", els)
                pg.evaluate("document.querySelector('#cx-out').innerHTML=''; window._t0=performance.now()")
                pg.fill("#cx-mz", mz); pg.press("#cx-mz", "Enter")
                pg.wait_for_selector("#cx-out table, #cx-out .muted", timeout=15000)
                ms = pg.evaluate("performance.now()-window._t0"); print("calculation", els, mz, round(ms), "ms")
                assert ms < 1000, ms
            pg.evaluate("e=>{const t=document.querySelector('#cx-els');t.value=e;t.dispatchEvent(new Event('input'))}", "C:0-13,H:0-25,N:0-4,O:0-3,S:0-1"); pg.fill("#cx-mz", "317.1639")
        step("the calculation answers within a second even with wide limits (the time is printed)", speed)
        def edit():
            pg.fill(".cx-els input[data-f=max][data-i='0']", "5"); pg.press(".cx-els input[data-f=max][data-i='0']", "Tab"); pg.wait_for_timeout(800)
            assert pg.input_value("#cx-els") if False else pg.evaluate("document.querySelector('#cx-els').value").startswith("C:0-5,"), "the table edits the text"
            pg.wait_for_function("document.querySelector('#cx-out').innerText.includes('No formula within the tolerance')", timeout=15000)
            pg.fill(".cx-els input[data-f=max][data-i='0']", "13"); pg.press(".cx-els input[data-f=max][data-i='0']", "Tab"); pg.wait_for_function("document.querySelector('#cx-out').innerText.replace(/\\s/g,'').includes('C13H25N4O3S')", timeout=15000)
        step("editing max in the table recalculates (no candidate, then back)", edit)
        def generate():
            pg.evaluate("BARRA.setTab('hdr',{noFocus:true,instant:true})"); pg.wait_for_timeout(300)
            xy = peak_xy(); pg.mouse.click(xy["x"], xy["y"], button="right"); pg.wait_for_timeout(400)
            assert "Generate formula (m/z" in pg.inner_text("#ctx")
            pg.click("#ctx >> text=Generate formula"); pg.wait_for_selector("#cx-out table, #cx-out .muted", timeout=20000)
            assert abs(float(pg.input_value("#cx-mz")) - xy["m"]) < 1e-3, (pg.input_value("#cx-mz"), xy["m"])
            assert pg.evaluate("BARRA.curTab") == "cmp"
        step("right click on a peak → «Generate formula» opens the panel with that m/z", generate)
        def apply():
            sid = sp_id(); xy = peak_xy()
            pg.evaluate("document.querySelector('#cx-els').value='C:0-30,H:0-60,N:0-6,O:0-8,S:0-2'; document.querySelector('#cx-els').dispatchEvent(new Event('input')); document.querySelector('#cx-mz').dispatchEvent(new Event('input'))")
            pg.wait_for_selector("#cx-out tr[data-i]", timeout=20000)
            calc = pg.evaluate("document.querySelector('#cx-out tr[data-i=\"0\"]').innerText"); print("first candidate:", calc.replace("\n", " ").replace("\t", " "))
            pg.evaluate(f"setActive(E.panels.find(q=>q.id=={sid}))"); pg.click("#cx-apply"); pg.wait_for_timeout(500)
            fm = pg.evaluate(f"E.panels.find(q=>q.id=={sid}).fm"); assert fm and abs(fm[0]["m"] - xy["m"]) < 1e-4 and fm[0]["text"], fm
            xy = peak_xy(); pg.mouse.click(xy["x"], xy["y"], button="right"); pg.wait_for_timeout(300)
            assert "Remove chart formulas" in pg.inner_text("#ctx"); pg.keyboard.press("Escape")
        step("«Apply» writes the formula (candidate) on the spectrum under the peak", apply)
        def expand():
            pg.click("#cx-exp"); pg.wait_for_selector("#cmp-els", timeout=5000)
            t = pg.inner_text("#bigbody")
            for w in ("Prediction settings", "Isotope pattern matching", "Fragments matching", "Periodic table", "Intensity threshold", "Intensity tolerance", "Min spectral fit", "Centroid algorithm", "Normalization", "representative elements"):
                assert w in t, w
            assert pg.input_value("#cmp-ithr") == "0.1" and pg.input_value("#cmp-sint") == "30"
            pg.click("#bigbody summary:has-text('Periodic table')"); pg.click("#cmp-ptb button[data-s='P']"); pg.wait_for_timeout(200)
            assert "P:" in pg.input_value("#cmp-els")
            pg.click("#cmp-go"); pg.wait_for_selector("#cmp-out table", timeout=20000)
            pg.evaluate("document.querySelector('#bigdlg').close()")
        step("expanded form: prediction settings, pattern and fragments matching, periodic table", expand)
        def clip():
            for w in (1280, 1440, 1680):
                pg.set_viewport_size({"width": w, "height": 1000}); pg.wait_for_timeout(300)
                drawer(pg, "cmp"); pg.fill("#cx-mz", "317.1639"); pg.wait_for_selector("#cx-out tr[data-i]", timeout=20000); ready(pg)
                bad = pg.evaluate("""() => { const R = document.querySelector('#dfiles').getBoundingClientRect(), out = [];
                  document.querySelectorAll('#dfiles *').forEach(e => { if (!e.offsetParent || e.closest('#cx-out,.cx-els,.sr-only')) return; if (![...e.childNodes].some(n => n.nodeType === 3 && n.textContent.trim())) return;
                    const cs = getComputedStyle(e), b = e.getBoundingClientRect(); if ((e.scrollWidth > e.clientWidth + 1 && cs.overflowX !== 'visible') || b.right > R.right + 1) out.push([e.id || e.className || e.tagName, e.textContent.trim().slice(0, 30)]); }); return out; }""")
                assert not bad, f"at {w}: {bad[:3]}"
                pg.locator("#dfiles").screenshot(path=os.path.join(SHOTS, f"hr_formule_{w}.png"))
        step("no clipped text in the panel at 1280, 1440 and 1680 px", clip)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
