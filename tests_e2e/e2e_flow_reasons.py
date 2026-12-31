"""Why a product has no structure from its MS2: each case has its own words and no structure, a calculation that broke can be asked again. The engine is a stand-in with invented answers."""
# covers: flow/lazy/flow-button-reasons.js, flow/lazy/flow-button-structures.js, flow/lazy/flow-button-ions.js, mzlab/web/lang/en/flow-tps-why.js, mzlab/web/lang/en/flow-ions.js, mzlab/web/lang/en/flow-detail.js, mzlab/web/app-flow-results.css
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
  window.TPLAZY = {load: async () => {}};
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
  window.structures = n => Array.from({length: n}, (_, i) => ({smiles: "C".repeat(i + 1), change: [0]}));
  window.answers = (answer, list, peaks = 1, zone = {atoms: []}) => ({text: JSON.stringify({answer, zone, reason: answer === "none" ? list : undefined, structures: answer === "none" ? [] : list, spectra: {product: Array(peaks).fill({}), parent: []}})});
  window.show = async (row = {}, doc = {}, d = {}) => {
    const r = {tp: "tp", adduct: "[M+H]+", proposal: {formula: "C7H6O2"}, ...row};
    const about = {digits: 4, parent: {}, sites: {parent: "COC(=O)c1ccccc1"}, formulas: () => [], ...d}, spectra = {polarity: 1, ms2: {mz: [77.04], y: [9]}, ...doc};
    const again = async () => {
      const said = await u.structures.answer(r, about, spectra, null).catch(error => ({why: "failed", error}));
      window.said = said;
      document.querySelector("article").replaceChildren(said && !said.said ? u.reasons.part(said, r, again) : "");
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
    for name in ("flow-tps-why", "flow-ions", "flow-detail", "flow-where", "flow-losses", "flow-compound", "flow-button", "draw"):
        page.add_script_tag(path=WEB / f"lang/en/{name}.js")
    for module in ("structures", "reasons", "ions"):
        page.add_script_tag(path=LAZY / f"flow-button-{module}.js")
    page.add_script_tag(path=LAZY / "product-losses.js")
    page.evaluate(READY)
    one = page.locator(".flow-one")
    verdict = one.locator(".tp-said")
    retry = one.get_by_role("button", name="Try again")

    # what is known before the engine is asked
    for args, why, words in (
        ("{}, {}, {sites: null}", "parent", "The parent has no structure in this result"),
        ("{}, {}, {sites: null, digits: 1}", "unit", "Not proposed at unit resolution"),     # a unit-resolution run has no sites/1: the parent is there, the reason is the resolution
        ("{proposal: {}}", "formula", "No formula for this signal"),
        ("{adduct: '[M+Na]+'}", "ion", "Not available for [M+Na]+"),
    ):
        assert page.evaluate(f"show({args})") == why
        expect(verdict).to_have_text(words)
        expect(retry).to_have_count(0)
    assert page.evaluate("asked.length") == 0
    assert page.evaluate("show({tp: 'parent'})") is None

    # no usable MS2: the reason alone, no structure, even when the engine has some; without a spectrum of this ion it is not asked
    page.evaluate("window.reply = answers('open', structures(3), 0)")
    for doc, why, words in (("{ms2: null}", "ms2", "No MS² spectrum"), ("{ms2: {own: false, mz: [77.04], y: [9]}}", "shared", "The MS² is of another ion"), ("{}", "peaks", "The MS² has no usable peak")):
        assert page.evaluate(f"show({{}}, {doc})") == why
        expect(one).to_have_text("Proposed structures" + words)
        expect(one.locator("svg, button")).to_have_count(0)
        assert page.evaluate("asked.length") == (1 if why == "peaks" else 0)

    # unit resolution: no structure even with an MS2 that ranks them, only the zone when the engine says one
    zone = "{atoms: [1, 2], probability: .95}"
    for reply, kept in (("'open', structures(3)", None), (f"'zone', structures(3), 1, {zone}", {"atoms": [1, 2], "probability": 0.95})):
        page.evaluate(f"window.reply = answers({reply})")
        assert page.evaluate("show({}, {}, {digits: 1})") == "unit"
        assert page.evaluate("[said.zone, 'said' in said, asked.at(-1).resolution]") == [kept, False, "unit"]
        expect(one).to_have_text("Proposed structuresNot proposed at unit resolution")
        expect(one.locator("svg, button")).to_have_count(0)
        assert page.evaluate("show()") == "said"      # the same answer at high resolution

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
        for width in (1440, 1024, 768, 390):
            page.set_viewport_size({"width": width, "height": 800})
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), width
        assert page.evaluate("ended") == n
        page.evaluate("window.reply = answers('structure', structures(1))")
        retry.press("Enter")
        page.wait_for_function("window.said.said")
        expect(retry).to_have_count(0)
        assert page.evaluate("started") == n + 1

    # every reason has its tooltip, one short line
    tips = page.evaluate("['parent','formula','ion','ms2','shared','peaks','unit','change','site'].map(k => I18N.t('flow.tps.why.' + k + 'Tip'))")
    assert all(0 < len(x) <= 90 for x in tips), tips
    # the ions of the parent in the product: closed, the reading of the acquisition first, the reason a missing ion may only be missing, and the copy carries both
    page.evaluate("""() => {
      const e = {delta: 15.9949, status: "unassessable", reasons: ["missing_method", "missing_energy"], ions: [
        {parent_mz: 105.0335, outcome: "shifted", product_mz: 121.0284, ppm: -.1, shift: 15.9949},
        {parent_mz: 93.0573, outcome: "retained", product_mz: 93.0573, ppm: 0, competing: 1},
        {parent_mz: 51.023, outcome: "unobserved", cause: "unassessable_acquisition"}]};
      window.copied = null;
      const block = QTOOLS.guided.ions.block(e, (name, text) => Object.assign(document.createElement("button"), {textContent: name, onclick: () => { window.copied = text()["text/plain"]; }}));
      document.querySelector("article").replaceChildren(block);
      window.none = QTOOLS.guided.ions.block({status: "no_parent_ms2", reasons: [], ions: []}, () => null);
    }""")
    ions = one.locator("details.tp-ions")
    assert page.evaluate("none") is None
    assert not ions.evaluate("d => d.open")
    expect(ions.locator("summary")).to_have_text("Parent fragments in the product: 1 kept, 1 shifted, 1 not seen")
    ions.locator("summary").press("Enter")
    expect(ions).to_have_attribute("open", "")
    expect(ions.locator(".tp-ions-status")).to_have_text("Not assessable: method not given, collision energy not given. A missing ion may only reflect how the spectra were measured.")
    expect(ions.locator("tbody tr")).to_have_count(3)
    expect(ions.locator("tbody tr").nth(0)).to_contain_text("Shifted")
    expect(ions.locator("tbody tr").nth(1)).to_contain_text("1 other ion(s) fit too")
    expect(ions.locator("tbody tr").nth(2)).to_contain_text("Measurement not assessable")
    # pointing at one ion of the product: the parent ion it keeps or moves, and the groups the rules link to its loss; nothing for an ion no evidence names
    link = page.evaluate("""() => {
      const e = {ions: [{parent_mz: 105.0335, outcome: "shifted", product_mz: 121.0284, shift: 15.9949}, {parent_mz: 93.0573, outcome: "retained", product_mz: 93.0573},
        {parent_mz: 51.023, outcome: "unobserved", cause: "unassessable_acquisition"}]};
      const set = {arcs: [{mz: 121.0284, report: {direct: [{rule: {loss: "H2O", all_groups: ["alcohol"], any_groups: [], refs: [{key: "ref1"}]}}]}, support: [{group: "alcohol", weak_only: false, ions: []}]}]};
      const g = QTOOLS.guided;
      return {shifted: g.ions.about(e, 121.0285), kept: g.ions.about(e, 93.0573), absent: g.ions.about(e, 51.023), other: g.ions.about(e, 200), none: g.ions.about(null, 93),
        arc: g.losses.about(set, 121.0284), noarc: g.losses.about(set, 93.0573), skipped: g.losses.about({skipped: "no_ms2"}, 121.0284), nothing: g.losses.about(null, 1)};
    }""")
    assert link["shifted"] == ["Shifted: the precursor ion m/z 105.0335 is here, moved by +15.9949."], link
    assert link["kept"] == ["Kept: the precursor ion m/z 93.0573 is in the product at m/z 93.0573."], link
    assert link["absent"] == [] and link["other"] == [] and link["none"] == [], link
    assert link["arc"] and link["arc"][0].startswith("m/z 121.0284") and not link["noarc"] and not link["skipped"] and not link["nothing"], link
    ions.get_by_role("button", name="Copy fragments").click()
    assert page.evaluate("copied").startswith("Not assessable: method not given")
    for width in (1440, 1024, 768, 390):
        page.set_viewport_size({"width": width, "height": 800})
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), width

    # the detail the evidence supports: the change, the formula and where it comes from, the level, and each structure with its reason; the copy carries the same lines
    page.evaluate("""() => {
      const d = {delta: 15.9949, composition: {formula: "C13H12N2O2", from: "change"}, level: "answer", reason: undefined, zone: [2, 3], structure: null, more: 2, alternatives: [
        {smiles: "OC1", atoms: [3], status: "kept", reasons: ["not_separable"]},
        {smiles: "OC2", atoms: [5], status: "excluded", reasons: ["contradicted_by_ion", "unstable_by_rule"], ion: {of: "product", mz: 121.0284}}]};
      window.copied = null;
      const copy = (name, text) => Object.assign(document.createElement("button"), {textContent: name, onclick: () => { window.copied = text()["text/plain"]; }});
      document.querySelector("article").replaceChildren(QTOOLS.guided.ions.detail(d, copy));
      window.unreadable = QTOOLS.guided.ions.detail({level: "answer"}, copy);
    }""")
    detail = one.locator("details.tp-detail")
    assert page.evaluate("unreadable") is None
    assert not detail.evaluate("d => d.open")
    detail.locator("summary").press("Enter")
    expect(detail.locator("li")).to_have_text([
        "Observed change: +15.9949 Da", "Formula from the change named: C13H12N2O2", "Answer: Atoms 3, 4",
        "OC1 \u2014 Kept \u2014 no ion sets it apart from the others kept",
        "OC2 \u2014 Left out \u2014 the ion at m/z 121.0284 is not explained by it \u2014 unstable by a fixed rule, not measured", "2 more left out"])
    detail.get_by_role("button", name="Copy detail").click()
    assert page.evaluate("copied").splitlines()[0] == "Observed change: +15.9949 Da" and "Left out" in page.evaluate("copied")
    # where the change can be (`where` of the engine) joins the same list and the same copy; a record without it reads as before, and a reason says why nothing is placed
    page.evaluate("""() => {
      const d = {delta: -43.9898, composition: {formula: "C9H13N", from: "formula"}, level: "hypothesis", zone: [[2], [5]], more: 0, alternatives: []};
      const copy = (name, text) => Object.assign(document.createElement("button"), {textContent: name, onclick: () => { window.copied = text()["text/plain"]; }});
      const at = (w) => QTOOLS.guided.ions.detail(d, copy, w);
      window.placed = at({skipped: null, stays: [0, 1], changes: [4, 5], ions: [], lost: "CO2"}).querySelectorAll("li");
      window.placed = [...window.placed].map(li => li.textContent);
      window.reasoned = [...at({skipped: "unit_resolution", stays: [], changes: [], ions: [], lost: null}).querySelectorAll("li")].map(li => li.textContent);
      window.empty = [...at({skipped: null, stays: [], changes: [], ions: [], lost: null}).querySelectorAll("li")].map(li => li.textContent);
      window.plain = [...at(undefined).querySelectorAll("li")].map(li => li.textContent);
      document.querySelector("article").replaceChildren(at({skipped: null, stays: [0], changes: [4], ions: [], lost: null}));
    }""")
    assert page.evaluate("placed").count("Possible site of the change: Atoms 5, 6") == 1 and "Kept in the ions of the product: Atoms 1, 2" in page.evaluate("placed")
    assert "Formula taken away: CO2" in page.evaluate("placed")
    assert "Where the change can be: not placed (not measured at unit resolution)" in page.evaluate("reasoned")
    assert "Where the change can be: no atoms placed" in page.evaluate("empty")
    assert not [x for x in page.evaluate("plain") if x.startswith("Where the change")]
    one.locator("details.tp-detail summary").press("Enter")
    one.locator("details.tp-detail").get_by_role("button", name="Copy detail").click()
    assert "Possible site of the change: Atoms 5" in page.evaluate("copied")
    for width in (1440, 1024, 768, 390):
        page.set_viewport_size({"width": width, "height": 800})
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), width

    assert not errors, errors
    browser.close()
print("ok")
