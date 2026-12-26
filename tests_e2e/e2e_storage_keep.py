"""The page asks the browser to keep what it stores (navigator.storage.persist): not on an empty visit, once after the first sample, never again in the visit after a refusal,
and an answer that does not come (Firefox asks the person) does not hold the loading. The call exists in windows only: from a worker it did nothing, in silence (STORAGE-PERSIST-WORKER)."""
# covers: mzlab/web/lr.js, mzlab/web/archivio.js, mzlab/web/rust-worker.js
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
r = Run(port=8987, wd="/tmp/wd_storage_keep")
FILES = [str(ROOT / "mzlab" / "web" / "esempi" / n) for n in ("FullScan-0min.mzML", "FullScan-30min.mzML")]
FAKE = """(() => { window.__asked = 0; const S = StorageManager.prototype; S.persisted = async () => false;
  S.persist = () => { window.__asked++; return new Promise(ok => { window.__answer = ok; }); }; })()"""
ASKED = "window.__asked"
IDLE = "fetch('api/state').then(() => new Promise(ok => requestIdleCallback(() => ok(0))))"      # the engine answered and the page has nothing left to do
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.add_init_script(FAKE); pg.reload(); wait_for_js(pg, "window.qqReady === true", 60000)

        def empty():
            pg.evaluate(IDLE)
            assert pg.evaluate(ASKED) == 0, "a visit with nothing stored asked"
        step("an empty visit asks nothing", empty)

        def first():
            pg.set_input_files("#pick", FILES[0])
            wait_for_js(pg, "ST.files.length === 1 && UPBUSY === 0 && OPENNOW.busy() === 0", 60000)      # the answer is still open
            wait_for_js(pg, "window.__asked === 1", 10000)
        step("the first sample opens while the browser still waits for the answer, asked once", first)

        def refused():
            pg.evaluate("window.__answer(false)")
            pg.set_input_files("#pick", FILES[1])
            wait_for_js(pg, "ST.files.length === 2 && UPBUSY === 0 && OPENNOW.busy() === 0", 60000)
            pg.evaluate("Promise.resolve(nbSave(true)).then(() => 0)"); pg.evaluate(IDLE)
            assert pg.evaluate(ASKED) == 1, pg.evaluate(ASKED)
        step("a refusal is not asked again: a second sample and a save of the notebook ask nothing", refused)

        def work():
            pg.reload(); wait_for_js(pg, "window.qqReady === true && ST.files.length === 2", 60000)
            before = pg.evaluate(ASKED)
            pg.evaluate("NB.drawName = 'kept'; nbSave(true)")
            wait_for_js(pg, "window.__asked === 1", 10000)
            assert before in (0, 1), before
        step("the next visit asks again once there is work to keep", work)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
