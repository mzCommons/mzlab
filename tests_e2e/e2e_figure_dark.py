"""«Export figure» from the dark theme has dark ink on a transparent background, in the PNG and in the SVG, as on white paper.
The panel on screen comes back with the colours of the page."""
# covers: mzlab/web/pannelli.js, mzlab/web/figure-preview.js, mzlab/web/figure-chrom.js
import io
import re

from PIL import Image

from lib import ROOT, Run, frames, loaded, open_first, ready, sync_playwright, wait_for_js

def save(pg, kind, fmt):
    pg.locator(f'.pnl.{kind}:visible [data-a="dl"]:visible').first.click()
    pg.locator("#ctx").get_by_role("menuitem", name="Export figure", exact=True).click()
    dialog = pg.locator("dialog.figure-preview")
    dialog.locator("img").wait_for()
    dialog.locator("[name=background]").select_option("transparent")
    dialog.locator("[name=format]").select_option(fmt)
    button = dialog.locator(".figure-save")
    wait_for_js(pg, "!document.querySelector('dialog.figure-preview .figure-save').disabled")
    with pg.expect_download() as download:
        button.click()
    data = download.value.path().read_bytes()
    dialog.wait_for(state="detached")
    ready(pg)
    return data


def figures(p):
    r = Run(port=8881, wd="/tmp/wd_figure_dark")
    try:
        pg = r.page(p, viewport={"width": 1280, "height": 900}, color_scheme="dark")
        pg.set_input_files("#pick", [str(ROOT / "mzlab" / "web" / "esempi" / "FullScan-0min.mzML")])
        loaded(pg); open_first(pg); ready(pg)
        assert pg.evaluate("isDark()")
        for kind in ("chrom", "spec"):
            live = f"E.panels.find(q => q.tab === E.tab && q.type === '{kind}').cv.toDataURL()"
            before = pg.evaluate(live)
            png = Image.open(io.BytesIO(save(pg, kind, "png"))).convert("RGBA")
            axis = png.crop((0, 0, 44, png.height)).tobytes()          # the numbers and the title of the intensity axis
            tones = [max(axis[i:i + 3]) for i in range(0, len(axis), 4) if axis[i + 3] > 200]
            assert len(tones) > 100 and max(tones) < 150, f"{kind}: pale axis text on a transparent figure ({len(tones)}, {max(tones, default=0)})"
            fills = set(re.findall(r'<text[^>]* fill="(#[0-9a-f]{6})"', save(pg, kind, "svg").decode()))
            assert fills and all(int(f[i:i + 2], 16) < 128 for f in fills for i in (1, 3, 5)), (kind, fills)
            frames(pg, 4)
            assert not pg.evaluate("EXPORTING") and pg.evaluate(live) == before, f"{kind}: the panel kept the colours of the figure"
        assert not [e for e in r.errs if e[0] in ("pageerror", "console.error")], r.errs
    finally:
        r.close()


with sync_playwright() as pw:
    figures(pw)
print("OK dark theme figures")
