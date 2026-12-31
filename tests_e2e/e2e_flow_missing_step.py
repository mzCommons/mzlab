"""Advanced identifies a missing source separately from its output port."""
# covers: flow/lazy/flow-ui.js
from pathlib import Path

from playwright.sync_api import sync_playwright


def check(page):
    page.set_content("<script>window.FLOW = {}</script>")
    page.add_script_tag(path=Path(__file__).resolve().parents[1] / "flow/lazy/flow-ui.js")
    for source in ("sample", "sample.one", "sample.one.two"):
        ref = source + ".table"
        message, original = page.evaluate("""ref => {
            const problem = {key:"err.flow.ref.unknown", port:"features", params:{ref}};
            return [FLOW.message(problem), problem.params.ref];
        }""", ref)
        assert original == ref
        assert message == f"Step {source} is missing. Reconnect input features to an existing step.", message


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium.launch().new_page())
