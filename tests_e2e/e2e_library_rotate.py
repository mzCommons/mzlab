"""Library mirrors follow repeated viewport rotations until the dialog closes."""
# covers: mzlab/web/libreria-corpo.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port


msp = "\n".join(
    f"Name: Sample{i}\nPrecursorMZ: 400\nIon_mode: Positive\nPrecursor_type: [M+H]+\n"
    f"Collision_energy: 30\nInstrument_type: QTRAP\nNum Peaks: 3\n110 100\n120 200\n{130+i} 300\n"
    for i in range(6)
)
run = Run(port=free_port(), wd="/tmp/wd_library_rotate")
try:
    with sync_playwright() as pw:
        page = run.page(pw, touch=True, viewport={"width": 820, "height": 1180})
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.evaluate("LIB.open()")
        page.set_input_files("#lib-file", {"name": "demo.msp", "mimeType": "text/plain", "buffer": msp.encode()})
        page.wait_for_selector("#lib-list [data-rm]")
        page.locator("#lib-x").tap()
        page.evaluate("""LIB.searchFrom({_a: {data: [{f: {label: 'Demo', instrument: 'QTRAP', polarity: 'positive'},
            d: {mz: [110, 120, 130], y: [100, 200, 300], prec: 400}}]}})""")
        rows = page.locator("#libres tr.row")
        expect(rows.nth(1)).to_be_visible()
        rows.nth(1).tap()
        canvas = page.locator("#lr-cv")
        expect(canvas).to_be_visible()
        for width, height in [(1180, 820), (820, 1180), (1280, 800), (1440, 900)]:
            page.set_viewport_size({"width": width, "height": height})
            page.wait_for_function("""() => {
                const cv = document.querySelector('#lr-cv');
                return Math.abs(cv.width / devicePixelRatio - cv.clientWidth) <= 2;
            }""", timeout=3000)
            expect(page.locator("#libres tr.sel")).to_have_attribute("data-i", "1")
        page.locator("#lr-x").tap()
        expect(canvas).to_be_hidden()
        size = canvas.evaluate("cv => cv.width")
        page.set_viewport_size({"width": 820, "height": 1180})
        page.evaluate("new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => done(true))))")
        assert canvas.evaluate("cv => cv.width") == size
        assert not errors, errors
        print("  ", ("Library mirror rotation and close", "ok"))
finally:
    run.close()
