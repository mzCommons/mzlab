"""The cascade of the RT x m/z map saved as an SVG figure («SVG» of mappa-cascade.js): the lazy Rust module `cascadefig` draws it from the answer on screen."""
# covers: mzlab/web/mappa-cascade.js, mzlab/web/lr-map.js, mzlab/web/rust-worker.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
step = steps = Steps()
r = Run(port=8841, wd="/tmp/wd_mappa_cascade_svg")
BTN = ".pnl.map [data-o=cascade]"
INK = "(()=>{const c=document.querySelector('dialog.casc canvas');const g=c.getContext('2d');const d=g.getImageData(0,0,c.width,c.height).data;let n=0;for(let i=3;i<d.length;i+=4)if(d[i])n++;return n})()"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); r.b = b
        pg = b.new_context(viewport={"width": 1440, "height": 950}).new_page()
        pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.goto(f"http://127.0.0.1:{r.port}/"); ready(pg)
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML")]); wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length>=1")
        pg.click("#opbtn"); ready(pg); pg.click("#np-map"); ready(pg)
        pg.locator(BTN).scroll_into_view_if_needed()
        def opens():
            pg.locator(BTN).click(); pg.wait_for_selector("dialog.casc[open]")
            wait_for_js(pg, "window.__casc && window.__casc.last && window.__casc.last.channels.length > 0")
            ch = pg.evaluate("window.__casc.last.channels.map(c => c.mz)")
            assert len(ch) <= 15 and ch == sorted(ch), ch
            assert pg.evaluate("atob(__casc.last.sampled).length === __casc.last.nrt")
            wait_for_js(pg, INK + " > 200")
        step("«Cascade» opens, the channels come lowest m/z first and the canvas draws", opens)
        status = pg.locator("dialog.casc .casc-msg")
        found = status.inner_text()
        def rejected():
            downloads = []
            def record(d): downloads.append(d)
            pg.on("download", record)
            pg.evaluate("""() => {
                const send = window.fetch;
                window.fetch = (url, opts) => url === "api/cascade_figure"
                    ? Promise.resolve(new Response(window.reply.body, {status: window.reply.code}))
                    : send(url, opts);
                window.restoreFetch = () => { window.fetch = send; };
            }""")
            try:
                svg = '<svg xmlns="http://www.w3.org/2000/svg">'
                for code, body in [(200, "<html>Unavailable</html>"), (206, svg + "</svg>"), (200, svg)]:
                    pg.evaluate("""reply => {
                        window.reply = reply;
                        document.querySelector("dialog.casc .casc-msg").textContent = "";
                    }""", {"code": code, "body": body})
                    pg.click("dialog.casc [data-c=svg]")
                    wait_for_js(pg, "document.querySelector('dialog.casc .casc-msg').textContent !== ''", timeout=3000)
                    assert status.inner_text() == "The image could not be saved."
                    assert not downloads, (code, body)
            finally:
                pg.evaluate("restoreFetch()")
                pg.remove_listener("download", record)
        step("SVG rejects HTML, partial replies and malformed XML", rejected)
        def figure():
            with pg.expect_download() as dl:
                pg.click("dialog.casc [data-c=svg]")
            assert status.inner_text() == found
            path = dl.value.path(); text = open(path, encoding="utf-8").read()
            n = pg.evaluate("window.__casc.last.channels.length")
            assert dl.value.suggested_filename.endswith("_cascade.svg"), dl.value.suggested_filename
            assert text.startswith("<svg") and text.rstrip().endswith("</svg>"), text[:80]
            # one polyline per channel, plus the baselines and the axis the figure draws itself
            assert text.count("<polyline") >= n, (text.count("<polyline"), n)
            for mz in pg.evaluate("window.__casc.last.channels.map(c => c.mz)"):
                assert f"{mz:.1f}" in text, mz
        step("«SVG» saves the figure drawn by the lazy Rust module with every channel", figure)
        assert not r.errs, r.errs
        b.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
finally:
    r.close()
for s in steps: print(" ", s)
r.report()
