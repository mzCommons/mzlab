"""Freeing space lets a tablet retry Save result without repeating the run."""
# covers: flow/lazy/flow-button-export.js
from e2e_flow_button_reports import expect, serve_reports, stub_page, sync_playwright


def check(browser):
    page = browser.new_page(viewport={"width": 768, "height": 1024}, has_touch=True, reduced_motion="reduce")
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    serve_reports(page, [], errors, "partial")
    page.goto("https://example.test/?flow=1")
    stub_page(page)
    page.locator("#flow-start").click()
    dialog = page.locator("#flow-review")
    dialog.get_by_role("button", name="Start", exact=True).click()
    page.wait_for_function("!!window.finish")
    page.evaluate("window.finish()")
    dialog.get_by_text("All (101)", exact=True).wait_for()
    dialog.get_by_role("tab", name="Export").click()
    page.evaluate("TPLAZY.load('flow-button-package.js')")
    page.evaluate("""() => {
      QTOOLS.guided.package.save = async () => {
        throw new DOMException("Disk full", "QuotaExceededError");
      };
    }""")
    save = dialog.get_by_role("button", name="Save result", exact=True)
    status = save.locator("..").get_by_role("status")
    save.click()
    page.set_viewport_size({"width": 1024, "height": 768})
    expect(status).to_have_text("Not enough space to save this file. Free some space and try saving again.")
    expect(save).to_be_enabled()
    page.evaluate("QTOOLS.guided.package.save = async () => new Uint8Array([1])")
    with page.expect_download() as download:
        save.click()
    assert download.value.suggested_filename == "flow-one.flowpkg"
    expect(status).to_be_empty()
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium.launch())
