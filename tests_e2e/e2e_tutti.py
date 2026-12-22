"""Single view (low-resolution world): only the block of the first file at the start; a click on a closed file adds the block of its type on the same page, one experiment type per panel; no tabs, no overview button,
no switch; a click on a file of another group makes its type the current one and goes to its block."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_tutti.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
VIS = "E.panels.filter(p=>p.el&&p.el.style.display!=='none'&&p.el.offsetParent).map(p=>p.tab)"
r = Run(port=8990, wd="/tmp/wd_tutti")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 1000})
        pg.set_input_files("#pick", [mz("B_FullMass-t15"), mz("B_MS2-t15"), mz("B_MRM-t0")])
        pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length>=3", timeout=30000)
        pg.click("text=Load data"); ready(pg)
        def first_only():
            pg.wait_for_function("E.panels.length>0", timeout=30000)
            assert set(pg.evaluate("E.panels.map(p=>p.tab)")) == {"full"} and pg.evaluate("E.files.filter(f=>f.vis).length") == 1
            n = pg.evaluate("document.querySelectorAll('#flst .fl input[data-k]').length"); assert n == 3, n          # one list with the three files, the others closed
        step("only the first file is open; the list holds all three", first_only)
        def together():
            open_kind(pg, "ms2"); wait_for_js(pg, "E.panels.some(p=>p.tab==='ms2')")
            open_kind(pg, "mrm")
            pg.wait_for_function("new Set(E.panels.map(p=>p.tab)).size>=3", timeout=30000)
            wait_for_js(pg, "(()=>{const m={};E.panels.forEach(p=>{(m[p.tab]=m[p.tab]||[]).push([p.y,p.y+p.h])});const r=Object.values(m).map(a=>[Math.min(...a.map(x=>x[0])),Math.max(...a.map(x=>x[1]))]).sort((a,b)=>a[0]-b[0]);return r.every((x,i)=>i===0||r[i-1][1]<=x[0]+1)})()", timeout=30000)      # the new blocks are placed under the ones already there
            v = pg.evaluate(VIS); assert {"full", "ms2", "mrm"} <= set(v), v
            ys = pg.evaluate("(()=>{const m={};E.panels.forEach(p=>{(m[p.tab]=m[p.tab]||[]).push([p.y,p.y+p.h])});return Object.fromEntries(Object.entries(m).map(([t,a])=>[t,[Math.min(...a.map(x=>x[0])),Math.max(...a.map(x=>x[1]))]]))})()")
            order = sorted(ys, key=lambda t: ys[t][0])
            for a, b in zip(order, order[1:]): assert ys[a][1] <= ys[b][0] + 1, (a, b, ys)          # blocks one under the other, never overlapping
            assert pg.locator("#dtabs, #ovbtn, #uip-tog").count() == 0 and pg.evaluate("'tog' in UIP") is False, "no tabs, no overview button, no switch"
            assert pg.evaluate("STATO.verifica()") == [], pg.evaluate("STATO.verifica()")
        step("opening the other two files: three blocks one under the other, no tabs", together)
        def rule():
            for pl in ("full", "ms2", "mrm"):
                assert pg.evaluate(f"E.panels.filter(p=>p.tab==='{pl}'&&p._a&&p._a.sr).every(p=>p._a.sr.every(s=>E.files[s.k].kind==='{pl}'))"), pl      # a panel draws one experiment type only
        step("a panel holds only the files of its experiment type", rule)
        def tools():
            assert pg.is_visible("#np-mrm") and pg.is_visible("#np-map") and pg.is_visible("#np-chrom"), "buttons of every type present"
        step("the toolbar offers the buttons of every experiment type that has files", tools)
        def goto():
            open_kind(pg, "mrm")
            assert pg.evaluate("E.tab") == "mrm"
            # the page scrolls smoothly to the block after a short delay: wait for it to arrive (a slow runner needs longer than a fixed pause)
            try: wait_for_js(pg, "(()=>{const t=E.panels.find(p=>p.tab==='mrm').el.getBoundingClientRect().top;return t>-5&&t<600})()", timeout=20000)      # the page went to the MRM block
            except TimeoutError: raise AssertionError("the page never reached the MRM block: " + pg.evaluate("JSON.stringify({tab: E.tab, top: E.panels.filter(p => p.tab === 'mrm').map(p => Math.round(p.el.getBoundingClientRect().top)), y: scrollY, h: document.documentElement.scrollHeight, ih: innerHeight, wrap: [...document.querySelectorAll('*')].filter(e => e.scrollHeight > e.clientHeight + 50 && /(auto|scroll)/.test(getComputedStyle(e).overflowY)).slice(0, 4).map(e => (e.id || e.className) + ':' + e.scrollTop + '/' + e.scrollHeight), rm: matchMedia('(prefers-reduced-motion: reduce)').matches})"))
            open_kind(pg, "ms2"); pg.wait_for_timeout(3500)
            assert pg.evaluate("E.tab") == "ms2" and "full" in pg.evaluate(VIS)
            # the page is still short when the scroll starts (a panel is being drawn) and grows after it: the page still gets there
            pg.evaluate("scrollTo({top: 0, behavior: 'instant'})"); frames(pg, 3)
            pg.evaluate("""() => { const w = document.querySelector('#dpanels'), y = Math.round(w.getBoundingClientRect().top + scrollY);
              w.style.setProperty('max-height', innerHeight + 150 - y + 'px', 'important'); w.style.overflow = 'clip'; setTimeout(() => { w.style.maxHeight = w.style.overflow = ''; }, 1500); }""")
            open_kind(pg, "mrm")
            wait_for_js(pg, "(()=>{const t=E.panels.find(p=>p.tab==='mrm').el.getBoundingClientRect().top;return t>-5&&t<600})()", timeout=10000)
            open_kind(pg, "ms2"); wait_for_js(pg, "E.tab === 'ms2'")
        step("a click on a file of another group makes its type the current one and goes to its block", goto)
        def empty_area():
            for kind in ("full", "ms2", "mrm"):
                for k in pg.evaluate("E.files.filter(f=>f.vis).map(f=>f.k)"):
                    pg.locator(f"#flst .fl input[data-k='{k}']").uncheck()
                pg.wait_for_timeout(500)
                assert pg.evaluate("E.panels.length") == 0, "every file hidden: no panel left"
                open_kind(pg, kind); pg.wait_for_timeout(2500)
                assert pg.evaluate(f"E.panels.some(p=>p.tab==='{kind}'&&(p.type==='chrom'||p.type==='mrm'))"), f"{kind}: the TIC appears"
        step("empty work area: a click on a file of any type opens its TIC", empty_area)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
