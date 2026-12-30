"""Open link reports named progress while waiting and clears busy after success or failure."""
# covers: mzlab/web/public-link.js
import re
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port

# Hold each request until the browser has exposed the intermediate state.
SOURCE = """() => {
  const pending = () => new Promise((ok, fail) => {
    window.finishLink = ok;
    window.failLink = () => fail(new Error("Synthetic failure"));
  });
  window.MZLAB_PUBLIC = {
    list: pending,
    get: (runs, progress) => { progress(250000); return pending(); },
    stop() {}
  };
}"""
RECORD = {"title": "Synthetic", "page": "https://example.invalid/record",
          "runs": [{"name": "demo.mzML", "known": True, "bytes": 1000000, "files": []}]}


def check(page):
    dialog = page.locator("#publinkdlg")
    bar = dialog.locator("#pl-bar")
    go = dialog.locator("#pl-go")

    def pending():
        expect(bar).to_be_visible()
        expect(bar).to_have_accessible_name(re.compile(r"\S"))
        expect(dialog).to_have_attribute("aria-busy", "true")
        expect(go).to_be_disabled()

    def idle():
        expect(bar).to_be_hidden()
        assert dialog.get_attribute("aria-busy") in (None, "false")

    page.locator("#linkpick").click()
    field = dialog.locator("#pl-in")
    field.fill("zenodo:7000001")
    field.press("Enter")
    pending()
    assert bar.get_attribute("value") is None
    page.evaluate("failLink()")
    expect(dialog.locator("#pl-msg")).to_have_text("Synthetic failure")
    idle()
    go.click()
    pending()
    page.evaluate("record => finishLink(record)", RECORD)
    expect(dialog.get_by_role("checkbox")).to_be_checked()
    idle()
    for fail in (True, False):
        go.click()
        pending()
        expect(bar).to_have_attribute("value", "250000")
        expect(bar).to_have_attribute("max", "1000000")
        if fail:
            page.evaluate("failLink()")
            expect(dialog.locator("#pl-msg")).to_have_text("Synthetic failure")
            expect(go).to_be_enabled()
        else:
            page.evaluate("finishLink([])")
            expect(dialog).to_be_hidden()
        idle()


run = Run(port=free_port(), wd="/tmp/wd_public_link_progress")
try:
    with sync_playwright() as pw:
        page = run.page(pw, viewport={"width": 1280, "height": 800})
        page.evaluate(SOURCE)
        for theme in ("light", "dark"):
            page.evaluate("theme => document.documentElement.dataset.theme = theme", theme)
            check(page)
            print("OK Open link progress", theme)
finally:
    run.close()
