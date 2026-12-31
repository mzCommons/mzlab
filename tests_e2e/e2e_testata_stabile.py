"""The header is final from the first paint: the tabs (Tabui, Flow), the panel button and the side list hint are written in index.html, so neither the header
height, the width of #nav nor the top of #drop change while the page starts (at 400 px the header used to wrap in steps and push #drop down)."""
# covers: mzlab/web/app-header.css, mzlab/web/toolbar-groups.js
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib
lib.AUTO_TIMES = False
from lib import *

# rAF log from the first frame: [header height, #nav width, #drop top, #dropwrap top] whenever it changes
LOG = """window.__h = []; (function f() { try { const h = document.querySelector('header'), n = document.querySelector('#nav'), d = document.querySelector('#drop');
  if (h && n && d && !document.documentElement.classList.contains('i18n-wait')) { const v = [Math.round(h.getBoundingClientRect().height), Math.round(n.getBoundingClientRect().width), Math.round(d.getBoundingClientRect().top), Math.round(d.closest("#dropwrap").getBoundingClientRect().top)];
    const l = __h[__h.length - 1]; if (!l || l.join() !== v.join()) __h.push(v); } } catch (e) {} requestAnimationFrame(f); })()"""
SKIP_TOUR = "try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}))}catch(e){}"

if __name__ == "__main__":
    r = Run(port=8830 + 171, wd="/tmp/wd_testata_stabile"); bad = []
    try:
        with sync_playwright() as p:
            for w, h, loc in ((400, 800, "en-US"), (400, 800, "it-IT"), (800, 700, "en-US"), (1400, 900, "it-IT")):
                b = p.chromium.launch(); ctx = b.new_context(viewport={"width": w, "height": h}, locale=loc, flow_hidden=True)      # the default header includes Flow before its package loads
                pg = ctx.new_page(); pg.add_init_script(SKIP_TOUR); pg.add_init_script(LOG)
                pg.goto(f"http://127.0.0.1:{r.port}/"); wait_for_js(pg, "window.qqReady || document.querySelector('#fl-hint')"); frames(pg, 30)
                seen = pg.evaluate("window.__h")
                # The wrapper, including its padding, is the clickable surface. The nested button is a compact
                # row centred in it once the table is shown, with the folder action beside it.
                dw, tw, inset = pg.evaluate("""() => {
                  const table = document.querySelector('#wtable'), was = table.hidden, stub = document.createElement('i');
                  table.querySelector('#flist').appendChild(stub); table.hidden = false;
                  const wrap = document.querySelector('#dropwrap'), box = wrap.getBoundingClientRect();
                  const inner = document.querySelector('#drop').getBoundingClientRect(), style = getComputedStyle(wrap);
                  // With the table shown the drop area is a compact centred row (app-landing.css): the row (button + folder action) has equal side gaps
                  const link = document.querySelector('#droplink'), lr = link && !link.hidden ? link.getBoundingClientRect() : inner;
                  const gl = Math.min(inner.left, lr.left) - box.left - parseFloat(style.paddingLeft), gr = box.right - Math.max(inner.right, lr.right) - parseFloat(style.paddingRight);
                  const v = [box.width, table.getBoundingClientRect().width, Math.abs(gl - gr)];
                  stub.remove(); table.hidden = was; return v;
                }""")
                print(f"{w}x{h} {loc}: {seen} drop {dw} table {tw}")
                if abs(dw - tw) > 1: bad.append((w, loc, "drop width", dw, tw))
                if inset > 1: bad.append((w, loc, "drop alignment", inset))
                if len(seen) != 1: bad.append((w, loc, seen))
                ctx.close(); b.close()
    finally:
        r.close()
    print("OK   header, #nav and #drop do not move at start" if not bad else f"FAIL header moves at start: {bad}")
    sys.exit(1 if bad else 0)
