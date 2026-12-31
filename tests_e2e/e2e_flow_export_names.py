"""Dotted step identifiers must survive Flow export and download."""
# covers: flow/lazy/flow-button-export.js
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]


def check(page):
    page.set_content("<script>window.QTOOLS = {}; window.I18N = {t:(key,p)=>p?.name || key}</script>")
    for part in ("button", "button-export"):
        page.add_script_tag(path=ROOT / f"flow/lazy/flow-{part}.js")
    page.evaluate("""() => {
        const steps = [
            {id:"labels.one", step:"export.annotations@1"},
            {id:"table.final", step:"export.table_csv@1"}
        ];
        const files = steps.map(s => ({name:s.id + ".csv", text:"id\\n" + s.id}));
        document.body.append(...QTOOLS.guided.saves.files({}, {group:"demo"}, {files}, steps, ""));
    }""")
    buttons = page.locator(".flow-saves button")
    assert buttons.all_text_contents() == ["CSV", "flow.export.names"]
    for index, (name, step) in enumerate([("flow-demo.csv", "table.final"), ("flow-demo-labels.one.csv", "labels.one")]):
        with page.expect_download() as event:
            buttons.nth(index).click()
        download = event.value
        assert download.suggested_filename == name
        assert download.path().read_bytes() == f"id\n{step}".encode()


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium.launch().new_page())
