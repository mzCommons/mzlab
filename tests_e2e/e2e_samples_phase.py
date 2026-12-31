"""Review explicit sample phases from a saved notebook, leaving legacy dark rows alone.
Synthetic files exercise a first assignment, cancellation, confirmation, separate clocks and undo."""
# covers: mzlab/web/samples-phase.js, mzlab/web/columns-samples.js, mzlab/web/samples.js, mzlab/web/samples-doc.js, mzlab/web/samples-table.js
from pathlib import Path
from tempfile import TemporaryDirectory

import lib
import synth

FIRST, SECOND, DARK = "X_t005min.mzML", "X_t010min.mzML", "X_dark-adsorption.mzML"
CADS = "X_cads.mzML"                  # its name suggests the end of adsorption
PHASE = dict(phase="adsorption", phase_confirmed=False, reactor_id="r1", phase_id="p1",
             adsorption_time=0, adsorption_time_unit="h", irradiation_time=None, irradiation_time_unit="min")
SESSION = "SAMPLES_DOC.session(E.files.filter(f => !f.gone))"


def check_rows(rows, confirmed=False):
    by_name = {row["file"]: row for row in rows}
    assert by_name[DARK]["kind"] == "dark" and by_name[DARK].get("phase") is None, by_name[DARK]
    for name in (FIRST, SECOND):
        row = by_name[name]
        expected = dict(PHASE, phase_confirmed=confirmed)
        if name == FIRST:
            expected["injection_id"] = "inj-1"
        else:
            assert not row.get("injection_id")
        if confirmed and name == FIRST:
            expected["phase"] = "adsorbed"
        assert {key: row[key] for key in expected} == expected, row


def review(pg):
    lib.show_table(pg)
    button = pg.locator("#sample-phases")
    pg.evaluate("() => SAMPLES.apply([{file:'X_dark-adsorption.mzML', role:'dark'}])")
    assert button.is_hidden()
    # Finish pending writes before replacing the notebook with a phase-aware project.
    pg.evaluate("""async ({names, phase}) => {
        uiSave(true);
        window.uiSave = window.nbSave = () => {};
        await nbQueue;
        await nbFlight;
        const notebook = await fetch('api/notebook').then(r => r.json());
        for (const row of notebook.session) if (names.includes(row.file)) Object.assign(row, phase);
        notebook.session.find(row => row.file === names[0]).injection_id = "inj-1";
        await fetch('api/notebook', {method:'POST', body:JSON.stringify(notebook)});
    }""", {"names": [FIRST, SECOND], "phase": PHASE})
    pg.reload()
    pg.wait_for_function("typeof E !== 'undefined' && E.files.length === 4", timeout=90000)
    lib.ready(pg)
    lib.show_table(pg)
    check_rows(pg.evaluate(SESSION))
    dialog = pg.locator("dialog#sample-phase-dialog:modal")
    field = dialog.locator(f'select[aria-label="{FIRST}"]')
    button.press("Enter")
    dialog.wait_for()
    # the dark row carries no phase: it is listed, with none chosen
    assert dialog.locator("select").count() == 4
    assert dialog.locator(f'select[aria-label="{DARK}"]').input_value() == ""
    assert "inj-1" in dialog.inner_text()
    first = dialog.locator("section > div").filter(has=pg.locator(f'select[aria-label="{FIRST}"]'))
    assert first.get_by_label("Reactor").input_value() == "r1"
    assert first.get_by_label("Adsorption (h)").input_value() == "0"
    assert dialog.locator(f'select[aria-label="{SECOND}"]').input_value() == "adsorption"
    assert field.evaluate("s => Array.from(s.options, o => o.value)") == [
        "initial", "adsorption", "adsorbed", "light", "parallel_dark", "blank"]
    field.press("ArrowDown")
    assert field.input_value() == "adsorbed"
    pg.keyboard.press("Escape")
    dialog.wait_for(state="hidden")
    check_rows(pg.evaluate(SESSION))
    assert button.evaluate("b => b === document.activeElement")
    button.press("Enter")
    assert field.input_value() == "adsorption"
    field.press("ArrowDown")
    dialog.locator(f'select[aria-label="{CADS}"]').select_option("")
    dialog.get_by_role("button", name="Confirm phases", exact=True).click()
    dialog.wait_for(state="hidden")
    check_rows(pg.evaluate(SESSION), confirmed=True)
    pg.evaluate("uiSave(true)")
    lib.wait_for_js(pg, """fetch('api/notebook').then(r => r.json()).then(n =>
        n.session.filter(row => row.phase_confirmed).length === 2)""")
    check_rows(pg.evaluate("fetch('api/notebook').then(r => r.json()).then(n => n.session)"), confirmed=True)
    pg.evaluate("document.activeElement.blur()")
    pg.keyboard.press("Control+z")
    lib.wait_for_js(pg, SESSION + ".every(row => !row.phase_confirmed)")
    check_rows(pg.evaluate(SESSION))


def assign(pg):
    """A document with no phase yet: assign one from the columns window, with both durations, then undo."""
    lib.show_table(pg)
    assert pg.locator("#sample-phases").count() == 0 or pg.locator("#sample-phases").is_hidden()
    pg.click("#colsbtn")
    pg.click("#colsphases")
    dialog = pg.locator("dialog#sample-phase-dialog:modal")
    dialog.wait_for()
    # proposed from the name, not counted until confirmed
    assert dialog.locator(f'select[aria-label="{CADS}"]').input_value() == "adsorbed"
    assert "Needs confirmation" in dialog.locator("section > div").filter(has=pg.locator(f'select[aria-label="{CADS}"]')).inner_text()
    dialog.locator(f'select[aria-label="{CADS}"]').select_option("")
    row = dialog.locator("section > div").filter(has=pg.locator(f'select[aria-label="{FIRST}"]'))
    row.locator("select").select_option("light")
    row.get_by_label("Reactor").fill("r2")
    row.get_by_label("Adsorption (min)").fill("30")
    row.get_by_label("Irradiation (min)").fill("5")
    dialog.get_by_role("button", name="Confirm phases", exact=True).click()
    dialog.wait_for(state="hidden")
    rows = {r["file"]: r for r in pg.evaluate(SESSION)}
    expected = dict(phase="light", phase_confirmed=True, reactor_id="r2", adsorption_time=30,
                    adsorption_time_unit="min", irradiation_time=5, irradiation_time_unit="min")
    assert {key: rows[FIRST].get(key) for key in expected} == expected, rows[FIRST]
    assert rows[SECOND].get("phase") is None and rows[DARK].get("phase") is None, rows
    pg.locator("#sample-phases").wait_for()
    pg.evaluate("document.activeElement.blur()")
    pg.keyboard.press("Control+z")
    lib.wait_for_js(pg, SESSION + ".every(row => !row.phase)")


with TemporaryDirectory(prefix="sample_phase_") as tmp:
    paths = []
    for index, name in enumerate((FIRST, SECOND, DARK, CADS)):
        path = Path(tmp) / name
        synth.write_full(path, 5 * index, seed=index)
        paths.append(str(path))
    run = lib.Run(port=lib.free_port(), wd=str(Path(tmp) / "browser"))
    try:
        with lib.sync_playwright() as playwright:
            page = run.page(playwright)
            page.wait_for_selector("#start:not([hidden])", timeout=60000)
            lib.stage(page, paths)
            page.click("#opbtn")
            lib.ready(page)
            assign(page)
            review(page)
    finally:
        run.close()
    assert not [error for error in run.errs if error[0] == "pageerror"], run.errs
    print("OK   Review and undo explicit sample phases")
