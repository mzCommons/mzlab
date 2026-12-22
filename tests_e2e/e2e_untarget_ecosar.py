"""mzFinder, feature tables (untargeted), ECOSAR by file exchange: «ECOSAR input» downloads the `ID,SMILES` list the molkit .wasm writes from the best candidates
(the key of a feature is its ID; a feature with no SMILES is listed as left out), «ECOSAR results...» reads a synthetic result file (tests/dati/ecosar_output.csv with
the IDs of the table) and shows the predictions marked as QSAR predictions, the rows left out of the file and the IDs no row has; the joined table downloads with the `_pred` columns.
Run from the repo root after tools/build_site.py and tools/build_feat_wasm.sh site/static (molkit); SKIP without molkit there."""
# covers: TP_Mine/js/31_untarget_ecosar.js, TP_Mine/js/28_untarget_export.js
import json, os, shutil, sys, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import ROOT
MF = ROOT / "site" / "static" / "wasm-feat" / "manifest.json"
if not MF.exists() or "molkit" not in json.loads(MF.read_text(encoding="utf-8")):
    print("SKIP no molkit in site/static/wasm-feat (tools/build_feat_wasm.sh site/static)"); sys.exit(0)
from playwright.sync_api import sync_playwright
from lib import Run, open_mzfinder, free_port, write_file as lib_write_file
from lib_copie import copy_site_file

errs, steps = [], []
def step(name, fn):
    try: fn(); print("  ", (name, "ok")); steps.append(1)
    except Exception as e: print("  ", (name, "FAIL " + str(e)[:500])); steps.append(0)

# the page of the site is a copy: make sure it has the current sources of mzFinder
mf = ROOT / "site" / "static" / "mzfinder"
for f in (ROOT / "TP_Mine" / "js").glob("*.js"): copy_site_file(f, mf / f.name)
idx = json.loads((mf / "indice.json").read_text()); idx["js"] = sorted(f.name for f in (ROOT / "TP_Mine" / "js").glob("*.js")); lib_write_file(mf / "indice.json", json.dumps(idx))

A = [(85.0284, 40), (105.0699, 120), (130.0651, 300), (158.0964, 1000), (186.0913, 600), (212.1070, 250), (240.1019, 180), (283.1441, 90)]
ALPHA = "Name: Alpha\nPrecursorMZ: 301.1547\nIon_mode: Positive\nPrecursor_type: [M+H]+\nCollision_energy: 30\nInstrument_type: Orbitrap\nSMILES: CCO\nNum Peaks: %d\n%s\n" % (len(A), "\n".join(f"{m:.4f}\t{i}" for m, i in A))
mgf = lambda fid: f"BEGIN IONS\nFEATURE_ID={fid}\nPEPMASS=301.1547\nMSLEVEL=2\nIONMODE=Positive\n" + "".join(f"{m} {i}\n" for m, i in A) + "END IONS\n"
HEAD = "id,mz,rt,fragment_scans,datafile:S1_pos.mzML:feature_state,datafile:S1_pos.mzML:area,spectral_db_matches:compound_name,spectral_db_matches:similarity_score,spectral_db_matches:n_matching_signals,spectral_db_matches:ion_adduct,spectral_db_matches:mol_formula,spectral_db_matches:precursor_mz\n"
ROWS = ["1,301.1547,5.0,\"1,2,3\",DETECTED,100000,,,,,,", "2,301.1547,6.0,\"1\",DETECTED,90000,,,,,,", "3,450.2,6.5,,DETECTED,5000,,,,,,"]
tmp = Path(tempfile.mkdtemp()); (tmp / "tabella_pos.csv").write_text(HEAD + "\n".join(ROWS) + "\n"); (tmp / "fbmn.mgf").write_text(mgf(1) + mgf(2))
# the synthetic ECOSAR result with the IDs the page wrote (TP1, TP2 -> the keys of features 1 and 2); s7 stays without a row
out = (ROOT / "tests" / "dati" / "ecosar_output.csv").read_text(encoding="utf-8").replace("\nTP1,", "\nPOS:1,").replace("\nTP2,", "\nPOS:2,")
(tmp / "ecosar_result.csv").write_text(out, encoding="utf-8")
ADD = """async ([name, text]) => { const r = await LIB.call("add", { file: new File([text], name, { type: "text/plain" }) }); return r.info; }"""

