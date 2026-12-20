"""Desktop app in a narrow window (500 and 683 px: a half of a 1366 px laptop screen, the minimum of the window): the page has no horizontal scroll, the window buttons
sit at the top right inside the window, nothing of the header lies under them, and the tools bar (Method included) is in reach. The site page plus the desktop's own
title bar CSS and a window-button box stand in for the app (the same rules, prepare.py links the CSS the same way); macOS shows its traffic-light room instead."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CSS = open(os.path.join(ROOT, "crates", "mzlab-desktop", "shim", "desktop-titlebar.css"), encoding="utf-8").read()
EX = os.path.join(ROOT, "mzlab", "web", "esempi")
FILES = [os.path.join(EX, "FullScan-10min.mzML"), os.path.join(EX, "FullScan-30min.mzML")]
SETUP = """(mac) => { const d = document.documentElement; d.classList.add(mac ? 'desk-mac' : 'desk-custom'); if (mac) return;
  const c = document.createElement('div'); c.id = 'win-ctl';
  c.innerHTML = ['min', 'max', 'cls'].map(k => '<button type="button" id="win-' + k + '" aria-label="' + k + '"><svg width="16" height="16"></svg></button>').join('');
  document.querySelector('header').appendChild(c); }"""
CHECK = """() => { const d = document.documentElement, W = d.clientWidth, out = [];
  if (d.scrollWidth > W) out.push('page scrolls sideways: ' + d.scrollWidth + ' > ' + W);
  const wc = document.querySelector('#win-ctl'), wr = wc && wc.getBoundingClientRect();
  if (wc) { if (wr.right > W + 0.5 || wr.left < 0 || wr.width < 100 || wr.top < -0.5) out.push('window buttons off the window: ' + [wr.left, wr.right, wr.top].map(Math.round));
    if (wr.right < W - 2) out.push('window buttons not at the right edge: ' + Math.round(wr.right) + ' of ' + W);
    for (const b of wc.querySelectorAll('button')) { const r = b.getBoundingClientRect(); const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); if (top !== b && !b.contains(top)) out.push('covered: ' + b.id); } }
  for (const e of document.querySelectorAll('header button, header #nav button')) { const r = e.getBoundingClientRect(); if (!r.width || e.closest('#win-ctl')) continue;
    if (r.right > W + 0.5) out.push('header control past the edge: ' + (e.id || e.textContent.trim()));
    if (wr && r.right > wr.left + 1 && r.bottom > wr.top && r.top < wr.bottom) out.push('header control under the window buttons: ' + (e.id || e.textContent.trim())); }
  const m = document.querySelector('#tools #np-method, #tools [data-i18n="bar.method"], #tools .ib[id*=ethod]'); return out; }"""
METHOD = """() => { const b = [...document.querySelectorAll('#tools button')].find(x => /method/i.test(x.id + x.textContent)); if (!b) return 'no Method button';
  const r = b.getBoundingClientRect(); return r.right <= document.documentElement.clientWidth + 0.5 && r.left >= 0 ? '' : 'Method outside the window: ' + Math.round(r.left) + '-' + Math.round(r.right); }"""
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).replace("\n", " ")[:900]))
r = Run(port=8893, wd="/tmp/wd_app_narrow")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.add_style_tag(content=CSS)
        pg.evaluate(SETUP, False)
        pg.set_viewport_size({"width": 1200, "height": 700})
        stage(pg, FILES); open_first(pg)
        for view in ("data", "draw"):
            if view == "draw": pg.click("#nav [data-v=draw]")
            for w in (683, 500):
                for theme in ("light", "dark"):
                    def one(w=w, theme=theme, view=view):
                        pg.set_viewport_size({"width": w, "height": 640}); pg.evaluate("t => document.documentElement.setAttribute('data-theme', t)", theme); wait_for_js(pg, "document.documentElement.clientWidth === %d" % w); frames(pg, 3); pg.evaluate("() => scrollTo(0, 0)"); wait_for_js(pg, "scrollY === 0 && document.querySelector('header').getBoundingClientRect().top >= 0"); frames(pg, 2)   # a smooth scroll back to the top can be unfinished on a loaded runner
                        bad = pg.evaluate(CHECK)
                        if view == "data": bad = bad + [m for m in [pg.evaluate(METHOD)] if m]
                        pg.evaluate("() => scrollTo(0, 58)"); frames(pg, 3)   # a scrolled page must not carry the window buttons away (the header stays sticky): the red of 20 Dec was a late scroll of 58 px
                        if pg.evaluate("() => scrollY") > 0: bad = bad + [x for x in pg.evaluate(CHECK) if x not in bad]
                        assert not bad, bad
                    step(f"{view} {w} px {theme}", one)
        pg.click("#nav [data-v=data]")
        pg.evaluate("() => { const d = document.documentElement; d.classList.remove('desk-custom'); d.classList.add('desk-mac'); document.querySelector('#win-ctl')?.remove(); }")
        for w in (683, 500):
            def mac(w=w):
                pg.set_viewport_size({"width": w, "height": 640}); wait_for_js(pg, "document.documentElement.clientWidth === %d" % w); frames(pg, 3)
                bad = pg.evaluate(CHECK); assert not bad, bad
                assert pg.evaluate("() => document.querySelector('header').getBoundingClientRect().left === 0 && parseFloat(getComputedStyle(document.querySelector('header')).paddingLeft) >= 100"), "no traffic-light room"
            step(f"macOS {w} px", mac)
finally:
    r.close()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
