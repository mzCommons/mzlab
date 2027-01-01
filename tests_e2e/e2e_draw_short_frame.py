"""Drawing in a short frame (low window, phone held sideways): every tool of the left column stays visible and can be pressed. mzLab's tools used to
squeeze Ketcher's column to nothing, which covered the bond and chain tools (DRAW-SHORT-TOOLS)."""
# covers: mzlab/web/disegno-barra.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
# the buttons of the left column that a pointer cannot reach (cut by the frame or under another button), and whether the two columns are side by side
LEFT = """() => { const d = document.querySelector('#kframe').contentDocument, w = d.defaultView, root = d.querySelector('[class*="LeftToolbar-module_root"]');
  const all = [...root.querySelectorAll('button')].filter(b => !b.closest('[role=menu]') && b.getClientRects().length);
  const lost = all.filter(b => { const r = b.getBoundingClientRect(), h = d.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return r.bottom > w.innerHeight + 1 || !b.contains(h); });
  return { n: all.length, side: root.hasAttribute('data-tp-cols'), lost: lost.map(b => b.dataset.testid || b.dataset.tp || b.title) }; }"""
MENU = """() => { const d = document.querySelector('#kframe').contentDocument, m = [...d.querySelectorAll('#tp-bar [role=menu]')].find(e => !e.hidden);
  return [...m.querySelectorAll('button')].map(b => { const r = b.getBoundingClientRect(); return b.contains(d.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); }); }"""


def open_draw(pg):
    pg.click("#nav [data-v=draw]")
    wait_for_js(pg, "!!window.TPDraw && TPDraw.ready() && !!document.querySelector('#kframe').contentDocument.querySelector('#tp-bar')", 60000)
    frames(pg, 5)


def reachable(pg, side):
    wait_for_js(pg, f"({LEFT})().side === {str(side).lower()} && ({LEFT})().lost.length === 0", 15000)
    got = pg.evaluate(LEFT)
    assert got["n"] >= 12, got


r = Run(port=8994, wd="/tmp/wd_draw_short")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_viewport_size({"width": 1280, "height": 900})
        open_draw(pg)
        step("a normal window: one column", lambda: reachable(pg, False))
        pg.set_viewport_size({"width": 1280, "height": 470})
        step("a low window: two columns, every tool can be pressed", lambda: reachable(pg, True))
        pg.set_viewport_size({"width": 1280, "height": 900})
        step("tall again: one column", lambda: reachable(pg, False))

        phone = r.b.new_context(viewport={"width": 844, "height": 390}, has_touch=True, is_mobile=True, reduced_motion="reduce").new_page()
        one_load(phone)
        phone.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1')}catch(_){}")
        phone.goto(f"http://127.0.0.1:{r.port}/")
        open_draw(phone)
        step("phone held sideways: every tool can be pressed", lambda: reachable(phone, True))

        def menu():
            phone.frame_locator("#kframe").locator("#tp-bar [data-tp=rings]").tap()
            wait_for_js(phone, "[...document.querySelector('#kframe').contentDocument.querySelectorAll('#tp-bar [role=menu]')].some(m => !m.hidden)", 10000)
            got = phone.evaluate(MENU)
            assert len(got) == 9 and all(got), got
        step("phone: the menu of the rings is not under the second column", menu)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
