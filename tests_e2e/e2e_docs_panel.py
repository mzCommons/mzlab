"""On-demand documentation, navigation and keyboard focus."""
# covers: mzlab/web/help.js, mzlab/web/help-about.js, mzlab/web/docs-panel.js, mzlab/web/app-cards.css
import os
from pathlib import Path
import sys
import tempfile

os.environ["MZLAB_SITO_PRODUZIONE"] = "1"
from lib import Run, axe_path, sync_playwright
from playwright.sync_api import expect

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import build_manual


def check(page, home, width, height):
    page.set_viewport_size(dict(width=width, height=height))
    page.goto(home + "?sito=docs")
    page.wait_for_function("typeof S !== 'undefined' && !!S.view", timeout=60000)
    button = page.locator("button[data-help=header]")
    button.click()
    expect(page.locator('a[href$="/tutorial-mrm.md"]')).to_have_count(1)
    page.locator("#helppop a[data-docs]").click()
    panel = page.locator("#docs-panel")
    expect(panel).to_be_visible()
    expect(panel.locator("button")).to_be_focused()
    frame = page.frame_locator("#docs-panel iframe")
    expect(frame.locator("h1").first).to_be_visible()
    assert panel.evaluate("e => e.scrollWidth <= e.clientWidth")
    if axe_path():
        page.add_script_tag(path=axe_path())
        errors = page.evaluate("""async () => (await axe.run('#docs-panel')).violations
            .filter(v => ['serious','critical'].includes(v.impact)).map(v=>v.id)""")
        assert not errors, errors
    expect(panel.locator("a")).to_have_attribute("target", "_blank")
    if width == 1440:
        frame.locator("body").evaluate("() => location.assign('start/open.html')")
        expect(panel.locator("a")).to_have_attribute("href", home + "docs/start/open.html")
    frame.locator("h1").first.click()
    page.keyboard.press("Escape")
    expect(panel).to_be_hidden()
    expect(button).to_be_focused()
    button.click()
    page.locator("#helppop a[data-docs]").click()
    expect(panel.locator("button")).to_be_focused()
    page.keyboard.press("Escape")
    expect(panel).to_be_hidden()
    print("OK", width, height)


if __name__ == "__main__":
    server = Run(port=8987, wd="/tmp/wd_docs_panel")
    try:
        with sync_playwright() as p, tempfile.TemporaryDirectory() as dest:
            assert not build_manual.build(Path(dest))
            page = server.page(p)
            home = f"http://127.0.0.1:{server.port}/"
            page.route(home + "docs/**", lambda route: route.fulfill(path=Path(dest) / route.request.url.split("/docs/")[1]))
            page.wait_for_function("typeof S !== 'undefined' && !!S.view", timeout=60000)
            expect(page.locator("#docslink, #docs-panel")).to_have_count(0)
            for size in [(1280, 800), (1440, 900), (820, 1180), (1180, 820)]:
                check(page, home, *size)
            page.evaluate("window.MZLAB_DESKTOP = true")
            page.locator("button[data-help=header]").click()
            online = page.locator("#helppop a[data-docs]")
            expect(online).to_have_attribute("href", "https://mzcommons.github.io/mzlab/docs/")
            expect(online).to_have_attribute("target", "_blank")
    finally:
        server.close()
