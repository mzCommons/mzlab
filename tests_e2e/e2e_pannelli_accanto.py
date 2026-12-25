# e2e_pannelli_accanto: the panels button (#sb-toggle) is the first control of the header, left of the first tab (only the logo between) at every width (also when the header wraps), the header never overflows, and the Flow tab icon is whole and centred in its box
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
r = Run(port=8846, wd="/tmp/wd_pannelli_accanto")
JS = """(()=>{const t=[...document.querySelectorAll('#nav button')].filter(b=>{const q=b.getBoundingClientRect();return q.width&&getComputedStyle(b).visibility!=='hidden'});
const l=t[0].getBoundingClientRect(),s=document.querySelector('#sb-toggle').getBoundingClientRect();
return {tabs:t.length,gap:Math.round(l.left-s.right),dy:Math.round(s.top-l.top),w:Math.round(s.width)}})()"""
try:
    with sync_playwright() as p:
        pg = r.page(p)
        for w in (500, 600, 700, 900, 1024, 1200, 1440):
            def chk(w=w):
                pg.set_viewport_size({"width": w, "height": 900}); pg.reload()
                wait_for_js(pg, "document.querySelector('#stbar .tb') && !document.documentElement.classList.contains('i18n-wait')"); frames(pg, 5)
                d = pg.evaluate(JS)
                assert d["w"] > 0 and abs(d["dy"]) < 20 and 0 <= d["gap"] <= 130, (w, d)
            step(f"{w} px: the panels button sits left of the first tab (logo and name between)", chk)
        def fits():
            pg.set_viewport_size({"width": 390, "height": 800}); pg.reload()
            wait_for_js(pg, "document.querySelector('#stbar .tb') && !document.documentElement.classList.contains('i18n-wait')"); frames(pg, 5)
            h = pg.evaluate("(() => { const h = document.querySelector('header'); return [h.scrollWidth, h.clientWidth, document.documentElement.scrollWidth, innerWidth] })()")
            assert h[0] <= h[1] + 1 and h[2] <= h[3], h
        step("390 px: the header and the page do not overflow sideways", fits)
        def icon():
            # the Flow glyph (a peak with an arrow) drawn on a 64 px canvas: centred in its viewBox and not cut at an edge
            d = pg.evaluate("""async () => {
                const svg = document.querySelector('#nav [data-v=flow] svg').cloneNode(true); svg.setAttribute('width', 64); svg.setAttribute('height', 64);
                const x = new XMLSerializer().serializeToString(svg).replaceAll('currentColor', '#000');
                const img = new Image(); img.src = URL.createObjectURL(new Blob([x], {type: 'image/svg+xml'})); await img.decode();
                const c = document.createElement('canvas'); c.width = c.height = 64; const g = c.getContext('2d'); g.drawImage(img, 0, 0);
                const a = g.getImageData(0, 0, 64, 64).data; let ink = 0, minx = 64, maxx = 0, miny = 64, maxy = 0;
                for (let y = 0; y < 64; y++) for (let xx = 0; xx < 64; xx++) if (a[(y * 64 + xx) * 4 + 3] > 40) { ink++; minx = Math.min(minx, xx); maxx = Math.max(maxx, xx); miny = Math.min(miny, y); maxy = Math.max(maxy, y); }
                return {ink, minx, maxx, miny, maxy, cx: minx + maxx, cy: miny + maxy};
            }""")
            assert d["ink"] > 100 and min(d["minx"], d["miny"]) > 0 and max(d["maxx"], d["maxy"]) < 63 and abs(d["cx"] - 63) <= 2 and abs(d["cy"] - 63) <= 6, d
        step("Flow tab icon: whole and centred in its box", icon)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
