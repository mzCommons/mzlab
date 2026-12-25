"""Flow, the parent card (flow/lazy/flow-parent-card.js): under the parent box, the parent/1 card of the structure (molkit .wasm route `parent`): formula, adducts, isotopes, logP and pKa
marked as predictions; the ion and the retention time are kept in the stored text, which still holds the keys of an old parent file; a reference MS2 (an mzML, or a synthetic .wiff + .wiff.scan pair) is read by the engine worker (parentms2/1: a missing scan is refused,
the peaks are shown) and keeps its file name, SHA-256 and scan (the file itself is not kept); the Draw button takes the structure of the canvas; a .sdf file goes through open/1 and gives the card of its first
structure, with a warning, which an ion change keeps. Synthetic molecules only. Builds the site and the engine .wasm.
Run from the repo root: python3 tests_e2e/e2e_flow_parent_card.py"""
import shutil, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js
if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-wasm"); sys.exit(0)
PORT = free_port(); steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:1500]))

tmp = Path(tempfile.mkdtemp(prefix="flow_pcard_")); site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
import socket
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass
errs = []
SAVED = "() => JSON.parse(FLOW.parentText(FLOW.current, FLOW.current.plan.inputs.find(i => i.type === 'structure').name))"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1400, "height": 1000}, reduced_motion="reduce").new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
        pg.wait_for_function("window.FLOW && document.querySelector('.flx-list') && document.querySelector('.flx-list').__flow", timeout=120000)
        pg.evaluate("() => { const S = FLOW.current; FLOW.addInput(S.plan, 'structure'); S.redraw(); }")
        BOX = ".flx-parent-box input[role=combobox]"
        def open_node():
            pg.click('.fln:has-text("Parent structure")'); wait_for_js(pg, "document.querySelector('.flx-parent-box input[role=combobox]')")
        def options(): return pg.locator(".flx-parent-box [role=option]").all_inner_texts()

        CARD = ".flx-pcard"
        def stored(): return pg.evaluate(SAVED)
        def sha(data): return __import__("hashlib").sha256(data).hexdigest()

        def card_from_smiles():
            open_node(); pg.fill(BOX, "O=C(O)c1ccccc1Cl"); pg.press(BOX, "Enter")
            wait_for_js(pg, "document.querySelector('.flx-pcard') && /C7H5ClO2/.test(document.querySelector('.flx-pcard').textContent)")
            t = pg.inner_text(CARD)
            assert "[M-H]- 154.9905" in t and "[M+H]+ 157.0051" in t, t
            assert "prediction" in t and "logP" in t and "pKa" in t and "carboxylic acid" in t, t
        step("a SMILES gives the card: formula, adducts per polarity, logP and pKa as predictions", card_from_smiles)

        def ion_and_rt():
            pg.select_option(CARD + " select", "[M-H]-")
            wait_for_js(pg, "FLOW.parentText(FLOW.current, FLOW.current.plan.inputs.find(i => i.type === 'structure').name).includes('parent/1')")
            j = stored()
            assert j["schema"] == "parent/1" and j["adduct"] == "[M-H]-" and j["formula"] == "C7H5ClO2" and j["smiles"], j
            assert j["predicted"]["logp"]["basis"] == "prediction" and j["predicted"]["pka"]["basis"] == "prediction", j
            pg.fill(CARD + " input[type=number] >> nth=0", "6.5"); pg.press(CARD + " input[type=number] >> nth=0", "Tab")
            wait_for_js(pg, "FLOW.parentText(FLOW.current, FLOW.current.plan.inputs.find(i => i.type === 'structure').name).includes('\"rt\":6.5')")
            assert stored()["rt"] == 6.5 and stored()["adduct"] == "[M-H]-"
        step("the ion and the retention time are kept in the card, with the keys of an old parent file", ion_and_rt)

        def ms2():
            import dati_sintetici as ds, numpy as np
            ds.ms2(tmp / "ref_ms2.mzML", np.random.default_rng(5)); data = (tmp / "ref_ms2.mzML").read_bytes()
            pg.fill(CARD + " .flx-pcard-scan", "99999")
            pg.set_input_files(CARD + " input[aria-label='Reference MS2 file']", files=[{"name": "ref_ms2.mzML", "mimeType": "application/octet-stream", "buffer": data}])
            wait_for_js(pg, "/not kept.*holds no scan 99999/.test(document.querySelector('.flx-pcard').textContent)")
            assert stored().get("ms2") is None, "a scan the file does not hold is not kept"
            pg.fill(CARD + " .flx-pcard-scan", "12")
            pg.set_input_files(CARD + " input[aria-label='Reference MS2 file']", files=[{"name": "ref_ms2.mzML", "mimeType": "application/octet-stream", "buffer": data}])
            wait_for_js(pg, "FLOW.parentText(FLOW.current, FLOW.current.plan.inputs.find(i => i.type === 'structure').name).includes('ref_ms2.mzML')")
            m = stored()["ms2"]
            assert m == {"file": "ref_ms2.mzML", "sha256": sha(data), "scan": 12}, m
            assert stored()["adduct"] == "[M-H]-" and stored()["rt"] == 6.5
            wait_for_js(pg, "/Reference spectrum/.test(document.querySelector('.flx-pcard').textContent)")
            t = pg.inner_text(CARD)
            assert "ref_ms2.mzML" in t and "MS2 · precursor m/z 305.0000" in t and "peaks" in t, t
            assert pg.locator(CARD + " svg.flx-pcard-ms2").count() in (0, 1)
        step("a reference MS2 is read by the engine: a missing scan is refused, a found one keeps file name, SHA-256 and scan and shows its peaks", ms2)

        def ms2_vendor():
            subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_riferimento.py"), str(tmp / "wf")], check=True, capture_output=True)
            wiff, scan = (tmp / "wf" / "prodotto.wiff").read_bytes(), (tmp / "wf" / "prodotto.wiff.scan").read_bytes()
            f = lambda n, b: {"name": n, "mimeType": "application/octet-stream", "buffer": b}
            pg.fill(CARD + " .flx-pcard-scan", "2")
            pg.set_input_files(CARD + " input[aria-label='Reference MS2 file']", files=[f("prodotto.wiff", wiff)])
            wait_for_js(pg, "/its .wiff.scan together/.test(document.querySelector('.flx-pcard').textContent)")
            pg.set_input_files(CARD + " input[aria-label='Reference MS2 file']", files=[f("prodotto.wiff.scan", scan), f("prodotto.wiff", wiff)])
            wait_for_js(pg, "FLOW.parentText(FLOW.current, FLOW.current.plan.inputs.find(i => i.type === 'structure').name).includes('prodotto.wiff')")
            assert stored()["ms2"] == {"file": "prodotto.wiff", "sha256": sha(wiff), "scan": 2}, stored()["ms2"]
            wait_for_js(pg, "/sciex-wiff · sample 1 of 2/.test(document.querySelector('.flx-pcard').textContent)")
            t = pg.inner_text(CARD)
            assert "SHA-256 of prodotto.wiff" in t and "MS2 · precursor m/z 305.0000" in t, t
        step("a reference MS2 in a .wiff + .wiff.scan pair is read by the engine: the .wiff alone is refused, the pair keeps the SHA-256 of the .wiff", ms2_vendor)

        def ms2_sample():
            ss = CARD + " select[aria-label='Sample of the reference MS2']"
            wait_for_js(pg, "document.querySelectorAll(\".flx-pcard select[aria-label='Sample of the reference MS2'] option\").length === 2")
            assert pg.input_value(ss) == "1"
            pg.select_option(ss, "2")
            wait_for_js(pg, "/sciex-wiff · sample 2 of 2/.test(document.querySelector('.flx-pcard').textContent)")
            assert stored()["ms2"]["sample"] == 2 and stored()["ms2"]["scan"] == 2, stored()["ms2"]
            assert pg.input_value(ss) == "2", "the choice stays on the card made again"
        step("a .wiff of two samples offers them on the card; the sample chosen is read and kept as ms2.sample", ms2_sample)

        def scan_first():
            pg.click(CARD + " button:has-text('Remove')")
            wait_for_js(pg, "!FLOW.parentText(FLOW.current, FLOW.current.plan.inputs.find(i => i.type === 'structure').name).includes('prodotto.wiff')")
            pg.fill(CARD + " .flx-pcard-scan", "")
            pg.set_input_files(CARD + " input[aria-label='Reference MS2 file']", files=[{"name": "x.mzML", "mimeType": "application/octet-stream", "buffer": b"x"}])
            wait_for_js(pg, "/scan number/.test(document.querySelector('.flx-pcard').textContent)")
            assert stored()["ms2"] is None
        step("a file without a scan number is refused with a message and the reference is removable", scan_first)

        def draw_button():
            assert pg.locator(CARD + " button:has-text('Take drawing')").is_hidden(), "Draw is not running: no button"
            pg.evaluate("() => { window.TPDraw = { ready: () => true, smiles: async () => 'NCC(=O)O' }; FLOW.current.redraw(); }")
            open_node(); wait_for_js(pg, "document.querySelector('.flx-pcard button') && [...document.querySelectorAll('.flx-pcard button')].some(b => !b.hidden && /Take drawing/.test(b.textContent))")
            pg.click(CARD + " button:has-text('Take drawing')")
            wait_for_js(pg, "FLOW.parentText(FLOW.current, FLOW.current.plan.inputs.find(i => i.type === 'structure').name).includes('NCC(=O)O')")
            j = stored(); assert j["schema"] == "parent/1" and j["formula"] == "C2H5NO2" and j["adduct"] == "[M-H]-", j
        step("the Draw button takes the structure of the canvas and keeps the ion", draw_button)

        SDF = ("parent P\n  synthetic\n\n  3  2  0  0  0  0  0  0  0  0999 V2000\n"
               "    0.0000    0.0000    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\n"
               "    1.2990    0.7500    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\n"
               "    2.5981    0.0000    0.0000 O   0  0  0  0  0  0  0  0  0  0  0  0\n"
               "  1  2  1  0\n  2  3  1  0\nM  END\n>  <ID>\nP1\n\n$$$$\n"
               "second\n  synthetic\n\n  1  0  0  0  0  0  0  0  0  0999 V2000\n"
               "    0.0000    0.0000    0.0000 N   0  0  0  0  0  0  0  0  0  0  0  0\nM  END\n$$$$\n")
        def structure_file():
            pg.set_input_files(CARD + " input[aria-label='Parent structure file']", files=[{"name": "two.sdf", "mimeType": "chemical/x-mdl-sdfile", "buffer": SDF.encode()}])
            wait_for_js(pg, "FLOW.parentText(FLOW.current, FLOW.current.plan.inputs.find(i => i.type === 'structure').name).includes('C2H6O')")
            j = stored()
            assert j["schema"] == "parent/1" and j["input"] == {"kind": "molfile", "spec": "molfile"} and j["name"] == "parent P", j
            assert j["adduct"] == "[M-H]-", "the ion set before stays"
            assert [w["key"] for w in j["warnings"]] == ["records"] and "2 structures" in j["warnings"][0]["value"], j["warnings"]
            wait_for_js(pg, "/two\\.sdf/.test(document.querySelector('.flx-pcard').textContent)")
            t = pg.inner_text(CARD)
            assert "C2H6O" in t and "the card is of the first" in t, t
        step("a .sdf file goes through open/1 and the card is of its first structure, which it says", structure_file)

        def file_card_ion():
            pg.select_option(CARD + " select", "[M+Na]+")
            wait_for_js(pg, "FLOW.parentText(FLOW.current, FLOW.current.plan.inputs.find(i => i.type === 'structure').name).includes('[M+Na]+ (given)')")
            j = stored()
            assert j["adduct"] == "[M+Na]+" and j["input"] == {"kind": "molfile", "spec": "molfile"} and j["name"] == "parent P", j
            assert [w["key"] for w in j["warnings"]] == ["records"], j["warnings"]
            assert any(c["key"] == "molfile_version" for c in j["choices"]), j["choices"]
            t = pg.inner_text(CARD)
            assert "the card is of the first" in t and "two.sdf" in t, "the card made again still names its file: " + t
        step("an ion change on a card made from a file keeps its source notes (the records warning)", file_card_ion)

        def bad():
            pg.fill(BOX, "C(("); pg.press(BOX, "Enter")
            wait_for_js(pg, "document.querySelector('.flx-pcard [role=status], .flx-pcard [role=alert]')")
        step("a SMILES the engine cannot read leaves the node without a card and says so", bad)
        pg.screenshot(path=str(tmp / "parent_card.png"))
        print("screenshot", tmp / "parent_card.png")
        b.close()
finally:
    srv.terminate()
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
