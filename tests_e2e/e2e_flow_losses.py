"""The groups behind the losses, in the page of a product: closed, a formula to pick, «if the formula is X», water alone never names a group, and nothing is read before a pick. The engine is a stand-in with invented answers."""
# covers: flow/lazy/flow-button-losses.js, mzlab/web/lang/en/flow-losses.js
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[1]
WEB, LAZY = ROOT / "mzlab/web", ROOT / "flow/lazy"

SETUP = """() => {
  const words = {};
  window.I18N = {
    add: (_, all) => Object.assign(words, all),
    t: (key, p = {}) => { if (!(key in words)) throw Error("no words for " + key); return words[key].replace(/\\{(\\w+)\\}/g, (_, k) => p[k]); },
  };
  window.QTOOLS = {guided: {}};
  window.asked = []; window.copied = null;
  const rule = (loss, all, any = []) => ({loss, all_groups: all, any_groups: any, refs: [{key: "Ref1"}]});
  window.answer = {
    skipped: null,
    arcs: [
      {mz: 91.0392, report: {direct: [{rule: rule("H2O", ["hydroxyl"])}]}, support: [{group: "hydroxyl", weak_only: true, ions: []}]},
      {mz: 73.0284, report: {direct: [{rule: rule("CH2O2", ["carboxylic_acid"])}]}, support: [{group: "carboxylic_acid", weak_only: false, ions: [{loss: "H2O", mz: 91.0392}]}]},
    ],
  };
  const copy = (name, text) => Object.assign(document.createElement("button"), {textContent: name, onclick: () => { copied = text()["text/plain"]; }});
  window.mount = (formulas) => {
    const block = QTOOLS.guided.losses.block({formulas, run: async f => { asked.push(f); return f === "C0" ? {skipped: "no_root", arcs: []} : answer; }}, copy);
    document.querySelector("article").replaceChildren(...(block ? [block] : []));
    return !!block;
  };
}"""

with sync_playwright() as pw:
    browser = pw.chromium.launch()
    page = browser.new_page(viewport={"width": 1280, "height": 720})
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.set_content('<div id="flow-review"><article class="flow-one"></article></div>')
    page.evaluate(SETUP)
    page.add_script_tag(path=WEB / "lang/en/flow-losses.js")
    page.add_script_tag(path=LAZY / "flow-button-losses.js")
    assert page.evaluate("mount([])") is False
    assert page.evaluate("mount(['C3H6O3', 'C3H4O3', 'C0'])") is True
    block = page.locator("details.tp-losses")
    assert not block.evaluate("d => d.open")
    block.locator("summary").press("Enter")
    expect(block).to_have_attribute("open", "")
    assert page.evaluate("asked.length") == 0
    expect(block.locator("p.tp-said")).to_contain_text("An assumption, not a result")

    block.locator("select").select_option("C3H6O3")
    expect(block.locator("p").nth(1)).to_have_text("If the formula is C3H6O3")
    arcs = block.locator("ul > li")
    expect(arcs.first).to_contain_text("m/z 91.0392, loss of H2O")
    text = block.inner_text()
    assert "water, ammonia and CO2 do not name a group alone. no other ion points to it" in text, text
    assert "carboxylic acid: 1 other ion(s) point to it: loss of H2O m/z 91.0392" in text, text
    assert "hydroxyl" in text and "Ref1" in text
    assert page.evaluate("asked") == ["C3H6O3"]
    block.get_by_role("button", name="Copy groups").click()
    assert page.evaluate("copied").startswith("If the formula is C3H6O3\nm/z 91.0392, loss of H2O")

    block.locator("select").select_option("C0")
    expect(block.locator("div[role=status]")).to_contain_text("Not read: no ion of the spectrum fits this formula.")
    block.locator("select").select_option("")
    expect(block.locator("div[role=status]")).to_have_text("")
    assert page.evaluate("copied") is not None
    for width in (1440, 1024, 768, 390):
        page.set_viewport_size({"width": width, "height": 800})
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), width
    assert not errors, errors
    browser.close()
print("ok")
