"""The card «Align» of a plan with the MRM table: that step aligns its own peaks, so the card says where its result comes from. Invented plan."""
# covers: flow/lazy/flow-button-steps.js, flow/lazy/flow-button-wait.js
from e2e_flow_button import BATCH, WEB, expect, sync_playwright, tab
from e2e_flow_button_reports import serve_reports

# the plan of the engine of that test, with the step of the MRM table when `window.mrm` is set
DET, STAGE = '{id:"det",', 'id.startsWith("features.detect")'
assert DET in BATCH and STAGE in BATCH
ENGINE = BATCH.replace(DET, '...(window.mrm?[{id:"mrm",step:"features.mrm@1"}]:[]),' + DET, 1).replace(STAGE, '/^features[.](detect|mrm)/.test(id)', 1)


def check(browser):
    page = browser.new_page(viewport={"width": 1280, "height": 900})
    errors, unexpected = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    serve_reports(page, [], unexpected, "")
    page.route("**/engine.js", lambda route: route.fulfill(body=ENGINE.replace('record:{prov:', 'samples:JSON.stringify({schema:"samples/1",samples:[{file:"a"}]}),record:{prov:'), content_type="text/javascript"))
    page.goto("https://example.test/?flow=1")
    page.evaluate("""() => { E.files=[{file:"a"}]; document.dispatchEvent(new Event("filelist")); }""")
    page.locator("#flow-start").click()
    dialog = page.locator("#flow-review")
    align = tab(dialog, "Align")
    expect(align).to_contain_text("Not in this plan")
    page.evaluate("window.mrm = true")
    tab(dialog, "Find peaks").click()
    field = dialog.get_by_label("Noise floor")
    field.fill("8")
    field.press("Tab")
    expect(align).to_contain_text("Part of Find peaks")
    align.click()
    expect(dialog.get_by_role("tabpanel")).to_contain_text("Find peaks also aligns the peaks")
    # the same words while the plan runs, when the cards show the state of each step
    dialog.get_by_role("button", name="Start", exact=True).click()
    page.wait_for_function("typeof window.finish === 'function'")
    expect(page.locator("ol.flow-steps > li", has_text="Align")).to_contain_text("Part of Find peaks")
    # An unresolved series is not a successful search with zero products.
    page.add_script_tag(content=(WEB / "lang/en/flow-dig.js").read_text(encoding="utf-8"))
    missing, empty, mixed = page.evaluate("""() => {
        const unresolved = {proposed:true, parentMissing:true, rows:[{tp:"tp"}]};
        const summary = tables => {
            let detail;
            QTOOLS.guided.steps.found({say(id, title, text) {
                if (id === "identify") detail = text;
            }}, {groups:[]}, tables, 0);
            return detail;
        };
        return [summary([unresolved]), summary([{proposed:true, rows:[]}]),
                summary([unresolved, {proposed:true, rows:[{tp:"tp"}]}])];
    }""")
    assert "did not find the parent" in missing and "Proposed products" not in missing
    assert empty == "Proposed products: 0"
    assert "did not find the parent" in mixed and "Proposed products: 1" in mixed
    assert not errors and not unexpected, (errors, unexpected)
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium.launch())
        print("OK the card of Align with the MRM table")
