"""Sort the full synthetic feature table while preserving the original matrix and profile links."""
# covers: mzlab/web/tabella.js, mzlab/web/app-side-panels.css
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab/web"
# The last feature starts outside the preview. Equal counts must keep source order.
rows = [(f"F{i}", 1 + (i * 5) % 19, 20 - i, i % 3) for i in range(18, 0, -1)]

with sync_playwright() as pw:
    browser = pw.chromium.launch()
    page = browser.new_page(viewport={"width": 640, "height": 520})
    page.set_content('<div id="sb-panel-stat" style="width:270px;zoom:200%"></div>')
    for sheet in ("app-side-panels", "app-dialogs"):
        page.add_style_tag(path=WEB / f"{sheet}.css")
    page.evaluate("""() => {
      const labels = {};
      window.I18N = {add: (_, data) => Object.assign(labels, data),
        t: (key, p) => (labels[key] || key).replace('{column}', p?.column || ''), dash: String};
      window.EH = String;
      window.SAMPLES = {files: () => [{file:'alpha'}, {file:'beta'}]};
      window.opened = [];
      window.PROFILO = {show: (mz, rt) => opened.push([mz, rt])};
    }""")
    for catalog in ("more-feat-lst", "spectrum-list", "library-review", "flow-course"):
        page.add_script_tag(path=WEB / f"lang/en/{catalog}.js")
    for script in ("ordine", "tabella"):
        page.add_script_tag(path=WEB / f"{script}.js")
    page.evaluate("""rows => {
      window.UNTUI = {state:{table:{samples:['alpha','beta'],
        features:rows.map(([id,mz,rt,count]) => ({key:id,mz,rt,areas:{alpha:+(count>0),beta:+(count>1)}}))}}};
      TABELLA.fromMzFinder();
      TABELLA.mount(document.querySelector('#sb-panel-stat'));
    }""", rows)
    original = page.evaluate("[TABELLA.table, TABELLA.matrix()]")
    table = page.locator("#feat-tab")
    headers = table.locator('th[scope="col"] button[type="button"]')
    expect(headers).to_have_count(4, timeout=1500)
    expect(table.locator("[aria-sort]")).to_have_count(0)
    body = table.locator("tbody tr")
    expect(body).to_have_count(15)
    expect(body.first.locator("td").first).to_have_text(rows[0][0])
    for col, label in enumerate(("ID", "m/z", "RT", "With area")):
        button = headers.nth(col)
        expect(button).to_have_accessible_name(label)
        expect(button).to_have_attribute("aria-description", "Sortable")
        assert button.evaluate("b => b.offsetHeight >= 24 && b.offsetWidth >= 24")
        for key, order in (("Enter", "ascending"), ("Space", "descending")):
            button.press(key)
            expect(button).to_be_focused()
            expect(table.locator("th[aria-sort]")).to_have_count(1)
            expect(table.locator("th").nth(col)).to_have_attribute("aria-sort", order)
            ordered = sorted(rows, key=lambda row: int(row[0][1:]) if col == 0 else row[col],
                             reverse=order == "descending")
            assert body.evaluate_all("rs => rs.map(r => [r.cells[0].textContent,r.cells[3].textContent])") == [
                [row[0], f"{row[3]}/2"] for row in ordered[:15]]
    assert page.evaluate("[TABELLA.table, TABELLA.matrix()]") == original
    assert page.evaluate("opened") == []
    headers.nth(1).click()
    for key in ("Enter", "Space"):
        body.first.press(key)
    body.first.click()
    first = min(rows, key=lambda row: row[1])
    assert page.evaluate("opened") == [[str(x) for x in first[1:3]]] * 3
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    browser.close()
