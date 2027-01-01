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


def open_docs(page):
    page.locator("button[data-help=header]").click()
    page.locator("#helppop a[data-docs]").click()


def check_about_offline(page, home, cancel):
    page.goto(home)
    page.wait_for_function("typeof S !== 'undefined' && !!S.view", timeout=60000)
    button = page.locator("button[data-help=header]")
    held = []
    pattern = "**/help-about.js*"
    page.route(pattern, lambda r: held.append(r))
    with page.expect_request(pattern):
        button.focus()  # starts the preload
        # Observe the actual load so the negative assertion waits for its rejection.
        page.evaluate("""() => {
            const load = window.sayLoading;
            window.sayLoading = job => {
                window.sayLoading = load;
                window.aboutJob = job;
                return load(job);
            };
        }""")
        page.keyboard.press("Enter")
    while not held:         # the request is announced before its route is called
        page.evaluate("() => new Promise(requestAnimationFrame)")
    if cancel:
        page.keyboard.press("Escape")
    held[0].abort("internetdisconnected")
    page.unroute(pattern)
    assert page.evaluate("() => window.aboutJob.then(() => false, () => true)")
    notice = page.locator("#askdlg")
    if not cancel:
        expect(notice).to_be_visible()
        expect(notice.locator("#askok")).to_be_focused()
        page.keyboard.press("Escape")
    expect(notice).to_be_hidden()
    expect(page.locator("#helppop")).to_be_hidden()
    expect(button).to_be_focused()


def check(page, home, width, height):
    page.set_viewport_size(dict(width=width, height=height))
    page.goto(home)
    page.wait_for_function("typeof S !== 'undefined' && !!S.view", timeout=60000)
    button = page.locator("button[data-help=header]")
    button.click()
    expect(page.locator('#helppop a[data-docs]')).to_have_count(1)
    expect(page.locator('#helppop a[href$="/tutorial-mrm.md"]')).to_have_count(0)  # one guide among many: the manual links it
    page.locator("#helppop a[data-docs]").click()
    panel = page.locator("#docs-panel")
    expect(panel).to_be_visible()
    expect(panel.locator("button")).to_be_focused()
    frame = page.frame_locator("#docs-panel iframe")
    expect(frame.locator("h1").first).to_be_visible()
    assert panel.evaluate("e => e.scrollWidth <= e.clientWidth")
    assert panel.evaluate("e => e.getBoundingClientRect().top >= document.querySelector('header').getBoundingClientRect().bottom - 1"), "the header of the program does not cover the bar of the panel"
    panel.locator("button").click(trial=True)
    assert frame.locator("h1").first.evaluate("e => e.getBoundingClientRect().top") < 160, "the text comes first, not the list of pages"
    assert frame.locator("html").evaluate("e => [...e.classList].join()") == "framed", "the light theme of the program"
    expect(frame.locator(".top .open")).to_be_hidden()
    frame.locator(".top .contents").click()
    expect(frame.locator("#contents a").first).to_be_in_viewport()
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
            page = server.page(p, service_workers="block")   # the requests of a service worker pass by page.route: the panel would show the 404 of a site without docs/
            home = f"http://127.0.0.1:{server.port}/"
            page.route(home + "docs/**", lambda route: route.fulfill(path=Path(dest) / route.request.url.split("/docs/")[1]))
            page.wait_for_function("typeof S !== 'undefined' && !!S.view", timeout=60000)
            expect(page.locator("#docs-panel")).to_have_count(0)
            held = []
            page.route("**/search-data.js*", lambda r: held.append(r))   # no answer yet: the short header does not wait for the search index
            open_docs(page)
            expect(page.frame_locator("#docs-panel iframe").locator("h1").first).to_be_visible()
            assert page.frame_locator("#docs-panel iframe").locator("html").evaluate("e => e.className") == "framed"
            assert held
            held[0].abort()
            page.keyboard.press("Escape")
            page.unroute("**/search-data.js*")
            for size in [(1280, 800), (1440, 900), (820, 1180), (1180, 820)]:
                check(page, home, *size)
            page.emulate_media(color_scheme="dark")
            open_docs(page)
            expect(page.frame_locator("#docs-panel iframe").locator("body")).to_have_css("background-color", "rgb(242, 245, 249)")   # a dark computer, a light program
            page.keyboard.press("Escape")
            page.evaluate("document.documentElement.dataset.theme = 'dark'")
            open_docs(page)
            expect(page.frame_locator("#docs-panel iframe").locator("body")).to_have_css("background-color", "rgb(20, 23, 27)")
            page.keyboard.press("Escape")
            page.evaluate("window.MZLAB_DESKTOP = true")
            page.locator("button[data-help=header]").click()
            online = page.locator("#helppop a[data-docs]")
            expect(online).to_have_attribute("href", "https://mzcommons.github.io/mzlab/docs/")
            expect(online).to_have_attribute("target", "_blank")
            check_about_offline(page, home, cancel=False)
            check_about_offline(page, home, cancel=True)
    finally:
        server.close()
