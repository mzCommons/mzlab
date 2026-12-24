"""A reset in one tab removes the folders of the browser storage: the other tab, which keeps their handles, still opens files afterwards (DEAD-FOLDER-HANDLE).
Before, it said «This file cannot be read» until the page was loaded again. Synthetic mzML of synth.py, no laboratory data. Needs the site and the .wasm."""
# covers: mzlab/web/archivio.js, mzlab/web/reset.js
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

INIT = "try{sessionStorage.setItem('mzlab.coiReload','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');}catch(_){}"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))


def opens(pg, name):
    """The file is picked and read; the words of the page are the error when it is not."""
    pg.set_input_files("#pick", [mz(name)])
    wait_for_js(pg, f"!!document.querySelector('#unopen')?.textContent.trim() || UPBUSY === 0 && E.files.some(f => f.file.startsWith('{name}') && !f._pre)", timeout=60000)
    assert not pg.evaluate("document.querySelector('#unopen')?.textContent.trim() || ''"), pg.inner_text("#unopen")[:300]


r = Run(port=free_port(), wd=tempfile.mkdtemp(prefix="due_tab_reset_"))
try:
    with sync_playwright() as p:
        r.b = p.chromium.launch(); c = r.b.new_context(viewport={"width": 1400, "height": 900}, reduced_motion="reduce"); c.add_init_script(INIT); tabs = []
        for _ in range(2):          # one context: the tabs share the storage, as in a browser
            pg = c.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e)))); tabs.append(pg)
            pg.goto(f"http://127.0.0.1:{r.port}/"); pg.wait_for_selector("#drop"); wait_for_js(pg, "!!window.QQRESET && window.MZLAB_LR !== undefined && !!document.getElementById('pick').onchange")
        A, B = tabs
        step("the first tab opens a file", lambda: opens(A, "B_FullMass-t0"))
        def reset():
            rep = B.evaluate("QQRESET.wipe('files')")
            # the first tab may make the folder again at once, empty: the report says it was removed, and the file must not be there
            assert "mzlab" in rep["opfs"] and not [e for e in rep["errors"] if e.startswith("opfs")], ("the reset left the folder", rep)
            kept = B.evaluate("(async () => { try { const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab')).getDirectoryHandle('files'), out = []; for await (const n of d.keys()) out.push(n); return out; } catch (_) { return []; } })()")
            assert not kept, ("the reset left files", kept)
            B.close()
        step("the second tab removes all the files with their folders", reset)
        step("the first tab opens another file without a reload", lambda: opens(A, "B_FullMass-t15"))
        step("no page errors", lambda: (lambda e: e and (_ for _ in ()).throw(AssertionError(e)))([x for x in r.errs if x[0] == "pageerror"]))
finally:
    r.close()
for s in steps: print("  ", s)
r.report()
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
