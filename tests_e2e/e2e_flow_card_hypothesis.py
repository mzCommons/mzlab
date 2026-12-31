"""The Flow side card keeps ranked zones and their evidence separate from the answer."""
# covers: flow/lazy/flow-button-card.js, mzlab/web/app-flow-results.css, mzlab/web/lang/en/flow-detail.js, mzlab/web/lang/contesto/flow-detail.json
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[1]
WEB = ROOT / "mzlab/web"
SETUP = r"""() => {
  const words = {};
  window.I18N = {
    add: (_, all) => Object.assign(words, all),
    fix: (value, digits) => value.toFixed(digits),
    t: (key, p = {}) => (words[key] || key).replace(/\{(\w+)\}/g, (_, k) => p[k]),
  };
  const node = (tag, text = "") => Object.assign(document.createElement(tag), {textContent:text});
  const empty = () => node("div");
  window.QTOOLS = {guided:{
    node, button: (text, onclick) => Object.assign(node("button", text), {onclick}),
    course: {curves: () => [], merge: () => [], legend: () => null}, figures: {fluid: empty},
    scan: {create: () => ({section:empty(), listen(){}, start(){}})},
    productPicture: async () => ({svg:document.createElementNS("http://www.w3.org/2000/svg", "svg")}),
    traces: {read: async () => ({doc:{ms2:{},xic:[]}})},
    structures: {answer: async () => ({said:window.reply})}, reason: String,
  }};
  window.draw = (mode) => {
    const U = QTOOLS.guided, kit = U.compound.kit;
    Object.assign(kit, {samples:()=>[], toData:empty, areas:empty, blankFacts:()=>[], keys:()=>[],
      pointed:()=>[], part:empty, legend:empty, againstControl:()=>false});
    const box = document.querySelector("article");
    box.replaceChildren();
    const evidence = of => ({of, mz:Math.PI, height:50});
    const zones = [{rank:1, atoms:[3], for:[evidence("product")], against:[evidence("parent")]},
      {rank:1, atoms:[1,2]}, {rank:3, atoms:[0]}];
    window.reply = {answer:"open", hypothesis:{tier:"hypothesis", ordered:true, zones, more:2}};
    if (mode === "none") reply.hypothesis = {tier:"none", ordered:false, reason:"nothing_separates",
      zones:zones.map(({atoms})=>({atoms}))};
    if (mode === "answer") window.reply = {answer:"structure", structures:[{explains:[], smiles:"C"}],
      hypothesis:{tier:"answer", zone:[0]}};
    if (mode === "legacy") delete reply.hypothesis;
    U.card.fill(box, {tp:"tp",proposal:{}}, {measures:new Map(), sites:{parent:"CCOC"}, digits:4,
      name:()=>({name:"Product"}), info:{}}, {n:0,of:1});
  };
}"""


CONTRAST = r"""() => {
  const rgb = c => c.match(/[\d.]+/g).map(Number), lum = ([r, g, b]) => [r, g, b].map(v => { v /= 255; return v <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; }).reduce((a, v, i) => a + v * [.2126, .7152, .0722][i], 0);
  const on = document.querySelector(".tp-zone-pick[aria-pressed=true]"), off = document.querySelector(".tp-zone-pick[aria-pressed=false]");
  const ground = rgb(getComputedStyle(document.body).backgroundColor), ink = rgb(getComputedStyle(on).color);
  const [a, b] = [lum(ground), lum(ink)].sort((x, y) => y - x);
  return { ratio: (a + .05) / (b + .05), ring: getComputedStyle(on).borderTopColor, plain: getComputedStyle(off).borderTopColor };
}"""


def themes(page):
    """The zone buttons stay legible and the chosen one stands out in both themes."""
    page.add_style_tag(path=WEB / "app-base.css")
    picks = page.locator("details", has=page.locator("summary", has_text="Location hypotheses")).get_by_role("button")
    for theme in ("light", "dark"):
        page.evaluate("t => document.documentElement.dataset.theme = t", theme)
        picks.nth(0).focus()
        page.keyboard.press("Enter")
        seen = page.evaluate(CONTRAST)
        assert seen["ratio"] >= 4.5, (theme, seen)
        assert seen["ring"] != seen["plain"], (theme, seen)
        page.keyboard.press("Enter")


def check(browser, width, height, zoom):
    page = browser.new_page(viewport={"width": width, "height": height}, has_touch=width <= 1024)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("console", lambda m: errors.append(m.text) if m.type == "error" else None)
    page.set_content("""<div id="flow-review"><aside class="flow-inspector" style="max-width:410px">
        <article class="flow-one flow-card"></article></aside></div>""")
    page.evaluate(SETUP)
    for css in ("app-flow-results", "app-flow-grid", "app-spectrum"):
        page.add_style_tag(path=WEB / f"{css}.css")
    for labels in ("flow-compound", "flow-detail"):
        page.add_script_tag(path=WEB / f"lang/en/{labels}.js")
    for module in ("compound", "card"):
        page.add_script_tag(path=ROOT / f"flow/lazy/flow-button-{module}.js")
    page.evaluate("z => document.body.style.zoom = z", zoom)
    page.evaluate("draw('ranked')")
    drawing = page.locator(".flow-card-structure")
    expect(drawing).to_have_attribute("title", "Not decided")
    summary = page.locator("summary", has_text="Location hypotheses")
    expect(summary).to_be_visible()
    rows = page.locator("details", has=summary).locator("li")
    expect(rows.first).to_be_hidden()
    summary.tap() if width <= 1024 else summary.press("Enter")
    expect(rows).to_have_count(3)
    expect(rows).to_contain_text(["Rank 1", "Rank 1", "Rank 3"])
    expect(rows).to_contain_text(["Atoms 4", "Atoms 2, 3", "Atoms 1"])
    picks = rows.get_by_role("button")
    expect(picks).to_have_count(3)
    picks.nth(1).focus()
    page.keyboard.press("Enter")
    zone = page.locator("details", has=summary).locator(".flow-zone svg")
    expect(zone).to_have_count(1)
    expect(picks.nth(1)).to_have_attribute("aria-pressed", "true")
    picks.nth(2).focus()
    page.keyboard.press("Space")
    expect(picks.nth(1)).to_have_attribute("aria-pressed", "false")
    expect(picks.nth(2)).to_have_attribute("aria-pressed", "true")
    expect(zone).to_have_count(1)
    page.keyboard.press("Space")
    expect(zone).to_have_count(0)
    if width == 1280:
        themes(page)
    expect(rows.first).to_contain_text("Supports")
    expect(rows.first).to_contain_text("product")
    expect(rows.first).to_contain_text("Against")
    expect(rows.first).to_contain_text("parent")
    expect(rows.first).not_to_contain_text("%")
    expect(page.locator("details", has=summary)).to_contain_text("2 more")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.evaluate("draw('none')")
    summary.press("Enter")
    expect(rows).to_have_count(3)
    expect(page.locator("details", has=summary)).to_contain_text("no peak sets the structures apart")
    expect(page.locator("details", has=summary)).not_to_contain_text("Rank")
    for mode in ("answer", "legacy"):
        page.evaluate("draw", mode)
        expect(drawing).to_be_visible()
        expect(summary).to_have_count(0)
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        for args in [(1280, 800, 1), (1440, 900, 1.25), (768, 1024, 1), (1024, 768, 1.25), (390, 844, 1)]:
            check(browser, *args)
            print("OK", args)
        browser.close()
