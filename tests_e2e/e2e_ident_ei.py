"""Libraries tab on a GC-MS (electron ionisation) full scan (LIB-EI-SEARCH-UI, #6342): searched with no precursor against the EI entries of the loaded libraries, ranked by
the Stein composite score, with an optional retention index; an LC full scan still asks for an MS2 spectrum. The library is made from a scan of the public GC-EI example."""
# covers: mzlab/web/ident-ei.js
import base64, json, math, struct, subprocess, sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
sys.path.insert(0, str(ROOT / "tests")); from cargo_util import cli_argv
step = steps = Steps()
def check_errors(errs):
    bad = [e for e in errs if "sandbox" not in e[1]]; assert not bad, bad[:5]
r = Run(port=8989, wd="/tmp/wd_identei")
D = synth("identei")
def ei(name, peaks, ri):
    return f"Name: {name}\nIonization: EI\nIon_mode: Positive\nRetentionIndex: {ri}\nNum Peaks: {len(peaks)}\n" + "\n".join(f"{m:.1f}\t{i:.1f}" for m, i in peaks) + "\n\n"
LC = "Name: LC entry\nPrecursorMZ: 300.1\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: 2\n80.0\t30\n120.0\t100\n\n"
ADD = "(async t => { await LIB.call('add', {file: new File([t[0]], t[1])}) })(%s)"
def alkane_mzml(path, at):
    """C8 to C14, one peak a step, C11 at `at` minutes: invented GC-EI spectra with the molecular ion, written as mzML."""
    step = min(0.5, at / 4)
    first, before = at - 3 * step, round(4 * step / 0.005)
    scans, spectra = before + round(5 * step / 0.005), []
    def arr(values, code, acc, name):
        b = base64.b64encode(struct.pack(f"<{len(values)}{code}", *values)).decode()
        return (f'<binaryDataArray encodedLength="{len(b)}"><cvParam cvRef="MS" accession="{"MS:1000523" if code == "d" else "MS:1000521"}" name="x"/>'
                f'<cvParam cvRef="MS" accession="MS:1000576" name="no compression"/><cvParam cvRef="MS" accession="{acc}" name="{name}"/><binary>{b}</binary></binaryDataArray>')
    for k in range(scans):
        rt = at + 0.005 * (k - before)      # a scan on the apex of C11
        n = min(max(round((rt - first) / step), 0), 6)
        h = 1e5 * math.exp(-(((rt - first - n * step) / (step / 25)) ** 2)) + 10
        ions = [(41.0, .3), (43.0, .9), (55.0, .2), (57.0, 1), (71.0, .6), (85.0, .4), (99.0, .1), (14.01565 * (8 + n) + 2.01565, .02)]
        spectra.append(f'<spectrum index="{k}" id="scan={k + 1}" defaultArrayLength="{len(ions)}"><cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="1"/>'
                       f'<cvParam cvRef="MS" accession="MS:1000130" name="positive scan"/><cvParam cvRef="MS" accession="MS:1000127" name="centroid spectrum"/>'
                       f'<scanList count="1"><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{rt:.5f}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/>'
                       f'<cvParam cvRef="MS" accession="MS:1000512" name="filter string" value="EI Scan"/></scan></scanList><binaryDataArrayList count="2">'
                       f'{arr([m for m, _ in ions], "d", "MS:1000514", "m/z array")}{arr([i * h for _, i in ions], "f", "MS:1000515", "intensity array")}</binaryDataArrayList></spectrum>')
    path.write_text('<?xml version="1.0" encoding="utf-8"?><mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><cvList count="1"><cv id="MS" fullName="PSI-MS" URI="x"/></cvList>'
                    f'<run id="r"><spectrumList count="{scans}">{"".join(spectra)}</spectrumList></run></mzML>')
    return path
