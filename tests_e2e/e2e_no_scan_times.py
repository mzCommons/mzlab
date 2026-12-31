# covers: mzlab/web/banco-file.js, mzlab/web/banco-scans.js
# e2e_no_scan_times: an mzML whose scans state no retention time shows no number in its place (chart, map, spectrum header, scan list, file tab) and says so in one
# sentence; a file where only some scans lack it opens with those scans counted as damaged (#7480); an mzXML without `retentionTime`, read by the module, says the same (#8545). Synthetic (tools/mzml_msconvert_synthetic.py), no laboratory data.
import base64, json, os, re, shutil, struct, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
sys.path.insert(0, str(ROOT / "tools"))
import mzml_msconvert_synthetic as gen
TIME = re.compile(r'\s*<cvParam[^>]*accession="MS:1000016"[^>]*/>')
step = steps = Steps()
def ask(pg, q): return json.loads(pg.evaluate("q => fetch(q).then(r => r.text())", q))
def timeless(pg):
    said = pg.evaluate("I18N.t('msg.noTimes')")
    def chart():
        pg.wait_for_function("t => document.querySelector('.pnl .eh-go')?.textContent === t", arg=said, timeout=20000)
        assert pg.evaluate("ST.files[0].scans") == 24 and pg.evaluate("CONVROWS.rows[0].missing") == 0
    step("the chromatogram panel says in one sentence that the file has no times, and nothing counts as damaged", chart)
    def no_number():
        pg.wait_for_function("E.panels.some(p => p.type === 'spec' && p._a)", timeout=20000)
        text = pg.evaluate("document.body.innerText")
        assert not re.search(r"NaN|\d\s*min\b", text), text[:300]
        assert pg.evaluate("window.__times || []") == [], "a time was shown while the file opened"
        assert set(ask(pg, "api/scanlist?k=0&level=1")["rt"]) == {None}
        assert ask(pg, "api/fileinfo?k=0")["rt"] == [None, None]
    step("no time is shown beside the spectrum, and the routes give null", no_number)
    def drawn_against_time():
        pg.evaluate("addPanel('map', {}); addPanel('xic', { traces: [{ id: 1, mz: 200, label: 'a' }], tol: 0.5 })")
        pg.wait_for_function("t => [...document.querySelectorAll('.pnl .eh-go')].filter(e => e.textContent === t).length === 3", arg=said, timeout=20000)
    step("the map and the XIC say the same", drawn_against_time)
    def tables():
        pg.evaluate("Promise.all([import('./static/banco-file.js'), loadScript('m:banco-scans.js')])")
        html = pg.evaluate("async () => (await import('./static/banco-file.js')).fileHtml(await (await fetch('api/fileinfo?k=0')).json())")
        assert pg.evaluate("I18N.t('warn.file.noTimes')") in html and "0.00" not in html, html[:300]
        cells = pg.evaluate("""async () => { const b = document.createElement('div'); b.style.cssText = 'height:300px'; document.body.append(b);
          BENCH_SCANS.render(b, await (await fetch('api/scanlist?k=0&level=1')).json(), null, false, () => {});
          const c = [...b.querySelectorAll('tbody tr')].map(r => r.cells[1].textContent); b.remove(); return c; }""")
        assert cells and set(cells) == {""}, cells
    step("the file tab says it and the scan list leaves the time empty", tables)
    walk(pg)
