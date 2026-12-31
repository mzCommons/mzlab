"""Folder pointed at and remembered (cartella-puntata.js), synthetic files, dev server. showDirectoryPicker is replaced by a folder of the browser's own private file
system (a REAL FileSystemDirectoryHandle: it is stored in IndexedDB and found again after a reload). Steps: grey rows (data / others), unknown files absent, a click loads one
(the row turns «loaded»), the handle is remembered across a reload, a file added to the folder shows up when the tab is shown again, the permission asked again with a click,
removal of rows and subfolders from the list, «Close the folder», and the message of a browser without the API. What a real folder of the disk adds (the picker window, FileSystemObserver on it) cannot be run in the cloud."""
# covers: mzlab/web/cartella-puntata.js
import sys, os, base64, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pathlib import Path
from lib import *
import synth
step = steps = Steps()
D = Path(tempfile.mkdtemp(prefix="cartp_e2e_")); synth.write_full(D / "a.mzML", 5, seed=1); synth.write_full(D / "c.mzML", 15, seed=3)
A = base64.b64encode((D / "a.mzML").read_bytes()).decode(); C = base64.b64encode((D / "c.mzML").read_bytes()).decode()
INIT = """(() => { if (localStorage.getItem('nopicker')) { delete window.showDirectoryPicker; return; }
  window.showDirectoryPicker = async (o) => { window.__pickOpts = o; const r = await navigator.storage.getDirectory(); return r.getDirectoryHandle('prova', { create: true }); };
  const q = FileSystemDirectoryHandle.prototype.queryPermission;
  FileSystemDirectoryHandle.prototype.queryPermission = async function (o) { return localStorage.getItem('perm') === 'prompt' ? 'prompt' : q.call(this, o); };
  FileSystemDirectoryHandle.prototype.requestPermission = async () => { localStorage.removeItem('perm'); return 'granted'; }; })()"""
PUT = """async ([path, b64, text]) => { let d = await (await navigator.storage.getDirectory()).getDirectoryHandle('prova', { create: true }); const parts = path.split('/'); const name = parts.pop();
  for (const p of parts) d = await d.getDirectoryHandle(p, { create: true });
  const w = await (await d.getFileHandle(name, { create: true })).createWritable(); await w.write(b64 ? Uint8Array.from(atob(b64), c => c.charCodeAt(0)) : text); await w.close(); }"""
