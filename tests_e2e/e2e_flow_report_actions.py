"""Tab through each optional report and its own actions, including a change of layout."""
# covers: flow/lazy/flow-button-reports.js
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[1]
with sync_playwright() as pw:
    browser = pw.chromium.launch()
    page = browser.new_page(viewport={"width": 1440, "height": 900})
    page.set_content('<button id="samptab">Samples</button><div id="flow-review"></div><button id="after">Next</button>')
    page.evaluate("""() => {
      const labels = {};
      window.I18N = {add: (_, data) => Object.assign(labels, data), t: key => labels[key] || key};
      window.QTOOLS = {guided: {
        node: (tag, text = '') => Object.assign(document.createElement(tag), {textContent:text}),
        button: (text, onclick) => Object.assign(document.createElement('button'), {textContent:text, onclick})
      }};
    }""")
    for catalog in ("flow-button", "more-feat-lst"):
        page.add_script_tag(path=ROOT / f"mzlab/web/lang/en/{catalog}.js")
    page.add_script_tag(path=ROOT / "flow/lazy/flow-button-reports.js")
    page.evaluate("""() => {
      window.actions = [];
      document.querySelector('#samptab').onclick = () => actions.push('sample');
      const reports = QTOOLS.guided.reportChoice(['blank', 'occurrence', 'libraries'], new Set(['blank']),
        {searched:false, add: () => actions.push('inputs')});
      document.querySelector('#flow-review').append(reports.box);
      reports.show([{id:'blank', missing:['blank']}, {id:'occurrence', missing:['sample']}], false);
    }""")
    asks = page.locator(".flow-asks")
    ticks = asks.get_by_role("checkbox")
    sample = asks.get_by_role("button", name="Sample table")
    add = asks.get_by_role("button", name="Add report inputs (JSON)")
    summary = asks.locator("summary")

    def move(key, target):
        page.keyboard.press(key)
        expect(target).to_be_focused(timeout=1800)

    for width, zoom in ((1440, 1), (640, 1), (1440, 2)):
        page.set_viewport_size({"width": width, "height": 900})
        page.evaluate("z => document.documentElement.style.zoom = z", zoom)
        summary.focus()
        move("Tab", ticks.first)
        move("Tab", sample)
        move("Shift+Tab", ticks.first)
        move("Tab", sample)
        page.keyboard.press("Enter")
        move("Tab", ticks.nth(1))
        move("Tab", sample)
        move("Tab", add)
        move("Shift+Tab", sample)
        move("Tab", add)
        page.keyboard.press("Space")
        move("Tab", ticks.last)
        move("Tab", page.locator("#after"))
        move("Shift+Tab", ticks.last)
        expect(ticks.first).to_be_checked()
        expect(ticks.nth(1)).not_to_be_checked()
    assert page.evaluate("actions") == ["sample", "inputs"] * 3

    # Crossing the breakpoint with focus inside the current report must not drop it.
    page.evaluate("document.documentElement.style.zoom = 1")
    summary.focus()
    move("Tab", ticks.first)
    move("Tab", sample)
    for width in (640, 1440):
        page.set_viewport_size({"width": width, "height": 900})
        page.wait_for_function("(narrow) => !!document.querySelector('.flow-asks aside').closest('details') === narrow",
                               arg=width == 640)
        expect(sample).to_be_focused()
    move("Shift+Tab", ticks.first)
    # Closing More reports hides the current checkbox. Shift+Tab must still leave its actions.
    move("Shift+Tab", summary)
    page.keyboard.press("Enter")
    move("Tab", sample)
    move("Shift+Tab", summary)
    browser.close()
