"""Warning / info / error / success boxes (class .notice) and the «Acquisition method» window: text readable (>= 4.5:1) in the light and in the dark theme.
Checks the contrast of every box variant from its computed colours, and axe-core (color-contrast) on the method window when axe is available."""
# covers: mzlab/web/metodo-finestra.js, mzlab/web/app-base.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

step = steps = Steps()
AXE = axe_path()
SHOTS = os.environ.get("MZ_SHOTS")
# contrast of the text of a box over its own background, composited on the panel (the tints are opaque color-mix results)
RATIO = """() => {
  const lum = c => { const m = c.match(/[\\d.]+/g).map(Number); if (c.startsWith('color(')) for (let i = 0; i < 3; i++) m[i] *= 255; const f = v => { v /= 255; return v <= .03928 ? v / 12.92 : Math.pow((v + .055) / 1.055, 2.4); }; return .2126 * f(m[0]) + .7152 * f(m[1]) + .0722 * f(m[2]); };
  const host = document.body, out = [];
  for (const k of ["", "warn", "bad", "ok", "info"]) {
    const d = document.createElement("div"); d.className = "notice " + k; d.textContent = "x"; host.appendChild(d);
    const cs = getComputedStyle(d), a = lum(cs.color), b = lum(cs.backgroundColor);
    out.push([k || "base", Math.round(((Math.max(a, b) + .05) / (Math.min(a, b) + .05)) * 100) / 100, cs.backgroundColor]);
    d.remove();
  }
  return out;
}"""
r = Run(port=8868, wd="/tmp/wd_avvisi")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0")]); pg.wait_for_selector("text=Load data")
        pg.click("text=Load data"); ready(pg)
        if AXE: pg.add_script_tag(path=AXE)
        for theme in ("light", "dark"):
            pg.evaluate(f"document.documentElement.setAttribute('data-theme','{theme}')")
            def boxes():
                bad = [x for x in pg.evaluate(RATIO) if x[1] < 4.5]; assert not bad, bad
            step(f"{theme}: every box variant has contrast >= 4.5:1", boxes)
            def method():
                pg.click("#np-method"); pg.wait_for_selector("#bigdlg[open] #bigbody .msec")
                # the window no longer carries a warning box of its own: put one in it, so axe still reads a box over the window's own background
                pg.evaluate("(() => { const d = document.createElement('div'); d.className = 'notice warn'; d.textContent = 'Warning box sample'; document.querySelector('#bigbody').prepend(d); })()")
                if SHOTS: pg.screenshot(path=os.path.join(SHOTS, f"metodo-{theme}.png"))
                if AXE:
                    v = pg.evaluate("axe.run(document, {runOnly: {type: 'rule', values: ['color-contrast']}}).then(r => r.violations.map(v => v.nodes.map(n => n.target.join(' ') + ' :: ' + (n.failureSummary||'').split('\\n').slice(0,2).join(' | '))).flat())")
                    assert not v, v
            step(f"{theme}: the «Acquisition method» window, warning box included, is readable", method)
            pg.keyboard.press("Escape")
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
