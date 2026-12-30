"""Flow product structure column with synthetic evidence and a counted drawing service."""
# covers: flow/lazy/flow-button-previews.js, flow/lazy/flow-button-result.js, flow/lazy/flow-button-structures.js, mzlab/web/app-flow-results.css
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
      u.structures.answer = async r => r.id === 6 ? {why:'unit', zone:{atoms:[0]}} : r.id === 7 ? {why:'unit', zone:null} : ({said:{
        answer:r.id === 2 ? 'zone' : r.id === 5 ? 'open' : 'structure',
        hypothesis:r.id === 5 ? {tier:"hypothesis", ordered:true, zones:[{atoms:[0],rank:1},{atoms:[2],rank:1},{atoms:[4],rank:3}]} : {tier:"answer",zone:[1]},
        zone:{atoms:[0]}, structures:Array(r.id===2?2:1).fill({smiles:'S'+r.id,explains:[],change:[0]})
      }});
      u.productPicture = async (spec, change) => {
        calls.push(spec);
        const svg = document.createElementNS('http://www.w3.org/2000/svg','svg');
        svg.dataset.spec = spec;
        svg.dataset.change = change.join();
        return {svg, at:[[10,10]], unit:4};
      };
      const head = document.querySelector('tr');
      window.fill = ids => {
        head.querySelector(".tp-preview")?.remove();
        const cell = previews.begin(head);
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
    expect(cells.nth(1).locator("button svg")).to_have_attribute("data-spec", "S1")
    expect(cells.nth(1).locator("button svg")).to_have_attribute("data-change", "0")
    expect(cells.nth(2).locator("button path")).to_have_count(1)
    expect(cells.nth(2).locator("button path[stroke-dasharray]")).to_have_count(1)
    assert page.evaluate("""() => {
      const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
      const drawing = {svg, at:[[0,0],[10,0],[20,0]], unit:4, bonds:[[1,2],[0,1]]};
      return [[], [0,2], [1,3], [2,0,1]].map(atoms => {
        QTOOLS.guided.structures.bracket(drawing, atoms);
        return svg.childElementCount;
      });
    }""") == [0, 0, 0, 1]
    expect(cells.nth(2).locator("button")).to_contain_text("×2")
    # unit resolution: the zone on the parent with no count of structures, or nothing
    expect(cells.nth(6).locator("button svg")).to_have_attribute("data-spec", "P")
    expect(cells.nth(6).locator("button path")).to_have_count(1)
    expect(cells.nth(6).locator("button span")).to_have_text("?")
    expect(cells.nth(8).locator("button")).to_be_visible()
    for i in (3, 4, 5, 7):
        expect(cells.nth(i)).to_be_empty()
    zones = page.locator("td.tp-preview + td")
    expect(zones.nth(1)).to_have_text("flow.tps.answer, flow.tps.atoms2")
    expect(zones.nth(3)).to_have_text("flow.tps.noSpectrum")
    expect(zones.nth(5)).to_have_text("flow.tps.hypothesis, flow.tps.atoms1 / flow.tps.atoms3")
    signals = page.locator("tbody tr td:first-child button")
    expect(signals.nth(7)).to_have_attribute("aria-description", "flow.tps.why.unit")
    expect(signals.nth(5)).to_have_attribute("aria-description", "flow.preview.unsupported")
    expect(signals.nth(1)).not_to_have_attribute("aria-description", "flow.preview.unsupported")
    zones.nth(5).locator("button").press("Enter")
    assert page.evaluate("opened") == 5
    assert page.evaluate("""() => {
      const u = QTOOLS.guided.structures;
      const none = {tier:"none", ordered:false, reason:"nothing_separates", zones:[{atoms:[4]}]};
      return u.tier(none);
    }""") == "flow.tps.noZone"
    assert len(page.evaluate("calls")) < 100
    page.evaluate("fill([2,1,0])")
    expect(cells.nth(2).locator("button svg")).to_have_attribute("data-spec", "P")
    assert page.evaluate("calls.filter(x=>x==='S1').length") == 1
    page.evaluate("""() => {
      const u = QTOOLS.guided, previews = u.productPreviews();
      const parent = {tp:'parent', proposal:{formula:'C3H6'}};
      const body = document.querySelector('tbody');
      body.replaceChildren();
      const cell = previews.begin(document.querySelector('tr'));
      window.originalRead = u.traces.read; window.reads = 0;
      u.traces.read = async (F,o,r) => {
        if (r.proposal.net) reads++;
        if (r.id === 3) throw Error('load');
        if (r.id === 6) return {away:['missing']};
        return {doc:{ms2:{own:false}}};
      };
      const rows = ['−H2','−H2 +O','−CH2 +O','—','+O','+O','−H2'].map((net,id) => ({
        id, tp:'tp', ms2:id!==0, proposal:{formula:['C3H4','C3H4O','C2H4O','C3H6','C3H6O','C3H6O','C3H4'][id],
          net, tentative:id===4, possible:id===5}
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
    for i, net in enumerate(("−H2", "−H2 +O", "−CH2 +O", "0")):
        expect(cells.nth(i).locator("button")).to_have_text(net)
    for i in (4, 5):
        expect(cells.nth(i)).to_be_empty()
    expect(cells.nth(6).locator("button")).to_have_text("−H2")
    assert page.evaluate("reads") == 5
    for i, reason in enumerate(("noScan", "unassigned", "unassigned", "failed", "tentative", "possible", "missingFiles")):
        expect(signals.nth(i)).to_have_attribute("aria-description", "flow.preview." + reason)
        expect(signals.nth(i)).to_have_attribute("title", "flow.preview." + reason)
    expect(cells.nth(3).locator("button")).to_have_attribute("title", "flow.preview.failed")
    page.evaluate("redraw()")
    cached = cells.first.locator("button")
    expect(cached).to_have_text("−H2")
    expect(cached).to_have_attribute("title", "flow.preview.missingFiles")
    assert "flow.preview.missingFiles" in (cached.get_attribute("aria-label") or "")
    cached.press("Enter")
    assert page.evaluate("opened") == 6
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
    page.set_viewport_size({"width": 820, "height": 1180})
    expect(cells.first).to_be_hidden()
    page.locator("tbody button").first.click()
    assert page.evaluate("opened") == 2
    page.evaluate("fill([5,1,3])")
    expect(zones.first).to_be_visible()
    expect(zones.first).to_contain_text("flow.tps.hypothesis")
    expect(zones.nth(1)).to_contain_text("flow.tps.answer")
    expect(zones.nth(2)).to_have_text("flow.tps.noSpectrum")
    expect(page.locator("th.tp-location")).to_have_count(1)
    expect(signals.nth(2)).to_have_attribute("aria-description", "flow.preview.noScan")
    page.evaluate("window.TIP_DELAY = 10")
    page.add_script_tag(path=ROOT / "mzlab/web/tooltip.js")
    zones.nth(1).locator("button").focus()
    page.keyboard.press("Tab")
    expect(signals.nth(2)).to_be_focused()
    expect(page.locator("#qtip")).to_have_text("flow.preview.noScan")
    expect(page.locator("#qtip")).to_be_visible()
    page.keyboard.press("Escape")
    expect(page.locator("#qtip")).to_be_hidden()
    page.keyboard.press("Enter")
    assert page.evaluate("opened") == 3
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
    signals.nth(3).focus()
    expect(page.locator("#qtip")).to_have_text(reasons[3])
    page.keyboard.press("Escape")
    page.set_viewport_size({"width": 1440, "height": 900})
    page.evaluate("refusals()")
    for i, reason in enumerate(reversed(reasons)):
        link = cells.nth(i).locator("button")
        expect(link).to_have_text("−H2")
        expect(link).to_have_attribute("title", reason)
        assert reason in (link.get_attribute("aria-label") or "")
    expect(cells.locator("svg")).to_have_count(0)
    assert page.evaluate("answered") == len(reasons)
    browser.close()
