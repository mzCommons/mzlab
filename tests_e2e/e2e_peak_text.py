"""Spectra saved as plain text (invented numbers): an MGF of a run, an MS2 and a `.raw` that is the text of Data Explorer open on the site through the module `misc` alone, a trace in two columns is refused
with what to do (lettori-famiglie.js; docs/agenti/peak-text.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/lettore-esterno.js, mzlab/web/upload-helpers.js, mzlab/web/drop-biblioteca.js, mzlab/web/shell.js, crates/mzlab-lettori/src/peaktext
import os, shutil, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

MGF = "".join(f"BEGIN IONS\nTITLE=made up {k}\nPEPMASS={300.25 + k}\nCHARGE=1+\nRTINSECONDS={60 + 30 * k}\n101.5 {10 + k}\n150.25 40\n210.75 5\nEND IONS\n" for k in range(3))
LIBRARY = "BEGIN IONS\nNAME=Invented\nPEPMASS=300.25\n101.5 10\n150.25 40\nEND IONS\n"
MS2 = "H\tExtractor\tx\nS\t5\t5\t450.75\nI\tRTime\t1.5\nZ\t2\t900.49\n101.5 10\n202.25 20\n"
SPOT = 'TITLE "Invented #1"\r\nTYPE MASSSPEC\r\n' + "".join(f"{500 + i / 10:.1f}\t{y}\r\n" for i, y in enumerate([7, 30, 100, 31, 6]))
TRACE = "".join(f"{k} {k % 9}\n" for k in range(60))
d = Path(tempfile.mkdtemp(prefix="e2e_peak_text_"))
for name, t in (("list.mgf", MGF), ("lib.mgf", LIBRARY), ("run.ms2", MS2), ("spot.raw", SPOT), ("trace.txt", TRACE), ("notes.txt", "notes"), ("peaks.txt", SPOT)): (d / name).write_bytes(t.encode())

r = Run(port=free_port(), wd="/tmp/wd_peak_text")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori/" in q.url else None)
        def load():
            pg.set_input_files("#pick", [str(d / n) for n in ("list.mgf", "run.ms2", "spot.raw", "notes.txt", "peaks.txt")])
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 4", timeout=120000)
            f = pg.evaluate("ST.files.map(f => f.n_spectra || f.scans || 0).sort()"); assert f == [1, 1, 1, 3], f
            assert "notes.txt" not in pg.inner_text("body")
        step("an MGF, MS2, raw text and text spectrum load without the note", load)
        def opens():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 4 && E.pending.length === 0", timeout=120000)
            def scan(name, sid):
                k = pg.evaluate("n => E.files.findIndex(f => f.file.startsWith(n))", name); assert k >= 0, name
                s = pg.evaluate("(async ([k, i]) => (await (await fetch('api/scan?k=' + k + '&sid=' + i)).json()))", [k, sid])
                return [y for y in s.get("py", s.get("y", [])) if y]
            assert scan("list", 1) == [11, 40, 5], scan("list", 1)
            assert scan("run", 0) == [10, 20], scan("run", 0)
            assert max(scan("spot", 0)) == 100
            assert scan("peaks", 0) == scan("spot", 0)
        step("their spectra are read", opens)
        def trace():
            pg.set_input_files("#pick", str(d / "trace.txt"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('trace.txt is a text in which no mass spectrum was found')", timeout=60000)
        step("two columns that are a trace are refused, with what to write", trace)
        def library():
            pg.evaluate("loadScript('drop-biblioteca.js')")
            got = pg.evaluate("ts => Promise.all(ts.map(t => DROPLIB.isLibrary(new File([t], 'x.mgf'))))", [LIBRARY, MGF, MGF.replace("TITLE", "NAME")])
            assert got == [True, False, True], got
        step("a dropped MGF is a library unless its spectra have a time and no compound", library)
        def module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0].split(".")[0] for u in asked}
            fams.discard("manifest"); assert fams == {"misc"}, fams
        step("only the module misc was downloaded", module)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
