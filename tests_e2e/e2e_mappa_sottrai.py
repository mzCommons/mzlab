"""Map «Subtract file» chooser: after the file of the map changes, the files offered are all the other loaded ones (the starting file included)."""
# covers: mzlab/web/sottrazione.js, mzlab/web/mappa.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
r = Run(port=8896, wd="/tmp/wd_mappa_sottrai")
OPTS = "(()=>{const p=E.panels.find(q=>q.type==='map'); return [...p.el.querySelectorAll('[data-o=corrf] option')].map(o=>o.textContent)})()"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); r.b = b
        ctx = b.new_context(locale="en-US", viewport={"width": 1280, "height": 950})
        ctx.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1')}catch(_){}")
        pg = ctx.new_page()
        pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.goto(f"http://127.0.0.1:{r.port}/"); pg.wait_for_timeout(800)
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML"), str(EX / "FullScan-15min.mzML"), str(EX / "FullScan-30min.mzML")]); pg.wait_for_timeout(800)
        pg.click("#opbtn"); ready(pg)
        pg.click("#np-map"); ready(pg); pg.wait_for_timeout(800)
        SHOWN = "(()=>{const s=E.panels.find(q=>q.type==='map').el.querySelector('select[data-o=k]'); return s.options[s.selectedIndex].textContent})()"
        first = pg.evaluate(SHOWN)
        o0 = pg.evaluate(OPTS); assert len(o0) == 2 and first not in o0, (first, o0)
        other = "-30min" if not first.endswith("-30min") else "-0min"
        pg.evaluate("(sfx)=>{const p=E.panels.find(q=>q.type==='map'); const s=p.el.querySelector('select[data-o=k]'); s.value=String(E.files.find(f=>f.label.endsWith(sfx)).k); s.dispatchEvent(new Event('change',{bubbles:true}))}", other)
        ready(pg); wait_for_js(pg, "(()=>{const s=E.panels.find(q=>q.type==='map').el.querySelector('select[data-o=k]'); return s.options[s.selectedIndex].textContent.endsWith('" + other + "')})()")
        o1 = pg.evaluate(OPTS)
        assert sorted(o1) == sorted(x for x in pg.evaluate("E.files.map(f=>f.label)") if not x.endswith(other)), o1
        assert first in o1, (first, o1)
        steps.append(("the starting file is offered after the map changes file", "ok"))
        # spectrum with a single file shown: that file is not offered to subtract from itself
        ctx2 = b.new_context(locale="en-US", viewport={"width": 1280, "height": 950})  # a fresh context: the first one keeps its three files
        ctx2.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1')}catch(_){}")
        pg2 = ctx2.new_page(); pg2.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg2.goto(f"http://127.0.0.1:{r.port}/")
        pg2.set_input_files("#pick", [str(EX / "FullScan-0min.mzML")])
        pg2.click("#opbtn"); ready(pg2)
        pg2.click("#np-spec"); ready(pg2); wait_for_js(pg2, "E.panels.some(q=>q.type==='spec'&&q.el)")
        o2 = pg2.evaluate("(()=>{const p=E.panels.find(q=>q.type==='spec'); return [...p.el.querySelectorAll('[data-o=corrf] option')].map(o=>o.textContent)})()")
        assert not any(x.endswith("-0min") for x in o2), o2
        steps.append(("the spectrum does not offer the shown file as its own background", "ok"))
        b.close()
finally:
    r.stop() if hasattr(r, "stop") else None
for s in steps: print(s)
print(r.errs if r.errs else "")
assert all(s[1] == "ok" for s in steps) and steps
