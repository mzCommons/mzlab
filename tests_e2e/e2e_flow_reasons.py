"""Why a product has no structure from its MS2: each case has its own words, the structures that fit the formula stay, a calculation that broke can be asked again. The engine is a stand-in with invented answers."""
# covers: flow/lazy/flow-button-reasons.js, flow/lazy/flow-button-structures.js, mzlab/web/lang/en/flow-tps-why.js, mzlab/web/app-flow-results.css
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
  const node = (tag, text = "") => Object.assign(document.createElement(tag), {textContent: text});
  window.QTOOLS = {ctx: {base: "https://example.org/"}, guided: {
    node, chem: (e, text) => { e.textContent = text; return e; }, reason: e => "Refused: " + JSON.parse(e.message).error_key,
    button: (text, onclick) => Object.assign(node("button", text), {type: "button", onclick}),
  }};
  // the engine: `reply` is what it says to a request, or how it breaks
  window.asked = []; window.started = 0; window.ended = 0;
  window.Worker = class {
    constructor() { started++; }
    terminate() { ended++; }
    postMessage({id, request}) {
      asked.push(JSON.parse(request));
      queueMicrotask(() => reply === "crash" ? this.onerror() : this.onmessage({data: {id, ...reply}}));
    }
  };
}"""

READY = """() => {
  const u = QTOOLS.guided;
  u.productPicture = async smiles => { if (smiles === "BROKEN") throw Error("no drawing"); const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg"); svg.dataset.smiles = smiles; return {svg}; };
  window.structures = n => Array.from({length: n}, (_, i) => ({smiles: "C".repeat(i + 1), change: [0]}));
  window.answers = (answer, list, peaks = 1) => ({text: JSON.stringify({answer, reason: answer === "none" ? list : undefined, structures: answer === "none" ? [] : list, spectra: {product: Array(peaks).fill({}), parent: []}})});
  const copy = (name, parts) => { const b = u.button(name, () => { window.copied = parts()["text/plain"]; }); return b; };
  window.show = async (row = {}, doc = {}, d = {}) => {
    const r = {tp: "tp", adduct: "[M+H]+", proposal: {formula: "C7H6O2"}, ...row};
    const about = {digits: 4, parent: {}, sites: {parent: "COC(=O)c1ccccc1"}, ...d}, spectra = {polarity: 1, ms2: {mz: [77.04], y: [9]}, ...doc};
    const again = async () => {
      const said = await u.structures.answer(r, about, spectra, null).catch(error => ({why: "failed", error}));
      window.said = said;
      document.querySelector("article").replaceChildren(said && !said.said ? u.reasons.part(said, r, {copy, again}) : "");
    };
    await again();
    return said && (said.why || "said");
  };
}"""

with sync_playwright() as pw:
    browser = pw.chromium.launch()
    page = browser.new_page(viewport={"width": 1280, "height": 720})
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.set_content('<div id="flow-review"><article class="flow-one"></article></div>')
    page.add_style_tag(path=WEB / "app-flow-results.css")
    page.evaluate(SETUP)
    for name in ("flow-tps-why", "flow-compound", "flow-button", "draw"):
        page.add_script_tag(path=WEB / f"lang/en/{name}.js")
    for module in ("structures", "reasons"):
        page.add_script_tag(path=LAZY / f"flow-button-{module}.js")
    page.evaluate(READY)
    one = page.locator(".flow-one")
    verdict, cards = one.locator(".tp-said"), one.locator(".tp-possible li")
    retry = one.get_by_role("button", name="Try again")

    # what is known before the engine is asked
    for args, why, words in (
        ("{}, {}, {sites: null}", "parent", "The parent has no structure in this result"),
        ("{proposal: {}}", "formula", "No formula for this signal"),
        ("{adduct: '[M+Na]+'}", "ion", "Not available for [M+Na]+"),
    ):
        assert page.evaluate(f"show({args})") == why
        expect(verdict).to_have_text(words)
        expect(retry).to_have_count(0)
    assert page.evaluate("asked.length") == 0
    assert page.evaluate("show({tp: 'parent'})") is None

    # no spectrum to read: the structures that fit the formula stay, without a share, and the peaks of another ion are not given to the engine
    page.evaluate("window.reply = answers('open', structures(3), 0)")
    for doc, why, words in (("{ms2: null}", "ms2", "No MS² spectrum"), ("{ms2: {own: false, mz: [77.04], y: [9]}}", "shared", "The MS² is of another ion"), ("{}", "peaks", "The MS² has no usable peak")):
        assert page.evaluate(f"show({{}}, {doc})") == why
        expect(verdict).to_have_text(words + "Possible structures: 3")
        expect(cards).to_have_count(3)
        assert "%" not in one.inner_text()
        assert page.evaluate("asked.at(-1).ms2.length") == (1 if why == "peaks" else 0)
    one.get_by_role("button", name="Copy SMILES").click()
    assert page.evaluate("copied") == "C\nCC\nCCC"

    # a long list shows the first ones; the rest comes where the focus goes; a drawing that fails leaves its SMILES
    page.evaluate("window.reply = answers('open', [...structures(14), {smiles: 'BROKEN'}], 0)")
    page.evaluate("show()")
    expect(cards).to_have_count(12)
    one.get_by_role("button", name="Show more").press("Enter")
    expect(cards).to_have_count(15)
    expect(cards.nth(12)).to_be_focused()
    expect(cards.nth(14)).to_have_text("BROKEN")
    for width in (1440, 1024, 768, 390):
        page.set_viewport_size({"width": width, "height": 800})
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), width
    page.set_viewport_size({"width": 1280, "height": 720})

    # the engine has no structure: a reaction it does not know, or one with no place in this parent
    for reason, words in (("change", "No rule for this change of formula"), ("site", "No rule places this change on the parent")):
        page.evaluate(f"window.reply = answers('none', '{reason}')")
        assert page.evaluate("show()") == reason
        expect(verdict).to_have_text(words)
        expect(retry).to_have_count(0)

    # a refusal says why and is not asked again; a worker that broke is replaced, also when only its module did not load
    page.evaluate("""window.reply = {error: '{"error_key":"error.grafo.tooBig"}'}""")
    page.evaluate("show()")
    expect(verdict).to_have_text("Refused: error.grafo.tooBig")
    expect(retry).to_have_count(0)
    assert page.evaluate("[started, ended]") == [1, 0]
    for n, broken in enumerate(("'crash'", "{error: 'Failed to fetch'}"), 1):
        page.evaluate(f"window.reply = {broken}")
        assert page.evaluate("show()") == "failed"
        expect(verdict).to_have_text("The calculation did not finish")
        assert page.evaluate("ended") == n
        page.evaluate("window.reply = answers('structure', structures(1))")
        retry.press("Enter")
        page.wait_for_function("window.said.said")
        expect(retry).to_have_count(0)
        assert page.evaluate("started") == n + 1

    # every reason has its tooltip, one short line
    tips = page.evaluate("['parent','formula','ion','ms2','shared','peaks','change','site','failed'].map(k => I18N.t('flow.tps.why.' + k + 'Tip'))")
    assert all(0 < len(x) <= 90 for x in tips), tips
    assert not errors, errors
    browser.close()
print("ok")
