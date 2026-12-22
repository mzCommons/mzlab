"""The study report says the real facts of the files: size, instrument data of an MRM file, long parameters inside the page, black on white in print.
Example files of the site; the report is opened as the user opens it, from the saved file."""
# covers: mzlab/web/rapporto-corpo.js, mzlab/web/workflow.js, mzlab/web/rust-bridge-info.js
import tempfile
from pathlib import Path

from lib import ROOT, Run, loaded, open_first, ready, sync_playwright

EX = ROOT / "mzlab" / "web" / "esempi"
NAMES = ["FullScan-0min.mzML", "MRM-Sample-0min.mzML"]
OVER = "() => [...document.querySelectorAll('table')].filter(t => t.getBoundingClientRect().right > document.documentElement.clientWidth + 1).length"


def check(p):
    r = Run(port=8879, wd="/tmp/wd_report_study")
    try:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(EX / n) for n in NAMES])
        loaded(pg); open_first(pg); ready(pg)
        rep, html = pg.evaluate("""async () => {
            await loadScript('rapporto-corpo.js');
            const rep = await RAPPORTO.build();
            rep.processing.parameters.long_value = 'x'.repeat(500);
            return [rep, RAPPORTO.html(rep)];
        }""")
        for f in rep["study_design"]["files"]:
            size = (EX / f["name"]).stat().st_size
            assert f["size"] == size, f
            assert f"<td>{size}</td>" in html, f"{f['name']}: size {size} is not in the report"
        for a in rep["acquisition"]:
            assert not a.get("error") and a["instrument"] and a["start"], a
            assert a["rt"][1] > a["rt"][0], a
        name = Path(tempfile.mkdtemp(prefix="report_study_")) / "report.html"
        name.write_text(html, encoding="utf-8")
        for width in (1280, 834):
            page = r.b.new_page(viewport={"width": width, "height": 900}, color_scheme="dark")
            page.goto(name.as_uri())
            assert page.evaluate(OVER) == 0, f"A table is wider than the page at {width} px"
            assert page.evaluate("getComputedStyle(document.body).color") == "rgb(228, 231, 235)"
            page.set_viewport_size({"width": 718, "height": 1000})          # the text width of an A4 sheet
            page.emulate_media(media="print", color_scheme="dark")
            assert page.evaluate(OVER) == 0, "A table is cut on paper"
            assert page.evaluate("getComputedStyle(document.body).color") == "rgb(29, 33, 39)", "The print keeps the dark colours"
            page.close()
        assert not [e for e in r.errs if e[0] in ("pageerror", "console.error")], r.errs
        return name
    finally:
        r.close()


with sync_playwright() as pw:
    check(pw)
print("OK study report")
