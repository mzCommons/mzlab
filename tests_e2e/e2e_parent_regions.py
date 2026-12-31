"""Synthetic SVG contract shared by the overview and inspector. No report schema."""
# covers: flow/lazy/parent-regions.js
from pathlib import Path

from playwright.sync_api import sync_playwright

SOURCE = Path(__file__).resolve().parents[1] / "flow/lazy/parent-regions.js"


def check(page):
    page.route("https://fixture.invalid/", lambda route: route.fulfill(
        content_type="text/html", body='<svg viewBox="0 0 200 80" role="img" aria-label="Parent">'
        '<polyline points="20,40 60,20 100,40 140,20 180,40" fill="none" stroke="currentColor"/></svg>'))
    page.route("https://fixture.invalid/module.js", lambda route: route.fulfill(
        path=SOURCE, content_type="text/javascript"))
    page.goto("https://fixture.invalid/")
    page.evaluate("""async () => {
      const {parentRegions} = await import('/module.js');
      const parent = document.querySelector('svg');
      const legacy = parentRegions(parent.cloneNode(true), 'Region');
      if (legacy.querySelector('path, select') || !legacy.querySelector('polyline')) throw Error('Legacy');
      const site = (label, x) => ({label, bounds: new DOMRectReadOnly(x, 10, 30, 50)});
      document.body.append(parentRegions(parent, 'Region', [
        {label:'Equivalent ends', sites:[site('Left', 5), site('Right', 165)]},
        {label:'Alternative', sites:[site('Middle', 85)]},
        {label:'Unknown', sites:[{label:'Unlocalized'}]}
      ]));
    }""")
    picker = page.get_by_role("combobox", name="Region")
    assert picker.locator("optgroup").first.locator("option").count() == 2
    for width, theme, zoom in [(1440, "light", 1), (768, "dark", 1.25)]:
        page.set_viewport_size({"width": width, "height": 900})
        page.evaluate("""([theme,z]) => {
          document.documentElement.style.cssText = 'color-scheme:'+theme+';zoom:'+z;
        }""", [theme, zoom])
        page.keyboard.press("Tab")
        assert picker.evaluate("e => e.matches(':focus-visible')")
        for index, x in enumerate([5, 165, 85, None]):
            picker.press("ArrowDown" if index else "Home")
            assert picker.evaluate("e => e.selectedIndex") == index
            mark = page.locator("svg path")
            assert mark.count() == int(x is not None)
            if x is not None:
                assert mark.evaluate("p => p.getBBox().x") == x
                assert mark.get_attribute("stroke-dasharray")
            assert page.locator("svg polyline").is_visible()
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        picker.press("Shift+Tab")


if __name__ == "__main__":
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch()
        check(browser.new_page())
        browser.close()
