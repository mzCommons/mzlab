"""Flow keeps a confirmed formula difference separate from measured mass."""
# covers: flow/lazy/flow-button-grid.js
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
with sync_playwright() as pw:
    browser = pw.chromium.launch()
    page = browser.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_content('<div class="flow-table"><table><tbody></tbody></table></div>')
    page.add_style_tag(path=ROOT / "mzlab/web/app-flow-grid.css")
    page.evaluate("""() => {
      window.I18N = {t: key => key === 'flow.grid.formula' ? 'Formula' : key};
      window.QTOOLS = {guided: {
        node: (tag, text) => Object.assign(document.createElement(tag), {textContent:text}),
        chem: (node, text) => Object.assign(node, {textContent:text})
      }};
    }""")
    page.add_script_tag(path=ROOT / "flow/lazy/flow-button-grid.js")
    page.evaluate("""() => {
      const column = rows => QTOOLS.guided.grid.base({
        rows, pair: () => null, delta: r => r.dm ?? null
      }).find(c => c.key === 'change');
      window.draw = measured => {
        const rows = ['+O', '—', '', '+O', '+O'].map((net, i) => ({
          dm: measured ? 0 : null,
          proposal: {net, tentative:i === 3, formula:i === 4 ? '' : 'C3H6O'}
        }));
        const body = document.querySelector('tbody');
        body.replaceChildren();
        const c = column(rows);
        if (c) for (const row of rows) body.insertRow().append(c.cell(row));
        return !!column(rows.slice(2));
      };
    }""")
    for width in (390, 768, 1024, 1280, 1440):
        page.set_viewport_size({"width": width, "height": 800})
        page.evaluate("document.documentElement.style.zoom='125%'")
        for measured in (False, True):
            assert page.evaluate("draw", measured) == measured
            mass = "+0.0000" if measured else "—"
            assert page.locator("td").all_text_contents() == [
                mass + " +O", mass + " ΔFormula = 0", mass, mass, mass
            ]
            assert page.evaluate("document.body.scrollWidth <= innerWidth")
    assert not errors
    browser.close()
