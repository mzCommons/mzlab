"""The keyboard focus never falls on the page body when the control in use goes grey, is drawn again or closes its panel; no wrong mass on a narrow periodic table.
- Undo and Redo of the panel bar: when the last step is used up the focus goes to the other button;
- Esc on a button of the top bar keeps the focus there when there is no earlier place to go back to;
- Flow, view List: Move, Disconnect and Remove keep the focus in the list; Terminal: Run here keeps it, Close gives it back to the Terminal button;
- periodic table at 820, 720 and 640 px (tablet in portrait, 200 % zoom): the mass is whole or not shown, never cut;
- the «ok» green is readable (4.5:1) on every tint of the light theme."""
# covers: mzlab/web/history.js, mzlab/web/barra.js, mzlab/web/tavola-periodica.js, flow/lazy/flow-page.js, flow/lazy/flow-run-ui.js, flow/lazy/flow-terminal.js
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).replace("\n", " ")[:500]))
ACTIVE = "(() => { const a = document.activeElement; return a === document.body ? 'BODY' : a.id || a.getAttribute('aria-label') || a.textContent.trim(); })()"
IN_LIST = "!!document.activeElement.closest('.fl-chain, .fl-inputs')"
# the visible part of every mass against its text: [cell, shown text, width of the text, room]
CUT = """() => { const probe = document.createElement('span'); probe.style.cssText = 'position:absolute;white-space:nowrap;visibility:hidden'; document.querySelector('#refbody').append(probe); const bad = [];
  for (const c of document.querySelectorAll('#refbody .pt-c')) { const s = c.querySelector('small'); if (!s.textContent || getComputedStyle(s).display === 'none') continue;
    const short = parseFloat(getComputedStyle(s).fontSize) === 0, from = short ? getComputedStyle(s, '::after') : getComputedStyle(s);
    for (const k of ['fontSize', 'fontFamily', 'fontWeight', 'fontVariantNumeric']) probe.style[k] = from[k]; probe.textContent = short ? s.dataset.m : s.textContent;
    const w = probe.getBoundingClientRect().width; if (w > c.clientWidth + 0.5) bad.push([c.dataset.s, probe.textContent, w, c.clientWidth]); }
  probe.remove(); return bad; }"""
