"""Two stacked TICs export as SVG only: a baseline and a numbered label per row, no file names unless chosen. The PNG is not offered."""
# covers: mzlab/web/grafici.js, mzlab/web/figure-chrom.js, mzlab/web/figure-scene.js, mzlab/web/figure-preview.js
import xml.etree.ElementTree as ET

from lib import ROOT, Run, free_port, ready, sync_playwright, wait_for_js
from lib_hr import load

FILES = ["FullScan-0min.mzML", "FullScan-10min.mzML"]


def export_svg(pg, include_names):
    pg.locator('.pnl.chrom:visible [data-a="dl"]:visible').first.click()
    pg.locator("#ctx").get_by_role("menuitem", name="Export figure", exact=True).click()
    dialog = pg.locator("dialog.figure-preview")
    dialog.locator("img").wait_for()
    assert dialog.locator("[name=format] option").all_inner_texts() == ["SVG", "PowerPoint"], "no PNG: its pixels would carry the names of the rows"
    dialog.locator("summary").click()
    dialog.locator("[name=legend]").check()
    if include_names:
        dialog.locator("[name=file]").check()
    pg.wait_for_function("document.querySelector('dialog.figure-preview output').textContent.includes('px')")
    preview = dialog.locator("img").evaluate("async img => (await fetch(img.src)).text()")
    with pg.expect_download() as download:
        dialog.get_by_role("button", name="Save SVG").click()
    data = download.value.path().read_bytes()
    assert data == preview.encode("utf-8"), "saved SVG differs from the active preview"
    return data


with sync_playwright() as pw:
    r = Run(port=free_port(), wd="/tmp/wd_figure_chrom_stack")
    try:
        pg = r.page(pw, flow_hidden=True, touch=False, viewport={"width": 1440, "height": 920})
        load(pg, [ROOT / "mzlab/web/esempi" / f for f in FILES], wait=0, n=2)
        ready(pg)
        wait_for_js(pg, "E.panels.some(p => p.type === 'chrom' && p._a?.sr?.length >= 1)")
        pg.evaluate("E.files.forEach(f => f.vis = true); syncBrowse(); redrawAll()")  # at first load only the first file is open
        wait_for_js(pg, "E.panels.some(p => p.type === 'chrom' && p._a?.sr?.length === 2 && p._a.chromFigure?.())")
        pg.evaluate("async () => { const p = E.panels.find(q => q.type === 'chrom'); p.mode = 'stk'; await draw(p); }")
        wait_for_js(pg, "E.panels.some(p => p.type === 'chrom' && p._a?.stk && p._a.sr.length === 2 && p._a.chromFigure?.())")
        for names in (False, True):
            data = export_svg(pg, names)
            root = ET.fromstring(data)
            assert not root.findall(".//{*}image"), "expected vector traces without embedded images"
            lines = root.findall(".//{*}path") + root.findall(".//{*}polyline") + root.findall(".//{*}line")
            assert len(lines) >= 4 + 2, len(lines)  # two traces, two row baselines and the axes
            text = " ".join("".join(t.itertext()) for t in root.findall(".//{*}text"))
            assert "#1" in text and "#2" in text and "separate rows" in text, text
            assert ("FullScan" in text) == names, text
        errors = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
        assert not errors, errors
        print("OK two stacked TICs: SVG only, numbered rows, names only on request")
    finally:
        r.close()
