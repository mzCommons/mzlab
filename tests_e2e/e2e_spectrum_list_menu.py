"""The list-only spectrum menu offers panel actions and restores the originating row."""
# covers: mzlab/web/spectrum-list.js, mzlab/web/spectrum-list-menu.js
from lib import ROOT, Run, free_port, ready, stage, sync_playwright, wait_for_js

SPEC = "E.panels.find(p => p.type === 'spec' && p.tab === E.tab)"


def check_menu(page, row, keyboard):
    if keyboard:
        row.press("Shift+F10")
    else:
        row.click(button="right")
    menu = page.locator("#ctx")
    menu.locator('[data-azione="spec.disp"]').wait_for(state="visible")
    actions = menu.locator("[data-azione]").evaluate_all("""items => items.map(item => {
        const id = item.dataset.azione;
        return [id, AZIONI.get(id)?.scope];
    })""")
    assert all(scope == "panel" for _, scope in actions), actions
    if keyboard:
        assert menu.evaluate("m => m.contains(document.activeElement)")
    page.keyboard.press("Escape")
    menu.wait_for(state="hidden")
    wait_for_js(page, "document.activeElement.matches('.sl-list tbody th button')")
    assert row.evaluate("button => button === document.activeElement")
    return actions


def check_search(page, row):
    rows = page.locator(".sl-list:visible tbody tr")
    snapshot = "rs => rs.map(r => [r.dataset.j, r.querySelector('button').getAttribute('aria-pressed')])"
    before = rows.evaluate_all(snapshot)
    row.press("Shift+F10")
    menu = page.locator("#ctx")
    search = menu.get_by_role("searchbox", name="Search commands")
    search.wait_for()
    assert search.evaluate("e => e === document.activeElement")
    for name in ("View", "Actions"):
        assert menu.get_by_role("group", name=name, exact=True).count() == 1
    search.fill("no such command")
    menu.get_by_text("No matching commands", exact=True).wait_for()
    assert menu.locator('[role^="menuitem"]').count() == 0
    search.press("Escape")
    assert search.input_value() == "" and menu.is_visible()
    search.press_sequentially("COPY list")
    # Candidate navigation, confirmation and cancellation belong to the input method.
    for key in ("ArrowDown", "ArrowUp", "Enter", "Escape"):
        assert search.evaluate("""(input, key) => input.dispatchEvent(new KeyboardEvent("keydown", {
            key, isComposing:true, bubbles:true, cancelable:true
        }))""", key), key
        assert menu.is_visible() and search.input_value() == "COPY list", key
        assert search.evaluate("e => e === document.activeElement"), key
    search.press("ArrowDown")
    item = menu.get_by_role("menuitem", name="Copy list", exact=True)
    assert item.evaluate("e => e === document.activeElement")
    page.keyboard.press("Escape")
    assert search.input_value() == "" and menu.is_visible()
    search.press("Escape")
    assert row.evaluate("e => e === document.activeElement")
    assert rows.evaluate_all(snapshot) == before
    trigger = page.get_by_role("button", name="Table commands", exact=True)
    trigger.click()
    search.click()
    assert search.is_visible() and search.evaluate("e => e === document.activeElement")
    page.mouse.click(2, 2)
    menu.wait_for(state="hidden")
    trigger.click()
    search.click()
    search.fill("relative bars")
    bars = menu.get_by_role("menuitemcheckbox", name="Relative bars")
    initial = bars.get_attribute("aria-checked")
    search.press("Enter")
    menu.wait_for(state="hidden")
    assert trigger.evaluate("e => e === document.activeElement")
    trigger.click()
    assert bars.get_attribute("aria-checked") != initial
    bars.click()
    assert rows.evaluate_all(snapshot) == before


run = Run(port=free_port(), wd="/tmp/wd_spectrum_list_menu")
try:
    with sync_playwright() as pw:
        page = run.page(pw, flow_hidden=True, viewport={"width": 1440, "height": 920})
        stage(page, [ROOT / "mzlab/web/esempi/FullScan-0min.mzML"])
        page.click("text=Load data")
        ready(page)
        wait_for_js(page, f"{SPEC}?._spectrumList && {SPEC}._a?.data?.[0]?.d?.mz?.length")
        page.evaluate(f"setActive({SPEC})")
        modes = page.locator(".sl-modes:visible")
        modes.get_by_role("button", name="List", exact=True).click()
        modes.get_by_role("button", name="Plot", exact=True).click()
        ready(page)
        assert page.evaluate(f"{SPEC}._spectrumList.mode === 'list' && {SPEC}.cv.inert")
        row = page.locator(".sl-list:visible tbody th button").nth(1)
        mouse = check_menu(page, row, False)
        assert check_menu(page, row, True) == mouse
        check_search(page, row)
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
        print("OK spectrum list panel menu, keyboard parity and focus return")
finally:
    run.close()
