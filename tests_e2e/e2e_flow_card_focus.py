"""Keyboard navigation through three synthetic compounds in the Flow side card."""
# covers: flow/lazy/flow-button-split.js, flow/lazy/flow-button-tp.js
from e2e_flow_button import BATCH, NO_APP, TABLE, expect, sync_playwright
from e2e_flow_button_reports import serve_reports


def check_preview(page, dialog, card, title, first):
    # A Structure preview forwards activation to the name button in its row.
    first.evaluate("""async name => {
        await TPLAZY.load("flow-button-previews.js", "flow-button-structures.js");
        const u = QTOOLS.guided, original = u.structures.marked;
        u.structures.marked = async () => {
            u.structures.marked = original;
            return {svg: document.createElementNS("http://www.w3.org/2000/svg", "svg")};
        };
        const cell = name.closest("tr").insertCell(0);
        u.productPreviews().begin(true)(cell, {tp:"parent"}, {sites:{parent:{}}}, name);
    }""")
    preview = dialog.locator('tr[data-uid="uid0"] .tp-preview button')
    preview.press("Enter", timeout=5000)
    expect(title).to_be_focused()
    next_button = card.get_by_role("button", name="Next compound")
    next_button.press("Enter")
    expect(title).to_have_text("Signal 1")
    expect(next_button).to_be_focused()
    page.keyboard.press("Escape")
    expect(card).to_be_hidden()
    expect(preview).to_be_focused()
    preview.locator("..").evaluate("cell => cell.remove()")


def check(browser, desktop, width, height):
    page = browser.new_page(viewport={"width": width, "height": height}, has_touch=width <= 1024)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.on("console", lambda msg: errors.append(msg.text) if msg.type == "error" else None)
    serve_reports(page, [], errors, "")
    page.route("**/api/session", lambda route: route.fulfill(json={}))
    page.route("**/api/metodo?*", lambda route: route.fulfill(json={}))       # no method in the invented file
    table = TABLE.replace("length:101", "length:3")
    page.route("**/table.js", lambda route: route.fulfill(body=table, content_type="text/javascript"))
    # The two-generation product has a reaction path as well as a net formula change.
    group = """[{group:"one",files:[{name:"products.json",text:JSON.stringify({
      schema:"rete/1",parent:0,nodes:[{id:1,tp_name:"Signal 1",neutral_formula:"C8H10O5S",net_change:"+O4S"}],
      arcs:[{from:0,to:1,modification:"Hydroxylation + sulfation"}]
    })}]}]"""
    engine = BATCH.replace("groups:window.cached?[]:", "groups:window.cached?" + group + ":")
    page.route("**/engine.js", lambda route: route.fulfill(body=engine, content_type="text/javascript"))
    page.add_init_script(NO_APP)
    page.goto("https://example.test/?flow=1")
    page.add_style_tag(url="/app-flow-grid.css")
    page.evaluate("""desktop => {
      window.MZLAB_BROWSER = !desktop;
      window.MZLAB_DESKTOP = desktop;
      window.cached = true;
      E.files = [{file:"a"}];
      document.dispatchEvent(new Event("filelist"));
    }""", desktop)
    page.locator("#flow-start").click()
    dialog = page.locator("#flow-review")
    dialog.get_by_role("button", name="Start", exact=True).click()
    dialog.get_by_text("All (3)", exact=True).click()
    card = dialog.locator(".flow-inspector")
    title = card.locator("h2")
    first = dialog.locator('tr[data-uid="uid0"] button').first
    first.press("Enter")
    expect(title).to_be_focused()
    page.keyboard.press("Escape")
    expect(card).to_be_hidden()
    expect(first).to_be_focused()
    check_preview(page, dialog, card, title, first)
    if width <= 1024:
        first.tap()
        expect(title).to_have_text("Signal 0")
        card.locator(".flow-close").tap()
        expect(card).to_be_hidden()
        expect(first).to_be_focused()
    for start, direction in [(0, "Next"), (2, "Previous")]:
        opener = dialog.locator(f'tr[data-uid="uid{start}"] button').first
        opener.press("Enter")
        expect(title).to_have_text(f"Signal {start}")
        move = card.get_by_role("button", name=f"{direction} compound")
        for _ in range(30):
            page.keyboard.press("Tab")
            if move.evaluate("b => b === document.activeElement"):
                break
        expect(move).to_be_focused()
        page.keyboard.press("Enter")
        expect(title).to_have_text("Signal 1")
        path = card.get_by_text("Hydroxylation + sulfation", exact=True)
        expect(path).to_be_visible()
        expect(move).to_be_focused()
        page.keyboard.press("Enter")
        expect(title).to_have_text(f"Signal {2 - start}")
        expect(path).to_have_count(0)
        expect(move).to_be_disabled()
        expect(title).to_be_focused()
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        page.keyboard.press("Escape")
        expect(card).to_be_hidden()
        expect(opener).to_be_focused()
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        for args in [(False, 1280, 800), (True, 1440, 900), (False, 768, 1024), (True, 1024, 768)]:
            check(browser, *args)
            print("OK", args)
        browser.close()
