"""MRM actions stay reachable while scrolling to manual results on a tablet."""
# covers: mzlab/web/app-pbar.css
from playwright.sync_api import sync_playwright
from lib import Run, bar, frames, free_port, mz, ready, wait_for_js


def assert_visible(page):
    frames(page, 4)
    actions = page.locator(".pnl.mrm > .hd")
    assert actions.locator("button.canb").is_visible()
    assert actions.locator("button.x").is_visible()
    blocked = actions.evaluate("""header => {
      const bottom = document.querySelector('#pbar').getBoundingClientRect().bottom;
      return [...header.querySelectorAll('button')].filter(b => {
        const r = b.getBoundingClientRect();
        return r.width && r.height && (r.top < bottom ||
          !b.contains(document.elementFromPoint(r.x + r.width/2, r.y + r.height/2)));
      }).map(b => b.className);
    }""")
    assert not blocked, blocked


def check(browser):
    run = Run(port=free_port(), wd="/tmp/wd_mrm_sticky")
    try:
        page = run.page(browser, viewport={"width": 768, "height": 1024}, has_touch=True, is_mobile=True)
        page.set_input_files("#pick", [mz("B_MRM-t0"), mz("B_MRM-t5")])
        ready(page)
        page.click("text=Load data")
        ready(page)
        wait_for_js(page, "E.panels.some(p => p.type === 'mrm' && p._a)", 60000)
        bar(page, ".pnl.mrm", "iauto")
        frames(page, 3)
        plot = page.locator(".pnl.mrm canvas").first
        box = plot.bounding_box()
        page.evaluate("""async () => {
          const integration = await intClickMod(), go = integration.go;
          window.clicksDone = 0;
          integration.go = async (...args) => {
            try { return await go(...args); } finally { window.clicksDone++; }
          };
        }""")
        integrated = "E.panels.some(p => p.type === 'mrm' && p.ints?.length)"
        for i, fraction in enumerate((.70, .71, .69, .72)):
            page.mouse.click(box["x"] + box["width"] * fraction, box["y"] + box["height"] / 2)
            wait_for_js(page, f"window.clicksDone > {i}", 60000)
            frames(page, 3)
            if page.evaluate(integrated):
                break
        assert page.evaluate(integrated)
        toggle = page.locator("#manint-h")
        toggle.wait_for(state="visible", timeout=60000)
        assert_visible(page)
        if toggle.get_attribute("aria-expanded") != "true":
            toggle.tap()
        page.locator("#manint").evaluate("e => e.scrollIntoView({block:'center'})")
        assert page.evaluate("scrollY > 0")
        assert_visible(page)
        button = page.locator(".pnl.mrm > .hd button.canb").first
        button.focus()
        page.keyboard.press("Tab")
        page.keyboard.press("Shift+Tab")
        assert button.evaluate("e => e.matches(':focus-visible')")
        assert_visible(page)
        button.tap()
    finally:
        run.close()


if __name__ == "__main__":
    with sync_playwright() as playwright:
        check(playwright)
