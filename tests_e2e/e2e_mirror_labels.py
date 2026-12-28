"""Library mirror labels: the base peak of each half keeps its m/z label next to the caption and the left edge; weaker labels are the ones hidden."""
# covers: mzlab/web/libreria-ms1.js
from pathlib import Path

from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"


def exercise(pg):
    pg.route("**/*", lambda route: route.fulfill(content_type="text/html", body="<main></main>"))
    pg.goto("http://localhost/")
    pg.evaluate("window.I18N = {t: k => k}")
    # mirrorLabels is defined before the script finishes registering LIB.myLab.
    errors = []
    pg.on("pageerror", lambda error: errors.append(str(error)))
    pg.add_script_tag(content=(WEB / "libreria.js").read_text())
    pg.add_script_tag(content=(WEB / "libreria-ms1.js").read_text())
    assert not errors, errors
    got = pg.evaluate("""() => {
      const g = {measureText: s => ({width: 7 * String(s).length})};   // 7 px per character, like the 12 px canvas font
      // the plot starts at x = 56; the base peak is 90 px to the right of it, under the caption «experimental», and its bar reaches the top
      const e = {X: m => 56 + (m - 75) * 6, mid: 120, half: 100, ml: 56, mr: 14, W: 700, H: 300, mt: 14, mb: 34};
      const mz = [76, 90, 91, 150], it = [0.3, 1, 0.5, 0.6];   // 90 is the base peak, 91 sits under its label, 76 is next to the left edge
      const [up, low] = window.mirrorLabels(g, e, {mz, it, hr: true}, {mz, it, prec: 300}, {q: new Set([1, 3]), l: new Set([1, 3])});
      return {up: [...up].sort(), low: [...low].sort()};
    }""")
    for half in ("up", "low"):
        assert 1 in got[half], got            # the base peak always keeps its label
        assert 2 not in got[half], got        # a weaker label that touches it is the one hidden
        assert 3 in got[half] and 0 in got[half], got   # the others stay, the one next to the left edge too


if __name__ == "__main__":
    with sync_playwright() as driver:
        browser = driver.chromium.launch()
        try:
            exercise(browser.new_page())
        finally:
            browser.close()
    print("OK mirror labels: the base peak keeps its label")
