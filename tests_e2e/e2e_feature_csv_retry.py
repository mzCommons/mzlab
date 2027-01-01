"""A feature table that fails to import can be corrected in place and chosen again at the same path."""
# covers: mzlab/web/tabella.js
import tempfile
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab/web"
BAD = "id,mass,time,alpha,beta\n1,100.5,1.5,10,20\n2,200.5,2.5,30,40\n"      # invented values; the headers name no m/z and no retention time
GOOD = "id,m/z,retention time,alpha,beta\n1,100.5,1.5,10,20\n2,200.5,2.5,30,40\n"

with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
    path = Path(tmp) / "features.csv"
    browser = pw.chromium.launch()
    page = browser.new_page(viewport={"width": 640, "height": 520})
    page.set_content('<div id="sb-panel-stat"></div>')
    page.evaluate("""() => {
      const labels = {};
      window.I18N = {add: (_, data) => Object.assign(labels, data), t: (key, p) => labels[key] || key, dash: String};
      window.EH = String;
      window.FILESICURI = {decode: bytes => new TextDecoder().decode(bytes)};
      window.SAMPLES = {files: () => [{file:'alpha'}, {file:'beta'}]};
    }""")
    for catalog in ("more-feat-lst", "spectrum-list", "library-review", "flow-course"):
        page.add_script_tag(path=WEB / f"lang/en/{catalog}.js")
    for script in ("ordine", "tabella"):
        page.add_script_tag(path=WEB / f"{script}.js")
    page.evaluate("TABELLA.mount(document.querySelector('#sb-panel-stat'))")
    field, message = page.locator("#feat-file"), page.locator("#feat-msg")

    draft = page.locator("#feat-list")
    ions = "100.5; 1.5\n200.5; 2.5"
    draft.fill(ions)
    path.write_text(BAD)
    field.set_input_files(str(path))
    expect(message).not_to_be_empty()
    first = message.text_content()
    assert page.evaluate("TABELLA.table") is None
    # the same path again, now corrected: a new change event reads it and the old error goes
    path.write_text(GOOD)
    field.set_input_files(str(path))
    expect(page.locator("#feat-tab tbody tr")).to_have_count(2)
    assert page.evaluate("TABELLA.table.features.length") == 2
    expect(message).to_be_empty()
    expect(draft).to_have_value(ions)
    # a second failure and a second recovery at the same path work as well
    path.write_text(BAD)
    clear = page.locator("#feat-clear")
    clear.focus()
    page.keyboard.press("Enter")
    expect(field).to_be_focused()
    expect(draft).to_have_value(ions)
    expect(clear).to_be_hidden()
    field.set_input_files(str(path))
    expect(message).to_have_text(first)
    path.write_text(GOOD)
    field.set_input_files(str(path))
    expect(page.locator("#feat-tab tbody tr")).to_have_count(2)
    page.locator("#feat-clear").click()
    expect(draft).to_have_value(ions)
    browser.close()
