"""A stored copy that was cut short while its index stayed whole says so on its row after a reload, keeps its role, and the original given again clears the warning (rust-worker.js storedCut).
Synthetic files only."""
# covers: mzlab/web/rust-worker.js, mzlab/web/lr.js, mzlab/web/lista-file.js
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import misura_lista_molti as mlm
CUT = ("async name => { const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab')).getDirectoryHandle('files'), h = await d.getFileHandle(name), w = await h.createWritable({ keepExistingData: true });"
       " await w.truncate(128); await w.close(); }")
CHIPS = "[...document.querySelectorAll('#flst .fl:not(.pr)')].map(r => r.querySelector('.ftag[data-partial]')?.textContent || '')"
ROLE = "n => (E.files.find(f => f.file === n) || {}).role"
def started(pg, n):
    wait_for_js(pg, "window.qqReady === true", 60000); wait_for_js(pg, f"UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.filter(f => !f.gone).length === {n}", 30000)
r = Run(wd="/tmp/wd_stored_copy_cut")
files = mlm.small_files(Path("/tmp/wd_stored_copy_cut_in"), 3); names = [os.path.basename(f) for f in files]
try:
    with sync_playwright() as p:
        pg = r.page(p)
        wait_for_js(pg, "window.qqReady === true", 60000)
        pg.set_input_files("#pick", files); started(pg, 3)
        pg.evaluate("n => { SAMPLES.apply([{ file: n, role: 'qc' }]); uiSave(true); }", names[1])
        saved = "fetch('api/notebook').then(r => r.json()).then(n => JSON.stringify(n).includes('qc'))"
        wait_for_js(pg, saved)
        pg.reload(); started(pg, 3)
        assert pg.evaluate(CHIPS) == ["", "", ""], f"intact copies: {pg.evaluate(CHIPS)}"
        role = pg.evaluate(ROLE, names[1])
        app = pg.url; pg.goto(f"http://127.0.0.1:{r.port}/no-page"); pg.evaluate(CUT, names[1]); pg.goto(app); started(pg, 3)      # cut from a page without the engine: it holds no handle on the copy
        assert pg.evaluate(CHIPS) == ["", "Damaged", ""], f"cut copy: {pg.evaluate(CHIPS)}"
        tip = pg.locator("#flst .ftag[data-partial]").get_attribute("title")
        assert "Add the original file again" in tip, tip
        assert pg.evaluate(ROLE, names[1]) == role, (role, pg.evaluate(ROLE, names[1]))
        other = Path(files[1]).parent / "other" / names[1]; other.parent.mkdir(exist_ok=True); other.write_bytes(Path(files[1]).read_bytes() + b"\n")
        pg.set_input_files("#pick", [str(other)]); started(pg, 4)      # another file of the same name does not take the row
        assert pg.evaluate(CHIPS) == ["", "Damaged", "", ""] and pg.evaluate(ROLE, names[1]) == role, pg.evaluate(CHIPS)
        pg.set_input_files("#pick", [files[1]]); wait_for_js(pg, f"UPBUSY === 0 && OPENNOW.busy() === 0 && JSON.stringify({CHIPS}) === '[\"\",\"\",\"\",\"\"]'", 30000)
        assert pg.evaluate(ROLE, names[1]) == role, "role after the file was given again"
        assert pg.evaluate("E.files.map(f => f.file)")[:3] == names and pg.evaluate("ST.files.length") == 4, "the file given again takes its own row"
        pg.reload(); started(pg, 4)
        assert pg.evaluate(CHIPS) == ["", "", "", ""], f"after the file was given again: {pg.evaluate(CHIPS)}"
        assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
        print("OK stored copy cut")
finally:
    r.close()
