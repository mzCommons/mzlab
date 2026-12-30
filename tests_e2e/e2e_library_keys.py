"""Keyboard and touch select the same Library match and mirror."""
# covers: mzlab/web/libreria-corpo.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port


msp = "\n".join(
    f"Name: Sample{i}\nPrecursorMZ: 400\nIon_mode: Positive\nPrecursor_type: [M+H]+\n"
    f"Collision_energy: 30\nInstrument_type: QTRAP\nNum Peaks: 3\n110 100\n120 200\n{130+i} 300\n"
    for i in range(6)
)
run = Run(port=free_port(), wd="/tmp/wd_library_keys")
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
        choices = page.get_by_role("radio")
        for width, height in [(820, 1180), (1180, 820), (1280, 800), (1440, 900)]:
            page.set_viewport_size({"width": width, "height": height})
            rows.first.locator("td").first.tap()
            page.locator("#lr-libs").focus()
            page.keyboard.press("Tab")
            expect(choices.first).to_be_focused()
            expect(choices.first).to_be_checked()
            page.keyboard.press("ArrowDown")
            second = choices.nth(1)
            expect(second).to_be_focused()
            expect(second).to_be_checked()
            name = rows.nth(1).locator("td").nth(1).inner_text().strip()
            expect(second).to_have_accessible_name(name)
            expect(page.locator("#libres tr.sel")).to_have_attribute("data-i", "1")
            expect(page.locator("#libres .sr-only")).to_contain_text(name)
            assert second.evaluate("e => e.matches(':focus-visible') && getComputedStyle(e).outlineStyle !== 'none'")
            page.keyboard.press("ArrowUp")
            expect(choices.first).to_be_checked()
            rows.nth(1).locator("td").nth(2).tap()
            expect(second).to_be_checked()
        assert not errors, errors
        print("  ", ("Library match keyboard and touch selection", "ok"))
finally:
    run.close()
