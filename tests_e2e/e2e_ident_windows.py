"""«Identify all the MS2»: the windows and the polarity of the search follow the file. A high-resolution survey with ion-trap MS2 is searched with ppm for the precursor and
0.5 Da for the fragments (it was 0.5 ppm and 0.01 Da: no name at all); a file that states no polarity is searched in both. Synthetic files, invented names and values."""
# covers: mzlab/web/libreria.js, mzlab/web/libreria-finestra.js, mzlab/web/libreria-tutti.js

import sys, os, json, re; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).replace("\n", " | ")[:400]))
D = synth("identwindows"); SRC = (D / "HR_DDA-Exploris-t30.mzML").read_text(encoding="utf-8")
TRAP, BARE = D / "Trap_DDA-t30.mzML", D / "Bare_DDA-t30.mzML"
trap = SRC.replace("FTMS + p ESI d Full ms2", "ITMS + c ESI d Full ms2"); assert trap != SRC; TRAP.write_text(trap, encoding="utf-8")
bare = re.sub(r'<cvParam [^>]*accession="MS:1000130"[^>]*/>', "", SRC).replace("FTMS + p ESI", "FTMS p ESI"); assert bare != SRC; BARE.write_text(bare, encoding="utf-8")
# six precursors of the file as library spectra: the precursor 2 ppm away, the fragments `shift` Da away
LIBRARY = """(async ({ shift, mode, name }) => { const k = E.files.find(f => f.kind === 'ms2').k, d = await J('api/dda?k=' + k), seen = new Set(); let out = '', n = 0;
  for (let i = 0; i < d.sid.length && n < 6; i++) { const t = d.tgt[i]; if (!t || seen.has(t)) continue; seen.add(t); const s = await J('api/scan?k=' + k + '&sid=' + d.sid[i]); if (s.mz.length < 4) continue;
    out += `Name: Test compound ${n + 1}\\nPrecursorMZ: ${(t * (1 + 2e-6)).toFixed(5)}\\nIon_mode: ${mode}\\nInChIKey: ${String.fromCharCode(65 + n).repeat(14)}-UHFFFAOYSA-N\\nNum Peaks: ${s.mz.length}\\n` + s.mz.map((m, j) => (m + shift).toFixed(5) + ' ' + s.y[j].toFixed(1)).join('\\n') + '\\n\\n'; n++; }
  await LIB.call('add', { file: new File([out], name) }); return n; })(%s)"""
r = Run(port=8987, wd="/tmp/wd_identwindows")
def table(pg, file, **lib):
    load(pg, [file], 4000, 2); n = pg.evaluate(LIBRARY % json.dumps(lib)); assert n == 6, n
    pg.evaluate("LIB.identifyAll(E.files.find(f => f.kind === 'ms2').k)"); pg.wait_for_selector("#li-list", timeout=60000)
    return pg.locator("#li-list tr.row")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        def ion_trap():
            rows = table(pg, TRAP, shift=0.12, mode="Positive", name="trap.msp")
            assert pg.evaluate("(() => { const f = E.files.find(f => f.kind === 'ms2'); return [HR.isHr(f, 1), HR.isHr(f, 2)] })()") == [True, False]
            assert rows.count() >= 6, rows.count()
            tip = pg.locator('#libwhat [title^="tolerances"]').get_attribute("title"); assert "precursor 5 ppm, peaks 0.5 Da" in tip, tip
            pars = pg.evaluate("(() => { let got; const was = window.dlx; window.dlx = (n, sheets) => { got = sheets[1].rows; }; try { document.querySelector('#li-xlsx').onclick(); } finally { window.dlx = was; } return got.map(x => x[1]) })()"); assert "5 ppm" in pars and "0.5 Da" in pars, pars
            rows.first.focus(); pg.keyboard.press("Enter"); pg.wait_for_selector("#lw-list tr.row", timeout=30000)
            assert [pg.input_value("#lw-tol"), pg.input_value("#lw-frag")] == ["5", "0.5"] and "Test compound" in pg.inner_text("#lw-list")
        step("ion-trap MS2 after a high-resolution survey: the names are found, and the row opens with the same windows", ion_trap)
    r.close(); r = Run(port=8988, wd="/tmp/wd_identwindows2")
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        def no_polarity():
            rows = table(pg, BARE, shift=0, mode="Negative", name="neg.msp")
            assert pg.evaluate("E.files.find(f => f.kind === 'ms2').polarity") == "unknown"
            assert rows.count() >= 6, rows.count()
        step("a file that states no polarity is not taken for positive", no_polarity)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
