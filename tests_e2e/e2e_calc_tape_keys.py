"""Calculator history supports keyboard and touch recall in both tablet orientations."""
# covers: mzlab/web/eventi.js
from lib import Run, free_port, sync_playwright, wait_for_js

with sync_playwright() as pw:
    r = Run(port=free_port(), wd="/tmp/wd_calc_tape")
    try:
        pg = r.page(pw, touch=True, viewport={"width": 1024, "height": 768})
        pg.tap("#np-addloss")
        for expr, count in (("2+3", 1), ("6+4", 2)):
            pg.fill("#calcin", expr)
            pg.press("#calcin", "Enter")
            wait_for_js(pg, f"document.querySelectorAll('#calctape [data-i]').length === {count}")
        rows = pg.locator("#calctape").get_by_role("button")
        for w, h in ((1024, 768), (768, 1024)):
            pg.set_viewport_size({"width": w, "height": h})
            for key, index, value in (("Enter", 0, "10"), ("Space", 1, "5"), ("tap", 0, "10")):
                pg.fill("#calcin", "7")
                wait_for_js(pg, "document.querySelector('#calcres').textContent === '7'")
                if key == "tap":
                    rows.nth(index).tap()
                else:
                    pg.focus("#calcpad button:last-child")
                    for _ in range(index + 1):
                        pg.keyboard.press("Tab")
                    assert rows.count() == 2, "History rows need button semantics"
                    assert rows.nth(index).evaluate("""e => e.matches(':focus-visible') &&
                        getComputedStyle(e).outlineStyle !== 'none'"""), (w, key)
                    pg.keyboard.press(key)
                assert pg.input_value("#calcin") == value, (w, key)
                assert pg.locator("#calcin:focus").count() == 1, (w, key)
        assert not [e for e in r.errs if e[0] in ("pageerror", "console.error")], r.errs
    finally:
        r.close()
