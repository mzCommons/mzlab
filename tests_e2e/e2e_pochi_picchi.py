"""«What is it?» with a short library entry: its strongest peaks found in the spectrum is L3a «few peaks» (L2a is never given), a weak match stays L5 and says which gates fail
(tab «Below the gates», reason under each row, note in the detail); no horizontal overflow at desktop and tablet sizes."""
# covers: mzlab/web/libreria-finestra.js, mzlab/web/libreria-sotto-soglia.js, mzlab/web/livelli.js
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:400].replace("\n", " | ")))
D = synth("pochipicchi")
TRIO = "(()=>{const s2=E.panels.find(p=>p.dda!=null);return {s2}})()"
def scenario(port, make_entry, fn):
    """A fresh site with one library entry made by `make_entry(peaks, precursor)` (peaks strongest first); `fn(pg)` looks at the window."""
    r = Run(port=port, wd=f"/tmp/wd_pochipicchi{port}")
    try:
        with sync_playwright() as p:
            pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
            load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2); wait_for_js(pg, "E.files.some(f=>f.kind==='ms2')")
            info = pg.evaluate("""(async()=>{const k=E.files.find(f=>f.kind==='ms2').k, d=await J('api/dda?k='+k), cnt={};d.tgt.forEach(t=>{if(t)cnt[t]=(cnt[t]||0)+1});
              const t=+Object.keys(cnt).sort((a,b)=>cnt[b]-cnt[a])[0], i=d.tgt.indexOf(t), s=await J('api/scan?k='+k+'&sid='+d.sid[i]);
              return {t, sid:d.sid[i], mz:s.mz, y:s.y}})()""")
            pk = sorted([(m, y) for m, y in zip(info["mz"], info["y"]) if m < info["t"] - 1.5 and y > 0], key=lambda x: -x[1])
            peaks = make_entry(pk)
            text = f"Name: Short entry\nPrecursorMZ: {info['t']}\nPrecursor_type: [M+H]+\nIon_mode: Positive\nFormula: C10H10\nInChIKey: AAAAAAAAAAAAAA-AAAAAAAAAA-N\nLicense: CC BY 4.0\nAccession: ACC001\nNum Peaks: {len(peaks)}\n" + "\n".join(f"{m:.5f} {y:.1f}" for m, y in sorted(peaks)) + "\n\n"
            pg.evaluate("(async t=>{await LIB.call('add',{file:new File([t],'entry.msp')})})(%s)" % json.dumps(text))
            pg.evaluate("(async()=>{const t=" + TRIO + ";await DDA.selectMs2(t.s2," + str(info["sid"]) + ")})()"); wait_for_js(pg, "(()=>{const t=" + TRIO + ";return !!(t.s2&&t.s2._a)})()")
            pos = pg.evaluate("(()=>{const t=" + TRIO + ";t.s2.el.scrollIntoView({block:'center'});const r=t.s2.cv.getBoundingClientRect();return {x:r.left+r.width*0.5,y:r.top+r.height*0.3}})()")
            pg.mouse.click(pos["x"], pos["y"], button="right"); wait_for_js(pg, "!document.querySelector('#ctx').hidden && document.querySelector('#ctx').innerText.includes(\"Identify in libraries\")")
            pg.click("#ctx >> text=Identify in libraries"); pg.wait_for_selector("#libwhat[open] #lw-list table", timeout=60000)
            fn(pg)
    finally:
        r.close()
def share_k(pk, want):
    tot, acc = sum(y for _, y in pk), 0
    for k, (_, y) in enumerate(pk, 1):
        acc += y
        if acc / tot >= want: return k
    return len(pk)
def few_entry(pk):                       # the strongest peaks that hold 65 % of the spectrum, plus as many peaks it does not have, stronger than the first: entropy falls, the share stays
    k = share_k(pk, 0.65); assert 2 <= k <= 3, k
    return pk[:k] + [(m + 33.3 + 7 * i, 4 * pk[0][1]) for i, (m, _) in enumerate(pk[:k])]
def weak_entry(pk):                      # two weak peaks of the spectrum and two it does not have
    return [pk[8], pk[9], (pk[0][0] + 20.1, pk[0][1]), (pk[1][0] + 31.9, pk[0][1])]
def look_few(pg):
    def verdict():
        t = pg.inner_text("#lw-verdict"); assert t.strip().startswith("L3a"), t
        pg.evaluate("document.querySelector('#lw-verdict details').open = true"); t = pg.inner_text("#lw-verdict")
        assert "has few peaks" in t and "Not L2a" in t, t
    step("a short entry whose strongest peaks are found is L3a «few peaks», never L2a", verdict)
    def table():
        assert "Below the gates (1)" in pg.inner_text("#lw-tab-id"), pg.inner_text("#lw-tab-id")
        assert "Does not pass" in pg.inner_text("#lw-list"), pg.inner_text("#lw-list")
        assert "shared peaks" in pg.inner_text("#lw-list"), pg.inner_text("#lw-list")
        assert "only a tentative candidate" in pg.inner_text("#lw-detail"), pg.inner_text("#lw-detail")
    step("the table is «Below the gates (1)» with the failing gates under the row and a note in the detail", table)
    def overflow():
        for name, (w, h) in {"desktop": (1440, 900), "tablet-land": (1180, 820), "tablet-port": (820, 1180)}.items():
            pg.set_viewport_size({"width": w, "height": h}); pg.wait_for_timeout(400)
            g = pg.evaluate("(() => { const d = document.querySelector('#libwhat'), L = document.querySelector('#lw-list'); return {page: d.scrollWidth - d.clientWidth, over: L.scrollWidth - L.clientWidth}; })()")
            assert g["page"] <= 1 and g["over"] <= 1, (name, g)
            pg.screenshot(path=f"/tmp/pochi_few_{name}.png")
    step("no horizontal overflow at desktop and tablet sizes", overflow)
def look_weak(pg):
    def verdict():
        t = pg.inner_text("#lw-verdict"); assert t.strip().startswith("L5") and "No library match" in t, t
        assert "Below the gates (1)" in pg.inner_text("#lw-tab-id")
        d = pg.inner_text("#lw-detail"); assert "No library match, exact mass only" in d and "entropy" in d, d
        pg.screenshot(path="/tmp/pochi_weak_desktop.png")
    step("a weak entry stays L5: the headline says no library match and the detail names the gates", verdict)
try:
    scenario(8983, few_entry, look_few)
    scenario(8984, weak_entry, look_weak)
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
