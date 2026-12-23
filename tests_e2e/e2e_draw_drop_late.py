"""A structure file dropped on the Draw page while the editor still loads, or beside the canvas, is drawn; a drop or an export whose script is late says so."""
# covers: mzlab/web/drop-unico.js, mzlab/web/disegno-file.js, mzlab/web/draw.js
import re

from lib import Run, free_port, sync_playwright, wait_for_js

MOL = "\n  t\n\n  2  1  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.0000 C   0  0\n    1.0000    0.0000    0.0000 O   0  0\n  1  2  1  0\nM  END\n"
ATOMS = "document.querySelector('#kframe').contentWindow.ketcher.editor.struct().atoms.size"
SAID = "[...document.querySelectorAll('.toast-msg')].some(m => m.textContent === I18N.t('inf.loading'))"
DROP = """([where, text]) => { const data = new DataTransfer(); for (const n of ["one.mol", "two.mol"].slice(0, where === "#v-draw" ? 2 : 1)) data.items.add(new File([text], n));
  const event = new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: data }); document.querySelector(where).dispatchEvent(event); return event.defaultPrevented; }"""

run = Run(port=free_port(), wd="/tmp/wd_draw_drop_late")
try:
    with sync_playwright() as pw:
        page = run.page(pw, viewport={"width": 1280, "height": 800}, service_workers="block")
        held = []
        page.route(re.compile(r"/ketcher/assets/index-[^/]*\.js"), lambda route: held.append(route))
        page.click("#nav [data-v=draw]")
        wait_for_js(page, "!!window.TPDraw && !document.querySelector('#kload').hidden")
        assert page.evaluate(DROP, ["#v-draw", MOL])
        page.evaluate("new Promise(done => setTimeout(done, 500))")
        assert held and not page.evaluate("TPDraw.ready()"), "the editor was not held: the test proves nothing"
        assert not page.evaluate("document.body.innerText.includes(I18N.t('drop.all.none'))"), "refused while the editor loads"
        for route in held:
            route.continue_()
        wait_for_js(page, f"TPDraw.ready() && {ATOMS} === 4", timeout=90000)
        print("OK two files dropped while the editor loads are drawn")
        assert page.evaluate(DROP, ["#exp-card", MOL])
        wait_for_js(page, f"{ATOMS} === 6")
        assert page.evaluate("S.view") == "draw"
        print("OK a file dropped beside the canvas is drawn")
        wait_for_js(page, f"!{SAID}")
        late = []
        page.route(re.compile(r"/static/disegno-esporta\.js"), lambda route: late.append(route))
        page.evaluate("document.querySelector('#ex-open').click(); document.querySelector('#ex-fmt').value = 'mol'; 0")
        with page.expect_download() as got:
            page.evaluate("document.querySelector('#ex-save').click()")
            wait_for_js(page, SAID)
            assert late, "the script was not held: the test proves nothing"
            late.pop().continue_()
        assert got.value.suggested_filename.endswith(".mol")
        print("OK an export that waits for its script says so")
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
finally:
    run.close()
