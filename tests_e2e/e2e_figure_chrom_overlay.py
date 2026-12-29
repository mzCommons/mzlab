"""Two overlaid TICs export as SVG with one polyline each and a numbered colour legend. Names appear only when chosen."""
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
    dialog.locator("[name=format]").select_option("svg")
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


def check_sample_colors(pg):
    colors = ["#0072b2", "#cc6677"]
    pg.evaluate("""colors => E.files.forEach((f, i) => {
        f.color = colors[i];
        f.colorSet = true;
    })""", colors)
    live = "E.panels.find(p => p.type === 'chrom')._a.chromLines.map(line => line.color)"
    for theme in ("light", "dark"):
        pg.evaluate("theme => { UIP.theme = theme; uipApply(); redrawAll(); }", theme)
        ready(pg)
        wait_for_js(pg, "E.panels.some(p => p.type === 'chrom' && p._a?.chromFigure?.()?.length === 2)")
        assert pg.evaluate("isDark()") == (theme == "dark")
        assert pg.evaluate(live) == colors
        root = ET.fromstring(export_svg(pg, False))
        # The frame precedes the two traces in draw order. The legend uses text.
        traces = root.findall(".//{*}polyline")[-2:]
        assert [line.get("stroke") for line in traces] == colors, theme
        legend = {t.text: t.get("fill") for t in root.findall(".//{*}text")}
        assert [legend["#1"], legend["#2"]] == colors, theme
        assert pg.evaluate(live) == colors, f"{theme}: export changed the live traces"


with sync_playwright() as pw:
    r = Run(port=free_port(), wd="/tmp/wd_figure_chrom_overlay")
    try:
        pg = r.page(pw, flow_hidden=True, touch=False, viewport={"width": 1440, "height": 920})
        load(pg, [ROOT / "mzlab/web/esempi" / f for f in FILES], wait=0, n=2)
        ready(pg)
        wait_for_js(pg, "E.panels.some(p => p.type === 'chrom' && p._a?.sr?.length >= 1)")
        pg.evaluate("E.files.forEach(f => f.vis = true); syncBrowse(); redrawAll()")  # at first load only the first file is open
        wait_for_js(pg, "E.panels.some(p => p.type === 'chrom' && p._a?.sr?.length === 2 && p._a.chromFigure?.())")
        assert pg.evaluate("E.panels.find(p => p.type === 'chrom')._a.chromFigure?.()?.length") == 2
        for names in (False, True):
            data = export_svg(pg, names)
            root = ET.fromstring(data)
            assert not root.findall(".//{*}image"), "expected vector traces without embedded images"
            lines = root.findall(".//{*}path") + root.findall(".//{*}polyline")
            colors = {l.get("stroke") for l in lines if l.get("stroke") and l.get("stroke") != "none"}
            assert len(colors) >= 3, colors  # two traces plus the axes
            text = " ".join("".join(t.itertext()) for t in root.findall(".//{*}text"))
            assert "#1" in text and "#2" in text, text
            assert ("FullScan" in text) == names, text
        check_sample_colors(pg)
        errors = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
        assert not errors, errors
        print("OK two overlaid TICs: SVG polylines, numbered legend, names only on request")
    finally:
        r.close()