run = Run(port=free_port(), wd="/tmp/wd_untarget_ecosar"); srv, PORT = run.srv, run.port          # lib.Run serves site/ and returns once the server answers
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None); pg = b.new_context(viewport={"width": 1500, "height": 1200}).new_page()
        pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
        def boot():
            pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
            pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.LIB !== undefined && LIB.engine !== undefined", timeout=60000)
            open_mzfinder(pg)
            info = pg.evaluate(ADD, ["alpha.msp", ALPHA]); assert info["n"] == 1, info
            pg.evaluate("() => window.UNTUI.open()"); pg.wait_for_selector("#unt[open]", timeout=10000)
            pg.set_input_files("#unt-in", [str(tmp / "tabella_pos.csv"), str(tmp / "fbmn.mgf")])
            pg.wait_for_function("document.querySelector('#unt-sum').textContent.includes('3 features')", timeout=20000)
            pg.click("#unt-go"); pg.wait_for_selector("#unt-res:not([hidden])", timeout=60000); pg.wait_for_selector("#unt-x-ecosar", timeout=20000)
        step("the table is matched and the ECOSAR buttons are in the export bar", boot)
        def write():
            with pg.expect_download() as d: pg.click("#unt-x-ecosar")
            t = Path(d.value.path()).read_text(encoding="utf-8")
            assert d.value.suggested_filename.startswith("ecosar_untargeted_") and t.startswith("ID,SMILES\n"), (d.value.suggested_filename, t)
            assert "POS:1,CCO\n" in t and "POS:3" not in t, t
            pg.wait_for_function("document.querySelector('#unt-ecosar').textContent.includes('features written')", timeout=20000)
            s = pg.inner_text("#unt-ecosar"); assert "of 3 features written" in s and "POS:3: no SMILES" in s, s
        step("«ECOSAR input»: the engine's ID,SMILES list, the feature with no SMILES left out by key", write)
        def read():
            pg.set_input_files("#unt-x-ecosar-file", str(tmp / "ecosar_result.csv"))
            pg.wait_for_selector("#unt-ecosar table", timeout=20000)
            s = pg.inner_text("#unt-ecosar")
            assert "QSAR predictions, not measurements" in s and "2 of 3 structures" in s, s
            rows = pg.evaluate("[...document.querySelectorAll('#unt-ecosar tbody tr')].map(r => [...r.children].map(c => c.textContent))")
            assert rows[0][:3] == ["POS:1", "2300", "900"] and rows[1][:3] == ["POS:2", "9.8", "1.7"] and len(rows) == 2, rows
            assert "no row of the table (1): s7" in s and "line 7 of the file: no number" in s and "line 12 of the file: no ID" in s, s
            with pg.expect_download() as d: pg.click("#unt-x-ecosar-save")
            t = Path(d.value.path()).read_text(encoding="utf-8").split("\n")
            assert d.value.suggested_filename.endswith("_ecosar.csv") and t[0].endswith(",ecosar_acute_mg_l_pred,ecosar_chronic_mg_l_pred,ecosar_provenance"), t[0]
            assert t[1].startswith("POS:1,") and ",2300,900,\"ECOSAR; QSAR prediction" in t[1] and t[3].startswith("POS:3,") and t[3].endswith(",,,"), t
        step("«ECOSAR results...»: predictions marked, rows left out, unmatched IDs, joined table with the _pred columns", read)
        def bad():
            (tmp / "bad.csv").write_text("a,b\n1,2\n"); pg.set_input_files("#unt-x-ecosar-file", str(tmp / "bad.csv"))
            pg.wait_for_function("document.querySelector('#unt-ecosar').textContent.endsWith('(error.ecosar.columns)')", timeout=20000)
            assert pg.inner_text("#unt-ecosar").startswith("The ECOSAR file lacks a needed column"), pg.inner_text("#unt-ecosar")
        step("a file that is not an ECOSAR result gives the engine's keyed error", bad)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
bad = [e for e in errs if not (isinstance(e, tuple) and "wasm-lib" in str(e[1]))]
print("  ", ("browser errors", "ok" if not bad else "FAIL " + str(bad[:3])))
ok = all(steps) and not bad
print("RESULT", "PASS" if ok else "FAIL"); sys.exit(0 if ok else 1)
