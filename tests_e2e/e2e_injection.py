"""A flow injection run: the menu of the chromatogram opens the mean spectrum of the plug minus the stream, the peak table then holds the ions of the plug only,
and a steady syringe says that it has no injection. Invented numbers."""
# covers: mzlab/web/injections.js, mzlab/web/spectrum-ions.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from lib import *
from lib_hr import ds
OUT = HERE / "shots" / "injection_tmp"; OUT.mkdir(parents=True, exist_ok=True)
rng = np.random.default_rng(5)
STREAM = [(150.1100, 3e5), (207.0330, 2e5)]
PLUG = [(250.1734, 2e6), (301.1410, 8e5)]
SPEC = "E.panels.find(q => q.type === 'spec' && q.bg === 'w')"


def scan(i, plug):
    rt = .02 * (i + 1); up = float(np.exp(-.5 * ((rt - .9) / .06) ** 2)) if plug else 1.0
    ions = STREAM + [(m, a * up) for m, a in PLUG if a * up > 100]
    mz = np.array([m for m, _ in ions]) * (1 + rng.normal(0, 1.5e-6, len(ions)))
    return ds._spec(i, rt, mz, np.array([a for _, a in ions]) * rng.normal(1, .02, len(ions)), filt="FTMS + p ESI Full ms [100.0000-600.0000]")


ds._write(OUT / "fia_07.mzML", [scan(i, True) for i in range(100)], [])
ds._write(OUT / "syringe_08.mzML", [scan(i, False) for i in range(100)], [])


def opened(r, p, name, width=1440, height=900):
    pg = r.page(p, viewport={"width": width, "height": height})
    pg.set_input_files("#pick", str(OUT / name)); pg.click("text=Load data"); ready(pg, 120000)
    wait_for_js(pg, "E.panels.some(q => q.type === 'chrom' && q._a?.sr?.length)", 60000)
    return pg


def ask(pg, x):
    return pg.evaluate(f"""() => {{ const p = E.panels.find(q => q.type === 'chrom'), a = AZIONI.forContext({{ view: 'chrom', p, x: {x}, k: 0 }}).find(q => q.id === 'chrom.injection');
      if (a) a.fn(); return a && a.label; }}""")


r = Run(port=free_port(), wd="/tmp/wd_injection")
try:
    with sync_playwright() as p:
        for width, height in ((1440, 900), (820, 1180)):
            pg = opened(r, p, "fia_07.mzML", width, height)
            assert ask(pg, 1.6) == "Injection spectrum"           # a click beside the plug: the nearest one
            wait_for_js(pg, f"{SPEC}?._a?.data?.[0]?.d.mz.length", 30000)
            rt = pg.evaluate(f"(() => {{ const p = {SPEC}; return [p.r0, p.r1, p.bw0, p.bw1]; }})()")
            assert .7 < rt[0] < .9 < rt[1] < 1.1 and rt[2] < rt[3] < rt[0], rt
            pg.evaluate(f"setActive({SPEC})"); wait_for_js(pg, f"!!AZIONI.btn({SPEC}, 'tabp')"); pg.evaluate(f"AZIONI.btn({SPEC}, 'tabp').click()")
            wait_for_js(pg, "document.querySelectorAll('.tp-pop th').length === 7", 30000)
            ions = pg.evaluate("[...document.querySelectorAll('.tp-pop tbody tr')].map(t => +t.cells[0].textContent.replace(',', '.'))")
            assert [round(m) for m in ions] == [250, 301], ions
            pg.screenshot(path=str(HERE / "shots" / f"injection_{width}.png"))
            assert pg.evaluate("document.documentElement.scrollWidth <= innerWidth"), "the page scrolls sideways"
        print("ok the plug of a flow injection: its mean spectrum and its ions, without the stream")

        pg = opened(r, p, "syringe_08.mzML"); n = pg.evaluate("E.panels.length")
        ask(pg, 1.0); wait_for_js(pg, "document.body.innerText.includes('No injection found')", 30000)
        assert pg.evaluate("E.panels.length") == n
        print("ok a steady syringe has no injection")
finally:
    r.close()
