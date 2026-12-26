"""Runs with no mass spectra on the built site: a gas chromatograph with an FID, an HPLC with a UV detector. They open by themselves on the trace of their detector, one after the other with a
click in the list, beside runs of a mass spectrometer of either resolution, and they are there again after a reload. Invented data. Run from the repo root: python3 tests_e2e/e2e_traces_only.py"""
# covers: mzlab/web/open-now.js, mzlab/web/open-now-raro.js, mzlab/web/esperimenti.js, mzlab/web/tabs.js, mzlab/web/canali.js, mzlab/web/lr-sessione.js, mzlab/web/lr.js, mzlab/web/tipo-file.js
import base64, math, os, shutil, struct, sys, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

step = steps = Steps()
D = Path(tempfile.mkdtemp(prefix="traces_only_"))
COUNTS, AU, PA = "MS:1000131\" unitName=\"number of detector counts", "UO:0000269\" unitName=\"absorbance unit", "UO:0000110\" unitName=\"pascal"


def arr(v, term):
    b = base64.b64encode(struct.pack(f"<{len(v)}d", *v)).decode()
    return f'<binaryDataArray encodedLength="{len(b)}"><cvParam cvRef="MS" accession="MS:1000523" name="64-bit float"/><cvParam cvRef="MS" accession="MS:1000576" name="no compression"/>{term}<binary>{b}</binary></binaryDataArray>'


def trace(i, name, kind, unit, apex):
    """One `<chromatogram>` of 600 points: a flat line at 10 with one peak at `apex` minutes."""
    t = [k * 0.02 for k in range(600)]
    y = [10 + 500 * math.exp(-((x - apex) / 0.1) ** 2) for x in t]
    return (f'<chromatogram index="{i}" id="{name}" defaultArrayLength="600"><cvParam cvRef="MS" accession="{kind}" name="x"/><binaryDataArrayList count="2">'
            + arr(t, '<cvParam cvRef="MS" accession="MS:1000595" name="time array" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/>')
            + arr(y, f'<cvParam cvRef="MS" accession="MS:1000515" name="intensity array" unitCvRef="{unit[:2]}" unitAccession="{unit}"/>') + "</binaryDataArrayList></chromatogram>")


def uv(i, apex):
    """One UV spectrum of 40 wavelengths, its maximum at 260 nm, highest at `apex` minutes."""
    t, nm = i * 0.1, [200 + 4 * k for k in range(40)]
    y = [(1 + 90 * math.exp(-((t - apex) / 0.2) ** 2)) * math.exp(-((w - 260) / 15) ** 2) for w in nm]
    return (f'<spectrum index="{i}" id="scan={i + 1}" defaultArrayLength="40"><cvParam cvRef="MS" accession="MS:1000806" name="absorption spectrum"/><scanList count="1"><scan>'
            f'<cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{t:.2f}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/></scan></scanList><binaryDataArrayList count="2">'
            + arr(nm, '<cvParam cvRef="MS" accession="MS:1000617" name="wavelength array" unitCvRef="UO" unitAccession="UO:0000018" unitName="nanometer"/>')
            + arr(y, f'<cvParam cvRef="MS" accession="MS:1000515" name="intensity array" unitCvRef="UO" unitAccession="{AU}"/>') + "</binaryDataArrayList></spectrum>")


def mzml(name, *traces, spectra=()):
    p = D / name
    sp = f'<spectrumList count="{len(spectra)}" defaultDataProcessingRef="d">{"".join(spectra)}</spectrumList>' if spectra else ""
    p.write_text('<?xml version="1.0"?><mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><run id="r">'
                 f'{sp}<chromatogramList count="{len(traces)}" defaultDataProcessingRef="d">{"".join(traces)}</chromatogramList></run></mzML>')
    return str(p)


FID_A = mzml("gc_a.mzML", trace(0, "Front FID", "MS:1000626", COUNTS, 3))
FID_B = mzml("gc_b.mzML", trace(0, "Back FID", "MS:1000626", COUNTS, 5))
UV = mzml("lc_uv.mzML", trace(0, "Pump", "MS:1003019", PA, 1), trace(1, "UV 254 nm", "MS:1000812", AU, 7), spectra=[uv(i, 7) for i in range(120)])
EX = ROOT / "mzlab" / "web" / "esempi"
LOW, HIGH = str(EX / "FullScan-0min.mzML"), str(EX / "HRMS-0min.mzML")
# the lines drawn in the panels of the gas chromatographs or of the UV: [name of the file, time of the highest point]
DRAWN = """t => E.panels.filter(p => p.type === 'chrom' && p.tab === 'trace' && (p.kind === 'pda') === (t === 'uv') && p.cv.offsetHeight > 100).flatMap(p => (p._a?.sr || []).map(s => [s.name, +s.x[s.y.indexOf(Math.max(...s.y))].toFixed(1)]))"""


def drawn(pg, tab, want):
    wait_for_js(pg, f"JSON.stringify(({DRAWN})('{tab}')) === JSON.stringify({want!r})", timeout=20000)


def add(pg, paths, n):
    pg.set_input_files("#pick", paths)
    wait_for_js(pg, f"UPBUSY === 0 && new Set(E.files.map(f => f.file.split('#')[0])).size === {n}", timeout=90000)


