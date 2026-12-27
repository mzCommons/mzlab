"""Open-data exports from an HR MS2 spectrum: right-click menu → MassBank record (dialog with checks, download) and SIRIUS 6 .ms; nothing in low resolution."""
# covers: mzlab/web/fair.js, tests/test_fair.py
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
D = synth("fair")
S2 = "E.panels.find(p=>p.dda!=null)"
TRIO = "(()=>{const c=E.panels.find(p=>p.type==='chrom'&&p.tab==='full'),s1=E.panels.find(p=>p.type==='spec'&&p.link===c.id);return {c,s1}})()"
def bar_of(pg, expr, id):
    """The #pbar button `id` of the panel given by the JS expression `expr` (selects it first)."""
    pg.evaluate(f"(() => {{ document.querySelectorAll('[data-e2e-pick]').forEach(x => x.removeAttribute('data-e2e-pick')); ({expr}).el.setAttribute('data-e2e-pick', '1'); }})()")
    return bar_loc(pg, ".pnl[data-e2e-pick]", id)
r = Run(wd="/tmp/wdfair")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1500, "height": 1400})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2); ready(pg)
        pg.evaluate("(async()=>{const t=" + TRIO + ";const D=await DDA.get(t.s1.k);await DDA.selectMs2(" + S2 + ",D.sid[3])})()"); pg.wait_for_timeout(2500)
        def open_dl():
            # the MassBank record and the SIRIUS file are in the download menu of the panel (download: true in fair.js), not in the right-click menu
            pg.evaluate("(()=>{const s=" + S2 + ";s.el.scrollIntoView({block:'center'})})()")
            bar_of(pg, S2, "dl").click()
            pg.wait_for_timeout(400)
        def menu():
            open_dl()
            t = pg.inner_text("#ctx"); assert "MassBank record" in t and "SIRIUS 6" in t, t
            pg.keyboard.press("Escape")
        step("HR MS2: the download menu of the panel offers the MassBank record and the SIRIUS file", menu)
        def refuse():
            open_dl(); pg.click("#ctx >> text=MassBank record"); pg.wait_for_selector("#fairdlg[open]")
            pg.fill("#fa-name", "Test compound"); pg.click("#fa-go"); pg.wait_for_timeout(400)
            t = pg.inner_text("#fa-msg"); assert "SMILES" in t and "InChIKey" in t and "authors" in t.lower(), t        # nothing is downloaded with fields missing
        step("MassBank dialog: missing fields are listed and block the download", refuse)
        def record():
            pg.fill("#fa-smiles", "Cn1cnc2c1c(=O)n(C)c(=O)n2C"); pg.dispatch_event("#fa-smiles", "change"); pg.wait_for_function("document.querySelector('#fa-calc').textContent.includes('C8H10N4O2')", timeout=30000)
            pg.fill("#fa-ik", "RYYVLZVUVIJVGH-UHFFFAOYSA-N"); pg.fill("#fa-contrib", "Prova_Lab"); pg.fill("#fa-authors", "A. Autore"); pg.fill("#fa-instr", "Exploris"); pg.fill("#fa-itype", "LC-ESI-ITFT")
            try:
                with pg.expect_download(timeout=8000) as dl:
                    pg.click("#fa-go")
            except Exception:
                raise AssertionError("no download: " + pg.inner_text("#fa-msg"))
            txt = open(dl.value.path(), encoding="utf-8").read(); print(txt[:400])
            assert txt.startswith("ACCESSION: MSBNK-Prova_Lab-") and txt.rstrip().endswith("//") and "CH$FORMULA: C8H10N4O2" in txt and "LICENSE: CC BY" in txt and "AC$MASS_SPECTROMETRY: MS_TYPE MS2" in txt, txt[:300]
            n = int(txt.split("PK$NUM_PEAK: ")[1].split("\n")[0]); assert n > 0 and txt.count("\n  ") == n, n
            assert not pg.evaluate("document.querySelector('#fairdlg').open")
        step("MassBank record: downloaded with the compound, the spectrum and the licence", record)
        def sirius():
            open_dl(); pg.click("#ctx >> text=SIRIUS 6"); pg.wait_for_selector("#fairdlg[open]")
            with pg.expect_download() as dl:
                pg.click("#fa-go")
            txt = open(dl.value.path(), encoding="utf-8").read(); print(txt[:300])
            assert ">compound" in txt and ">parentmass" in txt and ">ionization [M+H]+" in txt and ("\n>collision" in txt or "\n>ms2" in txt), txt[:300]
            ms1 = txt.split("\n>ms1\n")[1].split("\n>")[0].split("\n")      # the isotope pattern of the parent scan, around the precursor
            prec = float(txt.split(">parentmass ")[1].split("\n")[0]); assert all(prec - 1.5 <= float(x.split()[0]) <= prec + 7 for x in ms1 if x), ms1[:5]
        step("SIRIUS: .ms with parent mass, ionisation, MS1 and MS2", sirius)
        def send():
            open_dl(); pg.click("#ctx >> text=SIRIUS 6"); pg.wait_for_selector("#fairdlg[open]")
            assert not pg.locator("#ctx >> text=Send to SIRIUS").count()
            b = pg.locator("#fa-send"); assert b.is_disabled() and "desktop app" in b.get_attribute("title"), b.get_attribute("title")
            pg.click("#fa-x")
            # the app: the same dialog hands the text of the file to the engine. The page is the app only while the dialog is drawn (this server has no engine of the app); its answer is played here, first a refusal
            pg.evaluate("""() => { const opt = WORKFLOW.engineExportOptions; window._sent = []; window.MZLAB_DESKTOP = true;
              window._back = () => { delete window.MZLAB_DESKTOP; WORKFLOW.engineExportOptions = opt; };
              WORKFLOW.engineExportOptions = async a => { window.MZLAB_DESKTOP = false; try { return await opt(a); } finally { window.MZLAB_DESKTOP = true; } };
              WORKFLOW.engineCall = async (_, op, msg) => { _sent.push([op, msg.ms]); if (_sent.length === 1) throw I18N.err({ error: "", error_key: "err.sirius.closed", params: {} }); return { project: "mzLab", features: [{}], skipped: [] }; }; }""")
            # the app has an entry of its own in the menu: the same dialog, with the focus on Send
            try:
                open_dl(); pg.click("#ctx >> text=Send to SIRIUS"); pg.wait_for_selector("#fairdlg[open]")
                pg.wait_for_function("document.activeElement.id === 'fa-send'", timeout=5000)
            finally: pg.evaluate("_back()")
            pg.click("#fa-send"); pg.wait_for_function("document.querySelector('#fa-msg').textContent.includes('SIRIUS is not open')", timeout=5000)
            assert pg.evaluate("document.querySelector('#fairdlg').open") and pg.locator("#fa-send").is_enabled()
            pg.click("#fa-send"); pg.wait_for_function("!document.querySelector('#fairdlg').open", timeout=5000)
            op, text = pg.evaluate("_sent[1]"); assert op == "sirius" and "\n>compound" in text and "\n>ms1" in text, text[:200]
        step("SIRIUS: Send is grey on the site; in the app it hands over the text, keeps the dialog on an error", send)
        def lr():
            assert pg.evaluate("WORKFLOW.engineExport('massbank', {lr: true}, {mz: [], it: []}).then(d => d.errors[0].key)") == "err.export.lr"
        step("low resolution: the engine refuses the record", lr)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
