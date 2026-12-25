"""Panel numbers and link chips: one «#n» style everywhere, a chip click reveals and flashes its target panel for about 0.5 s without moving any panel."""
# covers: mzlab/web/pannelli.js, mzlab/web/app.css, mzlab/web/arrange.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import ds
import numpy as np
D = HERE / "shots" / "panel_pulse_tmp"; D.mkdir(parents=True, exist_ok=True)
for t in (0, 60): ds.full_scan(D / f"B_FullMass-t{t}.mzML", t, np.random.default_rng(2026 + t))
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:240]))
r = Run(port=8897, wd="/tmp/wd97")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1200, "height": 560})
        pg.set_input_files("#pick", [str(D / "B_FullMass-t0.mzML"), str(D / "B_FullMass-t60.mzML")])
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("(()=>{const c=E.panels.find(p=>p.type==='chrom');newSpec(c,5,5.2,E.cur)})()"); ready(pg)
        pg.wait_for_selector(".pnl.chrom .ppair.go")
        def style():
            assert pg.locator(".arrange-grip").first.inner_text().strip() == "", "no dots in the header"
            assert pg.locator("#sb-grip").count() == 0, "no six dots in the Files header"
            assert pg.evaluate("(()=>{const q=stackOrder().find(p=>p._grip&&!p._grip.hidden);return q ? getComputedStyle(q.el.querySelector('.hd')).cursor : 'grab'})()") == "grab", "the header shows the grab cursor"
            nums = pg.evaluate("[...document.querySelectorAll('.pnl .pnum')].map(e => e.textContent)"); assert all(n.isdigit() for n in nums), nums   # plain numbers, no «#»
            chip = pg.locator(".pnl.chrom .ppair.go").first; n = chip.locator(".pn").inner_text()
            tgt = pg.evaluate("(()=>{const q=E.panels.find(p=>p.type==='spec');return q.el.querySelector('.pnum').textContent})()")
            assert n == tgt, (n, tgt)
            assert pg.evaluate("(()=>{const a=getComputedStyle(document.querySelector('.pnl .pnum')),b=getComputedStyle(document.querySelector('.ppair .pn'));return parseFloat(b.fontSize)<parseFloat(a.fontSize)&&+b.fontWeight<+a.fontWeight})()")   # the linked panel's number is lighter and smaller than the panel's own
            # header look: number flush left (before the move grip), not an oval, accessible name; link pill without an outline
            assert pg.evaluate("(()=>{const h=document.querySelector('.pnl .hd'),n=h.querySelector('.pnum'),r=n.getBoundingClientRect(),all=[...h.children].filter(c=>c.offsetParent&&c!==n);return all.every(c=>c.getBoundingClientRect().left>=r.left)&&r.width<=r.height*1.6&&parseFloat(getComputedStyle(n).borderRadius)<=r.height/2&&n.getAttribute('aria-label')==='Panel '+n.textContent})()"), "number badge: far left, rounded square, named"
            assert pg.evaluate("(()=>{const b=document.querySelector('.ppair.go');return getComputedStyle(b).borderTopColor==='rgba(0, 0, 0, 0)'&&!!b.querySelector('svg.plk path')&&b.querySelector('svg.plk').getAttribute('viewBox')==='0 0 24 24'})()"), "link pill: chain glyph, no outline"
        step("number style: the link number is lighter and smaller than the own number, same digits, no grip glyph", style)
        def pulse():
            ys = pg.evaluate("E.panels.map(p => [p.id, p.x, p.y])")
            pg.evaluate("window.scrollTo(0, 0)")
            pg.locator(".pnl.chrom .ppair.go").first.click()
            wait_for_js(pg, "!!document.querySelector('.pnl.spec.pn-hit')")
            wait_for_js(pg, "!document.querySelector('.pnl.pn-hit')", 2000)
            assert pg.evaluate("E.panels.map(p => [p.id, p.x, p.y])") == ys, "no panel moved"
        step("chip click flashes the target for 0.5 s and moves nothing", pulse)
        def mode_sel():
            S = ".pnl.chrom [data-o=mode]"; assert pg.locator(S).first.is_visible(), "two files: the layout selector shows"
            pg.evaluate("(()=>{const p=E.panels.find(p=>p.type==='chrom');window.__k=E.files;E.files=[E.files[0]];ctl(p)})()")
            try: assert not pg.locator(S).first.is_visible(), "one file: the layout selector is hidden"
            finally: pg.evaluate("(()=>{E.files=window.__k;ctl(E.panels.find(p=>p.type==='chrom'))})()")
            assert pg.locator(S).first.is_visible(), "a second file brings it back"
        step("layout selector: hidden with one file, visible with two", mode_sel)
        def fs_scroll():
            pg.evaluate("document.body.style.minHeight='3000px'; window.scrollTo(0, 200)"); y = pg.evaluate("scrollY"); assert y > 100, y
            # a DOM click: at this scroll the button sits above the viewport and Playwright's click would scroll it into view first, hiding the very scroll under test
            tap = lambda: pg.evaluate("document.querySelector('.pnl.chrom [data-a=max]').click()")
            tap(); wait_for_js(pg, "!!document.querySelector('.pnl.max')")
            tap(); assert abs(pg.evaluate("scrollY") - y) <= 1, "scroll restored right after close"
            drift = pg.evaluate("(Y) => new Promise(r => { let m = 0; const t0 = performance.now(); const f = () => { m = Math.max(m, Math.abs(scrollY - Y)); performance.now() - t0 < 700 ? requestAnimationFrame(f) : r(m); }; f(); })", y)
            assert drift <= 1, ("the page drifted after close", drift)
        step("closing full screen leaves the page scroll where it was", fs_scroll)
        def scan_cap():
            m = pg.evaluate("(()=>{const l=document.querySelector('.pnl.spec .leg'),c=l.closest('.pnl').querySelector('canvas').getBoundingClientRect(),r=l.getBoundingClientRect(),s=getComputedStyle(l);return [r.right<=c.right+1,r.left>c.left+c.width/2-1,s.fontWeight,s.textAlign]})()")
            assert m[0] and m[1] and m[2] == "400" and m[3] == "right", m
        step("scan caption sits right of the centre, light and right-aligned", scan_cap)
        def reduced():
            pg.emulate_media(reduced_motion="reduce")
            pg.locator(".pnl.chrom .ppair.go").first.click()
            wait_for_js(pg, "!!document.querySelector('.pnl.spec.pn-hit')")
            assert pg.evaluate("getComputedStyle(document.querySelector('.pnl.spec.pn-hit')).animationName") == "none"
        step("reduced motion: no animation, a static outline", reduced)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
