"""Printing the Data view: only the panels, whole, in the order of the screen and on paper colours; Ctrl+P gives the same pages from the light and the dark theme,
a print from the browser menu is readable too, and the page is as before afterwards."""
# covers: mzlab/web/print-page.js, mzlab/web/app-print.css
import sys, os, re; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
STUB = "window.__prints=0;window.print=()=>{window.__prints++};0"
PIX = "E.panels.filter(p=>p.el&&p.el.offsetWidth).map(p=>[...p.el.querySelectorAll('canvas')].map(c=>c.width?c.toDataURL():'').join())"
STATE = "[document.documentElement.className,document.documentElement.dataset.theme,EXPORTING]"
# the plots kept by name, and what is different between now and then ("" for nothing). Compared are the mean colours of squares of 4 x 4 pixels: the browser draws a canvas
# with the graphics card or, once it was read, in the memory, and the edges of thin lines get other shades; a colour, a label or a line somewhere else still counts
KEEP = """window.__keep = {}; window.__shots = () => E.panels.filter(p => p.el && p.el.offsetWidth).flatMap(p => [...p.el.querySelectorAll('canvas')].filter(c => c.width && c.height).map((c, i) => {
    const w = c.width, h = c.height, W = Math.ceil(w / 4), g = Object.assign(document.createElement('canvas'), { width: w, height: h }).getContext('2d', { willReadFrequently: true }), d = (g.drawImage(c, 0, 0), g.getImageData(0, 0, w, h).data), m = new Float32Array(W * Math.ceil(h / 4) * 4);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) for (let q = 0; q < 4; q++) m[((y >> 2) * W + (x >> 2)) * 4 + q] += d[(y * w + x) * 4 + q] / 16;
    return { n: p.num + '/' + i, w, h, W, m }; }));
  window.__draw = () => Promise.all(E.panels.filter(p => p.el && p.el.offsetWidth).map(p => draw(p)));
  window.__diff = (name) => { const a = __keep[name], b = __shots(); if (a.length !== b.length) return `${a.length} plots, now ${b.length}`;
    for (let i = 0; i < a.length; i++) { const x = a[i], y = b[i]; if (x.n !== y.n || x.w !== y.w || x.h !== y.h) return `plot ${x.n} ${x.w}x${x.h}, now ${y.n} ${y.w}x${y.h}`;
      const H = x.m.length / 4 / x.W, at = Array.from({ length: 10 }, () => Array(72).fill('.')); let k = 0, top = 0;
      for (let j = 0; j < x.m.length; j += 4) { const e = [0, 1, 2, 3].reduce((t, q) => t + Math.abs(x.m[j + q] - y.m[j + q]), 0); if (e <= 60) continue;
        k++; top = Math.max(top, e); at[Math.floor(10 * Math.floor(j / 4 / x.W) / H)][Math.floor(72 * (j / 4 % x.W) / x.W)] = '#'; }
      if (k > x.W * H * 0.002) return `plot ${x.n}: ${(100 * k / x.W / H).toFixed(2)} % changed, at most by ${Math.round(top)}, ${x.w}x${x.h}: ` + at.map(l => l.join('')).join(' | '); }
    return ''; }; 0"""
def keep(pg, name):
    """Keeps the plots once nothing changes any more: two drawings half a second apart are the same."""
    pg.mouse.move(2, 2)      # no plot under the pointer: what it lights up is not in a print, and the layout of the fonts decides what is there
    for i in range(40):      # drawn again each time, as after a print: whatever arrived late is in it
        if i and not pg.evaluate("async n => { await __draw(); return __diff(n); }", name): return
        pg.evaluate("async n => { await __draw(); __keep[n] = __shots(); await new Promise(f => setTimeout(f, 500)); }", name)
    raise AssertionError("the plots never stop changing")
def same_plots(pg, name):
    """The plots are the kept ones, at the latest after 15 s: the page draws them again after the print."""
    for _ in range(75):
        d = pg.evaluate("n => __diff(n)", name)
        if not d: return
        pg.evaluate("new Promise(f => setTimeout(f, 200))")
    again = pg.evaluate("async n => { await __draw(); return __diff(n); }", name)
    raise AssertionError("not the plots of before" + ("" if again else " (they are after one more drawing)") + ": " + d)
# the left and right margin of the last drawing of every plot: the axes stand one under the other only when all are the same
MARGINS = """(() => { const o = window.setup; window.__mar = new Map(); window.setup = c => { const x = o(c); __mar.set(c, M.l + '/' + M.r); return x; };
  window.__margins = () => [...new Set(E.panels.filter(p => p.el && p.el.offsetWidth).map(p => __mar.get(p.cv)))]; })()"""
SHOWN = """(() => { const v = x => x.offsetWidth > 0 && x.offsetHeight > 0;
  return { extra: [...document.querySelectorAll('header,#dfiles,#tools,#pbar,#tour-invito,.pnl .hd>*,.pnl .cl,.pgrip')].filter(v).map(x => x.id || x.className || x.tagName),
    pnl: E.panels.filter(p => v(p.el)).sort((a, b) => a.num - b.num).map(p => { const r = p.el.getBoundingClientRect(), s = getComputedStyle(p.el); return [r.top, r.width, r.height, s.breakInside, p.el.querySelector('.hd').dataset.print]; }),
    ink: [...document.querySelectorAll('.pnl canvas')].filter(v).length }; })()"""