def show(pg, name):
    k = pg.evaluate("n => E.files.find(f => f.file === n).k", name)
    while pg.locator("#flst .fgh .chv[aria-expanded=false]").count() and not pg.is_visible(f"#flst .fl .nm[data-k='{k}']"): pg.click("#flst .fgh .chv[aria-expanded=false] >> nth=0")
    pg.click(f"#flst .fl .nm[data-k='{k}']")


r = Run(port=free_port(), wd="/tmp/wd_traces_only")
try:
    with sync_playwright() as p:
        pg = r.page(p)

        def alone():
            add(pg, [FID_A], 1)
            drawn(pg, "gc", [["gc_a", 3]])
            assert pg.evaluate("[E.panels.length, E.panels[0].kind]") == [1, "an:Front FID"]
        step("an FID run opens by itself on the trace of its detector", alone)

        def others():
            add(pg, [FID_B, UV], 3)
            show(pg, "gc_b.mzML"); drawn(pg, "gc", [["gc_a", 3], ["gc_b", 5]])
            show(pg, "lc_uv.mzML"); drawn(pg, "uv", [["lc_uv", 7]])
            assert pg.evaluate("E.panels.map(q => [q.tab, q.kind])") == [["trace", "an:Front FID"], ["trace", "an:Back FID"], ["trace", "pda"]]
        step("a click opens another one, each detector in its own chart, and a UV run on its UV, not on the pressure of the pump", others)

        def peak():
            box = pg.evaluate("(() => { const c = E.panels.find(q => q.kind === 'pda').cv; c.scrollIntoView({ block: 'center' }); const b = c.getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()")
            pg.mouse.dblclick(*box); wait_for_js(pg, "E.panels.some(q => q.type === 'spec' && q.uv)")
            assert not pg.evaluate("E.panels.some(q => q.type === 'spec' && !q.uv)"), "a mass spectrum of a file with no scans"
            pg.evaluate("E.panels.filter(q => q.uv).forEach(q => closePanel(q))")
        step("a double click on the UV opens the UV spectrum, never a mass spectrum", peak)

        def arrows():
            pg.evaluate("(() => { const q = E.panels.find(x => x.kind === 'pda'); setActive(q); q.cur = 7; stepScan(q, 1); })()")
            assert 7 < pg.evaluate("E.panels.find(x => x.kind === 'pda').cur") < 7.2
        step("an arrow moves the cursor to the next point of the trace", arrows)

        def matrix():
            wait_for_js(pg, "!document.querySelector('#np-map').dataset.why"); pg.click("#np-map")
            wait_for_js(pg, "E.panels.some(q => q.type === 'map' && q.mapKind === 'pda' && q.tab === 'trace')"); pg.evaluate("E.panels.filter(q => q.type === 'map').forEach(q => closePanel(q))")
        step("the map button draws the map of the diode array", matrix)

        def high():
            add(pg, [HIGH], 4)
            assert pg.evaluate("ST.files.every(f => f.use)"), pg.evaluate("ST.files.map(f => [f.name, f.use])")
            pg.set_input_files("#pick", [LOW]); wait_for_js(pg, "UPBUSY === 0 && ST.files.length === 5 && OPENNOW.busy() === 0", timeout=60000)
            assert pg.evaluate("ST.files.filter(f => !f.use).map(f => f.name)") == ["FullScan-0min.mzML"], "the low resolution run waits, as before"
        step("a high-resolution run joins them; a low-resolution one is then set aside", high)

        def both():
            show(pg, "HRMS-0min.mzML#MS1"); wait_for_js(pg, "E.panels.some(q => q.type === 'spec' && q.tab === 'full') && E.panels.some(q => q.type === 'chrom' && q.tab === 'full' && q._a?.sr?.length)", timeout=30000)
            drawn(pg, "gc", [["gc_a", 3], ["gc_b", 5]])
            ys = pg.evaluate("E.panels.map(q => [q.y, q.y + q.h]).sort((a, b) => a[0] - b[0])"); assert all(a[1] <= b[0] for a, b in zip(ys, ys[1:])), ys
        step("the high-resolution run gets its own chart and spectrum under theirs", both)

        def hide():
            k = pg.evaluate("E.files.find(f => f.file === 'gc_b.mzML').k"); pg.click(f"#flst .fl[data-k='{k}'] input")
            drawn(pg, "gc", [["gc_a", 3]]); assert pg.evaluate("E.panels.filter(q => q.tab === 'trace').length") == 2
            pg.click(f"#flst .fl[data-k='{k}'] input"); drawn(pg, "gc", [["gc_a", 3], ["gc_b", 5]])
        step("a run unticked takes its chart away, ticked again it is back", hide)

        def menu():
            types = pg.evaluate("ST.files.map(f => [f.kind, /<select/.test(expCell(f))])")
            assert sorted(types) == [["full", True], ["ms2", False], ["trace", False], ["trace", False], ["trace", False]], types
            assert pg.evaluate("TIPOF.KINDS") == ["full", "ms2", "mrm", "infusion"]
        step("the experiment of a trace is not a choice in the table", menu)

        def again():
            pg.evaluate("uiSave(true)"); wait_for_js(pg, "nbLast === JSON.stringify(NB)")
            pg.reload(); wait_for_js(pg, "typeof E !== 'undefined' && E.files.length >= 4", timeout=60000)
            drawn(pg, "gc", [["gc_a", 3], ["gc_b", 5]]); drawn(pg, "uv", [["lc_uv", 7]])
        step("they are there again after a reload", again)
finally:
    r.close(); r.report(); shutil.rmtree(D, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
