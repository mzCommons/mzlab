"""A damaged file index must not hide injections or change which file owns an area."""
# covers: flow/lazy/flow-button-reports.js
import json

from e2e_flow_button_reports import expect, serve_reports, stub_page, sync_playwright


def check(page):
    errors, unexpected = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    serve_reports(page, [], unexpected, "partial")
    page.goto("https://example.test/?flow=1")
    stub_page(page)
    page.locator("#flow-start").click()
    dialog = page.locator("#flow-review")
    dialog.get_by_role("tab", name="Export").click()
    dialog.get_by_text("Optional reports", exact=True).click()
    dialog.get_by_text("Files in JSON", exact=True).click()
    pick = dialog.get_by_label("Open a saved report (JSON)")

    def load(name, files, cells):
        row = {"row_uid": "r1", "name": "Sample", "cells": cells}
        doc = {"schema": "flow-reports/1", "nodes": [], "inputs": {"files": files, "rows": [row]}}
        pick.set_input_files({"name": name, "mimeType": "application/json", "buffer": json.dumps(doc).encode()})

    files = [{"file_uid": "f1", "file": "first"}, {"file_uid": "f2", "file": "second"}]
    cells = [{"file_uid": "f2", "signal": "absent", "area": None},
             {"file_uid": "f1", "signal": "detected", "area": 5}]
    for broken_files, broken_cells in [
        (files[:1], cells),
        (files + [dict(files[0], file="wrong")], cells),
        (files, cells[:1]),
        (files, [cells[0], cells[0]]),
        (files, [cells[0], dict(cells[1], file_uid="unknown")]),
        ([files[0], dict(files[0], file="wrong")], [cells[1], cells[1]]),
    ]:
        load("valid.json", files, cells)
        expect(dialog).to_contain_text("Saved report: valid.json")
        dialog.get_by_text("Sample, r1", exact=True).click()
        table = dialog.get_by_role("table", name="r1")
        expect(table.get_by_role("row").filter(has_text="first")).to_contain_text("5")
        expect(table.get_by_role("row").filter(has_text="second")).to_contain_text("absent")
        load("broken.json", broken_files, broken_cells)
        expect(dialog).to_contain_text("Not a saved report")
        expect(table.get_by_role("row")).to_have_count(3)
        with page.expect_download() as got:
            dialog.get_by_text("Export filtered evidence", exact=True).click()
        evidence = json.loads(got.value.path().read_text())
        assert evidence["files"] == files and evidence["rows"][0]["cells"] == cells
    load("empty.json", [], [])
    expect(dialog).to_contain_text("Saved report: empty.json")
    assert not errors and not unexpected, (errors, unexpected)


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        check(browser.new_page())
        browser.close()
