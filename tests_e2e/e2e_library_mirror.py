"""An empty search clears the mirror and its accessible data. A later hit restores only its own peaks."""
# covers: mzlab/web/libreria-corpo.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port


def spectrum(name, precursor, peak):
    return (f"Name: {name}\nPrecursorMZ: {precursor}\nIon_mode: Positive\nPrecursor_type: [M+H]+\n"
            f"Num Peaks: 3\n110 100\n120 200\n{peak} 300\n\n")


msp = spectrum("First", 400, 130) + spectrum("Selected", 400, 131) + spectrum("Current", 500, 132)
run = Run(port=free_port(), wd="/tmp/wd_library_mirror")
try:
    with sync_playwright() as pw:
        page = run.page(pw, touch=True, viewport={"width": 820, "height": 1180})
        page.evaluate("LIB.open()")
        page.set_input_files("#lib-file", {"name": "demo.msp", "mimeType": "text/plain", "buffer": msp.encode()})
        page.wait_for_selector("#lib-list [data-rm]")
        page.locator("#lib-x").tap()
        page.evaluate("""LIB.searchFrom({_a: {data: [{f: {label: 'Demo', instrument: 'QTRAP', polarity: 'positive'},
            d: {mz: [110, 120, 130], y: [100, 200, 300], prec: 400}}]}})""")
        page.locator("#libres tr.row", has_text="Selected").tap()
        mirror = page.locator("#lr-cv")
        data = page.locator("#libres .tdbtn")
        expect(mirror).to_be_visible()
        expect(page.locator("#libres .sr-only")).to_contain_text("Selected")
        expect(data).to_be_visible()

        page.locator("#lr-prec").fill("999")
        page.locator("#lr-go").tap()
        expect(page.locator("#lr-body")).to_contain_text("No library entry")
        expect(mirror).to_be_hidden()
        expect(data).to_be_hidden()
        expect(page.locator("#libres")).not_to_contain_text("Selected")

        page.locator("#lr-prec").fill("500")
        page.locator("#lr-go").tap()
        expect(mirror).to_be_visible()
        expect(page.locator("#libres .sr-only")).to_contain_text("Current")
        data.tap()
        expect(page.locator("#tdati tbody tr")).to_have_count(6)
        expect(page.locator("#tdati tbody tr").last.locator("td").first).to_have_text("132")
        print("  ", ("the mirror data follows the current search", "ok"))
finally:
    run.close()
