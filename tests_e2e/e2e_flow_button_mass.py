"""Guided mass search with invented families. The engine supplies matched IDs and ion data."""
# covers: flow/lazy/flow-button-result.js
from e2e_flow_button import TABLE, expect, sync_playwright
from e2e_flow_button_reports import serve_reports

SEARCH = """
export function table_find_mass(read, size, mz, ppm, rt) {
  window.query = [mz, ppm, rt ?? null];
  if (!mz || !ppm) throw Error();
  const ion = {mz:201.0001, ppm:0.5, rt:2, role:"adduct"};
  const rows = mz !== 201 ? [] : [
    {id:17,ions:[ion,{...ion,mz:200.9999,ppm:-0.5,role:"in_source_fragment"}]},
    ...(rt === undefined ? [{id:100,ions:[{...ion,rt:7,role:"M"}]}] : [])
  ];
  return JSON.stringify({status:mz === 300 ? "members_unavailable" : "complete",rows});
}
"""


def check(browser):
    page = browser.new_page(viewport={"width": 820, "height": 900})
    errors, unexpected = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    serve_reports(page, [], unexpected, "")
    page.route("**/table.js", lambda route: route.fulfill(body=TABLE + SEARCH, content_type="text/javascript"))
    page.goto("https://example.test/?flow=1")
    page.evaluate("""() => { E.files=[{file:"a"}]; document.dispatchEvent(new Event("filelist")); }""")
    page.locator("#flow-start").click()
    dialog = page.locator("#flow-review")
    dialog.get_by_role("button", name="Start", exact=True).click()
    page.wait_for_function("typeof window.finish === 'function'")
    page.evaluate("window.finish()")
    dialog.get_by_text("All (101)", exact=True).click()
    dialog.locator(".flow-ion-search summary").first.click()
    expect(dialog.locator(".tp-map")).to_have_count(0)
    mz = dialog.get_by_label("Ion m/z")
    mz.fill("201")
    mz.press("Enter")
    expect(dialog).to_contain_text("Matching rows: 2")
    expect(dialog.locator(".flow-ion-search summary")).to_contain_text("201")
    assert page.evaluate("window.query") == [201, 5, None]
    rows = dialog.locator("tbody tr[data-uid]")
    expect(rows).to_have_count(2)
    expect(rows.first).to_contain_text("adduct in the family of Alpha")
    expect(rows.first).to_contain_text("in source fragment in the family of Alpha")
    expect(rows.first).to_contain_text("m/z 201.0001, ")
    expect(rows.first).to_contain_text("+0.50 ppm")
    expect(rows.first).to_contain_text("-0.50 ppm")
    expect(rows.last).to_contain_text("7.000 min")
    dialog.get_by_label("Tolerance (ppm)").fill("3")
    dialog.get_by_label("RT (min, ±0.1, optional)").fill("2")
    dialog.get_by_role("button", name="Search all ions").click()
    expect(dialog).to_contain_text("Matching rows: 1")
    expect(rows).to_have_count(1)
    assert page.evaluate("window.query") == [201, 3, 2]
    expect(rows.first).to_have_attribute("data-uid", "uid17")
    for value, message in [("250", "No matching ions"), ("300", "CSV has no family members"), ("0", "Search failed")]:
        mz.fill(value)
        mz.press("Enter")
        expect(dialog).to_contain_text(message)
        expect(rows).to_have_count(0)
        if value != "250":
            expect(dialog).not_to_contain_text("No matching ions")
    dialog.get_by_role("button", name="Clear search").click()
    expect(rows).to_have_count(100)
    expect(mz).to_have_value("")
    expect(dialog.get_by_label("Tolerance (ppm)")).to_have_value("5")
    assert not errors and not unexpected, (errors, unexpected)
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium.launch())
        print("OK guided mass search")
