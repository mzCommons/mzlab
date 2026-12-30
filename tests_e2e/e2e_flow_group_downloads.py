"""Keep live group names distinct without doubling reopened package prefixes."""
# covers: flow/lazy/flow-button-export.js
from pathlib import Path

from playwright.sync_api import sync_playwright


def check(page):
    page.set_content("<script>window.QTOOLS = {}; window.I18N = {t:key=>key}</script>")
    for part in ("button", "button-export"):
        page.add_script_tag(path=Path(__file__).resolve().parents[1] / f"flow/lazy/flow-{part}.js")
    for name, reopened, prefix, expected in [
        ("café", False, "", "flow-café"),
        ("flow-café", False, "", "flow-flow-café"),
        ("partial-flow-café", False, "", "flow-partial-flow-café"),
        ("flow-flow-café", True, "", "flow-flow-café"),
        ("partial-flow-café", True, "partial-", "partial-flow-café"),
    ]:
        page.evaluate("""([name, reopened, prefix]) => {
            const group = {record:{}, files:[{name:"table.csv", text:name}]};
            if (reopened) group.bytes = new Uint8Array([1]);
            const steps = [{id:"table", step:"export.table_csv@1"}];
            document.body.replaceChildren(...QTOOLS.guided.saves.files(
                {}, {group:name}, group, steps, prefix, async () => new TextEncoder().encode(name)));
        }""", [name, reopened, prefix])
        for i, ext in enumerate(["flowpkg", "csv"]):
            with page.expect_download() as event:
                page.locator(".flow-saves button").nth(i).click()
            download = event.value
            assert download.suggested_filename == f"{expected}.{ext}", download.suggested_filename
            assert download.path().read_bytes() == name.encode()


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium.launch().new_page())
