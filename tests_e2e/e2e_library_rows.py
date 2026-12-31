"""Library matches stay under their headings when a tablet rotates."""
# covers: mzlab/web/libreria-corpo.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port


msp = "\n".join(
    f"Name: Sample{i}\nPrecursorMZ: 400\nIon_mode: Positive\nPrecursor_type: [M+H]+\n"
    f"Collision_energy: 30\nInstrument_type: QTRAP\nNum Peaks: 3\n110 100\n120 200\n{130+i} 300\n"
    for i in range(6)
)
run = Run(port=free_port(), wd="/tmp/wd_library_rows")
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
        for width, height in [(820, 1180), (1180, 820), (1280, 800), (1440, 900)]:
            page.set_viewport_size({"width": width, "height": height})
            assert page.locator("#libres .tbl").evaluate("""box => {
                const [head, ...matches] = box.querySelector("table").rows;
                const aligned = () => matches.every(row => row.cells.length === head.cells.length &&
                    [...row.cells].every((cell, i) => {
                        const a = cell.getBoundingClientRect(), b = head.cells[i].getBoundingClientRect();
                        return Math.abs(a.left - b.left) < 1 && Math.abs(a.right - b.right) < 1;
                    }));
                box.scrollLeft = 0;
                if (!aligned()) return false;
                box.scrollLeft = box.scrollWidth;
                return aligned() && box.closest("dialog").scrollWidth <= box.closest("dialog").clientWidth + 1;
            }"""), width
        rows.nth(1).locator("td").nth(1).tap()
        expect(page.locator("#libres tr.row.sel")).to_have_attribute("data-i", "1")
        assert not errors, errors
        print("  ", ("Library column alignment and touch selection", "ok"))
finally:
    run.close()
