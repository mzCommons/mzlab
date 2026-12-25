"""PAGES-CHOICES-23: with several MRM samples drawn each sample has the colour of the file list and the ions differ by line width, with one sample the ions differ by colour;
the bar of a panel keeps its buttons after an integration (Clear integrations is in the integration menu) and the first integration brings its table into view; a high-resolution file
opens with an MS2 already shown. The example files of the site, no laboratory data. Run from the repo root: python3 tests_e2e/e2e_pages_choices.py"""
# covers: mzlab/web/sim-ui.js, mzlab/web/azioni-barra.js, mzlab/web/eventi.js, mzlab/web/integrazioni-manuali.js, mzlab/web/dda-marcatori.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
M = "E.panels.find(p=>p.type==='mrm')"
SR = f"{M}._a.sr.map(s=>[s.color,s.w||1,E.files[s.k].color])"
def demo(pg, kind):
    if not pg.is_visible("#demochoice"): pg.click("#demobtn")
    pg.click(f"#demochoice [data-demo={kind}]")
r = Run(port=8969, wd="/tmp/wd_pages_choices")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1280, "height": 620})
        demo(pg, "mrm"); wait_for_js(pg, f"!!({M} && {M}._a && {M}._a.sr && {M}._a.sr.length)", 60000); ready(pg)
        def colours():
            pg.evaluate("(()=>{const l=E.files.filter(f=>!f.gone);l.forEach((f,i)=>{f.vis=i<1});syncBrowse();redrawAll()})()"); ready(pg)
            wait_for_js(pg, f"{SR}.length===2", 10000); one = pg.evaluate(SR)
            assert one[0][0] == one[0][2] and one[1][0] != one[0][0] and one[0][1] == one[1][1], ("one sample: a colour for each ion, the first the file's", one)
            pg.evaluate("(()=>{const l=E.files.filter(f=>!f.gone);l.forEach((f,i)=>{f.vis=i<3});syncBrowse();redrawAll()})()"); ready(pg)
            wait_for_js(pg, f"{SR}.length===6", 10000); many = pg.evaluate(SR)
            assert all(c == f for c, _, f in many) and len({c for c, _, _ in many}) == 3, ("several samples: the colour of the file list", many)
            assert len({w for _, w, _ in many}) == 2, ("the ions differ by width", many)
        step("MRM colours: one sample, a colour for each ion; several samples, the colour of each file and a width for each ion", colours)
        def table():
            pg.evaluate("(()=>{const l=E.files.filter(f=>!f.gone);l.forEach((f,i)=>{f.vis=i<1});syncBrowse();redrawAll()})()"); ready(pg)
            names = "[...document.querySelectorAll('#pbar button')].filter(b=>b.checkVisibility()).map(b=>b.dataset.a).filter(a=>a!=='intf')"
            bar(pg, ".pnl.mrm", "iauto"); before = pg.evaluate(names)
            pt = pg.evaluate(f"(()=>{{const p={M},a=p._a,s=a.sr[0];let i=0;s.y.forEach((v,j)=>{{if(v>s.y[i])i=j}});const b=p.el.querySelector('canvas').getBoundingClientRect();return [b.left+a.X(s.x[i]),b.top+a.Y(s.y[i]/2)]}})()")
            pg.mouse.click(*pt); wait_for_js(pg, f"{M}.ints.length>0", 20000)
            wait_for_js(pg, "(()=>{const e=document.querySelector('#manint');if(!e||e.hidden)return false;const r=e.getBoundingClientRect();return r.top+60<innerHeight})()", 20000)
            assert pg.evaluate(f"{M}.el.getBoundingClientRect().bottom") > 0, "the integrated chart is still in view"
            assert pg.evaluate("document.querySelector('#manint [data-qcal]').innerText.trim()") == "Calibration"
            assert pg.evaluate(names) == before, "no button of the bar moves after an integration"
            bar(pg, ".pnl.mrm", "iall"); pg.locator("#ctx >> text=" + pg.evaluate("I18N.t('panel.iclr')")).first.click(); wait_for_js(pg, f"{M}.ints.length===0", 5000)
        step("the first integration shows its table; the bar does not move; Clear integrations is in the menu", table)
        def every_file():
            pg.evaluate("(()=>{const l=E.files.filter(f=>!f.gone);l.forEach((f,i)=>{f.vis=i<2});syncBrowse();redrawAll()})()"); ready(pg)
            pt = pg.evaluate(f"(()=>{{const p={M},a=p._a,s=a.sr[0];let i=0;s.y.forEach((v,j)=>{{if(v>s.y[i])i=j}});const b=p.el.querySelector('canvas').getBoundingClientRect();return [b.left+a.X(s.x[i]),b.top+a.Y(s.y[i]/2)]}})()")
            pg.mouse.click(*pt, button="right"); pg.locator("#ctx >> text=" + pg.evaluate("I18N.t('int.menu.files')")).first.click()
            wait_for_js(pg, f"new Set({M}.ints.map(i=>i.k)).size>1", 30000)
        step("the menu of a trace integrates every file too", every_file)
        r.b.close(); pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900}); ready(pg)
        def ms2():
            demo(pg, "hrms"); wait_for_js(pg, "(()=>{const s=E.panels.find(p=>p.dda!=null);return !!(s&&s.sid!=null&&s.auto)})()", 60000)
            t = pg.evaluate("(()=>{const s=E.panels.find(p=>p.dda!=null),f=E.panels.find(p=>p.duo!=null),d=f._a.data[0].d;let i=0;d.y.forEach((v,j)=>{if(v>d.y[i])i=j});const D=DDA.ready(s.k);return [D.prec[D.idx.get(s.sid)],d.mz[i]]})()")
            assert abs(t[0] - t[1]) < 0.02, ("the MS2 of the tallest ion", t)
        step("a high-resolution file opens with the MS2 of its tallest ion", ms2)
        step("no page error", lambda: (lambda e: e and (_ for _ in ()).throw(AssertionError(e)))([x for x in r.errs if x[0] == "pageerror"]))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
