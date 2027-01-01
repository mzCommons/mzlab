# e2e_legende_dentro: the open legend of an overlay (3, 9, 20 files) stays inside the plot area of its panel: never over the header, the axis labels or the readout
# covers: mzlab/web/legende.js, mzlab/web/grafici.js
import os, shutil, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
BOX = """() => { const q = stackOrder().find(x => x.type === 'chrom'); if (!q) return null; const c = q.cv.getBoundingClientRect(), g = 1;
  const plot = { l: c.left + M.l - g, r: c.right - M.r + g, t: c.top + M.t - g, b: c.bottom - M.b + g };
  const hd = q.el.querySelector('.hd').getBoundingClientRect();
  const out = [], n = q.leg.querySelectorAll('.tg').length;
  for (const el of [q.leg, q.leg.querySelector('.lgl')]) { if (!el || !el.offsetWidth) continue; const b = el.getBoundingClientRect();
    if (b.left < plot.l || b.right > plot.r || b.top < plot.t || b.bottom > plot.b) out.push(['outside', [b.left, b.top, b.right, b.bottom].map(Math.round), [plot.l, plot.t, plot.r, plot.b].map(Math.round)]);
    if (b.top < hd.bottom) out.push(['header', Math.round(b.top), Math.round(hd.bottom)]); }
  return { n, out }; }"""
d = tempfile.mkdtemp(); r = Run(port=8878, wd="/tmp/wd_legende_dentro")
try:
    with sync_playwright() as p:
        for N in (3, 9, 20):
            names = []
            for i in range(N):
                f = f"{d}/sample_with_a_long_descriptive_name_t{i}.mzML"; shutil.copy(mz("B_FullMass-t0"), f); names.append(f)
            for tag, vp, touch, ph in (("1024x600", (1024, 600), False, 0), ("short panel", (1024, 600), False, 170), ("390 touch", (390, 800), True, 0)):
                def run():
                    pg = r.page(p, touch=touch); pg.set_viewport_size({"width": vp[0], "height": vp[1]})
                    pg.set_input_files("#pick", names); pg.wait_for_selector("text=Load data"); pg.click("text=Load data"); ready(pg)
                    pg.evaluate("() => { const g = document.querySelector('input.gall'); if (g && !g.checked) g.click(); }"); wait_for_js(pg, "E.files.length >= %d && E.files.every(f => f.vis)" % N); frames(pg)
                    if ph: pg.evaluate("(h) => { const q = stackOrder().find(x => x.type === 'chrom'); q.el.style.height = h + 'px'; q.el.style.flex = 'none'; draw(q); }", ph); frames(pg)
                    pg.evaluate("() => { const c = document.querySelector('.pnl.chrom .lgc'); if (c) c.click(); }"); frames(pg)
                    res = pg.evaluate(BOX)
                    if N == 20 and touch:
                        chip = pg.locator(".pnl.chrom .lgc").first
                        chip.focus()
                        pg.keyboard.press("Tab")
                        assert pg.evaluate("!!document.activeElement.closest('.lgl')"), "scrolling list did not receive focus"
                        pg.keyboard.press("Escape")
                        frames(pg)
                        assert chip.get_attribute("aria-expanded") == "false"
                        assert chip.evaluate("el => el === document.activeElement"), "Escape lost focus"
                        pg.keyboard.press("Enter")
                        pg.keyboard.press("Shift+Tab")
                        outside = pg.evaluate_handle("document.activeElement")
                        pg.keyboard.press("Escape")
                        frames(pg)
                        assert chip.get_attribute("aria-expanded") == "false"
                        assert outside.evaluate("el => el === document.activeElement"), "Escape moved outside focus"
                    r.b.close()
                    assert res, "no chromatogram"
                    assert res["n"] == 0 or res["n"] >= min(N, 3), res
                    assert not res["out"], res["out"]
                step(f"{N} files, {tag}: legend inside the plot area", run)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
