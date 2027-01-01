"""Optical spectra with no known scale keep their detector counts across UV panels."""
# covers: mzlab/web/canali.js, mzlab/web/grafici.js, mzlab/web/uv-spettro.js
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lib import *

sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici_uv as du


def detector_file(path):
    du.write(path, n_uv=240, n_wl=121, n_scans=120, n_peaks=40, minutes=20.0)
    # No stored chromatograms. The reader must derive the trace from optical spectra.
    xml = path.read_text().split("<chromatogramList")[0] + "</run></mzML>"
    xml = xml.replace('<userParam name="intensity unit" value="mAU"/>', '')
    intensity = 'accession="MS:1000515"'
    counts = intensity + ' unitAccession="MS:1000131" unitName="number of detector counts"'
    path.write_text("".join(line.replace(intensity, counts) if "MS:1000617" in line else line
                            for line in xml.splitlines(True)))


def check_uv(pg, path, title, warnings):
    pg.evaluate("""() => {
        window.uvWarnings = 0;
        const notify = window.toast;
        window.toast = (text, ...args) => {
            if (text.includes('no UV scale')) window.uvWarnings++;
            return notify(text, ...args);
        };
        const paint = CanvasRenderingContext2D.prototype.fillText;
        CanvasRenderingContext2D.prototype.fillText = function(text, ...args) {
            if (/counts|mAU/.test(text)) this.canvas.uvTitle = text;
            return paint.call(this, text, ...args);
        };
    }""")
    stage(pg, [path])
    open_first(pg)
    ready(pg)
    pick_kind(pg, "pda")
    ready(pg)
    trace = "E.panels.find(p => p.type === 'chrom' && p.kind === 'pda')"
    wait_for_js(pg, f"!!{trace}?._a")
    assert pg.evaluate(f"{trace}._a.yTitle") == title
    pg.evaluate(f"{trace}.cv.scrollIntoView({{block:'center'}})")
    frames(pg, 3)
    x, y = pg.evaluate(f"""() => {{
        const p = {trace}, box = p.cv.getBoundingClientRect();
        return [box.x + p._a.X(6.4), box.y + box.height / 2];
    }}""")
    pg.mouse.dblclick(x, y)
    spectrum = "E.panels.find(p => p.uv)"
    wait_for_js(pg, f"!!{spectrum}?._a?.uvd")
    assert pg.evaluate(f"{spectrum}.cv.uvTitle") == title
    pg.evaluate("redrawAll()")
    ready(pg)
    assert pg.evaluate("window.uvWarnings") == warnings


steps = Steps()
r = Run(port=free_port(), wd="/tmp/wd_uv_counts")
try:
    with tempfile.TemporaryDirectory() as folder, sync_playwright() as browser:
        path = Path(folder) / "detector.mzML"
        detector_file(path)
        steps("unknown scale on both UV axes and one warning", lambda: check_uv(r.page(browser), path, "counts", 1))
        known = Path(folder) / "scaled.mzML"
        du.write(known, n_uv=240, n_wl=121, n_scans=120, n_peaks=40, minutes=20.0)
        steps("scaled UV keeps absorbance without a warning", lambda: check_uv(r.page(browser), known, "Absorbance (mAU)", 0))
finally:
    r.close()
for name, result in steps:
    print(result.split()[0].upper(), name, result)
r.report()
