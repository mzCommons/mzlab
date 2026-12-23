"""Files given while the scripts of the page are still on their way (slow network) are kept and opened, not lost."""
# covers: mzlab/web/first-paint.js, mzlab/web/shell.js, mzlab/web/drop-unico.js
import re

from lib import ROOT, Run, free_port, sync_playwright, wait_for_js
from lib_startup import scripts_as_files

EX = ROOT / "mzlab" / "web" / "esempi"
FILES = [EX / "MRM-Std-18ppm.mzML", EX / "MRM-Sample-0min.mzML"]
SHELL = re.compile(r"/static/shell\.js(\?.*)?$")
DROP = """async names => { const dt = new DataTransfer();
  for (const n of names) dt.items.add(new File([await (await fetch('static/esempi/' + n)).arrayBuffer()], n));
  const e = new DragEvent('drop', {dataTransfer: dt, bubbles: true, cancelable: true});
  document.querySelector('#drop').dispatchEvent(e); return e.defaultPrevented; }"""

run = Run(port=free_port(), wd="/tmp/wd_early_files")


def early(act, then):
    """A first visit with shell.js held back: act on the start screen, then let the script in."""
    ctx = run.b.new_context(viewport={"width": 1280, "height": 800}, service_workers="block", reduced_motion="reduce")
    ctx.add_init_script("sessionStorage.setItem('mzlab.coiReload', '1')")
    scripts_as_files(ctx)
    page, held, broken = ctx.new_page(), [], []
    page.on("pageerror", lambda e: broken.append(str(e)))
    page.route(SHELL, lambda route: held.append(route))
    page.goto(f"http://127.0.0.1:{run.port}/", wait_until="commit")
    wait_for_js(page, "window.MZLAB_EARLY && window.AVVIO && document.querySelector('#pick')")
    page.wait_for_selector("#drop", state="visible")
    assert page.evaluate("typeof upload") == "undefined", "shell.js was not held: the test proves nothing"
    act(page)
    wait_for_js(page, "[...document.scripts].some(s => /shell\\.js/.test(s.src))")
    page.evaluate("fetch('static/esempi/README.txt').catch(() => 0)")      # a round trip: the request of the script has reached the route
    held.pop().continue_()
    wait_for_js(page, "window.AVVIO.stato === 'ready'", 60000)
    then(page)
    assert not broken, broken
    ctx.close()


def two_files(page):
    wait_for_js(page, "E.files.filter(f => !f.gone).length === 2", 60000)


try:
    with sync_playwright() as pw:
        run.b = pw.chromium.launch()

        def dropped():
            def act(page):
                assert page.evaluate(DROP, [f.name for f in FILES]), "the browser would leave the page for the file"
                assert page.inner_text("#avvio-drop-info").startswith("2 files")
            early(act, two_files)
        dropped(); print("OK", "files dropped before the scripts are opened")

        def chosen():
            def act(page):
                with page.expect_file_chooser() as chooser: page.click("#drop")
                chooser.value.set_files([str(f) for f in FILES])
            early(act, two_files)
        chosen(); print("OK", "a click opens the picker before the scripts and the files are opened")

        def cancelled():
            def act(page):
                assert page.evaluate(DROP, [f.name for f in FILES])
                page.click("#avvio-annulla")
            early(act, lambda page: wait_for_js(page, "!E.files.some(f => !f.gone) && !UPBUSY"))
        cancelled(); print("OK", "Cancel forgets the files that wait")

        def examples():
            early(lambda page: page.click("#demobtn"), lambda page: page.wait_for_selector("#demochoice", state="visible"))
        examples(); print("OK", "an early click on the example files opens their list")
finally:
    run.close()