RENDER = "IDP.render(document.querySelector('#hri-body'), E.panels.find(p => p.type === 'spec'), () => false)"
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 1300})
        load(pg, [ROOT / "mzlab/web/esempi/GC-EI.mzML"], 3000, 1); open_first(pg)
        pg.wait_for_function("E.panels.some(p => p.type === 'spec' && p._a && p._a.data && p._a.data[0] && p._a.data[0].d.mz.length)", timeout=30000)
        def heads(): return [x.strip() for x in pg.locator("#idn-res thead th").all_inner_texts()]
        def rows(): return [t.split("\n")[0] for t in pg.locator("#idn-res tbody tr th").all_inner_texts()]
        def scores(): return [float(x) for x in pg.locator("#idn-res tbody tr:first-child td.num").all_inner_texts()[:2]]
        def no_library():
            pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-ri-row", timeout=20000)
            t = " ".join(pg.inner_text("#hri-body").split()); assert "EI · RT" in t and "m/z" not in t.split("Search")[0], t
            assert pg.locator("#idn-chrom").count() == 0 and not pg.is_visible(".idn-mode")
        step("a GC-EI scan is accepted: EI line, retention index in place of the chromatography, no analog mode", no_library)
        def library_arrives():
            # the tab is open when the library comes (the window of the libraries): it lists it with no click and no new draw asked by the test
            assert pg.get_attribute("#idn-go", "aria-disabled") == "true"
            pg.evaluate(ADD % json.dumps([ei("Early one", [(43.1, 999.0), (57.1, 800.0), (71.1, 500.0), (85.1, 300.0)], 1000), "early.msp"]))
            pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
            pg.wait_for_function("document.querySelector('#idn-go').getAttribute('aria-disabled') === 'false'", timeout=5000)
            pg.evaluate("(async () => { for (const l of (await LIB.call('list')).libs) await LIB.call('remove', {id: l.id}); })()")
            pg.wait_for_function("!document.querySelector('#hri-body input[data-id]') && document.querySelector('#idn-go').getAttribute('aria-disabled') === 'true'", timeout=15000)
        step("a library that arrives while the tab is open can be searched at once, and one removed leaves the list", library_arrives)
        def search():
            pk = pg.evaluate("LIB.queryOf(E.panels.find(p => p.type === 'spec')).peaks"); assert len(pk) > 3, pk
            top = max(i for _, i in pk); near = [(m, i / top * 999) for m, i in pk]
            pg.evaluate(ADD % json.dumps([ei("Right one", near, 1200) + ei("Wrong one", [(m, 1000 - i + 1) for m, i in near[: len(near) // 2]], 900), "gc.msp"])); pg.evaluate(ADD % json.dumps([LC, "lc.msp"]))
            pg.evaluate(RENDER); pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
            on = dict(pg.evaluate("[...document.querySelectorAll('#hri-body input[data-id]')].map(c => [c.getAttribute('aria-label'), c.checked])")); assert on == {"gc": True, "lc": True}, on      # a library that states no technique is searched: the engine leaves its LC entries out
            pg.click("#idn-go"); pg.wait_for_selector("#idn-res tbody tr", timeout=20000)
            assert rows()[0] == "Right one" and "LC entry" not in rows(), rows()
            assert heads()[1].startswith("Score") and heads()[2] == "Reverse", heads()
            assert min(scores()) > 0.98, scores()
            assert "RI 1200" in pg.inner_text("#idn-res tbody") and "Δ" not in pg.inner_text("#idn-res tbody") and "null" not in pg.inner_text("#idn-res") and "NaN" not in pg.inner_text("#idn-res")
            assert json.loads(pg.evaluate("document.querySelector('#idn-mir').dataset.lines")) and pg.locator("#idn-loss").count() == 0 and pg.locator("#idn-lvl").count() == 0
        step("search: the entry of the same compound is first by the Stein score, no LC entry is listed", search)
        def index():
            pg.fill("#idn-ri", "1400"); pg.press("#idn-ri", "Tab"); pg.wait_for_function("+document.querySelector('#idn-res tbody tr td.num').innerText < 0.6", timeout=15000)
            line = pg.inner_text("#idn-res tbody tr:first-child .sub"); assert "RI 1200, Δ +200, score without RI" in line, line
            pg.fill("#idn-riw", "10"); pg.press("#idn-riw", "Tab"); pg.wait_for_function("!document.querySelector('#idn-res tbody tr')", timeout=15000)
            assert "No EI spectrum" in pg.inner_text("#idn-res") and pg.locator("#idn-steps").count() == 0
            pg.fill("#idn-ri", "x"); pg.press("#idn-ri", "Tab"); pg.wait_for_selector("#idn-res tbody tr", timeout=15000); assert pg.get_attribute("#idn-ri", "aria-invalid") == "true"
        step("the retention index lowers the score of a far entry, the window leaves it out, a text that is not a number is marked and ignored", index)
        def assign():
            pg.click("#idn-assign"); pg.wait_for_selector("#idn-asg-ok", timeout=10000)
        step("the candidate can be assigned, without a level", assign)
        def skipped():
            # the engine's half (a damaged .mzlib is dropped and named) is tested in crates/mzlab-lib: here its answer is given the field
            pg.evaluate("""() => { const c = LIB.call; window.__skip = {libraries: [1], entries: 3}; LIB.call = async (op, m) => { const r = await c.call(LIB, op, m); if (op === 'match' && r.text && window.__skip) { const d = JSON.parse(r.text); d.skipped = window.__skip; r.text = JSON.stringify(d); } return r; }; }""")
            pg.evaluate(RENDER); pg.wait_for_function("document.querySelector('#idn-go')?.getAttribute('aria-disabled') === 'false'"); pg.click("#idn-go"); pg.wait_for_selector("#idn-skip", timeout=15000)
            t = pg.inner_text("#idn-skip"); assert "damaged: lc." in t and "left out: 3." in t and "again" in t, t
            assert pg.get_attribute("#idn-skip", "role") == "status" and rows() == ["✓ Right one", "Wrong one"], rows()      # one assigned: entries with no accession are told apart by name
            pg.evaluate("window.__skip = null"); pg.click("#idn-go"); pg.wait_for_function("!document.querySelector('#idn-skip') && document.querySelector('#idn-res tbody tr')", timeout=15000)
        step("a damaged library is named above the candidates of the others; no line when nothing was skipped", skipped)
        def follows():
            # a click on the chromatogram moves the spectrum: the tab goes with it, so Search never reads the scan before
            old = pg.inner_text("#hri-body .idn-row")
            box = pg.evaluate("(() => { const q = E.panels.find(p => p.type !== 'spec' && p.el.offsetParent).el.querySelector('canvas').getBoundingClientRect(); return [q.x + q.width * .8, q.y + q.height * .5]; })()")
            pg.mouse.click(*box)
            pg.wait_for_function(f"document.querySelector('#hri-body .idn-row')?.innerText !== {json.dumps(old)}", timeout=15000)
        step("the tab follows a click on another point of the chromatogram", follows)
        def lc_scan():
            load(pg, [D / "B_FullMass-t0.mzML"], 3000, 2); pg.evaluate("soloFile(E.files.find(f => /FullMass/.test(f.file)))")
            pg.wait_for_function("E.panels.some(p => p.type === 'spec' && p._a && p._a.data && p._a.data[0] && /FullMass/.test(p._a.data[0].f.file))", timeout=30000)
            pg.evaluate(RENDER)
            pg.wait_for_function("document.querySelector('#hri-body').innerText.includes('Choose a cell with an MS2 spectrum')", timeout=15000)
            assert pg.get_attribute("#idn-go", "aria-disabled") == "true"
        step("an LC full scan still asks for an MS2 spectrum", lc_scan)
        def thermo():
            # the same run with the filters a Thermo GC writes: EI is not the first word
            t = (ROOT / "mzlab/web/esempi/GC-EI.mzML").read_text().replace('name="filter string" value="EI scan"', 'name="filter string" value="+ c EI Full ms [35.0000-600.0000]"')
            f = D / "thermo_gc.mzML"; f.write_text(t); load(pg, [f], 3000, 3); pg.evaluate("soloFile(E.files.find(f => /thermo_gc/.test(f.file)))")
            pg.wait_for_function("E.panels.some(p => p.type === 'spec' && p._a && p._a.data && p._a.data[0] && /thermo_gc/.test(p._a.data[0].f.file))", timeout=30000)
            pg.wait_for_function("EI_FILES.any()", timeout=15000); pg.evaluate("BARRA.setTab('idn')"); pg.evaluate(RENDER); pg.wait_for_selector("#idn-ri-row", timeout=15000)
            assert "0.5" in pg.inner_text("#hri-body") or pg.locator("#hri-body [title*='0.5 Da']").count(), pg.inner_text("#hri-body")
        step("a GC-MS file whose filter is «+ c EI Full ms» is searched as EI, fragments within 0.5 Da", thermo)
        def msconvert():
            # the same run without scan filters, as MSConvert writes it: the source of the header says EI
            t = re.sub(r'\s*<cvParam[^>]*name="filter string"[^>]*/>', "", (ROOT / "mzlab/web/esempi/GC-EI.mzML").read_text()); assert "MS:1000389" in t and "filter string" not in t
            f = D / "plain_gc.mzML"; f.write_text(t); load(pg, [f], 3000, 4)
            assert pg.evaluate("EI_FILES.ask(E.files.find(f => /plain_gc/.test(f.file)).k)") is True
            assert pg.evaluate("EI_FILES.ask(E.files.find(f => !/gc/i.test(f.file)).k)") is False
        step("a GC-MS file without scan filters is known by the source of its header", msconvert)
        def alkanes():
            # a standard of n-alkanes (invented spectra) gives the index of the scan searched and the column RI of the integrations
            rt = pg.evaluate("LIB.queryOf(E.panels.find(p => p.type === 'spec')).rt")
            run = alkane_mzml(D / "alkanes.mzML", rt)
            load(pg, [run], 3000, 5); pg.evaluate("soloFile(E.files.find(f => /GC-EI/.test(f.file)))")
            pg.wait_for_function("E.panels.some(p => p.type === 'spec' && p._a && p._a.data && p._a.data[0] && /GC-EI/.test(p._a.data[0].f.file))", timeout=30000)
            pg.evaluate("BARRA.setTab('idn')"); pg.evaluate(RENDER); pg.wait_for_selector("#idn-alk", timeout=20000)
            k = pg.evaluate("String(E.files.find(f => /alkanes/.test(f.file)).k)")
            assert pg.input_value("#idn-alk") == "" and pg.get_attribute("label[for=idn-alk]", "title")
            pg.select_option("#idn-alk", k)
            pg.wait_for_function("/7 n-alkanes, C8 to C14/.test(document.querySelector('#idn-alk-msg')?.textContent || '')", timeout=30000)
            # the site's ri-ladder/1 is the bytes of the command line
            site = pg.evaluate("k => fetch('api/riladder?k=' + k).then(r => r.text())", k)
            cli = subprocess.run(cli_argv("peak", "alkanes", str(run)), capture_output=True, text=True, check=True, cwd=ROOT).stdout
            assert cli == site + "\n", (site[:300], cli[:300])
            pg.fill("#idn-ri", ""); pg.press("#idn-ri", "Tab"); pg.fill("#idn-riw", ""); pg.press("#idn-riw", "Tab")
            pg.click("#idn-go"); pg.wait_for_function("/Index of this peak: 1100\\.0/.test(document.querySelector('#idn-alk-msg')?.textContent || '')", timeout=30000)
            pg.select_option("#idn-alk", "")
            pg.wait_for_function("!document.querySelector('#idn-alk-msg')?.textContent", timeout=15000)
        step("an alkane run is chosen: its series is named, the search takes the index of the scan from it, none without it", alkanes)
        step("no page or console error", lambda: check_errors(r.errs))
finally:
    r.close()
for n, s in steps: print(("ok   " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else ": " + s))
sys.exit(0 if len(steps) == 12 and all(s == "ok" for _, s in steps) else 1)
