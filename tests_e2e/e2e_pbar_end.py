"""The panel bar when its tools do not fit (emulated tablet, touch, landscape and portrait): a 44 px button at the right edge moves the row to the hidden tools and
back, so every tool can be reached with taps; the arrow keys bring a tool into view clear of that button. A wide window with room for everything has no such button.
Run from the repo root: python3 tests_e2e/e2e_pbar_end.py"""
# covers: mzlab/web/pbar.js, mzlab/web/app-pbar.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
step = steps = Steps()
SKIP_TOUR = "['lr','hr'].forEach(k => localStorage.setItem('mzlab.tour.' + k, JSON.stringify({state: 'skipped'})))"
FREE = "const free = e => { const r = e.getBoundingClientRect(); return [.2, .5, .8].every(f => e.contains(document.elementFromPoint(r.left + r.width * f, r.top + r.height / 2))); };"
SEEN = "() => { " + FREE + " return [...document.querySelectorAll('#pbar .pbtools [data-a]')].filter(e => e.checkVisibility() && free(e)).map(e => e.dataset.a); }"
ALL = "() => [...document.querySelectorAll('#pbar .pbtools [data-a]')].filter(e => e.checkVisibility()).map(e => e.dataset.a)"
END = "() => { const e = document.querySelector('#pbar .pbend'); if (!e || e.hidden) return null; const r = e.getBoundingClientRect(); return {x: r.left + r.width / 2, y: r.top + r.height / 2, w: r.width, h: r.height, d: e.dataset.d, right: r.right}; }"
r = Run(port=9282, wd="/tmp/wd_pbar_end")
try:
    with sync_playwright() as p:
        r.b = p.chromium.launch()
        def page(w, h, **kw):
            c = r.b.new_context(viewport={"width": w, "height": h}, reduced_motion="reduce", **kw); c.add_init_script(SKIP_TOUR)
            pg = c.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
            pg.goto(f"http://127.0.0.1:{r.port}/"); ready(pg)
            pg.set_input_files("#pick", [str(EX / "HRMS-0min.mzML")])
            wait_for_js(pg, "typeof E !== 'undefined' && E.panels.length > 0 || document.querySelector('#opbtn')?.checkVisibility()", 60000)
            if pg.locator("#opbtn").is_visible(): pg.tap("#opbtn") if kw else pg.click("#opbtn")
            wait_for_js(pg, "E.panels.length > 0", 60000); ready(pg); hold(pg, 500)
            pg.evaluate("setActive(E.panels.find(p => p.type === 'chrom'))"); hold(pg, 300)
            return pg
        def reach(w, h):
            pg = page(w, h, has_touch=True, is_mobile=True)
            every, seen, e = pg.evaluate(ALL), set(pg.evaluate(SEEN)), pg.evaluate(END)
            assert "xic" in every and "xic" not in seen, f"the row must be too long here for this test: {seen}"
            assert e and e["w"] >= 44 and e["h"] >= 44 and e["right"] <= w, f"the button is whole and 44 px: {e}"
            assert pg.evaluate("document.querySelector('#pbar .pbrow').getBoundingClientRect().right") <= e["x"] - e["w"] / 2, "the button is beside the tools, not over them"
            for _ in range(6):
                if pg.evaluate(END)["d"] == "-1": break
                e = pg.evaluate(END); pg.touchscreen.tap(e["x"], e["y"]); hold(pg, 250); seen |= set(pg.evaluate(SEEN))
            assert seen == set(every), f"tools never in view: {set(every) - seen}"
            e = pg.evaluate(END); assert e["d"] == "-1", "at the end the button points back"
            pg.touchscreen.tap(e["x"], e["y"]); hold(pg, 250)
            assert pg.evaluate("document.querySelector('#pbar .pbrow').scrollLeft") == 0 and pg.evaluate(END)["d"] == "1", "and goes back to the first tools"
            pg.context.close()
        for w, h in ((1180, 820), (820, 1180), (1024, 768), (768, 1024)): step(f"{w}x{h}: every tool can be reached with taps", lambda: reach(w, h))
        def keys():
            pg = page(1024, 768)
            pg.evaluate("PBAR.focus()"); bad = []
            for _ in pg.evaluate(ALL):
                pg.keyboard.press("ArrowRight"); hold(pg, 60)
                n = pg.evaluate("() => { " + FREE + " const e = document.activeElement; return e.matches('#pbar .pbtools *') && !free(e) ? e.dataset.a : ''; }")
                if n: bad.append(n)
            assert not bad, f"focused tools under the button or out of view: {bad}"
            pg.context.close()
        step("the arrow keys bring each tool into view", keys)
        def wide():
            pg = page(1920, 1000); assert pg.evaluate(END) is None and pg.evaluate(SEEN) == pg.evaluate(ALL), "no button when everything fits"
            pg.context.close()
        step("a wide window has no such button", wide)
        def still():
            # one pixel at a time around the width where the button appears, with a small and a large chip: it comes or goes once, never at every frame
            pg = page(1920, 1000)
            for size in (13, 16, 20):      # the share of the chip follows the width of its digits: the system font, the text size of Settings
                pg.add_style_tag(content=f"#pbar .pbchip {{ font-size: {size}px !important }}"); hold(pg, 200)
                n = pg.evaluate("""async () => { const b = document.querySelector('#pbar'), x = b.querySelector('.pbend'), frames = async n => { while (n--) await new Promise(requestAnimationFrame); };
                  const at = async w => { b.style.width = w + 'px'; await frames(3); let t = 0; const o = new MutationObserver(l => { t += l.length; }); o.observe(x, { attributes: true, attributeFilter: ['hidden'] }); await frames(3); t += o.takeRecords().length; o.disconnect(); return t; };
                  let w = 1800; for (await at(w); x.hidden && w > 400; w -= 20) await at(w);
                  const bad = []; for (let k = w + 60; k > w - 60; k--) if (await at(k)) bad.push(k);
                  b.style.width = ''; return { w, bad }; }""")
                assert n["w"] > 400 and not n["bad"], f"chip of {size} px: the button flickers at widths {n}"
            pg.context.close()
        step("the button never flickers, at any width, with a small or a large text", still)
        step("no page error", lambda: r.errs and (_ for _ in ()).throw(AssertionError(r.errs[:3])))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
