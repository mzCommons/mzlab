# covers: mzlab/web/groups-dnd.js, mzlab/web/groups-tab.js, mzlab/web/shell.js, mzlab/web/lista-file.js
"""Sample table: a row dragged by its grip is placed where it is dropped. The upper / lower third of a row = before / after it (a line shows the place), the middle third
groups as ever; it works inside a group and across groups (the file takes the group of the row it lands next to); Alt+↑/↓ does the same from the keyboard; the order is
kept in ST.order, in the order of the open files (the side list, the legends, the exports), in the saved session, and one undo step brings it back."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split("\n")[:6])[:400]))
TAB = "[...document.querySelectorAll('#flist tr[data-nm]')].map(r => r.dataset.nm.replace(/\\.mzML$/, ''))"
OPEN = "E.files.filter(f => !f.gone).map(f => fileBase(f.file).replace(/\\.mzML$/, ''))"
LIVE = "document.getElementById('gdnd-live')?.textContent || ''"
def order(pg): return pg.evaluate(TAB)
def trow(pg, n): return pg.locator(f'#flist tr[data-nm^="{n}."]')
def grp(pg, n): return pg.evaluate("(n) => ST.files.find(f => f.name.replace(/\\.mzML$/, '') === n).ugrp || ''", n)
def drag(pg, name, target, frac, hold=None):
    """A real mouse drag of a row by its grip to the height `frac` (0 = top edge, 1 = bottom edge) of another row."""
    b = trow(pg, name).locator(".tg-grip").bounding_box(); x, y = b["x"] + b["width"] / 2, b["y"] + b["height"] / 2
    pg.mouse.move(x, y); pg.mouse.down(); pg.mouse.move(x + 4, y + 4); pg.mouse.move(x + 8, y + 8)
    t = trow(pg, target).bounding_box(); tx, ty = t["x"] + t["width"] / 2, t["y"] + t["height"] * frac
    pg.mouse.move(tx, ty, steps=10); pg.mouse.move(tx + 1, ty, steps=2)
    if hold: hold()
    pg.mouse.up()
r = Run(port=8968, wd="/tmp/wd_riordino_tabella")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 900})
        fs = sorted((ROOT / "tests" / "data" / "groups").glob("*.mzML"))[:5]
        stage(pg, fs)
        wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0", 120000)
        pg.evaluate("loadScript('groups.js').then(() => { const n = ST.files.map(f => f.name); GROUPS.set(n.slice(0, 2), 'Blank'); })")
        wait_for_js(pg, "document.querySelectorAll('#flist tr.tg-head').length === 2", 10000)
        if pg.get_attribute("#samptab", "aria-pressed") != "true": pg.click("#samptab")
        wait_for_js(pg, "!!document.querySelector('#flist').offsetParent", 10000); wait_still(pg, "#flist")
        start = order(pg); a, b, c, d, e = start
        def line():
            seen = []
            drag(pg, e, a, 0.12, hold=lambda: seen.extend([pg.evaluate("document.querySelector('#flist tr.gdnd-before')?.dataset.nm || ''"), pg.evaluate(LIVE)]))
            assert seen[0].startswith(a) and seen[1] == f"Drop to place before {a}", seen
            wait_for_js(pg, "ST.order && ST.order.length === 5", 10000); wait_still(pg, "#flist")
            assert order(pg) == [e, a, b, c, d], order(pg)
            assert grp(pg, e) == "Blank", "a file dropped next to a row of a group takes that group"
            assert pg.evaluate("document.querySelectorAll('#flist .gdnd-before, #flist .gdnd-after').length") == 0
        step("dropped on the upper edge of a row of another group: a line shows the place, the file lands before it and joins its group", line)
        def sidelist():
            assert pg.evaluate(OPEN) == [e, a, b, c, d], pg.evaluate(OPEN)
            pg.evaluate("uiSave(true)"); wait_for_js(pg, "NB.ui && NB.ui.rowOrder && NB.ui.rowOrder.length === 5", 5000)
        step("the open files (side list, legends, exports) follow the new order and the session keeps it", sidelist)
        def after():
            drag(pg, e, d, 0.9)
            wait_for_js(pg, "ST.order.indexOf(ST.files.find(f => f.name.startsWith('" + e + ".')).name) === 4", 10000); wait_still(pg, "#flist")
            assert order(pg) == [a, b, c, d, e], order(pg)
            assert grp(pg, e) == "" and pg.evaluate(OPEN) == [a, b, c, d, e], (grp(pg, e), pg.evaluate(OPEN))
        step("dropped on the lower edge of the last row: the file goes to the end and leaves the group", after)
        def middle():
            drag(pg, e, a, 0.5)
            wait_for_js(pg, f"ST.files.find(f => f.name.startsWith('{e}.')).ugrp === 'Blank'", 10000)
            assert order(pg)[:3] == [a, b, e] or order(pg)[0] == a, order(pg)
        step("the middle of a row still groups", middle)
        def undo():
            pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("Control+z")
            wait_for_js(pg, f"ST.files.find(f => f.name.startsWith('{e}.')).ugrp !== 'Blank'", 10000); wait_still(pg, "#flist")
            pg.keyboard.press("Control+z"); wait_for_js(pg, f"JSON.stringify(ST.order) !== undefined && ({TAB}).join() === '{','.join([e, a, b, c, d])}'", 10000)
            assert order(pg) == [e, a, b, c, d] and pg.evaluate(OPEN) == [e, a, b, c, d], (order(pg), pg.evaluate(OPEN))
        step("undo brings the order and the group back, one step per drop", undo)
        def kbd():
            pg.locator(f'#flist tr[data-nm^="{e}."] input[type=checkbox]').focus(); pg.keyboard.press("Alt+ArrowDown")
            wait_for_js(pg, f"({TAB}).join() === '{','.join([a, e, b, c, d])}'", 10000); wait_still(pg, "#flist")
            assert pg.evaluate(LIVE).startswith(e + " is now number 2"), pg.evaluate(LIVE)
            assert pg.evaluate("document.activeElement.closest('tr')?.dataset.nm || ''").startswith(e), "the focus stays on the moved row"
            pg.keyboard.press("Alt+ArrowUp"); wait_for_js(pg, f"({TAB}).join() === '{','.join([e, a, b, c, d])}'", 10000)
            assert pg.evaluate(OPEN) == [e, a, b, c, d]
        step("Alt+↓ / Alt+↑ on a row moves it one place, the focus stays on it", kbd)
        r.shot(pg, "riordino_tabella") if hasattr(r, "shot") else None
        r.close() if hasattr(r, "close") else None
finally:
    pass
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else " -> " + s))
print("RESULT", "ok" if not bad else "FAILED")
if bad: sys.exit(1)
