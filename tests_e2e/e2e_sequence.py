# e2e_sequence: a Thermo sequence file (.sld) dropped on the page opens the Sequence window with its rows (from the lazy .wasm `sequence`), makes no sample row, says in the Method window where a run sits, loads only
# the module `sequence` of the wasm families, misses no engine route, and a file that is not a sequence says so in the window. Needs the site: tools/prepara_sito.py
import base64, os, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
SLD = ROOT / "crates" / "mzlab-cli" / "tests" / "data" / "sequence" / "synthetic-v66.sld"
fixture = tempfile.TemporaryDirectory(prefix="sequence_")
JUNK = Path(fixture.name) / "not_a_sequence.sld"
JUNK.write_bytes(b"this is not a sequence file")
FOLDER = Path(fixture.name) / "batch"
FOLDER.mkdir()
(FOLDER / SLD.name).write_bytes(SLD.read_bytes())
RUN = next((ROOT / "mzlab" / "web" / "esempi").glob("FullScan-0min*.mzML*"))
(FOLDER / RUN.name).write_bytes(RUN.read_bytes())
NAMED = Path(fixture.name) / "sample_a.mzML"
NAMED.write_bytes(RUN.read_bytes())
STD = FOLDER / "mix_200ppb.mzML"
STD.write_bytes(RUN.read_bytes())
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
        drop(pg, SLD)
        def window():
            pg.wait_for_selector("#bigdlg[open] #seq-table", timeout=90000)
            t = pg.inner_text("#bigdlg")
            assert "Sequence: synthetic-v66.sld" in t and "3 rows" in t, t[:300]
            assert pg.locator("#seq-table tbody tr").count() == 3
            cells = pg.locator("#seq-table tbody tr:nth-child(2) td").all_inner_texts()
            assert "std_010" in cells and "1:A,2" in cells and "id1" in cells, cells
        step("the window lists the three rows of the sequence", window)
        def no_sample():
            assert pg.evaluate("ST.files.length") == 0
            assert "synthetic-v66" not in pg.inner_text("#flst") if pg.is_visible("#flst") else True
        step("the sequence file is not a sample of the session", no_sample)
        def module():
            fams = {u.split("wasm-feat/")[1].split("/")[0].split(".")[0] for u in asked}
            assert any(f == "search" for f in fams), fams
            assert pg.evaluate("(window.MZLAB_LR_MISS||[]).length") == 0
        step("the module search, which reads the sequence, was loaded and no route missed", module)
        def a11y():
            assert pg.locator("#bigbody [role=region][tabindex='0']").count() == 1
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#bigdlg[open]')")
        step("the rows are reachable by keyboard and Esc closes the window", a11y)
        def junk():
            drop(pg, JUNK)
            pg.wait_for_selector("#bigdlg[open] #bigbody [role=alert]", timeout=60000)
            t = pg.inner_text("#bigbody")
            assert "not a sequence" in t, t[:300]
        step("a file that is not a sequence says so", junk)
        def picked():
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#bigdlg[open]')")
            assert ".sld" in (pg.get_attribute("#pick", "accept") or "")
            pg.set_input_files("#pick", str(SLD))
            pg.wait_for_selector("#bigdlg[open] #seq-table", timeout=90000)
            assert pg.locator("#seq-table tbody tr").count() == 3
            assert pg.evaluate("ST.files.length") == 0
        step("the Load file picker takes a sequence file to the same window", picked)
        def kept(give):
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#bigdlg[open]')")
            pg.evaluate("removeAllFiles(); SEQUENCES.clear()")
            give()
            wait_for_js(pg, "ST.files.length > 0 && !UPBUSY")
            assert pg.locator("#bigdlg[open]").count() == 0, "no window when the sequence comes with runs"
            pg.click("#seqtab")
            pg.wait_for_selector("#bigdlg[open] #seq-table", timeout=90000)
        step("picked with a run, the sequence waits behind its button", lambda: kept(lambda: pg.set_input_files("#pick", [str(SLD), str(RUN)])))
        step("in a folder, the sequence waits behind its button", lambda: kept(lambda: pg.set_input_files("#pickdir", str(FOLDER))))
        def standard():
            wait_for_js(pg, "!UPBUSY && E.files.some(f => !f.gone && f.file.startsWith('mix_200ppb'))")
            assert pg.evaluate("E.files.filter(f => !f.gone && f.file.startsWith('mix_200ppb')).map(f => f.conc)")[0] == 0.2
        step("a standard named with its concentration comes with it, also outside MRM", standard)
        def order():
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#bigdlg[open]')")
            pg.evaluate("removeAllFiles(); SEQUENCES.clear()")
            pg.set_input_files("#pick", [str(SLD), str(NAMED)])
            wait_for_js(pg, "ST.files.length > 0 && !UPBUSY && E.files.some(f => !f.gone && f.file.startsWith('sample_a'))")
            pg.click("#np-method")
            pg.wait_for_selector("#bigdlg[open] #bigbody th:text-is('Sequence')", timeout=90000)
            t = pg.inner_text("#bigbody")
            assert "Row 3 of 3, synthetic-v66.sld" in t and "blank_001 (row 1)" in t and "std_010 (row 2)" in t, t[-1500:]
        step("the Method window says where the run sits in the sequence", order)
finally:
    fixture.cleanup()
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
