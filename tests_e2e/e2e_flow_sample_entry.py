"""Flow Files opens the editable Data table without changing the run selection."""
# covers: flow/lazy/flow-button-files.js, mzlab/web/shell.js
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright

from lib import ROOT, Run, build_feat, free_port, loaded
from synth import write_full

# The Files step needs the Flow planner. A site with only the reader routes also has a manifest.
static = ROOT / "site" / "static"
manifest = static / "wasm-feat" / "manifest.json"
if not (manifest.is_file() and '"feat"' in manifest.read_text(encoding="utf-8")):
    build_feat(static)

r = Run(port=free_port(), wd="/tmp/wd_flow_sample_entry")
try:
    with TemporaryDirectory() as folder, sync_playwright() as p:
        samples = [Path(folder) / f"Trial-{t}min.mzML" for t in (0, 10)]
        for i, path in enumerate(samples):
            write_full(path, 10 * i, seed=i)
        pg = r.page(p, viewport={"width": 1280, "height": 900})
        pg.set_input_files("#pick", samples)
        pg.wait_for_function("ST.files.length === 2")
        pg.wait_for_function("typeof E !== 'undefined' && E.files.filter(f => !f.gone).length === 2")
        loaded(pg)
        pg.locator("#flow-start").click()
        files = pg.locator(".flow-files")
        files.locator("summary").click()
        checks = files.locator(".flow-file input[type=checkbox]")
        expect(checks).to_have_count(2)
        checks.first.uncheck()
        entry = files.get_by_role("button", name="Sample table", exact=True)
        startup = list(r.errs)
        assert all(kind == "console.warning" for kind, _ in startup), startup
        entry.press("Enter")
        expect(pg.locator("#wtable .samphead b")).to_be_focused()
        cell = pg.locator("#flist tr", has_text="Trial-10min").locator("[data-k=time]")
        cell.fill("12")
        cell.press("Tab")
        pg.locator("#flow-start").click()
        if not files.evaluate("el => el.open"):
            files.locator("summary").click()
        expect(checks.first).not_to_be_checked()
        expect(checks.last).to_be_checked()
        expect(files.get_by_label("Time of Trial-10min.mzML, in minutes")).to_have_value("12")
        # Acquisition mode alone cannot distinguish two experiments.
        pg.evaluate("""() => {
            for (const f of E.files) if (f.file === "Trial-10min.mzML")
                f.cx = {...f.cx, series: "Reactor <B> & control"};
        }""")
        entry.press("Enter")
        mode = pg.locator('#flist select[data-exp="Trial-10min.mzML"]')
        expect(mode).to_be_visible()
        expect(mode.locator("..")).to_contain_text("Reactor <B> & control")
        expect(pg.locator('#flist select[data-exp="Trial-0min.mzML"]').locator("..")).not_to_contain_text("Reactor")
        assert r.errs == startup, r.errs
        print("Flow selection and sample table round trip passed")
finally:
    r.close()
