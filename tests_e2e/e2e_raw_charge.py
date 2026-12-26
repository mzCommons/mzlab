# e2e_raw_charge: the charge a Thermo .raw gives each peak of an MS2 reaches the spectrum panel, and «Charge in the labels» writes it where the isotope
# clusters give none (#4774). Synthetic .raw (crates/mzlab-lettori/examples/thermo_synthetic --charges: 0, 1, 2, 3, 0, ... along the peaks; every third one flagged as an exception), no laboratory data.
# Needs the site and cargo: python3 tools/prepara_sito.py, then python3 tests_e2e/e2e_raw_charge.py
# covers: mzlab/web/spec-deconv.js, mzlab/web/peak-info.js, crates/mzlab-core/src/rawreader/labels.rs, crates/mzlab-core/src/rawreader/extra.rs
import os, subprocess, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pathlib import Path
from lib import *
step = steps = Steps()
FILE = Path(tempfile.mkdtemp(prefix="rawz_")) / "charges.raw"
subprocess.run(["cargo", "run", "--release", "--locked", "-q", "-p", "mzlab-lettori", "--example", "thermo_synthetic", "--", str(FILE), "--scans", "40", "--peaks", "60",
                "--ms2", "3", "--ms2-peaks", "24", "--dda", "--charges"], cwd=str(ROOT), check=True, capture_output=True)
MS2 = "E.panels.find(p=>p.type==='spec'&&p.level===2&&p._a?.data[0]?.d.scan)"
r = Run(port=8991, wd="/tmp/wd_raw_charge")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.wait_for_selector("#start:not([hidden])", timeout=60000); wait_for_js(pg, "window.qqReady === true", 60000)
        pg.set_input_files("#pick", [str(FILE)])
        wait_for_js(pg, "ST.files.length === 1 && OPENNOW.isOpen(ST.files[0].name) && UPBUSY === 0 && OPENNOW.busy() === 0", 120000)
        wait_for_js(pg, f"!!({MS2})", 60000); ready(pg)
        def charges():
            got = pg.evaluate(f"(d=>({{n:d.mz.length,extra:d.scan.extra}}))(({MS2})._a.data[0].d)")
            assert got["n"] == 24 and [e["cv"] for e in got["extra"] or []] == ["MS:1000516"], got
            assert got["extra"][0]["values"] == [k % 4 for k in range(24)], got
        step("the charges of the file reach the MS2 panel, one per peak", charges)
        def labels():
            pg.evaluate(f"(q=>{{q.lblz=true;q.thr=0;draw(q)}})({MS2})")
            wait_for_js(pg, f"!!window.SPECDC && SPECDC.fields({MS2}) !== null", 30000)
            pg.evaluate(f"draw({MS2})")
            wrong = pg.evaluate(f"""(q=>{{const d=q._a.data[0].d,z=SPECDC.fields(q).z,v=d.scan.extra[0].values;
              return Array.from(d.mz).map((m,i)=>[m,v[i],z.get(m.toFixed(5))]).filter(x=>x[1]&&x[1]!==x[2])}})({MS2})""")
            assert not wrong, wrong
            drawn = pg.evaluate(f"({MS2})._a.lbls.map(l=>[l.m,l.formula])")
            assert any("z=2" in t for _, t in drawn) and any("z=3" in t for _, t in drawn), drawn
        step("«Charge in the labels» writes the charge of the instrument", labels)
        def resolution():
            # the box of a peak, opened by the keys: the resolution the file stores comes from the engine, asked once for all the peaks of the scan
            pg.evaluate("() => { window.__asked = 0; const f = window.fetch; window.fetch = (u, o) => { if (/api\\/scaninfo/.test(String(u))) window.__asked++; return f(u, o); }; }"); pg.evaluate(f"draw({MS2})"); ready(pg)
            assert pg.evaluate("__asked") == 0, "a drawing asks nothing"
            said = f"() => /resolution 30000/.test(({MS2}).tip.textContent)"
            pg.evaluate(f"({MS2}).cv.focus()"); pg.keyboard.press("ArrowUp"); wait_for_js(pg, said, 30000)
            pg.keyboard.press("ArrowUp"); wait_for_js(pg, said, 5000)
            assert pg.evaluate(f"({MS2})._a.lbls.filter(l => l.m).every(l => /resolution/.test(l.tip))"), "the boxes of the labels have it too"
            assert pg.evaluate("__asked") == 1, pg.evaluate("__asked")
        step("the box of a peak says the resolution of the instrument", resolution)
        def flags():
            # the same answer names the peaks the instrument flagged: one in three, and only those boxes say so
            wrong = pg.evaluate(f"""(q=>{{const mz=Array.from(q._a.data[0].d.mz);
              return q._a.lbls.filter(l=>l.m).map(l=>[l.m,mz.findIndex(m=>Math.abs(m-l.m)<1e-4)%3===0,/exception/.test(l.tip)]).filter(x=>x[1]!==x[2])}})({MS2})""")
            assert not wrong, wrong
            assert pg.evaluate(f"({MS2})._a.lbls.some(l => l.m && /exception/.test(l.tip))"), "one label at least is of a flagged peak"
            assert pg.evaluate("__asked") == 1, pg.evaluate("__asked")
        step("the box of a flagged peak says the flag of the instrument", flags)
finally: r.close()
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else " -- " + s))
bad = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
for e in bad: print("ERR", e)
sys.exit(1 if any(s != "ok" for _, s in steps) or bad else 0)