pages = lambda pdf: len(re.findall(rb"/Type\s*/Page\b(?!s)", pdf))
r = Run(port=8741, wd="/tmp/wd_print_page")
try:
    with sync_playwright() as p:
        got = {}
        def open_page(theme):
            pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
            pg.evaluate("t => localStorage.setItem('mzlab.prefs', JSON.stringify({ v: 2, theme: t }))", theme)
            pg.reload(); pg.evaluate(STUB); pg.evaluate(KEEP); pg.evaluate(MARGINS)
            stage(pg, [mz("B_FullMass-t0"), mz("B_FullMass-t15")]); open_first(pg); ready(pg)
            wait_for_js(pg, "!!window.PRINTPAGE"); assert pg.evaluate("document.documentElement.dataset.theme") == theme
            return pg
        def keys(theme):
            def run():
                pg = open_page(theme); keep(pg, "before"); state = pg.evaluate(STATE)
                pg.keyboard.press("Control+p"); wait_for_js(pg, "window.__prints === 1")
                got[theme] = pg.evaluate(PIX); assert all(got[theme]), "a plot is empty"
                m = pg.evaluate("__margins()"); assert len(m) == 1, f"the axes of the plots on paper are not aligned: margins {m}"
                assert pg.evaluate("__diff('before')"), "the plots do not wear the paper colours"
                pg.evaluate("dispatchEvent(new Event('beforeprint'))"); pg.emulate_media(media="print"); s = pg.evaluate(SHOWN)
                assert not s["extra"], s["extra"]
                assert len(s["pnl"]) >= 2 and s["ink"] >= 2, s
                tops = [x[0] for x in s["pnl"]]; assert tops == sorted(tops), tops
                assert all(300 < x[1] <= 701 and 60 < x[2] <= 901 and x[3] == "avoid" and x[4] for x in s["pnl"]), s["pnl"]
                pg.emulate_media(media="null"); n = pages(pg.pdf()); assert n == 1, f"{n} pages"      # pdf() sends beforeprint and afterprint
                wait_for_js(pg, "!EXPORTING"); now = pg.evaluate(STATE); assert now == state, (state, now)
                same_plots(pg, "before"); m = pg.evaluate("__margins()"); assert len(m) == 1, f"the axes of the plots are not aligned after the print: margins {m}"
                got["page"] = pg
            return run
        step("Ctrl+P from the light theme: panels only, one page, the page is as before", keys("light"))
        step("Ctrl+P from the dark theme: panels only, one page, the page is as before", keys("dark"))
        def same(): assert got["light"] == got["dark"], "the plots differ between the themes"
        step("the dark theme prints the plots of the light one", same)
        def menu():
            pg = got["page"]; keep(pg, "menu"); state = pg.evaluate(STATE)
            pg.evaluate("dispatchEvent(new Event('beforeprint'))"); pg.emulate_media(media="print")
            assert pg.evaluate("[document.documentElement.dataset.theme, getComputedStyle(document.querySelector('.pnl canvas')).filter]") == ["light", "invert(1) hue-rotate(180deg)"]
            pg.emulate_media(media="null"); frames(pg, 3); pg.evaluate("__draw()"); assert pg.evaluate("__diff('menu')"), "a plot drawn before the end of the print, for the size it takes back, has the colours of the paper"
            pg.evaluate("dispatchEvent(new Event('afterprint'))"); assert pg.evaluate(STATE) == state; same_plots(pg, "menu")
        step("print from the browser menu in the dark theme: colours turned over, then as before", menu)
        def many():
            pg = got["page"]
            pg.evaluate("(()=>{const c=E.panels.find(p=>p.type==='chrom');for(let i=0;i<8;i++)newSpec(c,5+i/5,5.1+i/5,E.cur)})()"); ready(pg); keep(pg, "many")
            rows = pg.evaluate("[...new Map(E.panels.filter(p => p.el.offsetWidth).map(p => [p.el.offsetTop, p.el.offsetHeight])).entries()].sort((a, b) => a[0] - b[0]).map(x => x[1])")
            k = pg.evaluate("700 / Math.max(...E.panels.map(p => p.el.offsetLeft + p.el.offsetWidth))"); want, used = 1, 0      # 700 x 900 is the paper of print-page.js
            for h in rows:                                                                         # the panels stand side by side or in one column: whole rows on each page
                if used + h * k > 900: want, used = want + 1, 0
                used += h * k
            n = pages(pg.pdf()); assert want >= 2 and n == want, f"{n} pages for {len(rows)} rows, not {want}"      # one more would be blank
        step("many panels go on over the next pages", many)
        def dialog():
            pg = got["page"]; pg.evaluate("(()=>{const d=document.createElement('dialog');d.id='dlg-print';document.body.append(d);d.showModal()})()")
            pg.evaluate("dispatchEvent(new Event('beforeprint'))"); assert not pg.evaluate("document.documentElement.classList.contains('print-panels')")
            pg.evaluate("document.querySelector('#dlg-print').remove()")
        step("with a dialog open the print is left as it is", dialog)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
sys.exit(1 if not steps or any(s[1] != "ok" for s in steps) else 0)
