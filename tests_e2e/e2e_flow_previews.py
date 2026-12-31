"""Flow product structure column with synthetic evidence and a counted drawing service."""
# covers: flow/lazy/flow-button-previews.js, flow/lazy/flow-button-result.js, flow/lazy/flow-button-structures.js, mzlab/web/app-flow-results.css, mzlab/web/app-flow-grid.css
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[1]
LAZY = ROOT / "flow/lazy"

with sync_playwright() as pw:
    browser = pw.chromium.launch()
    page = browser.new_page(viewport={"width": 1280, "height": 720})
    page.set_content('<div class="flow-table"><table><thead><tr><th>Signal</th></tr></thead><tbody></tbody></table></div>')
    page.add_style_tag(path=ROOT / "mzlab/web/app-flow-results.css")
    page.evaluate("""() => {
      window.I18N = { t: (key, p) => key + (p?.ids || p?.ion || "") };
      window.TPLAZY = {load: async () => {}};
      window.QTOOLS = {guided: {
        chem: (node, text) => Object.assign(node, {textContent:text}),
        node: (tag, text) => Object.assign(document.createElement(tag), {textContent:text}),
        button: (text, onclick) => Object.assign(document.createElement('button'), {onclick, textContent:text})
      }};
    }""")
    for module in ("structures", "previews"):
        page.add_script_tag(path=LAZY / f"flow-button-{module}.js")
    page.evaluate("""() => {
      const u = QTOOLS.guided, previews = u.productPreviews();
      const rows = Array.from({length: 300}, (_,id) => ({
        id, tp: id ? 'tp' : 'parent', ms2: id !== 3, proposal:{formula:'C',possible:id===4}
      }));
      const d = {parent:rows[0],sites:{parent:'P'}};
      window.calls = [];
      u.traces = {read: async () => ({doc:{ms2:{own:true}}})};
      window.answers = [];
      u.structures.answer = async r => { answers.push(r.id); return r.id === 6 ? {why:'unit', zone:{atoms:[0]}} : r.id === 7 ? {why:'unit', zone:null} : r.id === 5 ? {said:{answer:'open', where:{skipped:'no_ions', stays:[], changes:[]}}} : ({said:{
        answer:'structure', where:{skipped:null, stays:r.id === 2 ? [2,3] : [1], changes:r.id === 2 ? [] : [0]}
      }}); };
      u.structures.marked = async (spec, where) => {
        calls.push(spec);
        const svg = document.createElementNS('http://www.w3.org/2000/svg','svg');
        svg.dataset.spec = spec;
        svg.dataset.change = (where?.changes || []).join();
        svg.dataset.stays = (where?.stays || []).join();
        return {svg, at:[[10,10]], unit:4};
      };
      const head = document.querySelector('tr');
      window.fill = ids => {
        const cell = previews.begin(true);
        const body = document.querySelector('tbody');
        body.replaceChildren();
        for(const id of ids){
          const row = body.insertRow(), show = u.button(String(id), () => window.opened = id);
          row.insertCell().append(show);
          cell(row.insertCell(), rows[id], d, show);
        }
      };
      fill(rows.map(r=>r.id));
    }""")
    cells = page.locator("td.tp-preview")
    # the parent is drawn for every row, with the marks the engine places: what stays and where the change can be
    expect(cells.nth(0).locator("button svg")).to_have_attribute("data-change", "")
    expect(cells.nth(1).locator("button svg")).to_have_attribute("data-spec", "P")
    expect(cells.nth(1).locator("button svg")).to_have_attribute("data-change", "0")
    expect(cells.nth(1).locator("button svg")).to_have_attribute("data-stays", "1")
    expect(cells.nth(2).locator("button svg")).to_have_attribute("data-change", "")
    expect(cells.nth(2).locator("button svg")).to_have_attribute("data-stays", "2,3")
    expect(cells.nth(2).locator("button small")).to_have_count(0)
    # unit resolution: the zone alone, as a possible site
    expect(cells.nth(6).locator("button svg")).to_have_attribute("data-spec", "P")
    expect(cells.nth(6).locator("button svg")).to_have_attribute("data-change", "0")
    expect(cells.nth(6).locator("button small")).to_have_count(0)
    expect(cells.nth(8).locator("button")).to_be_visible()
    # the key in the head of the column
    assert page.evaluate("""() => {
      const head = QTOOLS.guided.productPreviews.heading();
      return [head.textContent, !!head.querySelector('.tp-key-kept'), !!head.querySelector('.tp-key-site')];
    }""") == ["draw.props.structureflow.grid.keptflow.grid.site", True, True]
    # no drawing and no stated change: a dash, and the reason in the tooltip
    for i in (3, 4, 5, 7):
        expect(cells.nth(i)).to_have_text("—")
    expect(cells.nth(3)).to_have_attribute("title", "flow.preview.noScan")
    signals = page.locator("tbody tr td:first-child button")
    expect(signals.nth(7)).to_have_attribute("aria-description", "flow.tps.why.unit")
    expect(signals.nth(5)).to_have_attribute("aria-description", "flow.preview.unsupported")
    expect(signals.nth(1)).not_to_have_attribute("aria-description", "flow.preview.unsupported")
    assert len(page.evaluate("calls")) < 100
    page.evaluate("fill([2,1,0])")
    expect(cells.nth(2).locator("button svg")).to_have_attribute("data-spec", "P")
    assert page.evaluate("answers.filter(x => x === 1).length") == 1
    page.evaluate("""() => {
      const u = QTOOLS.guided, previews = u.productPreviews();
      const parent = {tp:'parent', proposal:{formula:'C3H6'}};
      const body = document.querySelector('tbody');
      body.replaceChildren();
      const cell = previews.begin(true);
      window.originalRead = u.traces.read; window.reads = 0;
      u.traces.read = async (F,o,r) => {
        if (r.proposal.net) reads++;
        if (r.id === 3) throw Error('load');
        if (r.id === 6) return {away:['missing']};
        return {doc:{ms2:{own:false}}};
      };
      const rows = ['−H2','−H2 +O','−CH2 +O','—','+O','+O','−H2'].map((net,id) => ({
        id, tp:'tp', ms2:id!==0, proposal:{formula:['C3H4','C3H4O','C2H4O','C3H6','C3H6O','C3H6O','C3H4'][id],
          net, tentative:id===4, possible:id===5, others: id===2 ? ['C2H4O (m/z 1)', 'C3H4O', 'C2H4O'] : []}
      }));
      window.redraw = () => {
        body.replaceChildren();
        for (const r of rows) {
          const row = body.insertRow(), show = u.button(String(r.id), () => window.opened = r.id);
          row.insertCell().append(show);
          cell(row.insertCell(), r, {parent,sites:{parent:"P"}}, show);
        }
        rows.reverse();
      };
      redraw();
    }""")
    # no drawing: the net change of the formula, the same formula, or a dash when the engine states none
    for i, text in enumerate(("−H2", "−H2 +O", "−CH2 +O", "flow.preview.same", "—", "+O", "−H2")):
        expect(cells.nth(i)).to_have_text(text)
    assert page.evaluate("reads") == 5
    signals = page.locator("tbody tr td:first-child button")
    for i, reason in enumerate(("noScan", "unassigned", "unassigned", "failed", "tentative", "possible", "missingFiles")):
        # the other formulas that fit come after the reason, once (the duplicate and the formula of the row are left out)
        said = "flow.preview." + reason + (" flow.preview.others" if i == 2 else "")
        expect(signals.nth(i)).to_have_attribute("aria-description", said)
        expect(signals.nth(i)).to_have_attribute("title", said)
        expect(cells.nth(i)).to_have_attribute("title", said)
    page.evaluate("redraw()")
    expect(cells.first).to_have_attribute("title", "flow.preview.missingFiles")
    assert page.evaluate("reads") == 5
    expect(cells.locator("svg")).to_have_count(0)
    page.evaluate("QTOOLS.guided.traces.read = originalRead")
    page.evaluate("fill([2,1,0])")
    for theme in ("dark", "light"):
        page.emulate_media(color_scheme=theme)
        page.evaluate("document.documentElement.style.zoom='125%'")
        link = cells.first.locator("button")
        link.hover()
        expect(cells.first.locator(".tp-enlarged")).to_be_visible()
        page.mouse.move(700, 500)
        page.locator("tbody button").first.focus()
        page.keyboard.press("Tab")
        expect(link).to_be_focused()
        expect(cells.first.locator(".tp-enlarged")).to_be_visible()
        page.keyboard.press("Escape")
        expect(cells.first.locator(".tp-enlarged")).to_be_hidden()
        page.keyboard.press("Enter")
        assert page.evaluate("opened") == 2
    # a narrower window keeps the drawings: the table scrolls sideways
    page.set_viewport_size({"width": 820, "height": 1180})
    expect(cells.first).to_be_visible()
    signals = page.locator("tbody tr td:first-child button")
    page.evaluate("window.TIP_DELAY = 10")
    page.add_script_tag(path=ROOT / "mzlab/web/tooltip.js")
    # Different refusals for separate signals with the same neutral change.
    page.evaluate("""() => {
      const u = QTOOLS.guided, previews = u.productPreviews();
      const parent = {tp:'parent', proposal:{formula:'C3H6'}};
      const reasons = ['ion', 'peaks', 'change', 'site', 'ms2', 'unknown'];
      const rows = reasons.map((why,id) => ({
        id, why, tp:'tp', ms2:true, proposal:{formula:'C3H4', net:'−H2'}
      }));
      rows[0].adduct = '[M+Na]+';
      window.answered = 0;
      u.structures.answer = async r => { answered++; return {why:r.why}; };
      window.refusals = () => {
        const cell = previews.begin(document.querySelector('tr'));
        const body = document.querySelector('tbody');
        body.replaceChildren();
        for (const r of rows) {
          const row = body.insertRow(), show = u.button(String(r.id), () => window.opened = r.id);
          row.insertCell().append(show);
          cell(row.insertCell(), r, {parent,sites:{parent:'P'}}, show);
        }
        rows.reverse();
      };
      refusals();
    }""")
    reasons = ["flow.tps.why." + key for key in ("ion[M+Na]+", "peaks", "change", "site", "ms2")]
    reasons.append("flow.preview.unsupported")
    for i, reason in enumerate(reasons):
        expect(signals.nth(i)).to_have_attribute("aria-description", reason, timeout=2500)
    signals.nth(2).focus()
    page.keyboard.press("Tab")
    expect(signals.nth(3)).to_be_focused()
    expect(page.locator("#qtip")).to_have_text(reasons[3])
    page.keyboard.press("Escape")
    page.set_viewport_size({"width": 1440, "height": 900})
    page.evaluate("refusals()")
    for i, reason in enumerate(reversed(reasons)):
        expect(cells.nth(i)).to_have_text("−H2")
        expect(cells.nth(i)).to_have_attribute("title", reason)
    expect(cells.locator("svg")).to_have_count(0)
    assert page.evaluate("answered") == len(reasons)
    browser.close()
