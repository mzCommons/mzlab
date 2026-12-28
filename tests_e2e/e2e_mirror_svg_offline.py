"""Mirror SVG reopened standalone and offline: dense spectra and a long name still draw, with no external reference and no overlapping m/z labels."""
# covers: mzlab/web/ident-specchio.js
from pathlib import Path

from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"


def make_svg(pg):
    pg.route("**/*", lambda route: route.fulfill(content_type="text/html", body="<main></main>"))
    pg.goto("http://localhost/")
    pg.evaluate("window.I18N = {t: k => k}; window.EH = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;')")
    # mirrorLabels is defined before the script finishes registering LIB.myLab.
    errors = []
    pg.on("pageerror", lambda error: errors.append(str(error)))
    pg.add_script_tag(content=(WEB / "libreria.js").read_text())
    pg.add_script_tag(content=(WEB / "libreria-ms1.js").read_text())
    assert not errors, errors
    src = (WEB / "ident-specchio.js").read_text()
    return pg.evaluate("""async src => {
      const {svgOf} = await import(URL.createObjectURL(new Blob([src], {type: 'text/javascript'})));
      const g = document.createElement('canvas').getContext('2d'); g.font = '12px system-ui';
      // 300 synthetic peaks per half between m/z 100 and 400, one pixel apart in places, so most labels must give way
      const n = 300, mz = Array.from({length: n}, (_, i) => 100 + i + (i % 7) * 0.0123), it = mz.map((_, i) => 0.05 + ((i * 37) % 100) / 105);
      const X = m => 56 + (m - 90) * 2.2, W = 760, long = 'Synthetic long compound name '.repeat(6);
      const q = {mz, it, hr: true}, r = {mz, it, prec: 300, pairs: [], name: long};
      const [lblq, lbll] = window.mirrorLabels(g, {X, mid: 120, half: 100, ml: 56, mr: 14, W, H: 300, mt: 14, mb: 34}, q, r, {q: new Set(), l: new Set()});
      const cv = {_mg: {X, mid: 120, half: 100, W, H: 300, lo: 90, hi: 400, q, r, lblq, lbll}};
      return {svg: svgOf(cv, [long, 'second line'], false), kept: [lblq.size, lbll.size]};
    }""", src)


def reopen_offline(browser, svg):
    ctx = browser.new_context()
    ctx.set_offline(True)
    pg = ctx.new_page()
    pg.goto("data:image/svg+xml;charset=utf-8," + __import__("urllib.parse").parse.quote(svg))
    got = pg.evaluate("""() => {
      const s = document.documentElement, boxes = [...s.querySelectorAll('text')].filter(t => /^\\d+\\.\\d+$/.test(t.textContent)).map(t => {
        const b = t.getBBox(); return {x0: b.x, x1: b.x + b.width, y: Math.round(t.getAttribute('y')), txt: t.textContent};
      });
      return {tag: s.tagName, w: s.getBoundingClientRect().width, boxes, decimals: [...new Set(boxes.map(b => b.txt.split('.')[1].length))]};
    }""")
    ctx.close()
    return got


def exercise(browser):
    out = make_svg(browser.new_page())
    svg = out["svg"]
    assert "http" not in svg.replace("http://www.w3.org/2000/svg", ""), "external reference in the SVG"
    assert out["kept"][0] < 300 and out["kept"][1] < 300 and min(out["kept"]) > 5, out["kept"]
    got = reopen_offline(browser, svg)
    assert got["tag"] == "svg" and got["w"] > 100, got
    assert len(got["boxes"]) == sum(out["kept"]), (len(got["boxes"]), out["kept"])
    assert got["decimals"] == [4], got["decimals"]   # a high-resolution mirror labels with 4 decimals, as the canvas does
    for a in got["boxes"]:
        for b in got["boxes"]:
            if a is not b and abs(a["y"] - b["y"]) < 6:
                assert a["x1"] <= b["x0"] + 1 or b["x1"] <= a["x0"] + 1 or a["x0"] == b["x0"] and a["txt"] == b["txt"], (a, b)


if __name__ == "__main__":
    with sync_playwright() as driver:
        browser = driver.chromium.launch()
        try:
            exercise(browser)
        finally:
            browser.close()
    print("OK mirror svg offline: dense spectra reopen with separate labels")
