"""A Bruker `.d` folder of an FT-ICR with its signal alone, `ser` with the settings of the method (invented numbers, written here), opens on the site: its spectra are computed by the module `misc`.
The same folder without the settings is told what it lacks (agilent-d.js, lettore-esterno.js; docs/agenti/bruker-ftms.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/agilent-d.js, mzlab/web/lettore-esterno.js, mzlab/web/lettori-famiglie.js, crates/mzlab-lettori/src/brukerftms/mod.rs
import math, os, shutil, struct, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

POINTS, HIGHEST, ML1, ION = 4096, 500000.0, 1.6e8, 420.5
signal = [round(40000 * math.exp(-t * 150) * math.cos(2 * math.pi * ML1 / ION * t)) for t in (j / (2 * HIGHEST) for j in range(POINTS))]
values = {"TD": POINTS, "SW_h": HIGHEST, "ML1": ML1, "ML2": 0, "ML3": 0, "MW_low": 330, "MW_high": 1000, "WDW": 3, "SSB": 0}
method = ('<method version="solariXcontrol 9"><paramlist>' + "".join(f'<param name="{k}"><value>{v}</value></param>' for k, v in values.items())
          + '</paramlist><reportinfo><section title="Acquisition Mass Control"><param title="Detection Mode" value="Broadband" unit=""/></section></reportinfo></method>')
scans = "<scanlist>" + "".join(f"<scan><count>{k}</count><minutes>{k / 2}</minutes><tic>{k * 1000}</tic><maxpeak>{k * 100}</maxpeak></scan>" for k in (1, 2, 3)) + "</scanlist>"
top = Path(tempfile.mkdtemp(prefix="e2e_ftms_"))
whole, bare = top / "whole" / "Run.d", top / "bare" / "Bare.d"
(whole / "Test.m").mkdir(parents=True); bare.mkdir(parents=True)
for folder in (whole, bare):
    (folder / "ser").write_bytes(struct.pack(f"<{POINTS}i", *signal) * 3)
    (folder / "scan.xml").write_text(scans, encoding="utf-8")
(whole / "Test.m" / "apexAcquisition.method").write_text(method, encoding="utf-8")

r = Run(port=free_port(), wd="/tmp/wd_ftms")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori/" in q.url else None)
        def opens():
            pg.set_input_files("#pickdir", str(whole.parent))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 1", timeout=120000)
            f = pg.evaluate("ST.files.map(f => [f.name, f.n_spectra || f.scans])"); assert f == [["Run.mzML", 3]], f
        step("the folder is one sample of three spectra", opens)
        def masses():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            s = pg.evaluate("(async () => (await (await fetch('api/scan?k=0&sid=0')).json()))()")
            x, y = (s["pmz"], s["py"]) if s.get("py") else (s["mz"], s["y"])
            assert abs(x[y.index(max(y))] - ION) < 0.5, (x[y.index(max(y))], max(y))
        step("the ion of the signal is at its mass", masses)
        def module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0].split(".")[0] for u in asked} - {"manifest"}
            assert fams == {"misc"}, fams
        step("only the module misc was downloaded", module)
        def without():
            pg.set_input_files("#pickdir", str(bare.parent))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('apexAcquisition.method')", timeout=60000)
            assert pg.evaluate("ST.files.length") == 1
        step("a folder without the settings is told what it lacks", without)
finally:
    r.close(); r.report(); shutil.rmtree(top, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
