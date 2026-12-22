"""Printing the Data view: only the panels, whole, in the order of the screen and on paper colours; Ctrl+P gives the same pages from the light and the dark theme,
a print from the browser menu is readable too, and the page is as before afterwards."""
# covers: mzlab/web/print-page.js, mzlab/web/app-print.css
import sys, os, re; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
STUB = "window.__prints=0;window.print=()=>{window.__prints++};0"
PIX = "E.panels.filter(p=>p.el&&p.el.offsetWidth).map(p=>[...p.el.querySelectorAll('canvas')].map(c=>c.width?c.toDataURL():'').join())"
LOOK = "[document.documentElement.className,document.documentElement.dataset.theme,EXPORTING," + PIX + "]"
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
            pg.reload(); pg.evaluate(STUB)
            stage(pg, [mz("B_FullMass-t0"), mz("B_FullMass-t15")]); open_first(pg); ready(pg)
            wait_for_js(pg, "!!window.PRINTPAGE"); assert pg.evaluate("document.documentElement.dataset.theme") == theme
            return pg
        def keys(theme):
            def run():
                pg = open_page(theme); before = pg.evaluate(LOOK)
                pg.keyboard.press("Control+p"); wait_for_js(pg, "window.__prints === 1")
                got[theme] = pg.evaluate(PIX); assert all(got[theme]), "a plot is empty"
                pg.evaluate("dispatchEvent(new Event('beforeprint'))"); pg.emulate_media(media="print"); s = pg.evaluate(SHOWN)
                assert not s["extra"], s["extra"]
                assert len(s["pnl"]) >= 2 and s["ink"] >= 2, s
                tops = [x[0] for x in s["pnl"]]; assert tops == sorted(tops), tops
                assert all(300 < x[1] <= 701 and 60 < x[2] <= 901 and x[3] == "avoid" and x[4] for x in s["pnl"]), s["pnl"]
                pg.emulate_media(media="null"); n = pages(pg.pdf()); assert n == 1, f"{n} pages"      # pdf() sends beforeprint and afterprint
                wait_for_js(pg, "!EXPORTING"); ready(pg); frames(pg, 4)
                after = pg.evaluate(LOOK); assert after[:3] == before[:3], (before[:3], after[:3])
                assert after[3] == before[3], "a plot is not the one of before"
                got["page"] = pg
            return run
        step("Ctrl+P from the light theme: panels only, one page, the page is as before", keys("light"))
        step("Ctrl+P from the dark theme: panels only, one page, the page is as before", keys("dark"))
        def same(): assert got["light"] == got["dark"], "the plots differ between the themes"
        step("the dark theme prints the plots of the light one", same)
        def menu():
            pg = got["page"]; before = pg.evaluate(LOOK)
            pg.evaluate("dispatchEvent(new Event('beforeprint'))"); pg.emulate_media(media="print")
            assert pg.evaluate("[document.documentElement.dataset.theme, getComputedStyle(document.querySelector('.pnl canvas')).filter]") == ["light", "invert(1) hue-rotate(180deg)"]
            pg.emulate_media(media="null"); pg.evaluate("dispatchEvent(new Event('afterprint'))"); assert pg.evaluate(LOOK) == before
        step("print from the browser menu in the dark theme: colours turned over, then as before", menu)
        def many():
            pg = got["page"]
            pg.evaluate("(()=>{const c=E.panels.find(p=>p.type==='chrom');for(let i=0;i<8;i++)newSpec(c,5+i/5,5.1+i/5,E.cur)})()"); ready(pg)
            n = pages(pg.pdf()); assert n == 2, f"{n} pages for {pg.evaluate('E.panels.length')} panels"      # a third one would be blank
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
