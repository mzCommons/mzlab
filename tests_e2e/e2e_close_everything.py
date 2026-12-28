"""Everything that opens closes the same three ways (owner's rule, 9 Dec 2026): Esc (also when the focus is not inside it), a click outside it,
and an X in sight in its corner (menus and pickers: Esc and the click outside, no X). One step per window, pop-up and menu of the Data view;
`tests/test_close_inventory.py` checks that every file that builds one is named here or in its list of exceptions."""
# covers: mzlab/web/closable.js, mzlab/web/tabella-picchi.js, mzlab/web/xic-spettro.js, mzlab/web/xwc.js, mzlab/web/tic-fondo-ui.js, mzlab/web/arrange.js, mzlab/web/settings.js, mzlab/web/help.js, mzlab/web/paletta.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

step = steps = Steps()

SHOWN = "(s => { const e = document.querySelector(s); return !!e && e.isConnected && !e.closest('[hidden]') && e.getClientRects().length > 0 && getComputedStyle(e).visibility !== 'hidden'; })"
# a point on the page outside the surface and its opener, over nothing that reacts to a click (no control, no chart)
NEUTRAL = """(s => { const sf = document.querySelector(s), W = innerWidth, H = innerHeight;
  const busy = 'button,a,input,select,textarea,label,summary,canvas,svg,[role=button],[role=tab],[role=menuitem],[tabindex],[contenteditable],.pnl .plot,.hd,dialog,[role=dialog],[role=menu],[role=listbox],.sp-pop';
  for (let y = H - 6; y > 6; y -= 23) for (let x = 6; x < W; x += 37) { const e = document.elementFromPoint(x, y), r = sf.getBoundingClientRect(); if (!e || (x >= r.left && x <= r.right && y >= r.top && y <= r.bottom)) continue;
    if (e === sf || e.contains(sf)) return [x, y]; if (sf.contains(e) || e.closest(busy)) continue; return [x, y]; }
  return null; })"""
# the X: a visible button of the surface named Close (or class x), not covered by anything at its centre
XBTN = """(s => { const sf = document.querySelector(s); const bs = [...sf.querySelectorAll('button, [data-dlgx]')].filter(b => b.getClientRects().length && !b.closest('[hidden]')
  && (b.classList.contains('x') || b.hasAttribute('data-cl-x') || b.hasAttribute('data-dlgx') || /^(close|chiudi)$/i.test((b.getAttribute('aria-label') || b.title || '').trim())));
  for (const b of bs) { const r = b.getBoundingClientRect(), cx = r.left + r.width / 2, cy = r.top + r.height / 2;
    if (cx < 0 || cy < 0 || cx > innerWidth || cy > innerHeight) continue; const h = document.elementFromPoint(cx, cy); if (h && (h === b || b.contains(h))) return [cx, cy]; }
  return null; })"""

def shown(pg, sel): return pg.evaluate(SHOWN + "(%r)" % sel)
def gone(pg, sel, why):
    try: wait_for_js(pg, "!" + SHOWN + "(%r)" % sel, timeout=3000)
    except Exception: raise AssertionError(why)

def check(pg, name, opener, sel, x=True):
    """`opener(pg)` opens the surface `sel`; it must close with Esc (focus moved out first), with a click outside and, for a window, with its X."""
    def ways():
        opener(pg); wait_for_js(pg, SHOWN + "(%r)" % sel, timeout=8000)
        pg.evaluate("document.activeElement && document.activeElement.blur && document.activeElement.blur()")
        pg.keyboard.press("Escape"); gone(pg, sel, "Esc does not close it")
        opener(pg); wait_for_js(pg, SHOWN + "(%r)" % sel, timeout=8000); frames(pg, 2)
        pt = pg.evaluate(NEUTRAL + "(%r)" % sel); assert pt, "no free point outside it"
        pg.mouse.click(pt[0], pt[1]); gone(pg, sel, "a click outside does not close it (at %s)" % pt)
        if x:
            opener(pg); wait_for_js(pg, SHOWN + "(%r)" % sel, timeout=8000); frames(pg, 2)
            xy = pg.evaluate(XBTN + "(%r)" % sel); assert xy, "no X in sight"
            pg.mouse.click(xy[0], xy[1]); gone(pg, sel, "its X does not close it")
    step(name, ways)
    for _ in range(3):      # a failed step leaves nothing open for the next one
        if not shown(pg, sel): break
        pg.keyboard.press("Escape"); frames(pg, 2)

def click(sel): return lambda pg: pg.locator(sel).first.click()
def bar_btn(panel, a):
    def f(pg):
        pg.evaluate(f"setActive({panel})"); wait_for_js(pg, f"!!AZIONI.btn({panel}, '{a}')")
        pg.evaluate(f"AZIONI.btn({panel}, '{a}').scrollIntoView({{block:'center'}})"); frames(pg, 2)
        pg.evaluate(f"AZIONI.btn({panel}, '{a}').click()")
    return f
SPEC = "E.panels.find(p=>p.type==='spec')"
CHROM = "E.panels.find(p=>p.type==='chrom')"

