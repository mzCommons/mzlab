"""A saved work reopened while the modules of the page are still on their way is drawn whole, not left as empty panels."""
# covers: mzlab/web/carica.js, mzlab/web/shell.js, mzlab/web/grafici.js
import re
import sys

from lib import HERE, ROOT, Run, free_port, open_kind, ready, sync_playwright, wait_for_js
from lib_hr import load
from lib_saved import saved

sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "tests"))
from synthetic_data_jagged import jagged_file

PANEL = "E.panels.find(p => p.type === 'mrm')"
LATE = re.compile(r"/static/(sottrazione|sim-ui|barra-spettro)\.js(\?.*)?$")      # drawing uses them by name

run = Run(port=free_port(), wd="/tmp/wd_boot_late_modules")
try:
    with sync_playwright() as pw:
        page = run.page(pw, viewport={"width": 1280, "height": 800}, service_workers="block")
        folder = HERE / "shots" / "boot_late_modules_tmp"
        folder.mkdir(parents=True, exist_ok=True)
        path = folder / "J_MRM-jagged.mzML"
        jagged_file(path)
        load(page, [path], 4000, 1)
        open_kind(page, "mrm")
        ready(page)
        wait_for_js(page, f"{PANEL}?._a?.sr?.length")
        saved(page)

        held = []
        page.route(LATE, lambda route: held.append(route))
        page.reload(wait_until="commit")
        # the engine has the session back while the modules are still held: the start-up could draw now
        wait_for_js(page, "typeof J === 'function' && J('api/session').then(s => s.session?.length)", timeout=60000)
        page.evaluate("async () => { const end = performance.now() + 2000; while (performance.now() < end) await new Promise(requestAnimationFrame); }")
        assert held, "The modules were not held: the test proves nothing"
        assert page.evaluate("AVVIO.stato") == "pending", page.evaluate("[AVVIO.stato, document.querySelector('#err')?.innerText]")
        for route in held:
            route.continue_()
        wait_for_js(page, f"{PANEL}?._a?.sr?.length", timeout=60000)
        ready(page)
        assert page.evaluate("AVVIO.stato") == "ready"
        assert not page.evaluate("document.querySelector('#err')?.innerText.trim()")
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
        print("OK the saved work waits for the late modules and is drawn")
finally:
    run.close()
