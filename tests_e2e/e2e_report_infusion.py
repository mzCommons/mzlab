"""The downloaded study reports keep the Infusion role shown in the sample table."""
# covers: mzlab/web/rapporto-corpo.js, mzlab/web/workflow.js
import json
from collections import Counter
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import sync_playwright

from lib import Run, free_port, loaded, ready, show_table
from synth import write_full


def download(page, folder, kind):
    with page.expect_download() as event:
        page.evaluate("kind => RAPPORTO.export(kind).then(() => true)", kind)
    path = folder / event.value.suggested_filename
    assert path.suffix == "." + kind
    event.value.save_as(path)
    return path.read_text(encoding="utf-8-sig")


def compare(page, report, folder, infusions):
    rows = page.locator("#flist tr[data-nm]")
    visible = dict(rows.evaluate_all("""rows => rows.map(row => [
        row.dataset.nm, row.querySelector('select[data-k=type]').selectedOptions[0].textContent.toLowerCase()
    ])"""))
    counts = Counter(visible.values())
    assert counts == Counter(sample=4 - infusions, infusion=infusions, blank=1), visible
    design = json.loads(download(page, folder, "json"))["study_design"]
    assert {f["name"]: f["role"] for f in design["files"]} == visible
    assert Counter(design["roles"]) == counts
    assert design["n_files"] == sum(design["roles"].values()) == len(visible)
    report.set_content(download(page, folder, "html"))
    table = report.locator("table").first
    roles = table.locator("tr:has(td)").evaluate_all("""rows => rows.map(row =>
        [row.cells[0].innerText, row.cells[1].innerText.toLowerCase()])""")
    assert dict(roles) == visible
    summary = report.locator("h2 + p").first.inner_text()
    assert f'{counts["sample"]} samples, 1 blank,' in summary, summary
    assert summary.endswith(("dark.", "dark, 1 infusion.", "dark, 2 infusions.")[infusions]), summary


with TemporaryDirectory() as tmp, sync_playwright() as pw:
    folder = Path(tmp)
    paths = [folder / f"{name}.mzML" for name in ("alpha", "beta", "gamma", "delta", "epsilon")]
    for i, path in enumerate(paths):
        write_full(path, i, seed=i)
    run = Run(port=free_port(), wd=str(folder / "profile"))
    try:
        page = run.page(pw)
        page.set_input_files("#pick", paths)
        loaded(page)
        show_table(page)
        report = run.b.new_page()
        for n, (name, role) in enumerate((("gamma", "blank"), ("beta", "infusion"), ("alpha", "infusion"))):
            page.locator(f'#flist tr[data-nm="{name}.mzML"] select[data-k=type]').select_option(role)
            ready(page)
            compare(page, report, folder, n)
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
    finally:
        run.close()
print("OK Infusion in the sample table and both study reports")
