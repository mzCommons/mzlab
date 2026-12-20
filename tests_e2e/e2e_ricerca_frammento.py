"""Search box, «frag …» and «nl …»: the MS2 scans of the open files that hold a fragment or lose a neutral mass (Rust, api/rawms2 op=find). The rows name the
file, the retention time, the precursor and the peak found with its error; the group title prints the tolerance and the least share; a click opens that MS2
spectrum with the fragment marked; an unknown fragment says so; no engine miss."""
# covers: mzlab/web/ricerca-frammento.js, mzlab/web/ricerca.js
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_ricerca_frammento.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:300]))
D = synth("ricfrag")
r = Run(port=8984, wd="/tmp/wd_ricfrag")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 950})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2); wait_for_js(pg, "E.files.some(f=>f.kind==='ms2')")
        # the strongest product peak of the most fragmented precursor: what the engine must find again
        info = pg.evaluate("""(async()=>{const k=E.files.find(f=>f.kind==='ms2').k, d=await J('api/dda?k='+k), cnt={};d.tgt.forEach(t=>{if(t)cnt[t]=(cnt[t]||0)+1});
          const t=+Object.keys(cnt).sort((a,b)=>cnt[b]-cnt[a])[0], i=d.tgt.indexOf(t), s=await J('api/scan?k='+k+'&sid='+d.sid[i]);
          const pk=s.mz.map((m,j)=>[m,s.y[j]]).filter(x=>x[0]<t-1.5&&x[1]>0).sort((a,b)=>b[1]-a[1])[0];
          return {k, t, frag:pk[0]}})()""")
        frag = round(info["frag"], 4)
        def opn():
            if pg.is_visible("#paletta"): pg.keyboard.press("Escape"); wait_for_js(pg, "document.querySelector('#paletta').hidden")
            pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("Control+k"); pg.wait_for_selector("#paletta:not([hidden])")
        def typ(q, want):
            pg.fill("#pal-in", q); wait_for_js(pg, f"document.querySelector('#pal-l').innerText.includes({want!r})")
        txt = lambda: pg.inner_text("#paletta")
        def rows():
            opn(); typ(f"frag {frag}", "precursor"); t = txt()
            assert "Tolerance" in t and "% of the base peak" in t, t
            assert "#MS" not in t and t.count("RT 0.50") == 1, "a DDA file is asked once, named without its #MS tag"
            assert "ppm" in t and "%" in t, t
            assert "XIC of the" in t, t
        step("frag M: the scans that hold it, with tolerance, error and share, and the XIC of the precursors", rows)
        def click():
            n0 = pg.evaluate("E.panels.filter(p=>p.type==='spec').length")
            pg.locator("#pal-l li[role=option]", has_text="precursor").first.click()
            wait_for_js(pg, f"E.panels.filter(p=>p.type==='spec').length > {n0}")
            s = pg.evaluate("(()=>{const p=E.panels.filter(p=>p.type==='spec').pop();return {level:p.level, prec:p.prec, ref:p.meas&&p.meas.ref}})()")
            assert s["level"] == 2 and s["prec"] is not None, s
            assert s["ref"] is not None and abs(s["ref"] - frag) < 0.01, s
        step("a click opens that MS2 spectrum with the fragment marked", click)
        def loss():
            opn(); typ(f"nl {round(info['t'] - frag, 4)}", "loss"); t = txt(); assert "Tolerance" in t and "precursor" in t, t
        step("nl X: the same scan by its neutral loss", loss)
        def two():
            opn(); typ(f"frag {frag} 12.3456", "No MS2 scan")
        step("a fragment no scan holds says so", two)
        def tolmin():
            opn(); typ(f"frag {frag} tol 5ppm min 10", "marked on the chromatogram"); t = txt()
            assert "±5 ppm" in t and "from 10 %" in t, t
            assert "same MS2 scan" in t and "neutral loss" in t, t
            n = pg.evaluate("[...document.querySelectorAll('#pal-l li')].map(l=>l.innerText).join(' ')")
            assert "scan" in n and "marked on the chromatogram" in n, n
        step("tol 5ppm min 10 in the text: the tolerance and the share are shown, matches are marked, the combination rule is stated", tolmin)
        def fields():
            opn(); typ(f"frag {frag} tol 5ppm min 10", "marked on the chromatogram")
            assert pg.is_visible("#pal-f"), "the tolerance and intensity fields are on screen"
            v = pg.evaluate("[document.querySelector('#pal-f-tol').value, document.querySelector('#pal-f-unit').value, document.querySelector('#pal-f-min').value]")
            assert v == ["5", "ppm", "10"], v
            assert "set by you" in pg.inner_text("#pal-f-note") and "precursor minus the loss" in pg.inner_text("#pal-f-note")
            # 3 mDa written back as 0.003 Da in the search text, the answer is asked again with that tolerance
            pg.select_option("#pal-f-unit", "mda"); pg.fill("#pal-f-tol", "3"); pg.dispatch_event("#pal-f-tol", "change")
            wait_for_js(pg, "document.querySelector('#pal-in').value.includes('tol 0.003da')")
            wait_for_js(pg, "document.querySelector('#pal-l').innerText.includes('±0.003')")
            assert pg.evaluate("document.querySelector('#pal-f-unit').value") == "mda"
            before = pg.input_value("#pal-in")
            # an intensity out of range: the number gate of the page (campi.js) gives the old value back and says why; the search text is not touched
            pg.fill("#pal-f-min", "150"); pg.dispatch_event("#pal-f-min", "change")
            assert pg.input_value("#pal-in") == before and pg.input_value("#pal-f-min") == "10", (pg.input_value("#pal-in"), pg.input_value("#pal-f-min"))
            wait_for_js(pg, "[...document.querySelectorAll('[role=status]')].some(m=>!m.hidden && /100/.test(m.textContent))")
            # a tolerance out of range (the gate has no bound for it): the fields refuse in their own note and change nothing
            pg.fill("#pal-f-tol", "99999"); pg.select_option("#pal-f-unit", "ppm")
            assert pg.input_value("#pal-in") == before and "Nothing was changed" in pg.inner_text("#pal-f-note"), (pg.input_value("#pal-in"), pg.inner_text("#pal-f-note"))
            # a text that is not a fragment search hides the fields
            pg.fill("#pal-in", "caffeine"); assert not pg.is_visible("#pal-f")
        step("tolerance (ppm, mDa, Da) and least intensity are fields that rewrite the search; the basis is stated; out of range is refused", fields)
        def stale():
            # an older search whose answer comes late (the first request is held back) must not repaint the fields or the marks of the newer one
            pg.evaluate("""(()=>{window.__held=[];window.__setCalls=[];const f=window.fetch.bind(window);
              window.fetch=(u,o)=>{const s=String(u);if(s.includes('op=find')&&s.includes('7ppm')){return new Promise(res=>window.__held.push(()=>res(f(u,o))))}return f(u,o)};
              const set=RICMARCHE.set;RICMARCHE.set=(cur,found)=>{window.__setCalls.push(cur);return set(cur,found)}})()""")
            opn(); pg.fill("#pal-in", f"frag {frag} tol 7ppm min 10")
            wait_for_js(pg, "window.__held.length > 0")
            pg.fill("#pal-in", f"frag {frag} tol 3ppm min 20")
            wait_for_js(pg, "document.querySelector('#pal-l').innerText.includes('±3')")
            wait_for_js(pg, "document.querySelector('#pal-f-tol').value === '3'")
            n = pg.evaluate("window.__setCalls.length")
            pg.evaluate("window.__held.splice(0).forEach(g=>g())")
            wait_for_js(pg, f"window.__setCalls.length > {n}")
            wait_for_js(pg, "window.__setCalls.at(-1) === false")
            v = pg.evaluate("[document.querySelector('#pal-f-tol').value, document.querySelector('#pal-f-min').value, document.querySelector('#pal-l').innerText.includes('±3'), document.querySelector('#pal-l').innerText.includes('±7')]")
            assert v == ["3", "20", True, False], v
        step("a late answer of an older search leaves the fields, the rows and the marks of the newest one", stale)
        def marks():
            ok = pg.evaluate("window.RICMARCHE && typeof RICMARCHE.draw === 'function'")
            assert ok
        step("the marks module is loaded with the search", marks)
        def formula():
            opn(); typ(f"product {frag} loss {round(info['t'] - frag, 4)}", "Tolerance")
        step("a fragment and a loss together", formula)
        step("no engine miss", lambda: (lambda m: m == [] or (_ for _ in ()).throw(AssertionError(m)))(pg.evaluate("window.MZLAB_LR_MISS || []")))
finally:
    r.close()
for s in steps: print("  ", s)
print("--- BROWSER ERRORS", len(r.errs))
for e in r.errs: print(e)
bad = [e for e in r.errs if "escape its sandboxing" not in str(e)]
sys.exit(1 if any(s[1] != "ok" for s in steps) or bad else 0)