r = Run(port=8893, wd="/tmp/wd_focus_kept")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        def esc_bar():
            pg.focus("#stbar [data-cmd=file]"); pg.keyboard.press("Escape")
            assert pg.evaluate(ACTIVE) != "BODY", "Esc on the top bar dropped the focus"
        step("Esc on the top bar keeps the focus when there is nowhere to go back to", esc_bar)

        def table():
            seen = {}
            for w, h in ((1440, 900), (1024, 768), (820, 1180), (720, 450), (640, 360)):
                pg.set_viewport_size({"width": w, "height": h})
                pg.evaluate("document.querySelector('#np-pt').click()"); wait_for_js(pg, "document.querySelector('#refdlg')?.open && document.querySelectorAll('#refbody .pt-c').length >= 118 && !document.getAnimations().length")
                bad = pg.evaluate(CUT); assert not bad, (w, len(bad), bad[:4])
                seen[w] = pg.evaluate("(() => { const s = document.querySelector('#refbody .pt-c[data-s=C] small'), q = getComputedStyle(s); return q.display === 'none' ? '' : parseFloat(q.fontSize) ? s.textContent : s.dataset.m; })()")
                pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#refdlg').open")
            assert seen[1440] == seen[1024] == "12.0000" and seen[820] == "12.0", seen
        step("periodic table: no mass is cut on a narrow page", table)
        pg.evaluate("document.querySelector('#refdlg').close()"); pg.set_viewport_size({"width": 1500, "height": 2200})

        def green():
            low = pg.evaluate("""() => { const R = document.documentElement, was = [R.dataset.theme, R.dataset.tone], out = [], d = document.createElement('i'); document.body.append(d);
              const lum = v => { d.style.color = v; const c = getComputedStyle(d).color.match(/[\\d.]+/g).slice(0, 3).map(x => x / 255).map(x => x <= .03928 ? x / 12.92 : ((x + .055) / 1.055) ** 2.4); return .2126 * c[0] + .7152 * c[1] + .0722 * c[2]; };
              R.dataset.theme = 'light';
              for (const t of ['', 'paper', 'sage', 'lavender', 'slate', 'graphite', 'sky']) { if (t) R.dataset.tone = t; else delete R.dataset.tone;
                for (const b of ['--panel', '--bg', '--sel', '--soft', '--tint']) { const k = (lum(`var(${b})`) + .05) / (lum('var(--ok)') + .05); if (k < 4.5) out.push([t, b, k]); } }
              d.remove(); if (was[0]) R.dataset.theme = was[0]; else delete R.dataset.theme; if (was[1]) R.dataset.tone = was[1]; else delete R.dataset.tone; return out; }""")
            assert not low, low
        step("the green of «ok» has 4.5:1 on every light tint", green)

        def flow():
            pg.click('#nav button[data-v="flow"]'); pg.wait_for_selector("#flx-add"); choose()
            pg.click('[data-mode=advanced]'); pg.click('[data-tab=list]'); pg.wait_for_selector(".fl-chain .fl-card")
            for name in ("Move .* down", "Move .* up", "Disconnect ", "Remove input ", "Remove "):
                btn = pg.get_by_role("button", name=re.compile("^" + name)).locator("visible=true").first
                label = btn.get_attribute("aria-label") or btn.inner_text(); btn.focus(); pg.keyboard.press("Enter"); frames(pg)
                now = pg.evaluate(ACTIVE); assert pg.evaluate(IN_LIST), (label, "->", now)
                if name.startswith("Move"): assert now == label or "Move" in now, (label, "->", now)
        def choose():
            if not pg.locator(".flx-tpl.show").count(): pg.click('button:is([title="Start from template"],[data-tip="Start from template"])')
            pg.click('.flx-tc[data-tpl="table"]'); wait_for_js(pg, "document.querySelectorAll('.fln').length === 2")
        step("Flow list: Move, Disconnect and Remove keep the focus in the list", flow)

        def terminal():
            pg.focus("#flx-cli-show"); pg.keyboard.press("Enter"); pg.wait_for_selector(".fl-term .fl-line")
            go = pg.locator('.fl-term button:has-text("Run here")'); go.focus(); pg.keyboard.press("Enter")
            wait_for_js(pg, "!!document.querySelector('.fl-term pre, .fl-term [role=log], .fl-term .fl-out')?.textContent && [...document.querySelectorAll('.fl-term button')].every(b => !b.disabled)")
            assert "Run" in pg.evaluate(ACTIVE), pg.evaluate(ACTIVE)
            pg.locator('.fl-term button:has-text("Close")').focus(); pg.keyboard.press("Enter"); wait_for_js(pg, "!document.querySelector('.fl-term')")
            assert pg.evaluate(ACTIVE) == "flx-cli-show", pg.evaluate(ACTIVE)
        step("Flow terminal: Run here keeps the focus, Close gives it back", terminal)

        def undo():
            pg.click('#nav button[data-v="data"]')
            pg.set_input_files("#pick", [mz("B_FullMass-t0")]); pg.click("text=Load data"); ready(pg)
            pg.evaluate("E.panels.find(p => p.type === 'chrom').cv.focus()"); pg.keyboard.press("+"); wait_for_js(pg, "!document.querySelector('#np-undo').disabled")
            for a, b in (("np-undo", "np-redo"), ("np-redo", "np-undo")):
                pg.focus("#" + a)
                for _ in range(20):
                    if pg.evaluate(f"document.querySelector('#{a}').disabled"): break
                    pg.keyboard.press("Enter"); frames(pg, 3)
                assert pg.evaluate(ACTIVE) == b, (a, "->", pg.evaluate(ACTIVE))
        step("Undo and Redo hand the focus to each other when they go grey", undo)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any("FAIL" in s for _, s in steps) else 0)
