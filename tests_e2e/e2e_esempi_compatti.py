"""Compact «Try example files» (esempi-tip.js): one line per example, the description in an accessible tooltip (hover, keyboard focus, Esc, stays while the pointer is on it, never over the row,
inside the window), an info button on a touch screen that does not load the example, 5 rows visible without scrolling at 1280x720, readable text in every theme."""
# covers: mzlab/web/esempi-tip.js, mzlab/web/app-examples.css, mzlab/web/index.html
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_esempi_compatti.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:300]))
OUT = os.environ.get("SHOTS")
r = Run(port=8891, wd="/tmp/wd_esempi_compatti")
try:
    with sync_playwright() as p:
        pg = r.page(p); reqs = []
        pg.on("request", lambda q: reqs.append(q.url) if "/esempi/" in q.url else None)
        pg.set_viewport_size({"width": 1280, "height": 720}); pg.wait_for_selector("#demobtn"); assert not pg.is_visible("#demochoice"), "closed at start"; pg.click("#demobtn"); pg.wait_for_selector("#sb-panel-file #demochoice [data-demo]")
        rows = lambda: pg.evaluate("[...document.querySelectorAll('#demochoice [data-demo]')].map(b=>{const r=b.getBoundingClientRect();return [Math.round(r.height),Math.round(r.bottom),b.scrollWidth>b.clientWidth+1]})")
        def shot(name):
            if OUT: pg.screenshot(path=f"{OUT}/{name}.png")
        def compact():
            assert pg.locator("#demochoice .demo-line, #demochoice .demo-story").count() == 0
            rs = rows(); assert len(rs) == 5 and len({h for h, _, _ in rs}) == 1, rs
            assert not any(c for _, _, c in rs), ("a row wraps or is cut", rs)
            assert max(b for _, b, _ in rs) <= 720, ("all five rows are visible without scrolling at 1280x720", rs)
            foot = pg.evaluate("document.querySelector('#sb-pane #dlrow').getBoundingClientRect().top")
            assert max(b for _, b, _ in rs) <= foot + 1, ("the last row ends above the footer of the panel: nothing to scroll", rs, foot)
            assert not pg.evaluate("[...document.querySelectorAll('#demochoice [data-demo]')].some(b=>b.scrollWidth>b.clientWidth+1)"), "no row is cut"
            assert pg.evaluate("""(()=>{let e=document.getElementById('demochoice').parentElement;for(;e&&e!==document.body;e=e.parentElement){const o=getComputedStyle(e).overflowY;if(o==='auto'||o==='scroll')return e.scrollHeight<=e.clientHeight+1}return true})()"""), "the panel that holds the list does not scroll"
            assert not pg.evaluate("[...document.querySelectorAll('#demochoice .demo-tip')].some(t=>!t.hidden)")
            shot("1280-closed")
        step("one line per example, equal height, nothing scrolls at 1280x720", compact)
        def hover():
            b = pg.locator("[data-demo=full]"); b.hover(); pg.wait_for_selector("#demo-tip-full:not([hidden])")
            t = pg.evaluate("(()=>{const t=document.getElementById('demo-tip-full').getBoundingClientRect(),r=document.querySelector('#demochoice [data-demo=full]').closest('.demo-row').getBoundingClientRect(),n=document.querySelector('#demochoice [data-demo=ms2]').getBoundingClientRect();const i=(a,c)=>a.left<c.right&&a.right>c.left&&a.top<c.bottom&&a.bottom>c.top;return {w:t.width,in:t.left>=0&&t.right<=innerWidth&&t.top>=0&&t.bottom<=innerHeight,row:i(t,r),next:i(t,n)}})()")
            assert t["w"] <= 281 and t["in"] and not t["row"] and not t["next"], t
            assert "parent peak falls" in pg.text_content("#demo-tip-full")
            shot("1280-tip")
            box = pg.locator("#demo-tip-full").bounding_box(); pg.mouse.move(box["x"] + 10, box["y"] + 10); t0 = pg.evaluate("performance.now()"); wait_for_js(pg, f"performance.now() - {t0} > 450")
            assert pg.is_visible("#demo-tip-full"), "WCAG 1.4.13: stays open while the pointer is over the tooltip"
            pg.mouse.move(640, 650); pg.wait_for_selector("#demo-tip-full", state="hidden")
        step("hover opens a tooltip beside the row, stays under the pointer, closes when it leaves", hover)
        def keyboard():
            pg.locator("[data-demo=full]").focus(); pg.keyboard.press("Shift+Tab"); pg.keyboard.press("Tab")
            pg.wait_for_selector("#demo-tip-full:not([hidden])")
            assert pg.get_attribute("[data-demo=full]", "aria-describedby") == "demo-tip-full" and pg.get_attribute("#demo-tip-full", "role") == "tooltip"
            pg.keyboard.press("Escape"); pg.wait_for_selector("#demo-tip-full", state="hidden")
            assert pg.is_visible("#demochoice"), "Esc closes only the tooltip"
            pg.keyboard.press("Tab"); pg.keyboard.press("Shift+Tab"); pg.wait_for_selector("#demo-tip-full:not([hidden])"); pg.keyboard.press("Escape")
        step("keyboard focus opens it, Esc closes it, aria-describedby links it", keyboard)
        def contrast():
            js = """(([tone,theme])=>{const R=document.documentElement; R.setAttribute('data-theme',theme); if(tone==='day')R.removeAttribute('data-tone'); else R.setAttribute('data-tone',tone);
              const lum=c=>{const [r,g,b]=c.match(/[\\d.]+/g).slice(0,3).map(Number).map(v=>{v/=255;return v<=.03928?v/12.92:((v+.055)/1.055)**2.4});return .2126*r+.7152*g+.0722*b};
              const cr=(a,b)=>{const x=lum(a),y=lum(b);return (Math.max(x,y)+.05)/(Math.min(x,y)+.05)};
              const solid=e=>{for(;e;e=e.parentElement){const c=getComputedStyle(e).backgroundColor;if(c&&!/rgba\\(.*, 0\\)|transparent/.test(c))return c}return 'rgb(255,255,255)'};
              const m=document.querySelector('#demochoice [data-demo] .muted'), t=document.getElementById('demo-tip-full'); t.hidden=false;
              const out=[cr(getComputedStyle(m).color, solid(m)), cr(getComputedStyle(t).color, solid(t))]; t.hidden=true; return out})"""
            bad = []
            for tone in ("day", "slate", "graphite", "sage", "paper", "lavender"):
                for theme in ("light", "dark"):
                    c = pg.evaluate(js + f"({tone!r},{theme!r})")
                    if c[0] < 4.5 or c[1] < 4.5: bad.append((tone, theme, [round(x, 2) for x in c]))
            pg.evaluate("document.documentElement.removeAttribute('data-theme');document.documentElement.removeAttribute('data-tone')")
            assert not bad, ("contrast of the size label and of the tooltip below 4.5:1", bad)
        step("contrast of the size label and of the tooltip is at least 4.5:1 in every theme, light and dark", contrast)
        def click_loads():
            pg.set_viewport_size({"width": 1440, "height": 900}); assert not reqs
            pg.click("#demochoice [data-demo=gc]"); pg.wait_for_function("document.querySelectorAll('#flist [data-k]').length>=1||document.querySelector('#fl-up [data-up]')", timeout=60000)
            assert reqs, "a click on the row still loads the example"
        step("a click on the row still loads the example (1440 px)", click_loads)
    # touch, tablet landscape and portrait: the info button shows the tooltip and does not load
    with sync_playwright() as p:
        for size in ((1180, 820), (820, 1180)):
            pg = r.page(p, touch=True); reqs = []; pg.on("request", lambda q: reqs.append(q.url) if "/esempi/" in q.url else None)
            pg.set_viewport_size({"width": size[0], "height": size[1]}); pg.wait_for_selector("#demobtn")
            if not pg.is_visible("#demochoice"): pg.click("#demobtn")
            def touch(size=size, pg=pg, reqs=reqs):
                i = pg.locator("#demochoice [data-demo=ms2]").locator("xpath=../button[contains(@class,'demo-i')]"); assert i.is_visible()
                b = i.bounding_box(); assert b["width"] >= 44 and b["height"] >= 44, b
                i.tap(); pg.wait_for_selector("#demo-tip-ms2:not([hidden])"); assert not reqs, "the info button must not load the example"
                assert pg.evaluate("(()=>{const t=document.getElementById('demo-tip-ms2').getBoundingClientRect();return t.left>=0&&t.right<=innerWidth&&t.top>=0&&t.bottom<=innerHeight})()")
                if OUT: pg.screenshot(path=f"{OUT}/tablet-{size[0]}x{size[1]}-tip.png")
                pg.keyboard.press("Escape"); pg.wait_for_selector("#demo-tip-ms2", state="hidden")
                rs = pg.evaluate("[...document.querySelectorAll('#demochoice [data-demo]')].map(b=>Math.round(b.getBoundingClientRect().height))"); assert len(set(rs)) == 1, rs
                assert not pg.evaluate("[...document.querySelectorAll('#demochoice [data-demo]')].some(b=>b.scrollWidth>b.clientWidth+1)"), "no row is cut on a tablet"
            step(f"touch {size[0]}x{size[1]}: the info button shows the tooltip, does not load, rows keep one height", touch)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
