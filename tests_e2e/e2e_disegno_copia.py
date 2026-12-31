"""Disegno: when the browser refuses the clipboard, the copy actions say «Copy failed» (never «Copied») and raise no error box; when it accepts, they say «Copied»."""
# covers: mzlab/web/disegno-menu.js, mzlab/web/disegno-copia.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
r = Run(port=8994, wd="/tmp/wd_disegno_copia")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.click("#nav [data-v=draw]")
        pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
        KJ = "document.querySelector('#kframe').contentWindow.ketcher"
        pg.evaluate(f"{KJ}.addFragment('CCO')"); wait_for_js(pg, f"!{KJ}.editor.struct().isBlank()")
        pg.evaluate("window.__t = []; const o = window.toast; window.toast = m => { window.__t.push(m); o(m); }")
        OPEN = """(()=>{const d=document.querySelector('#kframe').contentDocument;d.body.dispatchEvent(new d.defaultView.MouseEvent('contextmenu',{bubbles:true,cancelable:true,clientX:200,clientY:200}))})()"""
        def copy_first(mode):
            pg.evaluate("window.__t.length = 0; document.getElementById('errbox') && document.getElementById('errbox').remove()")       # an earlier error (e.g. a wasm not built) must not hide this check
            # a refused clipboard falls back to the copy command (compat.js copyCommand), so a refusing browser refuses all three: write(), writeText() and the command (of the page and of the drawing frame)
            pg.evaluate("(m) => { const fd = document.querySelector('#kframe').contentDocument; window.__ec = window.__ec || document.execCommand; window.__fec = window.__fec || fd.execCommand; document.execCommand = m ? () => false : window.__ec; fd.execCommand = m ? () => false : window.__fec; for (const k of ['write', 'writeText']) Object.defineProperty(navigator.clipboard, k, { configurable: true, value: () => m ? Promise.reject(new DOMException('no', 'NotAllowedError')) : Promise.resolve() }) }", mode == "refuse")
            for _ in range(20):                                          # one right click at a time: a newer one replaces the menu of an older one still filling
                pg.evaluate(OPEN)
                try: pg.wait_for_selector("#ctx:not([hidden]) div[role=menuitem]", timeout=3000); break
                except Exception: pass
            pg.locator("#ctx [data-row=copy-values]").focus()
            pg.keyboard.press("ArrowRight")
            pg.locator("#ctx [data-row=copy-smiles]").click()
            wait_for_js(pg, "window.__t.length > 0")
            return pg.evaluate("window.__t.join('|')")
        def refused():
            t = copy_first("refuse"); assert "Copy failed" in t and "Copied" not in t, t
            assert pg.locator("#errbox").count() == 0, "error box shown"
        step("a refused clipboard says «Copy failed», no «Copied», no error box", refused)
        def accepted():
            t = copy_first("accept"); assert "Copied" in t and "failed" not in t, t
        step("an accepted clipboard says «Copied»", accepted)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
