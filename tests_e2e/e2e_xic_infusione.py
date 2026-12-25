"""An infusion has no real chromatogram: the XIC button of its spectrum is disabled (tooltip from the catalogue) and the lens (XIC preview over a peak)
never opens. An LC run keeps both (control)."""
# covers: mzlab/web/xic-spettro.js
import sys, os, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from lib import *
from lib_hr import ds, synth
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_xic_infusione.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = synth("xic_infusione")
# the lens exists on high-resolution MS1 spectra only; the engine calls an infusion the file of survey scans whose name says so, never a DDA run
rng = np.random.default_rng(3); ions = np.array([(180.1019, 2e5), (250.1734, 1e6), (301.1410, 4e5), (412.2050, 2e5)])
ds._write(D / "Infusion_syringe_t0.mzML", [ds._spec(i, .02 * (i + 1), ions[:, 0], ions[:, 1] * rng.normal(1, .05, 4), filt="FTMS + p NSI Full ms [100.0000-600.0000]") for i in range(40)], [])
shutil.copy(D / "HR_DDA-Exploris-t30.mzML", D / "Sofia_direct_wash_t30.mzML")      # an LC file: the words are inside others
SPEC = "E.panels.find(p=>p.type==='spec'&&p.level===1)"
def open_file(pg, name, kind="full"):
    stage(pg, [D / name])
    pg.click("text=Load data"); ready(pg); pg.evaluate(f"setTab('{kind}')"); ready(pg)
def hover_peak(pg):
    pg.evaluate(f"{SPEC}.el.scrollIntoView({{block: 'center'}})"); frames(pg)
    pos = pg.evaluate(f"""(() => {{ const p = {SPEC}, q = p.cv.getBoundingClientRect(); return {{ q: [q.left, q.top, q.width, q.height], id: p.id }}; }})()""")
    left, top, w, h = pos["q"]
    # scan the plot width at mid height for the first place where the lens opens (control) or never does
    for k in range(80):
        pg.mouse.move(left + w * (0.12 + 0.01 * k), top + h * 0.35); frames(pg, 2)
        if pg.evaluate("[...document.querySelectorAll('.xl')].some(e => !e.hidden)"): return True
    return False
def on_bar(pg):
    """Select the first-level spectrum: the XIC buttons live in the shared bar, for the selected panel only."""
    pg.evaluate(f"setActive({SPEC})"); wait_for_js(pg, f"E.active === {SPEC} && !!document.querySelector('#pbar [data-a=xicb]')")
r = Run(port=8867, wd="/tmp/wd_xic_infusione")
try:
    with sync_playwright() as p:
        pg = r.page(p); open_file(pg, "HR_DDA-Exploris-t30.mzML")
        def control():
            on_bar(pg); b = pg.evaluate("(() => { const e = document.querySelector('#pbar [data-a=xicb]'); return [e.disabled, e.hidden, e.title]; })()")
            assert b[0] is False and b[1] is False, b
            assert hover_peak(pg), "the lens never opened on an ordinary file (the test cannot tell)"
        step("ordinary file: XIC button on, lens opens", control)
        r.b.close(); pg = r.page(p); open_file(pg, "Sofia_direct_wash_t30.mzML")
        step("LC file with fia and direct in its name: as an ordinary one", control)
        r.b.close(); pg2 = r.page(p); open_file(pg2, "Infusion_syringe_t0.mzML", "infusion")
        def off():
            on_bar(pg2); b = pg2.evaluate("(() => { const e = document.querySelector('#pbar [data-a=xicb]'); return [e.disabled, e.title]; })()")
            assert b[0] is True and b[1] == pg2.evaluate("I18N.t('xicbtn.infusion')") and b[1] != "xicbtn.infusion", b
            pv = pg2.evaluate("(() => { const e = E.panels.find(q => q.type === 'spec').el.querySelector('.hd [data-a=xicp]'); return [e.hidden, e.getAttribute('aria-pressed')]; })()"); assert pv == [True, "false"], pv
            assert not hover_peak(pg2), "the lens opened on an infusion"
        step("infusion: XIC button disabled with its tooltip, no lens", off)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
