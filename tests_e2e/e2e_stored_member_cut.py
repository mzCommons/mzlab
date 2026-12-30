"""A stored member of a maker's sample that was cut short is told at the next start, its sample goes, and the folder given again takes back its role (rust-nativo.js shortDi).
Synthetic .D of tools/agilent_sintetico.py (invented numbers)."""
# covers: mzlab/web/rust-nativo.js, mzlab/web/rust-worker.js
import os, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
sys.path.insert(0, str(ROOT / "tools"))
import agilent_sintetico
D = Path(tempfile.mkdtemp(prefix="smc_"))
TOP = D / "serie"
agilent_sintetico.write(TOP, "uno.D", 120)
agilent_sintetico.write(TOP, "due.D", 120)
CUT = """async size => { const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab')).getDirectoryHandle('files');
  for await (const [n, h] of d.entries()) if (n.startsWith('nat~uno.D') && n.endsWith('MSScan.bin')) { const w = await h.createWritable({ keepExistingData: true }); await w.truncate(size < 0 ? Math.floor((await h.getFile()).size / 2) : size); await w.close(); return n; } }"""
IDLE = "typeof UPBUSY !== 'undefined' && UPBUSY === 0 && OPENNOW.busy() === 0"
ROWS = "ST.files.map(f => f.name).sort()"
ROLE = "(E.files.find(f => f.file === 'uno.mzML') || {}).role"
def started(pg, n):
    wait_for_js(pg, "window.qqReady === true", 60000); wait_for_js(pg, f"{IDLE} && ST.files.length === {n} && E.files.filter(f => !f.gone).length === {n}", 60000)
def case(size):
    r = Run(wd="/tmp/wd_stored_member_cut")
    try:
        with sync_playwright() as p:
            pg = r.page(p); wait_for_js(pg, "window.qqReady === true", 60000)
            pg.add_init_script("document.addEventListener('DOMContentLoaded', () => new MutationObserver(() => { const e = document.getElementById('rust-note'); if (e && !e.hidden) (window.__notes ||= new Set()).add(e.textContent); }).observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true }))")
            pg.set_input_files("#pickdir", str(TOP)); started(pg, 2)
            pg.evaluate("SAMPLES.apply([{ file: 'uno.mzML', role: 'qc' }]); uiSave(true)")
            wait_for_js(pg, "fetch('api/notebook').then(r => r.json()).then(n => JSON.stringify(n).includes('qc'))")
            app = pg.url; pg.goto(f"http://127.0.0.1:{r.port}/no-page"); assert pg.evaluate(CUT, size), "no member to cut"
            pg.goto(app); started(pg, 1)
            assert pg.evaluate(ROWS) == ["due.mzML"], pg.evaluate(ROWS)
            wait_for_js(pg, "(window.__notes || new Set()).size > 0", 10000)
            notes = pg.evaluate("[...window.__notes]"); assert any("uno.D" in n and "not complete" in n for n in notes), notes
            pg.set_input_files("#pickdir", str(TOP)); started(pg, 2)
            assert pg.evaluate(ROLE) == "qc", pg.evaluate(ROLE)
            assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
    finally:
        r.close()
case(-1)      # half of the member
case(0)       # nothing left of it
print("OK stored member cut")
