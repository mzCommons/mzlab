# e2e_sequence: a Thermo sequence file (.sld) makes no sample row and opens no window: it gives the «Order» column of the sample table (from the lazy .wasm `sequence`), with no
# sequence the order is that of acquisition; the Method window says where a run sits; a file that is not a sequence says so. Needs the site: tools/prepara_sito.py
import base64, os, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
SLD = ROOT / "crates" / "mzlab-cli" / "tests" / "data" / "sequence" / "synthetic-v66.sld"
fixture = tempfile.TemporaryDirectory(prefix="sequence_")
JUNK = Path(fixture.name) / "not_a_sequence.sld"
JUNK.write_bytes(b"this is not a sequence file")
RUN = next((ROOT / "mzlab" / "web" / "esempi").glob("FullScan-0min*.mzML*"))
def named(folder, name):
    folder.mkdir(exist_ok=True); p = folder / name; p.write_bytes(RUN.read_bytes()); return p
# the names of the three rows of the synthetic sequence, given in another order
RUNS = [str(named(Path(fixture.name) / "runs", n)) for n in ("sample_a.mzML", "blank_001.mzML", "std_010.mzML")]
FOLDER = Path(fixture.name) / "batch"
for n in ("sample_a.mzML", "mix_200ppb.mzML"):
    named(FOLDER, n)
(FOLDER / SLD.name).write_bytes(SLD.read_bytes())
TIMES = [str(next((ROOT / "mzlab" / "web" / "esempi").glob(f"FullScan-{n}min*.mzML*"))) for n in (10, 0)]
def drop(pg, path):
    """Drop the file on the page the way a user does: a DataTransfer with the File, a drop event on the body."""
    data = base64.b64encode(Path(path).read_bytes()).decode()
    pg.evaluate("""([name, b64]) => { const dt = new DataTransfer(); dt.items.add(new File([Uint8Array.from(atob(b64), c => c.charCodeAt(0))], name));
      for (const ty of ['dragenter', 'dragover', 'drop']) document.body.dispatchEvent(new DragEvent(ty, { bubbles: true, cancelable: true, dataTransfer: dt })); }""", [Path(path).name, data])
r = Run(port=8847, wd="/tmp/wd_sequence")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-feat/" in q.url else None)
        def shut():
            if pg.locator("#bigdlg[open], #askdlg[open]").count():
                pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#bigdlg[open], #askdlg[open]')")
        def clean():
            shut(); pg.evaluate("removeAllFiles(); SEQUENCES.clear()")
        def cells():
            return pg.evaluate("[...document.querySelectorAll('#flist tbody tr')].filter(r => r.querySelector('[data-ord]')).map(r => [r.querySelector('.ldname').title, r.querySelector('[data-ord]').textContent])")
        def places(want):
            wait_for_js(pg, "!UPBUSY")
            pg.wait_for_function("want => { const got = Object.fromEntries([...document.querySelectorAll('#flist tbody tr')].filter(r => r.querySelector('[data-ord]')).map(r => [r.querySelector('.ldname').title, r.querySelector('[data-ord]').textContent])); return Object.entries(want).every(([k, v]) => got[k] === v); }", arg=want, timeout=90000)
        def alone():
            drop(pg, SLD)
            pg.wait_for_selector("text=Sequence kept", timeout=90000)
            assert pg.evaluate("ST.files.length") == 0 and pg.locator("#bigdlg[open], #askdlg[open]").count() == 0
            assert pg.locator("#seqtab").count() == 0
        step("a sequence alone says to load its runs, with no window and no button", alone)
        def column():
            pg.set_input_files("#pick", RUNS)
            wait_for_js(pg, "ST.files.length === 3 && !UPBUSY")
            pg.click("#samptab")
            places({"blank_001.mzML": "1", "std_010.mzML": "2", "sample_a.mzML": "3"})
            assert "synthetic-v66.sld" in pg.get_attribute("#flist td[data-ord]", "title")
        step("the runs get their row of the sequence in the Order column", column)
        def sort():
            pg.click('#flist [data-colsort="order"]')
            wait_for_js(pg, "[...document.querySelectorAll('#flist td[data-ord]')].map(x => x.textContent).join() === '1,2,3'")
            pg.click('#flist [data-colsort="order"]')
            wait_for_js(pg, "[...document.querySelectorAll('#flist td[data-ord]')].map(x => x.textContent).join() === '3,2,1'")
        step("the column sorts the table both ways", sort)
        step("the module search, which reads the sequence, was loaded and no route missed", lambda: (
            None if any(u.split("wasm-feat/")[1].split(".")[0].split("/")[0] == "search" for u in asked) and pg.evaluate("(window.MZLAB_LR_MISS||[]).length") == 0 else (_ for _ in ()).throw(AssertionError(asked))))
        def method():
            shut()
            pg.click("#np-method")
            pg.wait_for_selector("#bigdlg[open] #bigbody th:text-is('Sequence')", timeout=90000)
            t = pg.inner_text("#bigbody")
            assert "synthetic-v66.sld" in t and "of 3" in t, t[-1500:]
        step("the Method window says where the run sits in the sequence", method)
        def junk():
            shut(); drop(pg, JUNK)
            pg.wait_for_selector("#askdlg[open]", timeout=60000)
            assert "not a sequence" in pg.inner_text("#askdlg")
        step("a file that is not a sequence says so", junk)
        def times():
            clean(); pg.set_input_files("#pick", TIMES)
            wait_for_js(pg, "ST.files.length === 2 && !UPBUSY")
            places({Path(TIMES[1]).name: "1", Path(TIMES[0]).name: "2"})
            assert "acquisition" in pg.get_attribute("#flist td[data-ord]", "title")
        step("with no sequence the order is that of acquisition", times)
        def folder():
            clean(); pg.set_input_files("#pickdir", str(FOLDER))
            wait_for_js(pg, "!UPBUSY && E.files.some(f => !f.gone && f.file.startsWith('mix_200ppb'))")
            places({"sample_a.mzML": "3", "mix_200ppb.mzML": ""})
            assert pg.locator("#bigdlg[open], #askdlg[open]").count() == 0, "no window when the sequence comes with runs"
            assert pg.evaluate("E.files.filter(f => !f.gone && f.file.startsWith('mix_200ppb')).map(f => f.conc)")[0] == 0.2
        step("in a folder the sequence fills the column, and a standard named with its concentration comes with it", folder)
        pg.screenshot(path="/tmp/table.png")
finally:
    fixture.cleanup()
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
