"""A damaged saved report must not replace the last usable evidence or its export.
Use synthetic files in Flow settings without starting a run.
"""
# covers: flow/lazy/flow-button-reports.js
import json

from e2e_flow_button_reports import expect, serve_reports, stub_page, sync_playwright


def check(browser, width, height):
    page = browser.new_page(viewport={"width": width, "height": height}, has_touch=True)
    errors, unexpected = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    serve_reports(page, [], unexpected, "partial")
    page.goto("https://example.test/?flow=1")
    stub_page(page)
    page.locator("#flow-start").tap()
    dialog = page.locator("#flow-review")
    dialog.get_by_role("tab", name="Export").press("Enter")
    dialog.get_by_text("Optional reports", exact=True).tap()
    dialog.get_by_text("Files in JSON", exact=True).press("Enter")
    pick = dialog.get_by_label("Open a saved report (JSON)")

    def load(name, doc):
        pick.set_input_files({"name": name, "mimeType": "application/json", "buffer": json.dumps(doc).encode()})

    rows = [{"row_uid": "row1", "name": "First", "cells": []}]
    original = {"schema": "flow-reports/1", "nodes": [], "inputs": {"rows": rows, "files": []}}
    other = {**original, "inputs": {"rows": [], "files": []}}
    name = "sample" * 30 + ".json"
    for damage in [{"places": [None]}, {"nodes": [{"id": "quality", "missing": {}}]},
                   {"inputs": {"rows": [{"row_uid": "row2", "cells": [None]}], "files": []}},
                   {"inputs": {"rows": [], "files": [None]}}]:
        load(name, original)
        expect(dialog).to_contain_text("Saved report: " + name)
        load("broken.json", {**other, **damage})
        expect(dialog).to_contain_text("Not a saved report")
        expect(dialog.get_by_role("button", name="First, row1")).to_be_visible()
        with page.expect_download() as got:
            dialog.get_by_role("button", name="Full report JSON").press("Enter")
        assert json.loads(got.value.path().read_text())["inputs"] == original["inputs"]
    load("next.json", other)
    expect(dialog).to_contain_text("Saved report: next.json")
    expect(dialog.get_by_role("button", name="First, row1")).to_have_count(0)
    assert not errors and not unexpected, (errors, unexpected)
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        for viewport in [(1280, 800), (1440, 900), (768, 1024), (1024, 768)]:
            check(browser, *viewport)
            print("OK", viewport)
        browser.close()