r = Run(port=8893, wd="/tmp/wd_close")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1500, "height": 950})
        stage(pg, [mz("B_FullMass-t0"), mz("B_FullMass-t15"), mz("B_MS2-t15")])
        pg.click("text=Load data"); ready(pg); pg.evaluate("setTab('full')"); ready(pg)
        wait_for_js(pg, f"(()=>{{const p={SPEC};return !!p&&!!p._a&&p._a.data[0].d.mz.length>0}})()")
        check(pg, "peak table of the spectrum", bar_btn(SPEC, "tabp"), ".tp-pop")
        def tall_panel_x():
            bar_btn(SPEC, "tabp")(pg); wait_for_js(pg, SHOWN + "('.tp-pop')")
            pg.evaluate(f"{SPEC}.el.style.height = '260px'"); bar_btn(SPEC, "tabp")(pg); bar_btn(SPEC, "tabp")(pg); wait_for_js(pg, SHOWN + "('.tp-pop')")
            assert pg.evaluate(XBTN + "('.tp-pop')"), "the X is cut off in a short panel"
            b = pg.evaluate(f"(() => {{ const f = document.querySelector('.tp-ft').getBoundingClientRect(), p = {SPEC}.el.getBoundingClientRect(); return [f.bottom, p.bottom]; }})()")
            assert b[0] <= b[1] + 1, "the buttons of the peak table pass the bottom of the panel: %s" % b
            pg.keyboard.press("Escape"); pg.evaluate(f"{SPEC}.el.style.height = ''")
        step("peak table in a short panel: X and buttons in sight", tall_panel_x)
        check(pg, "spectrum display options", bar_btn(SPEC, "par"), ".pnl.spec .sp-pop")
        check(pg, "settings", click("#np-set"), "#uipset")
        check(pg, "search", lambda pg: pg.keyboard.press("Control+k"), "#paletta .pal-b")
        check(pg, "periodic table", click("#np-pt"), "#refdlg")
        check(pg, "new session (asks first)", click("#newrun"), "#resetdlg")
        check(pg, "extract ion (XIC)", bar_btn(CHROM, "xic"), "#xicdlg")
        def ticbg(pg):
            bar_btn(CHROM, "ticbg")(pg); pg.evaluate(f"AZIONI.btn({CHROM}, 'ticbg').dispatchEvent(new MouseEvent('contextmenu', {{bubbles: true, cancelable: true}}))")
        check(pg, "background ions of the TIC (options)", ticbg, ".tb-pop")
        check(pg, "range of the chromatogram", bar_btn(CHROM, "cpar"), ".cpop")
        pg.evaluate("addPanel('xic', {traces: [{id: E.seq++, mz: 150.1, w: 0.5, label: 'm/z 150.1'}]})")
        wait_for_js(pg, "(() => { const p = E.panels.find(q => q.type === 'xic'); return !!(p && p.el.querySelector('[data-o=fpop]')); })()")
        check(pg, "files of a panel", lambda pg: pg.evaluate("(() => { const b = E.panels.find(q => q.type === 'xic').el.querySelector('[data-o=fpop]'); b.scrollIntoView({block:'center'}); b.click(); })()"), "#fpop")
        def help_box(pg):
            pg.evaluate("[...document.querySelectorAll('.hq[data-help]')].find(x => x.getClientRects().length).scrollIntoView({block:'center'})"); frames(pg, 3)   # a scroll closes the box: scroll first
            pg.evaluate("[...document.querySelectorAll('.hq[data-help]')].find(x => x.getClientRects().length).click()")
        check(pg, "help box", help_box, "#helppop")
        check(pg, "keyboard shortcuts", lambda pg: (pg.evaluate("document.activeElement && document.activeElement.blur()"), pg.keyboard.press("?")), "#scorc")
        def data_table(pg):
            pg.evaluate(f"{CHROM}.cv.focus()"); pg.keyboard.press("t")
            if not shown(pg, "#tdati"):      # the table opens within the key press: what the page had instead
                print("data table not open:", pg.evaluate(f"(() => {{ const p = {CHROM}, a = document.activeElement; return [a && a.outerHTML.slice(0, 200), a === p.cv, (p._a?.sr || []).length, document.querySelector('#tdati-live')?.textContent]; }})()"), flush=True)
        check(pg, "data table of a chart", data_table, "#tdati")
        check(pg, "menu: move or place side by side", click("[aria-label='Move or place side by side']"), ".arrange-menu", x=False)
        check(pg, "menu: integrate every peak", bar_btn(CHROM, "iall"), "#ctx", x=False)
        check(pg, "menu: download of a panel", bar_btn(CHROM, "dl"), "#ctx", x=False)
        def ctx_chart(pg):
            pg.evaluate(f"{CHROM}.el.scrollIntoView({{block:'center'}})"); frames(pg, 2)
            b = pg.evaluate(f"(() => {{ const c = {CHROM}.el.querySelector('canvas'), r = c.getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; }})()")
            pg.mouse.click(b[0], b[1], button="right")
        check(pg, "menu: right click on a chart", ctx_chart, "#ctx", x=False)
        print("ERRORS:", [e for e in r.errs if e[0] in ("pageerror", "console.error")][:5])
finally:
    for n, s in steps: print(("OK  " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else "  " + s))
    try: r.close()
    except Exception: pass
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
