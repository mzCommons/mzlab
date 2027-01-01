"""Bulk time validation must stop overflow before submitting any edits."""
# covers: flow/lazy/flow-button-roles.js
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]


def check(page):
    page.evaluate("""() => {
        window.QTOOLS = {};
        window.I18N = {t: key => key, num: String};
        window.HISTORY = {stack: {v: []}};
        window.edits = [];
        window.RUOLI = {edit: (file, changes) => { edits.push(changes); return true; }};
    }""")
    source = (ROOT / "mzlab/web/ordine.js").read_text(encoding="utf-8")
    page.add_script_tag(content=source[source.index("function parseDecimal"):].split("\n}", 1)[0] + "\n}")
    for part in ("button", "button-roles"):
        page.add_script_tag(path=ROOT / f"flow/lazy/flow-{part}.js")
    page.evaluate("""() => {
        const controls = QTOOLS.guided.several(["alpha", "beta"]);
        document.body.append(controls.box, controls.name("alpha"), controls.name("beta"));
    }""")
    field = page.locator(".flow-several input")
    apply = page.locator(".flow-several button")
    page.locator(".flow-name").first.click()
    for invalid in ("-2", "9" * 310):
        field.fill(invalid)
        apply.click()
        assert page.evaluate("edits.length") == 0
        assert field.get_attribute("aria-invalid") == "true"
        assert field.evaluate("el => el === document.activeElement")
    field.fill("0,5")
    apply.click()
    assert page.evaluate("edits") == [{"role": "sample", "time": 0.5}]
    assert field.get_attribute("aria-invalid") == "false"
    page.locator(".flow-name").first.click()
    assert apply.is_disabled()
    page.locator(".flow-several select").select_option("sample")
    apply.click()
    assert page.evaluate("edits[1]") == {"role": "sample"}


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium.launch().new_page())
