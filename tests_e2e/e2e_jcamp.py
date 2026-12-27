"""Mass spectra written as labelled text (invented numbers): a `.jpf` of JEOL and a JCAMP-DX library open on the site through the module `misc` alone, a file with an NMR spectrum is refused by name
(lettori-famiglie.js; docs/agenti/jcamp.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/lettore-esterno.js, mzlab/web/shell.js, mzlab/web/formati-noti.js, mzlab/web/cartella-carica.js, crates/mzlab-lettori/src/jcamp
import os, shutil, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

SHAPE = [0, 10, 60, 100, 60, 10, 0]
JPF = ("##JEOL-DX=2.00\r\n##DATA TYPE=Mass Profile Spectrum\r\n##SPECTROMETER=JMS-T999\r\n##IONIZATION POLARITY=+\r\n##RETENTION TIME=7.5 min\r\n##NPOINTS=7\r\n##DATA=\r\n"
       + "".join(f"{200 + i / 100:.6f}\t{y}\r\n" for i, y in enumerate(SHAPE)) + "##END=\r\n")
LIB = "".join(f"##TITLE=Invented {k}\n##JCAMP-DX=5.00\n##DATA TYPE=MASS SPECTRUM\n##NPOINTS=3\n##PEAK TABLE=(XY..XY)\n{91 + k},100 {65 + k},40 {150 + k},7\n##END=\n" for k in range(3))
NMR = "##TITLE=x\n##JCAMP-DX=5.00\n##DATA TYPE=NMR SPECTRUM\n##XYDATA=(X++(Y..Y))\n1 2 3\n##END=\n"
d = Path(tempfile.mkdtemp(prefix="e2e_jcamp_"))
(d / "one.jpf").write_bytes(JPF.encode()); (d / "lib.jdx").write_bytes(LIB.encode()); (d / "nmr.jdx").write_bytes(NMR.encode())

r = Run(port=free_port(), wd="/tmp/wd_jcamp")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori/" in q.url else None)
        def drop():
            pg.set_input_files("#pick", [str(d / "one.jpf"), str(d / "lib.jdx")])
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 2", timeout=120000)
            f = pg.evaluate("ST.files.map(f => f.n_spectra || f.scans || 0).sort()"); assert f == [1, 3], f
        step("a .jpf and a library of three spectra are two samples", drop)
        def opens():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
            def scan(name, sid):
                k = pg.evaluate("n => E.files.findIndex(f => f.file.startsWith(n))", name); assert k >= 0, name
                s = pg.evaluate("(async ([k, i]) => (await (await fetch('api/scan?k=' + k + '&sid=' + i)).json()))", [k, sid])
                return [y for y in s.get("py", s.get("y", [])) if y]
            assert max(scan("one", 0)) == 100
            assert scan("lib", 1) == [40, 100, 7], scan("lib", 1)
        step("their spectra are read, the peaks of the library by m/z", opens)
        def nmr():
            pg.set_input_files("#pick", str(d / "nmr.jdx"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('NMR SPECTRUM')", timeout=60000)
        step("an NMR spectrum is refused with its own label", nmr)
        def module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0].split(".")[0] for u in asked}
            fams.discard("manifest"); assert fams == {"misc"}, fams
        step("only the module misc was downloaded", module)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
