"""Mirror SVG: a caption or library name wider than the figure is cut with an ellipsis and keeps its full text in a <title>;
the bars have the colours and the widths of the screen (shifted, same neutral loss, paired, alone; rare and common pairs)."""
# covers: mzlab/web/ident-specchio.js
import re
from pathlib import Path

from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"


def exercise(pg):
    pg.route("**/*", lambda route: route.fulfill(content_type="text/html", body="<main></main>"))
    pg.goto("http://localhost/")
    src = (WEB / "ident-specchio.js").read_text()
    pg.evaluate("window.I18N = {t: k => k}; window.EH = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;')")
    got = pg.evaluate("""async src => {
      const url = URL.createObjectURL(new Blob([src], {type: 'text/javascript'}));
      const {svgOf} = await import(url);
      const X = m => 56 + (m - 50) * 4, long = "Very long compound name ".repeat(12);
      const cv = {_mg: {X, mid: 100, half: 80, W: 400, H: 260, lo: 50, hi: 150, q: {mz: [60, 100], it: [1, 0.5], hr: false, prec: 0}, r: {mz: [60, 100], it: [1, 0.5], pairs: [], name: long, prec: 0}, lblq: new Set([0]), lbll: new Set([1])}};
      return svgOf(cv, [long, "short"], false);
    }""", src)
    assert "<title>Very long compound name" in got and "…</text>" in got, got[:400]
    assert got.count("Very long compound name") >= 4 and "short" in got
    svg = pg.evaluate("""async src => {
      const {svgOf} = await import(URL.createObjectURL(new Blob([src], {type: 'text/javascript'})));
      const X = m => 56 + (m - 50) * 4, mz = [60, 80, 100, 120], it = [1, 1, 1, 1], none = new Set();
      window.mirrorWeight = () => (dir, i) => i ? 1 : 3;                                  // the width the screen asks for: a rare pair, then a common one
      const cv = {_mg: {X, mid: 100, half: 80, W: 400, H: 260, lo: 50, hi: 150, q: {mz, it, hr: false, prec: 0}, r: {mz, it, pairs: [[0, 0, 0], [1, 1, 1]], name: "x", prec: 0},
        lblq: none, lbll: none, nlq: new Set([2]), nll: new Set([2])}};
      return svgOf(cv, ["x"], false);
    }""", src)
    bars = re.findall(r'<line x1="([\d.]+)"[^>]* x2="\1"[^>]* stroke="(#[0-9A-Fa-f]{6})" stroke-width="([\d.]+)"', svg)
    want = [("#0072B2", "3"), ("#009E73", "1"), ("#D55E00", "1.3"), ("#8a8f98", "1.3")]
    assert [b[1:] for b in bars] == want * 2, bars


if __name__ == "__main__":
    with sync_playwright() as driver:
        browser = driver.chromium.launch()
        try:
            exercise(browser.new_page())
        finally:
            browser.close()
    print("OK mirror svg: long names are cut and keep a title")
