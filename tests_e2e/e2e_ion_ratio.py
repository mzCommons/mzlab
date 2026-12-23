"""Ion ratio in the card «Manual integrations» (synthetic MRM mzML, no laboratory data): two standards with the qualifier at half of the quantifier, a sample on
the same ratio and one far off. The switch «Ion ratio» adds the four columns of the engine, the verdict of the historic 2002/657 band is Pass for the sample on the
ratio and Fail for the other, the standards are the files the sample table calls std (the roles go to the engine), and the table is the bytes of `mzlab-cli
peak table --columns ionratio --roles`. Needs the site and the .wasm (python3 tools/prepara_sito.py) and cargo for the CLI.
Run from the repo root: python3 tests_e2e/e2e_ion_ratio.py"""
# covers: mzlab/web/integrazioni-manuali.js, mzlab/web/integrazioni-ir.js, mzlab/web/integrazioni-campione.js, mzlab/web/rust-bridge-info.js, crates/mzlab-core/src/manint_ionratio.rs
import base64, json, shutil, struct, subprocess, sys, os, tempfile, math
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from cli_cmd import cli_command

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

if not shutil.which("cargo"):
    print("SKIP cargo is needed for mzlab-cli peak table"); sys.exit(0)
D = Path(tempfile.mkdtemp(prefix="ionratio_"))
CLI = cli_command()
cli = lambda *a: subprocess.run(CLI + [str(x) for x in a], cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout
throw = lambda m: (_ for _ in ()).throw(AssertionError(m))
need = lambda c, m: c or throw(m)

T = [i * 0.05 for i in range(120)]
b64 = lambda v: base64.b64encode(struct.pack("<%dd" % len(v), *v)).decode()
def arr(acc, v):
    return f'<binaryDataArray encodedLength="1"><cvParam accession="MS:1000523" name="64-bit float"/><cvParam accession="{acc}" name="x"/><binary>{b64(v)}</binary></binaryDataArray>'
def mzml(name, quant, qual):
    peak = lambda h: [50.0 + h * math.exp(-(((t - 3.0) / 0.15) ** 2)) for t in T]
    chrom = lambda i, q3, y: (f'<chromatogram index="{i}" id="SRM SIC Q1=300.1 Q3={q3} CE=20 sample=1" defaultArrayLength="{len(T)}"><cvParam accession="MS:1001473" name="x"/>'
                              f'<binaryDataArrayList count="2">{arr("MS:1000595", T)}{arr("MS:1000515", y)}</binaryDataArrayList></chromatogram>')
    (D / name).write_text(f'<mzML><run><chromatogramList count="2">{chrom(0, 100.1, peak(quant))}{chrom(1, 200.1, peak(qual))}</chromatogramList></run></mzML>')
FILES = [("std1.mzML", 1.0e4, 5.0e3), ("std2.mzML", 2.0e4, 1.0e4), ("ok.mzML", 1.5e4, 7.5e3), ("off.mzML", 1.5e4, 1.2e4)]
for f in FILES: mzml(*f)

ROWS = "[...document.querySelectorAll('#manint tbody tr')].map(r => [...r.children].map(c => c.textContent))"
HEADS = "[...document.querySelectorAll('#manint thead th')].map(c => c.textContent)"
r = Run(port=8895, wd="/tmp/wd_ion_ratio")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [D / f[0] for f in FILES]); pg.click("text=Load data"); ready(pg); wait_for_js(pg, "E.files.length >= 4", timeout=120000)
        open_first(pg)
        pg.click("#np-mrm"); wait_for_js(pg, "E.panels.some(p => p.type === 'mrm' && p._a)", timeout=60000)
        pg.evaluate("(() => { E.browse = false; E.files.forEach(f => { f.vis = true; }); const p = E.panels.find(q => q.type === 'mrm'); p.tr = ''; draw(p); })()")
        wait_for_js(pg, "(() => { const p = E.panels.find(q => q.type === 'mrm' && q._a); return !!p && new Set(p._a.sr.map(s => s.k)).size === E.files.length; })()", timeout=60000)
        INTEG = """([name, tr, a, b]) => { const p = E.panels.find(q => q.type === 'mrm' && q._a);
          const f = E.files.find(x => x.file.startsWith(name + '.')); const s = p._a.sr.filter(x => x.k === f.k)[tr]; addInt(p, s, a, b, false); }"""
        # one window per transition on the first standard: the engine applies it to the other files
        for tr in (0, 1): pg.evaluate(INTEG, ["std1", tr, 2.5, 3.5])
        try: wait_for_js(pg, "document.querySelectorAll('#manint tbody tr').length === 8", timeout=60000)
        except Exception: throw("rows: " + json.dumps(pg.evaluate(ROWS)) + " ints " + str(pg.evaluate("E.panels.map(p => (p.ints||[]).length)")) + " files " + str(pg.evaluate("E.files.map(f => f.file)")))
        def off_by_default():
            need("ion_ratio" not in pg.evaluate("MANINT.state().csv.split('\\n')[0]"), "the group is a switch, off by default")
        step("the ion-ratio columns are off until the switch is on", off_by_default)
        pg.check('#manint input[data-opt=ir]')
        wait_for_js(pg, "MANINT.state().csv.split('\\n')[0].includes('ion_ratio_eu')", timeout=60000)
        wait_for_js(pg, "document.querySelectorAll('#manint tbody tr').length === 8", timeout=60000)
        def verdicts():
            heads, rows = pg.evaluate(HEADS), pg.evaluate(ROWS)
            lab = lambda k: pg.evaluate("k => I18N.t(k)", k)
            need(lab("canali.manint.h.irEu") in heads and lab("canali.manint.h.ir") in heads, heads)
            i, j = heads.index(lab("canali.manint.h.irEu")), heads.index(lab("canali.manint.h.sample"))
            got = {x[j]: x[i] for x in rows if x[i]}
            need(got == {"std1": lab("canali.manint.ir.pass"), "std2": lab("canali.manint.ir.pass"), "ok": lab("canali.manint.ir.pass"), "off": lab("canali.manint.ir.fail")}, got)
        step("a sample on the ratio of the standards passes the historic band, the one far off fails", verdicts)
        def verdicts40():
            heads, rows = pg.evaluate(HEADS), pg.evaluate(ROWS)
            lab = lambda k: pg.evaluate("k => I18N.t(k)", k)
            need(lab("canali.manint.h.ir40") in heads, heads)
            i, j = heads.index(lab("canali.manint.h.ir40")), heads.index(lab("canali.manint.h.sample"))
            got = {x[j]: x[i] for x in rows if x[i]}
            need(got.get("ok") == lab("canali.manint.ir.pass") and got.get("off") == lab("canali.manint.ir.fail"), got)
        step("the separate +-40 % check of 2021/808 has its own column", verdicts40)
        def parity():
            st = pg.evaluate("MANINT.state()")
            order = [n[:-5] for n in st["names"]]
            w = D / "windows.json"; w.write_text(st["windows"])
            roles = D / "roles.json"; roles.write_text(json.dumps({"std1": "std", "std2": "std", "ok": "sample", "off": "sample"}))
            kinds = pg.evaluate("E.files.map(f => SAMPLES_DOC.kindOf(f))")
            need(kinds[:2] == ["std", "std"] and kinds[2:] == ["sample", "sample"], kinds)
            files = [D / f"{n}.mzML" for n in order]
            tm = D / "times.json"; tm.write_text(json.dumps(st["times"]))      # the time points the page shows
            c = cli("peak", "table", *files, "--windows", w, "--times", tm, "--columns", "ionratio", "--roles", roles)
            need(st["csv"] == c, "the table is the bytes of mzlab-cli peak table: " + str([(a, b) for a, b in zip(st["csv"].split("\n"), c.split("\n")) if a != b][:2]))
        step("the table is the bytes of mzlab-cli peak table --columns ionratio --roles", parity)
        def restore_ratio():
            before = pg.evaluate("MANINT.state().csv")
            need("ion_ratio_ref" in before and "ion_ratio_tol" in before and "fail" in before, "missing failing control")
            pg.evaluate("uiSave(true)")
            pg.reload()
            wait_for_js(pg, "window.qqReady && E.files.length === 4 && window.MANINT && MANINT.state().csv.split('\\n').length >= 9", timeout=60000)
            need(pg.locator('#manint input[data-opt=ir]').is_checked(), "ion ratio switched off after reopening")
            need(pg.evaluate("MANINT.state().csv") == before, "reopening changed the exported table")
            verdicts()
            verdicts40()
        step("saved ion ratio, reference, tolerances and verdicts survive a reload byte for byte", restore_ratio)
        def concentration():
            # the amount of the standards of the sample table: in the card and in its Excel sheet, not in the engine's CSV
            conc = pg.evaluate("I18N.t('canali.manint.h.conc')")
            pg.evaluate("(() => { E.files.forEach(f => { f.conc = null; }); document.dispatchEvent(new Event('filelist')); })()")
            wait_for_js(pg, f"!{HEADS}.includes({json.dumps(conc)})", timeout=20000)      # no column while no standard has an amount
            csv = pg.evaluate("MANINT.state().csv")
            pg.evaluate("(() => { E.files.filter(x => x.file.startsWith('std')).forEach((f, i) => { f.conc = i + 1.5; f.cunit = 'mg/L'; }); document.dispatchEvent(new Event('filelist')); })()")
            wait_for_js(pg, f"{HEADS}.includes({json.dumps(conc)})", timeout=20000)
            heads, rows = pg.evaluate(HEADS), pg.evaluate(ROWS)
            i, j = heads.index(conc), heads.index(pg.evaluate("I18N.t('canali.manint.h.sample')"))
            need({x[j]: x[i] for x in rows} == {"std1": "1.5 mg/L", "std2": "2.5 mg/L", "ok": "", "off": ""}, rows)
            need(pg.evaluate("MANINT.state().csv") == csv, "the CSV stays the one of the engine")
            pg.evaluate("(() => { window._sheets = null; window._dlx = window.dlx; window.dlx = (n, s) => { window._sheets = s; }; })()")
            pg.click("#manint [data-xlsx]"); wait_for_js(pg, "!!window._sheets", timeout=20000)
            head = pg.evaluate("window._sheets[0].head"); k = head.index(conc)
            need(sorted({row[k] for row in pg.evaluate("window._sheets[0].rows")}) == ["", "1.5 mg/L", "2.5 mg/L"], head)
            pg.evaluate("(() => { window.dlx = window._dlx; })()")
        step("the concentration of the standards is a column of the card and of the Excel sheet", concentration)
        def role_change():
            # a standard turned into a sample leaves one standard: the verdicts still come, from the one left
            pg.evaluate("(() => { const f = E.files.find(x => x.file.startsWith('std2.')); f.role = 'sample'; document.dispatchEvent(new Event('filelist')); MANINT.sync(); })()")
            wait_for_js(pg, "MANINT.state().csv.includes('pass')", timeout=60000)
        step("the roles of the sample table decide which files are the standards", role_change)
        def older():
            # Keep the fixture without this field through the pagehide flush.
            pg.evaluate("""async () => { uiSave(true); delete NB.ui.ionRatio; await nbSave(true); window.QQ_RESETTING = true; }""")
            pg.reload()
            wait_for_js(pg, "document.querySelector('#toast-container')?.textContent.includes('did not save the ion ratio')", timeout=60000)
            wait_for_js(pg, "window.MANINT && MANINT.state().csv.split('\\n').length >= 9", timeout=60000)
            need(not pg.locator('#manint input[data-opt=ir]').is_checked(), "an old notebook has no saved switch")
            pg.evaluate("uiSave(true)")
            need(pg.evaluate("NB.ui.ionRatio === false"), "explicit off must be saved")
        step("old integrated MRM sessions warn that the ion ratio setting is unknown", older)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
sys.exit(1 if any(s.startswith("FAIL") for _, s in steps) else 0)
