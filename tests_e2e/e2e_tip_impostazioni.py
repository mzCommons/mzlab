"""Every control of the Settings panel (and of its bug-report form) has a short tooltip of its own, with no file, with a low-resolution
file and with a high-resolution one: the mouse shows it after the rest delay, a long touch press shows it too, and Tab reaches every control with a visible focus ring."""
# covers: mzlab/web/settings.js, mzlab/web/impostazioni-comp.js, mzlab/web/bug-report.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
# the visible controls of a panel and the tooltip the program would show for each (the nearest title / data-tip inside the panel, as eventi.js looks it up)
CTRLS = """root => { const R = document.querySelector(root), own = e => e.matches('input[type=radio],input[type=checkbox]') && e.closest('label') ? e.closest('label') : e;
  return [...R.querySelectorAll('button, input, select, textarea, summary, a[href]')].filter(e => { const t = own(e); return t.getClientRects().length > 0 && getComputedStyle(t).visibility !== 'hidden'; })
    .map(e => { let t = e.closest('[title],[data-tip],[data-tiph]'); if (t && !R.contains(t)) t = null;
      return { id: e.id || e.name || e.tagName, text: own(e).textContent.trim(), tip: t ? (t.getAttribute('title') || t.dataset.tip || t.dataset.tiph || '').trim() : '' }; }); }"""
def check_tips(pg, root, where):
    rows = pg.evaluate(CTRLS, root); bad = []
    system = pg.evaluate("I18N.t('settings.hc.system')")
    for c in rows:
        if c["id"] == "uip-hc" and c["tip"].endswith(" " + system):
            assert len(system) <= 60
            c["tip"] = c["tip"].removesuffix(" " + system)
        if not c["tip"]: bad.append(f"{c['id']}: no tooltip")
        elif len(c["tip"]) > 60: bad.append(f"{c['id']}: {len(c['tip'])} characters")
        elif c["tip"] == c["text"]: bad.append(f"{c['id']}: the tooltip repeats the label")
    expected = 6 if root == "#uip-bug" else 8
    assert len(rows) >= expected and not bad, f"{where}: {len(rows)} controls; {bad}"
def open_set(pg):
    if not pg.is_visible("#uipset"): pg.click("#np-set")
    pg.wait_for_selector("#uipset")
def bug_form(pg):
    pg.keyboard.press("Escape")
    pg.click("button.hq[data-help=header]")
    pg.click(".hp-contact > summary")
    pg.click("#uip-bugbtn"); pg.wait_for_selector("#bug-copy[title]")
D = synth("tipimp")
r, r2 = Run(port=free_port(), wd="/tmp/wd_tipimp"), Run(port=free_port(), wd="/tmp/wd_tipimp2")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        def hr():
            open_set(pg); assert pg.locator("#uip-ppm").count() == 1 and pg.locator("#uip-xiclens").count() == 0, "high-resolution rows are there, the XIC lens switch is not"
            check_tips(pg, "#uipset", "HR file"); bug_form(pg); check_tips(pg, "#uip-bug", "HR file, bug form"); pg.keyboard.press("Escape")
        step("HR file: every control of the settings and of the bug form has its own short tooltip", hr)
        def mouse():
            open_set(pg); pg.hover("#uip-reset")
            wait_for_js(pg, "(() => { const q = document.getElementById('qtip'); return !q.hidden && q.textContent === I18N.t('settings.reset.title'); })()", 8000)
            pg.mouse.move(5, 5)
        step("mouse: the tooltip of a control shows after the rest delay", mouse)
        def keyboard():
            open_set(pg); pg.focus("#uip-x"); seen, bare = set(), []
            for _ in range(40):
                pg.keyboard.press("Tab")
                o = pg.evaluate("""(() => { const e = document.activeElement; if (!e || !e.closest('#uipset')) return null; const l = e.closest('label'), st = x => x && getComputedStyle(x).outlineStyle;
                  return { id: e.id || e.name || e.tagName, ring: [st(e), st(l)].some(v => v && v !== 'none') }; })()""")
                if not o: break
                seen.add(o["id"])
                if not o["ring"]: bare.append(o["id"])
            assert {"uip-th", "uip-font", "uip-hc", "uip-ppm", "uip-reset"} <= seen and not bare, f"reached {sorted(seen)}; no ring: {bare}"
            pg.keyboard.press("Escape")
        step("keyboard: Tab reaches the controls, each with a visible focus ring", keyboard)
        def touch():
            open_set(pg); b = pg.locator("#uip-hc").locator("xpath=ancestor::label").bounding_box(); cdp = pg.context.new_cdp_session(pg)
            pt = [{"x": b["x"] + 30, "y": b["y"] + b["height"] / 2}]
            cdp.send("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": pt})
            wait_for_js(pg, "(() => { const q = document.getElementById('qtip'); return !q.hidden && q.textContent === I18N.t('settings.hc.tip') + ' ' + I18N.t('settings.hc.system'); })()", 8000)
            cdp.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
            assert pg.evaluate("document.getElementById('uip-hc').checked") is False, "the lift after a long press is not a click"
        step("touch: a long press shows the tooltip and does not toggle the switch", touch)
        pg = r2.page(p)
        def lr_file():
            stage(pg, [D / "B_FullMass-t0.mzML"]); pg.click("text=Load data"); ready(pg)
            open_set(pg); assert not pg.is_visible("#uip-tour"); check_tips(pg, "#uipset", "LR file, EN"); bug_form(pg); check_tips(pg, "#uip-bug", "LR file, EN, bug form")
        step("LR file: every control has its own short tooltip", lr_file)
        def admin():
            pg.evaluate("localStorage.setItem(NOMI.KEY('admin'), '1')"); pg.reload(); ready(pg); open_set(pg)
            pg.evaluate("document.querySelectorAll('#uipset details.imp-g').forEach(g => { g.open = true; })"); pg.wait_for_selector("#llm-on", state="attached")
            assert pg.locator("#uip-g-llm summary").count() == 1 and pg.locator("#uip-g-diag summary").count() == 1; check_tips(pg, "#uipset", "administrator mode, EN")
        step("administrator mode: the assistant and diagnostics groups have a tooltip too", admin)
finally:
    r.close(); r2.close()
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n, "" if s == "ok" else s)
sys.exit(1 if any(s != "ok" for _, s in steps) or len(steps) < 6 else 0)
