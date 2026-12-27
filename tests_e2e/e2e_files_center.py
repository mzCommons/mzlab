"""Files sidebar download alignment, wrapping and keyboard focus on the built site."""
# covers: mzlab/web/app-files-panel.css
from playwright.sync_api import sync_playwright
from lib import Run, frames, free_port

run = Run(port=free_port(), wd="/tmp/wd_files_center")
try:
    with sync_playwright() as pw:
        page = run.page(pw, viewport={"width": 1440, "height": 900})
        link = page.locator("#sb-pane #dlrow a.dl-b")
        link.wait_for(timeout=10000)
        href = link.get_attribute("href")
        assert href
        label = link.locator("span").inner_text()
        for width in (240, 460):
            for theme in ("light", "dark"):
                for zoom in (1, 1.25):
                    page.evaluate("""([width,theme,zoom]) => {
                        UIP.theme = theme; uipApply();
                        document.documentElement.style.zoom = zoom;
                        BARRA.setWidth(width);
                    }""", [width, theme, zoom])
                    frames(page, 4)
                    for text in (label, label + " for this computer with additional tools"):
                        link.locator("span").evaluate("(el, text) => el.textContent = text", text)
                        link.focus()
                        page.keyboard.press("Shift+Tab")
                        page.keyboard.press("Tab")
                        assert link.get_attribute("href") == href
                        metrics = link.evaluate("""a => {
                            const row = a.closest('#dlrow'), r = row.getBoundingClientRect();
                            const b = a.getBoundingClientRect(), s = getComputedStyle(a);
                            return [b.left-r.left, r.right-b.right, a.offsetHeight,
                                a.matches(':focus-visible'), s.outlineStyle,
                                row.scrollWidth-row.clientWidth, a.scrollWidth-a.clientWidth,
                                a.scrollHeight-a.clientHeight];
                        }""")
                        left, right, height, focused, outline, *overflow = metrics
                        assert abs(left-right) <= 1, (width, theme, zoom, metrics)
                        assert height >= 36 and focused and outline != "none", metrics
                        assert max(overflow) <= 1, metrics
                        if width == 240 and text != label:
                            assert height > 36, "extended label should wrap"
finally:
    run.close()
    run.report()
