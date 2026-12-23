"""On a slow computer or network a click must not stay without a word: areas dropped because the files changed, a library search still loading."""
# covers: mzlab/web/carica.js, mzlab/web/integra-tutti.js, mzlab/web/libreria.js
import re

from lib import ROOT, Run, free_port, open_kind, ready, sync_playwright, wait_for_js
from lib_hr import load

EX = ROOT / "mzlab" / "web" / "esempi"
MRM = "E.panels.find(p => p.type === 'mrm')"
MS2 = "E.panels.find(p => p.type === 'spec' && p.level >= 2 && p._a)"


def check_areas(page):
    """A file removed while the peaks are being found, from the panel or across the files: no area is added, and the page says why."""
    open_kind(page, "mrm")
    ready(page)
    page.evaluate("loadScript('m:integra-tutti.js')")
    page.evaluate("""() => { const hold = real => async (...a) => { window.asked = true; await window.gate; return real(...a); };
        const net = window.fetch, held = hold(net);
        window.fetch = (...a) => String(a[0]).startsWith("api/manauto?") ? held(...a) : net(...a);
        QUALITA.lrAuto = hold(QUALITA.lrAuto); }""")
    for name in ("run", "runFiles"):
        page.evaluate("(() => { E.browse = false; E.files.forEach(f => { f.vis = true; }); const p = " + MRM + "; p.tr = ''; draw(p); })()")
        wait_for_js(page, f"new Set({MRM}?._a?.sr?.map(s => s.k)).size === 2")
        page.evaluate("window.asked = false; window.gate = new Promise(ok => { window.letGo = ok; }); 0")
        page.evaluate(f"window.job = INTTUTTI.{name}({MRM}); 0")
        wait_for_js(page, "window.asked")
        page.evaluate("removeFile(E.files.filter(f => f.kind === 'mrm').at(-1)); 0")
        page.evaluate("letGo(); window.job")
        wait_for_js(page, "!document.querySelector('#qnote')?.hidden && document.querySelector('#qnote')?.textContent === I18N.t('int.autoStale')")
        assert page.evaluate(f"({MRM}.ints || []).length") == 0
        page.evaluate("document.querySelector('#qnote').hidden = true; HISTORY.undo(e => e.kind === 'removed')")
        wait_for_js(page, "E.files.filter(f => f.kind === 'mrm' && !f.gone).length === 2")


def wait(page, ms):
    """Real time during which the held routes are still served."""
    page.evaluate(f"new Promise(done => setTimeout(done, {ms}))")


def check_menu(page):
    """Any menu item whose script is late: the loader itself says so, and stops when the script is in. A load the page asks for on its own stays quiet."""
    held = []
    page.route(re.compile(r"/static/(banco-scans|integra-parametri)\.js"), lambda route: held.append(route))
    said = "[...document.querySelectorAll('.toast-msg')].some(m => m.textContent === I18N.t('inf.loading'))"
    page.evaluate("loadScript('m:banco-scans.js'); 0")
    wait(page, 1200)
    assert held, "the script was not held: the test proves nothing"
    assert not page.evaluate(said), "a load of the page itself was announced"
    page.evaluate("""() => { const b = document.createElement("button"); b.id = "late"; b.onclick = () => loadScript("m:integra-parametri.js").then(() => { window.came = true; }); document.body.append(b); b.click(); }""")
    wait_for_js(page, said)
    for route in held:
        route.continue_()
    wait_for_js(page, "window.came")
    wait_for_js(page, f"!{said}")
    wait(page, 1000)
    assert not page.evaluate(said), "the notice went on after the script"
    page.evaluate("document.querySelector('#late').remove()")


def check_library(page):
    """The scripts of the search are late: a notice says so, then the window opens."""
    open_kind(page, "ms2")
    ready(page)
    wait_for_js(page, MS2)
    held = []
    page.route(re.compile(r"/static/libreria-finestra\.js"), lambda route: held.append(route))
    page.evaluate(f"void LIB.whatIs({MS2}); 0")
    wait_for_js(page, "document.querySelector('#toast-container')?.innerText.includes(I18N.t('inf.loading'))")
    assert held, "the script was not held: the test proves nothing"
    held.pop().continue_()
    page.wait_for_selector("dialog[open]", timeout=60000)


run = Run(port=free_port(), wd="/tmp/wd_slow_no_word")
try:
    with sync_playwright() as pw:
        page = run.page(pw, viewport={"width": 1280, "height": 800}, service_workers="block")
        load(page, [EX / "MRM-Std-18ppm.mzML", EX / "MRM-Sample-0min.mzML", EX / "MS2-15min.mzML"], 4000, 3)
        check_menu(page)
        print("OK a late script asked by a click is announced")
        check_library(page)
        page.keyboard.press("Escape")
        print("OK a late library search says that it is loading")
        check_areas(page)
        print("OK dropped areas are said")
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
finally:
    run.close()
