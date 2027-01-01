"""Check the actual names and bytes of intermediate Flow downloads."""
# covers: flow/lazy/flow-button-export.js
from pathlib import Path

from playwright.sync_api import sync_playwright


def check(page):
    page.set_content("<script>window.QTOOLS = {}; window.I18N = {t:key=>key}</script>")
    for part in ("button", "button-export"):
        page.add_script_tag(path=Path(__file__).resolve().parents[1] / f"flow/lazy/flow-{part}.js")
    for name, reopened, prefix, expected in [
        ("alpha", False, "", "flow-alpha"),
        ("beta", False, "", "flow-beta"),
        ("partial-flow-beta", True, "partial-", "partial-flow-beta"),
    ]:
        page.evaluate("""([name, reopened, prefix]) => {
            const group = {files:[{name:"stats.json", text:JSON.stringify([name])}]};
            if (reopened) group.bytes = new Uint8Array([1]);
            document.body.replaceChildren(...QTOOLS.guided.saves.files(
                {}, {group:name}, group, [], prefix, null));
        }""", [name, reopened, prefix])
        page.locator("summary").click()
        with page.expect_download() as event:
            page.locator("details button").click()
        download = event.value
        assert download.suggested_filename == f"{expected}-stats.json", download.suggested_filename
        assert download.path().read_bytes() == f'["{name}"]'.encode()


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium.launch().new_page())