def rows(pg): return pg.evaluate("Array.from(document.querySelectorAll('#cartbody .cprow .cpn')).map(e=>e.textContent)")
def count(pg): return pg.evaluate("document.querySelectorAll('#flist input[data-k=use]').length")
r = Run(port=8830 + 150, wd="/tmp/wd_cartp")
try:
    with sync_playwright() as p:
        # a persistent context: in a throw-away profile the cloud Chromium dies when a stored FileSystemDirectoryHandle is read back
        r.b = p.chromium.launch_persistent_context(tempfile.mkdtemp(prefix="cartp_prof_"), viewport={"width": 1500, "height": 2200}, reduced_motion="reduce")
        pg = r.b.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}"); pg.add_init_script(INIT)
        # Match Run.page on this persistent context. Only explicit reloads should interrupt the folder setup.
        pg.add_init_script("try{sessionStorage.setItem('mzlab.coiReload',new URLSearchParams(location.search).get('ripn')||'1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{r.port}/"); pg.wait_for_selector("#cartpick", timeout=60000)
        for a in (["a.mzML", A, None], ["sub/b.mzML", A, None], ["m.dam", None, "x"], ["l.msp", None, "Name: x\n"], ["t.csv", None, "a,b\n"], ["note.txt", None, "x"], ["sub/.hid.mzML", A, None]): pg.evaluate(PUT, a)
        def grey():
            pg.click("#cartpick"); pg.wait_for_selector("#cartbody .cprow")
            assert rows(pg) == ["a.mzML", "b.mzML"] and pg.inner_text(".cpgroup h4") == "sub", rows(pg)
            t = pg.inner_text("#cartbody"); assert "2 files" in t and "not loaded" not in t, t
            assert pg.evaluate("getComputedStyle(document.querySelector('.cprow')).color") != pg.evaluate("getComputedStyle(document.body).color")
            assert count(pg) == 0
        step("rows in grey (Data only), unknown and hidden files absent, nothing loaded", grey)
        def desktop():
            o = pg.evaluate("window.__pickOpts"); assert o and o.get("startIn") == "desktop" and o.get("id") == "mzlab-dati", o
        step("the folder picker opens on the Desktop with a fixed id", desktop)
        def load():
            pg.click('.cprow:has-text("a.mzML")'); pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length>=1", timeout=90000)
            pg.wait_for_function("document.querySelector('.cprow.done .cpok[aria-label=loaded]')")
            # the row of the loading table exists before the file is open: wait for the open itself, or the removal below meets an empty E.files and the file lands after it
            pg.wait_for_function("E.files.some(f => f && !f.gone)", timeout=90000)
        step("a click loads the file and its row turns «loaded»", load)
        def remembered():
            # with a saved session a return visit opens the panels, not the landing (#2201): empty the session first so the reload shows the folder
            # (gone files leave E.files only once api/remove is done and the engine session was read again: the reload then finds it empty)
            pg.evaluate("removeAllFiles()"); pg.wait_for_function("!E.files.some(f=>f)", timeout=30000)
            pg.wait_for_function("J('api/session').then(j => !(j.session || []).length)", timeout=30000)
            pg.reload(); pg.wait_for_selector("#cartbody .cprow", timeout=60000)
            assert "prova" in pg.inner_text("#cartbody") and rows(pg)[0] == "a.mzML", rows(pg)
        step("the folder is remembered after a reload", remembered)
        def added():
            pg.evaluate(PUT, ["c.mzML", C, None])
            pg.evaluate("document.dispatchEvent(new Event('visibilitychange'))")
            pg.wait_for_function("document.querySelectorAll('#cartbody .cprow').length>=3", timeout=30000)
            assert "c.mzML" in rows(pg), rows(pg)
        step("a file added to the folder appears when the tab is shown again", added)
        def kept():
            # the scan every 20 s: nothing new leaves the page as it is, a new file (here one row above) gives the focus back to the same row
            pg.focus('.cprow:has-text("c.mzML")'); pg.evaluate("window.__row = document.activeElement; 0"); pg.evaluate("CartPunt.rescan()")
            assert pg.evaluate("document.activeElement === window.__row"), "a scan with nothing new redrew the list"
            pg.evaluate(PUT, ["aa.mzML", A, None]); pg.evaluate("CartPunt.rescan()"); pg.wait_for_function("document.querySelectorAll('#cartbody .cprow').length>=4", timeout=30000)
            assert pg.evaluate("document.activeElement.matches('.cprow') && document.activeElement.textContent.includes('c.mzML')"), pg.evaluate("document.activeElement.outerHTML.slice(0,200)")
            pg.evaluate("navigator.storage.getDirectory().then(r => r.getDirectoryHandle('prova')).then(d => d.removeEntry('aa.mzML'))"); pg.evaluate("CartPunt.rescan()")
            pg.wait_for_function("document.querySelectorAll('#cartbody .cprow').length===3", timeout=30000)
        step("a scan of the folder keeps the keyboard focus on its row", kept)
        def removed():
            # one file, then a whole subfolder: gone from the list (also after a reload), never from the folder, and back on request
            # each removal is written on the connection already open: one opened for the write is too slow for a reload right after the click
            pg.evaluate("window.__opens = 0; const o = IDBFactory.prototype.open; IDBFactory.prototype.open = function (...a) { if (new Error().stack.includes('qqq-db')) __opens++; return o.apply(this, a); }; 0")
            pg.focus('.cprow:has-text("a.mzML")'); pg.keyboard.press("Delete")
            assert rows(pg) == ["c.mzML", "b.mzML"], rows(pg)
            assert pg.evaluate("document.activeElement.textContent.includes('c.mzML')"), "the focus stays on the list"
            # the list is asked to redraw while the button is pressed: the click still counts
            pg.evaluate("window.__on = []; for (const t of ['pointerdown', 'click']) addEventListener(t, e => __on.push(t + ' ' + e.target.outerHTML.slice(0, 120) + ' ' + e.clientX + ',' + e.clientY), { capture: true })")
            box = lambda: pg.evaluate("(r => r && [r.x, r.y, r.width, r.height])(document.querySelector('.cpgx')?.getBoundingClientRect())")
            pg.hover(".cpgx"); at = box(); pg.mouse.down(); pg.evaluate("CartPunt.render()"); pg.mouse.up()
            assert rows(pg) == ["c.mzML"] and not pg.query_selector(".cpgroup"), (rows(pg), "the button at", at, "now at", box(), pg.evaluate("__on"))
            assert pg.evaluate("__opens") == 0, "a removal opened the database again"
            pg.reload(); pg.wait_for_selector("#cartrestore", timeout=60000); assert rows(pg) == ["c.mzML"], rows(pg)
            assert "2 files removed" in pg.inner_text("#cartbody")
            assert pg.evaluate("navigator.storage.getDirectory().then(r => r.getDirectoryHandle('prova')).then(d => d.getFileHandle('a.mzML')).then(() => true)")
            pg.click("#cartrestore"); assert rows(pg) == ["a.mzML", "c.mzML", "b.mzML"], rows(pg)
        step("files and subfolders are removed from the list only, and can be shown again", removed)
        def grant():
            pg.evaluate("localStorage.setItem('perm','prompt')"); pg.reload(); pg.wait_for_selector("#cartgrant", timeout=60000)
            assert not pg.query_selector("#cartbody .cprow")
            pg.click("#cartgrant"); pg.wait_for_selector("#cartbody .cprow", timeout=30000)
        step("permission asked again with one click", grant)
        def forget():
            pg.click("#cartforget"); pg.wait_for_selector("#cartforget", state="detached"); pg.reload(); pg.wait_for_selector("#cartpick", timeout=60000)
            assert not pg.query_selector("#cartbody .cprow")
        step("«Close the folder» is kept across a reload", forget)
        def nosup():
            pg.evaluate("localStorage.setItem('nopicker','1')"); pg.reload(); pg.wait_for_selector("#cartpick", timeout=60000)
            assert not pg.query_selector("#cartnosup") and not pg.query_selector("#cartbody .cprow")
            with pg.expect_file_chooser() as fc: pg.click("#cartpick")
            assert fc.value.is_multiple(), "the icon falls back to the one-time folder picker"
        step("a browser without the API: the icon opens the one-time folder picker", nosup)
        r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
for s in steps: print("  ", s)
r.report() if hasattr(r, "log") else None
bad = [s for s in steps if s[1] != "ok"]
sys.exit(1 if bad or any(e for e in r.errs if e[0] in ("pageerror",)) else 0)