SHOWN = "(() => { const p = E.panels.find(p => p.type === 'spec'), d = p._a?.data[0].d; return d && [d.scans, d.sid, d.mz.length, p.sid ?? null]; })()"
def walk(pg):
    def on(sid):
        pg.wait_for_function(f"([s]) => {{ const d = {SHOWN}; return d && d[0] === 1 && d[1] === s; }}", arg=[sid], timeout=15000)
        got = pg.evaluate("(() => { const d = E.panels.find(p => p.type === 'spec')._a.data[0].d; return [d.mz, d.y0 || d.y]; })()")
        want = ask(pg, f"api/spectrum?k=0&rt0=-0.0001&rt1=0.0001&level=1&sid={sid}")
        assert got == [want["mz"], want["y"]], (sid, got[0][:3], want["mz"][:3])
    row = lambda i: pg.locator("#hri-list tbody tr").nth(i)
    sids = ask(pg, "api/scanlist?k=0&level=1")["sid"]
    def click():
        pg.evaluate("setActive(E.panels.find(p => p.type === 'chrom')); BARRA.show('lst')")
        row(0).wait_for(timeout=15000)
        for i in (0, 2, 1):
            row(i).click(); on(sids[i])
            assert row(i).get_attribute("aria-selected") == "true"
    step("a click on a row of the scan list opens that scan", click)
    def arrows():
        pg.evaluate("document.activeElement?.blur()")
        pg.keyboard.press("ArrowRight"); on(sids[2])
        pg.keyboard.press("ArrowLeft"); on(sids[1])
        pg.evaluate("setActive(E.panels.find(p => p.type === 'spec'))")
        pg.keyboard.press("ArrowLeft"); on(sids[0]); pg.keyboard.press("ArrowLeft"); on(sids[0])
        pg.keyboard.press("ArrowRight"); on(sids[1])
    step("the arrow keys move from scan to scan and stop at the first", arrows)
    def header():
        pg.evaluate("BARRA.show('hdr')")
        def says(sid): pg.wait_for_function("no => document.querySelector('#hri-body .v')?.textContent === no", arg=str(ask(pg, f"api/scaninfo?k=0&sid={sid}")["no"]), timeout=15000)
        says(sids[1]); pg.keyboard.press("ArrowRight"); on(sids[2]); says(sids[2]); pg.keyboard.press("ArrowLeft"); on(sids[1]); says(sids[1])
        assert not re.search(r"NaN|RT \(min\)", pg.locator("#hri-body").inner_text())
        pg.evaluate("BARRA.show('lst')"); pg.wait_for_function("document.querySelectorAll('#hri-list tr[aria-selected=true]').length === 1", timeout=15000)
        assert row(1).get_attribute("aria-selected") == "true"
    step("the header tab and the list follow the scan on screen", header)
    def saved():
        kept = pg.evaluate("panelRec(E.panels.find(p => p.type === 'spec')).sid")
        assert kept == sids[1], kept
        pg.reload(); pg.wait_for_function("UPBUSY === 0 && E.files.some(f => !f._pre && !f.gone)", timeout=120000); on(sids[1])
    step("the session keeps the scan", saved)
def gap(pg):
    def counted():
        row = pg.evaluate("[CONVROWS.rows[0].missing, CONVROWS.rows[0].note]")
        assert row == [2, "conv.row.damaged"], row
        assert not pg.evaluate("E.files[0].no_times")
        pg.wait_for_function("E.panels.some(p => p.type === 'chrom' && p._a && p._a.sr.length) && !document.querySelector('.pnl .eh-go')", timeout=20000)
    step("two scans without a time in a file that has times count as damaged, and the chromatogram is drawn", counted)
def module(pg):
    said = pg.evaluate("I18N.t('msg.noTimes')")
    def told():
        assert pg.evaluate("E.files[0].no_times") is True
        pg.wait_for_function("t => document.querySelector('.pnl .eh-go')?.textContent === t", arg=said, timeout=20000)
        assert ask(pg, "api/scanlist?k=0&level=1")["rt"] == [None] * 3
    step("an mzXML without times says it too: the mark crosses from the module that reads the file", told)
def mzxml():
    peaks = base64.b64encode(struct.pack(">6d", 100.5, 10, 200.5, 20, 300.5, 30)).decode()
    scan = '<scan num="%d" msLevel="1" polarity="+" scanType="Full" centroided="1" peaksCount="3"><peaks precision="64" byteOrder="network" contentType="m/z-int" compressionType="none" compressedLen="0">' + peaks + "</peaks></scan>"
    return '<?xml version="1.0"?>\n<mzXML xmlns="http://sashimi.sourceforge.net/schema_revision/mzXML_3.2"><msRun scanCount="3">' + "".join(scan % (i + 1) for i in range(3)) + "</msRun></mzXML>\n"
def run():
    d = tempfile.mkdtemp(prefix="notime_")
    try:
        whole = os.path.join(d, "whole.mzML")
        gen.scrivi(whole, scans=24, peaks1=8, peaks2=4, variante="senza_wrapper")
        text = open(whole, encoding="utf-8").read(); n = len(TIME.findall(text)); assert n >= 6, n
        k = iter(range(n))
        files = {"none": TIME.sub("", text), "gap": TIME.sub(lambda m: "" if next(k) in (1, 3) else m.group(0), text), "module": mzxml()}
        for port, (name, check) in enumerate((("none", timeless), ("gap", gap), ("module", module)), 8895):
            f = os.path.join(d, name + (".mzXML" if name == "module" else ".mzML")); open(f, "w", encoding="utf-8").write(files[name])
            r = Run(port=port, wd=f"/tmp/wd_notime_{port}")
            try:
                with sync_playwright() as p:
                    pg = r.page(p)
                    pg.evaluate("new MutationObserver(() => document.querySelectorAll('.rtl').forEach(e => { if (e.textContent) (window.__times ||= []).push(e.textContent); })).observe(document.body, { childList: true, subtree: true, characterData: true })")
                    pg.set_input_files("#pick", [f])
                    pg.wait_for_function("UPBUSY === 0 && ST.files.length > 0 && E.files.some(f => !f._pre)", timeout=120000)
                    check(pg)
            finally: r.close()
    finally: shutil.rmtree(d, ignore_errors=True)
run()
print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
