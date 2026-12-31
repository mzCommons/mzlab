"""The first Ctrl/Cmd+K: paletta.js loads on first use, the keys typed meanwhile are replayed into the box (nothing lost)."""
# covers: mzlab/web/carica.js, mzlab/web/paletta.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
def fresh(p):
    r = Run(port=8873, wd="/tmp/wd_paletta_primo"); r.b = p.chromium.launch()
    ctx = r.b.new_context(viewport={"width": 1440, "height": 900}, locale="it-IT", reduced_motion="reduce"); pg = ctx.new_page()
    pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}))}catch(_){}")
    pg.goto(f"http://127.0.0.1:{r.port}/"); pg.wait_for_selector("#pick", state="attached"); wait_for_js(pg, "typeof CMD !== 'undefined'")
    return r, ctx, pg
with sync_playwright() as p:
    def modal_keys():
        r, ctx, pg = fresh(p)
        try:
            pg.set_viewport_size({"width": 1280, "height": 800})
            pg.focus("#np-set")
            sidebar = pg.locator("#sb-toggle")
            for loaded in (False, True):
                before = sidebar.get_attribute("aria-pressed")
                pg.keyboard.press("Shift+?")
                pg.wait_for_selector("#scorc[open]")
                pg.keyboard.press("Control+k")
                assert pg.evaluate("Array.from(document.scripts).some(s => s.src.endsWith('/paletta.js'))") == loaded
                assert not pg.evaluate("window.PALETTE?.isOpen")
                pg.keyboard.press("Control+b")
                assert sidebar.get_attribute("aria-pressed") == before
                pg.keyboard.press("Escape")
                pg.wait_for_selector("#scorc", state="hidden")
                pg.keyboard.press("Control+b")
                assert sidebar.get_attribute("aria-pressed") != before
                pg.keyboard.press("Control+k")
                pg.wait_for_selector("#pal-in:focus")
                pg.keyboard.press("Escape")
                pg.wait_for_selector("#paletta", state="hidden")
        finally: ctx.close(); r.close()
    step("Shortcuts keeps Ctrl+K and Ctrl+B out of the workspace before and after Search loads", modal_keys)
    def typed_at_once():
        r, ctx, pg = fresh(p)
        try:
            assert pg.evaluate("typeof PALETTE") == "undefined", "the palette must not be in the start-up list"
            pg.keyboard.press("Control+k"); pg.keyboard.type("calcul")      # no wait: the script is still arriving
            wait_for_js(pg, "!!document.getElementById('pal-in') && document.getElementById('pal-in').value === 'calcul'")
            wait_for_js(pg, "document.querySelectorAll('#pal-l [role=option]').length > 0")
        finally: ctx.close(); r.close()
    step("Ctrl+K then typing at once: every key reaches the box and the results appear", typed_at_once)
    def enter_before_rows():
        r, ctx, pg = fresh(p)
        try:
            pg.keyboard.press("Control+k"); pg.wait_for_selector("#pal-in"); pg.keyboard.type("calcul"); wait_for_js(pg, "document.querySelectorAll('#pal-l [role=option]').length > 0")
            pg.keyboard.press("Escape"); pg.evaluate("(() => { const f = window.fetch; window.fetch = async (u, o) => { if (String(u).includes('cmd_fuzzy')) await new Promise(k => setTimeout(k, 400)); return f(u, o); }; })()")
            pg.keyboard.press("Control+k"); pg.wait_for_selector("#paletta:not([hidden])"); wait_for_js(pg, "document.querySelectorAll('#pal-l [role=option]').length === 0")
            pg.keyboard.type("calcul"); pg.keyboard.press("Enter"); pg.wait_for_selector("#paletta", state="hidden", timeout=5000)
        finally: ctx.close(); r.close()
    step("Enter before the first rows arrive runs the first one", enter_before_rows)
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n, "" if s == "ok" else s)
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
