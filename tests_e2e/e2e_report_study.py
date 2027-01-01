"""The study report says the real facts of the files: size, instrument data of an MRM file, long parameters inside the page, black on white in print,
the name of the program that wrote an mzML of mzLab, the concentration of a standard.
Example files of the site; the report is opened as the user opens it, from the saved file."""
# covers: mzlab/web/rapporto-corpo.js, mzlab/web/workflow.js, mzlab/web/rust-bridge-info.js
import json
import tempfile
from pathlib import Path

from lib import ROOT, Run, free_port, loaded, open_first, ready, sync_playwright
from lib_hr import synth

EX = ROOT / "mzlab" / "web" / "esempi"
NAMES = ["FullScan-0min.mzML", "MRM-Sample-0min.mzML"]
OVER = "() => [...document.querySelectorAll('table')].filter(t => t.getBoundingClientRect().right > document.documentElement.clientWidth + 1).length"


def by_mzlab(folder):
    """A copy of an example whose header names mzLab the way our writer does: the generic PSI-MS term, with the name as its value."""
    text = (EX / NAMES[1]).read_text(encoding="utf-8").replace("pwiz_Reader_ABI", "mzlab").replace(
        '<cvParam cvRef="MS" accession="MS:1000615" name="ProteoWizard software" value=""/>',
        '<cvParam cvRef="MS" accession="MS:1000799" name="custom unreleased software tool" value="mzLab"/>').replace('version="3.0.24288"', 'version="9.8.7"')
    assert "custom unreleased" in text and "ProteoWizard software" not in text
    out = folder / "Std-ours.mzML"
    out.write_text(text, encoding="utf-8")
    return out


def software_and_concentration(p):
    r = Run(port=8878, wd="/tmp/wd_report_program")
    try:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(EX / NAMES[0]), str(by_mzlab(Path(tempfile.mkdtemp(prefix="report_program_"))))])
        loaded(pg); open_first(pg); ready(pg)
        rep, html, plain = pg.evaluate("""async () => {
            await loadScript('rapporto-corpo.js');
            const plain = RAPPORTO.html(await RAPPORTO.build());
            const f = E.files.find(x => x.file.startsWith('Std-ours')); f.conc = 2.5; f.cunit = 'mg/L';
            const rep = await RAPPORTO.build();
            return [rep, RAPPORTO.html(rep), plain];
        }""")
        ours = next(a for a in rep["acquisition"] if a["name"].startswith("Std-ours"))
        assert "mzLab 9.8.7" in ours["software"], ours
        assert "custom unreleased" not in html and "ProteoWizard software 3.0.24288" in html
        assert "<td>2.5 mg/L</td>" in html and "Concentration</th>" in html
        assert "Concentration</th>" not in plain, "no column when no file has a concentration"
        assert not [e for e in r.errs if e[0] in ("pageerror", "console.error")], r.errs
    finally:
        r.close()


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
            broken = page.evaluate("""() => { document.querySelectorAll('table tr td:nth-child(2)').forEach(e => { if (/^(sample|blank)$/.test(e.textContent)) e.textContent = 'standard'; }); return [...document.querySelectorAll('td')].filter(e => { if (!/^[a-z]{1,8}$/.test(e.textContent)) return false;
              const g = document.createRange(); g.selectNodeContents(e); return g.getClientRects().length > 1; }).map(e => e.textContent); }""")
            assert not broken, f"A short word is split over two lines on paper: {broken[:5]}"
            page.close()
        assert not [e for e in r.errs if e[0] in ("pageerror", "console.error")], r.errs
        return name
    finally:
        r.close()


def split_source(p):
    source = synth("report_split") / "HR_DDA-Exploris-t30.mzML"
    r = Run(port=free_port(), wd="/tmp/wd_report_split")
    try:
        pg = r.page(p)
        pg.set_input_files("#pick", str(source))
        loaded(pg); open_first(pg); ready(pg)
        names = {source.name + suffix for suffix in ("#MS1", "#MS2")}
        size = source.stat().st_size
        for kind in ("json", "html"):
            with pg.expect_download() as event:
                pg.evaluate("kind => RAPPORTO.export(kind).then(() => true)", kind)
            content = event.value.path().read_text(encoding="utf-8-sig")
            if kind == "json":
                rows = json.loads(content)["study_design"]["files"]
                assert {f["name"]: f["size"] for f in rows} == dict.fromkeys(names, size)
            else:
                report = r.b.new_page()
                report.set_content(content)
                rows = report.locator("table").first.locator("tr:has(td)").evaluate_all(
                    "rows => rows.map(r => [r.cells[0].textContent, r.cells[2].textContent])")
                assert dict(rows) == dict.fromkeys(names, str(size)), rows
                report.close()
    finally:
        r.close()


with sync_playwright() as pw:
    split_source(pw)
    check(pw)
    software_and_concentration(pw)
print("OK study report")
