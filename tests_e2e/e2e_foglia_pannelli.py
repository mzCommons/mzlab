"""Empty states of the side panels (lists, losses, adducts): the file-list leaf and one short line, no layout shift while it falls, still under reduced motion, light/dark, phone width, axe clean."""
# covers: mzlab/web/leaf-wind.js, mzlab/web/liste-panel.js
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

bad = []
def check(name, ok, info=""):
    print(("OK  " if ok else "FAIL"), name, "" if ok else info)
    if not ok: bad.append(name)

# the three panels in their empty state: the lists one is reached with a search that finds nothing, the other two get the same markup
# the quiet way their code uses (the catalogues are never empty on their own)
HOLD = {"lists": "#sb-panel-lists #lst-tbody", "losses": "#sb-panel-losses #nl-list", "adducts": "#sb-panel-adducts"}
KEY = {"lists": "empty.lists", "losses": "empty.losses", "adducts": "empty.adducts"}

def show(pg, which):
    if which == "lists":
        click_lists(pg); frames(pg, 6)
        pg.fill("#lst-q", "zzzzqqqq"); frames(pg, 20)
    else:
        pg.click('#stbar [data-cmd="addloss"]'); frames(pg, 6)
        pg.click("#al-t-" + ("losses" if which == "losses" else "adducts")); frames(pg, 4)
        pg.evaluate("([q, k]) => { document.querySelector(q).innerHTML = window.EMPTYLEAF(k); }", [HOLD[which], KEY[which]]); frames(pg, 3)

if __name__ == "__main__":
    r = Run(port=9124, wd="/tmp/wd_foglia_pannelli")
    try:
        with sync_playwright() as p:
            pg = r.page(p)
            pg.goto(f"http://127.0.0.1:{r.port}/"); wait_for_js(pg, "window.qqReady && document.querySelector('#fl-hint')"); frames(pg, 5)
            for which in ("lists", "losses", "adducts"):
                show(pg, which)
                S = HOLD[which] + " .empty-leaf"
                wait_for_js(pg, f"!!document.querySelector({(S + ' svg.leaf')!r})")      # the lists filter a moment after the typing: a count of frames is not enough on a busy runner
                v = pg.evaluate("""s => { const e = document.querySelector(s); if (!e) return null; const l = e.querySelector('svg.leaf'), t = e.querySelector('span');
                  return {svg: !!l, hid: l && l.getAttribute('aria-hidden'), line: t ? t.textContent.trim() : '', lines: e.querySelectorAll('span').length, vis: e.offsetParent !== null}; }""", S)
                check(f"{which}: leaf and one line", bool(v) and v["svg"] and v["hid"] == "true" and 0 < len(v["line"]) <= 40 and v["lines"] == 1 and v["vis"], v)
                a = pg.evaluate("s => { const l = document.querySelector(s + ' svg.leaf'), c = getComputedStyle(l); return [c.animationName, l.getAnimations().length]; }", S)
                check(f"{which}: still under reduced motion", a[0] == "none" and a[1] == 0, a)
                for th in ("light", "dark"):
                    pg.evaluate(f"document.documentElement.setAttribute('data-theme', '{th}')"); frames(pg, 2)
                    c = pg.evaluate("s => { const f = getComputedStyle(document.querySelector(s + ' .lf')); return [f.fill, +f.fillOpacity]; }", S)
                    check(f"{which}: tinted in {th}", c[0] != "none" and 0 < c[1] <= .15, c)
                pg.evaluate("document.documentElement.removeAttribute('data-theme')")
                ax = axe_path()
                if ax:
                    pg.add_script_tag(path=ax)
                    n = pg.evaluate("s => axe.run(document.querySelector(s)).then(r => r.violations.map(v => v.id))", S)
                    check(f"{which}: axe", not n, n)
                click_lists(pg) if which == "lists" else pg.click('#stbar [data-cmd="addloss"]'); frames(pg, 6)
            # motion allowed: the home leaf falls lazily after qqReady, settles to 0% CPU, reacts to cursor wind gusts, and stays inside the 280px panel
            # r.b, not pg.context.browser: in WebKit only the contexts made by lib.py have the browser storage the page needs to start
            ctx = r.b.new_context(viewport={"width": 1100, "height": 800}, reduced_motion="no-preference")
            pm = ctx.new_page()
            pm.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');}catch(_){}")
            pm.goto(f"http://127.0.0.1:{r.port}/?telefono=0")
            wait_for_js(pm, "window.qqReady && window.LEAFWIND && document.getElementById('fl-hint').dataset.leafLive === '1'")
            pm.evaluate("document.getElementById('fl-hint').hidden = false; document.getElementById('dfiles').style.width = '280px'; window.LEAFWIND.replay('ginkgo')")
            samples = []
            for _ in range(8):
                samples.append(pm.evaluate("() => { const h = document.getElementById('fl-hint'), l = h.querySelector('svg.leaf'), r = h.getBoundingClientRect(), b = l.getBoundingClientRect(), p = document.getElementById('dfiles').getBoundingClientRect(), s = window.LEAFWIND.state(); return [r.height, r.top, s.active, Math.round(b.top), Math.round(b.left), b.left >= p.left - 1 && b.right <= p.right + 1]; }"))
                frames(pm, 18)
            check("motion: the box never moves", len({(s[0], s[1]) for s in samples}) == 1, samples)
            check("motion: the leaf falls (active and position changes)", samples[0][2] is True and len({(s[3], s[4]) for s in samples}) > 2, samples)
            check("narrow panel (280 px): the swing stays inside", all(s[5] for s in samples), samples)
            wait_for_js(pm, "window.LEAFWIND && !window.LEAFWIND.state().active", 8000)
            check("idle: stops at rest (0% CPU)", pm.evaluate("!window.LEAFWIND.state().active && getComputedStyle(document.querySelector('#fl-hint svg.leaf')).opacity === '1'"))
            box = pm.locator("#fl-hint svg.leaf").bounding_box()
            assert box is not None
            cx, cy = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
            pm.mouse.move(cx - 50, cy)
            frames(pm, 1)
            for step in range(1, 6):
                pm.mouse.move(cx - 50 + step * 22, cy - step * 3)
                frames(pm, 1)
            gust_state = pm.evaluate("() => { const l = document.querySelector('#fl-hint svg.leaf'), b = l.getBoundingClientRect(), p = document.getElementById('dfiles').getBoundingClientRect(); return [window.LEAFWIND.state().active, b.left >= p.left - 1 && b.right <= p.right + 1]; }")
            check("pointer gust: reactivates and stays inside 280px panel", gust_state == [True, True], gust_state)
            wait_for_js(pm, "window.LEAFWIND && !window.LEAFWIND.state().active", 8000)
            check("pointer gust: settles back to 0% CPU", pm.evaluate("!window.LEAFWIND.state().active"))
            ctx.close()
            check("page errors", not [e for e in r.errs if e[0] == "pageerror"], r.errs[:3])
    finally:
        r.close()
    sys.exit(1 if bad else 0)
