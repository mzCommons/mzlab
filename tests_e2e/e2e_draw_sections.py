"""Draw sections, including canvas entry points and keyboard and touch navigation."""
# covers: mzlab/web/disegno-riquadri.js, mzlab/web/app-data-toolbar.css
from pathlib import Path
from tempfile import TemporaryDirectory

from lib import Run, free_port, sync_playwright, wait_for_js


def selected(page, name):
    tab = page.locator("#draw-sections [aria-selected=true]")
    assert tab.count() == 1 and tab.get_attribute("id") == "draw-" + name
    panel = page.locator("#v-draw aside [role=tabpanel]:visible")
    assert panel.count() == 1 and panel.get_attribute("id") == tab.get_attribute("aria-controls")
    assert panel.get_attribute("aria-labelledby") == tab.get_attribute("id")
    assert page.locator("#draw-sections [tabindex='0']").count() == 1
    for selector in ("#ex-smi", "#ex-open", "#ed-grp"):
        assert page.is_visible(selector), selector


def exercise(page, touch):
    page.click("#nav [data-v=draw]")
    wait_for_js(page, "window.TPDraw?.ready() && document.querySelector('#chk-card .rq-tg')", 60000)
    if touch:      # Draw hides its side cards by itself on a tablet, a moment after it is ready: a press before that would be undone by it
        wait_for_js(page, "document.querySelector('#v-draw').classList.contains('noside')")
    if page.evaluate("document.querySelector('#v-draw').classList.contains('noside')"):
        page.click("#sb-toggle")
        page.locator("#draw-sections").wait_for(state="visible")
    selected(page, "structure")
    tabs = page.locator("#draw-sections")
    assert tabs.evaluate("t => t.scrollWidth <= t.clientWidth"), tabs.inner_text()
    # a wider letter (another system font, the font for dyslexia) puts the names on two lines: none goes out of sight
    assert tabs.evaluate("t => { t.style.letterSpacing = '1.5px'; const all = t.scrollWidth <= t.clientWidth; t.style.letterSpacing = ''; return all; }")
    assert tabs.get_by_role("tab").count() == 2
    if touch:
        page.locator("#draw-reactivity").tap()
        selected(page, "reactivity")
        page.locator("#draw-structure").tap()
    else:
        page.focus("#draw-structure")
        for key, name in [("ArrowRight", "reactivity"), ("ArrowRight", "structure"), ("End", "reactivity"), ("Home", "structure"), ("ArrowLeft", "reactivity"), ("ArrowLeft", "structure")]:
            page.keyboard.press(key)
            selected(page, name)
            assert page.evaluate("document.activeElement.id") == "draw-" + name
    selected(page, "structure")
    assert not page.is_visible("#mech-arrow") and not page.is_visible("#cut-line")
    page.evaluate("document.dispatchEvent(new CustomEvent('mzlab-card-open', {detail: document.querySelector('#chk-card')}))")
    selected(page, "structure")                                                                  # the check is in the Editor menu: it opens there, the tab stays
    assert page.is_visible("#chk-card-b") and page.is_visible("#draw-editor-body")
    page.click("#ex-open")   # a press on another footer button closes the menu after its click: the click must not be lost
    wait_for_js(page, "document.querySelector('#ex-dlg').open")
    assert not page.is_visible("#draw-editor-body")
    page.keyboard.press("Escape"); wait_for_js(page, "!document.querySelector('#ex-dlg').open")
    page.click("#draw-editor"); assert page.is_visible("#draw-editor-body")
    page.click("#draw-editor"); assert not page.is_visible("#draw-editor-body")
    tool = page.frame_locator("#kframe").locator('[data-tp="bond-cuts"]')
    tool.click()
    wait_for_js(page, "document.querySelector('#cut-line').getAttribute('aria-pressed') === 'true'")
    selected(page, "structure")
    assert not page.is_visible("#cut-line"), "the options are in the menu of the tool, not in the panel"
    page.frame_locator("#kframe").locator("#tp-bar [data-palette]").nth(1).press("Enter")
    assert not page.is_visible("#cut-layer")
    assert page.is_visible("#mech-layer")
    page.click("#draw-reactivity")
    wait_for_js(page, "document.querySelector('#mech-layer').getClientRects().length === 0")
    if page.viewport_size["width"] >= 1024:
        assert page.locator("#v-draw aside").bounding_box()["x"] < page.locator("#kframe").bounding_box()["x"]
        assert page.locator("#ex-smi").bounding_box()["width"] >= 130


with sync_playwright() as pw:
    for width, height in [(1440, 900), (1280, 800), (1024, 768), (768, 1024)]:
        with TemporaryDirectory() as tmp:
            run = Run(port=free_port(), wd=str(Path(tmp) / "wd"))
            try:
                touch = width <= 1024
                page = run.page(pw, draw_cards=True, touch=touch, viewport={"width": width, "height": height})
                exercise(page, touch)
                assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
                print("OK Draw sections", width, height)
            finally:
                run.close()
