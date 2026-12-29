"""The Emerging signals report as tables: tracks, what each campaign saw, the list to acquire again. The payload is the engine's own answer to an invented request and
the tracks are the ones `emerging_map` proposed for it (tests/data/flow_reports/emerging_*.json, kept fresh by crates/mzlab-feat/src/flow_reports/emerging_map_tests.rs)."""
# covers: flow/lazy/flow-report-emerging.js, flow/lazy/flow-report-tables.js, flow/lazy/flow-button-reports.js, flow/lazy/worker-flow-reports.js
import json
import re
from e2e_flow_button_reports import serve_reports, sync_playwright, expect
from e2e_flow_report_tables import DATA, box

WORKER = """
window.Worker = class {
  postMessage() { setTimeout(() => this.onmessage({ data: { result: window.answer, map: window.proposal } })); }
  terminate() {}
};
null;  // tests_e2e/lib.py calls a script that ends with a class
"""


def mount(page, files):
    request, result, proposal = (json.loads((DATA / f"emerging_{name}.json").read_text()) for name in ("request", "result", "map"))
    page.goto("https://example.test/?flow=1")
    page.add_script_tag(content=WORKER)
    page.evaluate("""([answer, proposal, doc, files]) => { window.answer = answer; window.proposal = proposal; window.calls = []; QTOOLS.ctx ??= {base: location.href};
      (window.FLOW ??= {}).inData ??= name => name;      // flow-fix.js, loaded before any result is drawn
      E.files = files.map((file, i) => ({file, k: i + 1, vis: true})); E.panels = [];
      window.setView = () => {}; window.soloFile = f => calls.push(["qc", f.file]);
      window.openXic = async (_, o) => { calls.push(["xic", o.mz, o.diretto, o.file]); E.panels.push({_a: true}); };
      window.newSpec = () => { calls.push(["spec"]); return {}; }; window.reveal = () => {};
      window.ricGoRt = rt => calls.push(["rt", rt]);
      const host = document.createElement("div"), area = document.createElement("div");
      host.id = "flow-review"; host.append(area); document.body.replaceChildren(host);
      window.mount = () => QTOOLS.guided.mountReports(area, new Set(answer.nodes.map(n => n.id)),
        {group: {record: {prov: {schema: "prov/1"}}}, samples: "{}", doc, prefix: ""}); }""", [result, proposal, request["attrib"], files])
    page.evaluate("""async () => { await TPLAZY.load("flow-button.js"); await TPLAZY.load("flow-button-reports.js"); window.mount(); }""")
    return page.locator("#flow-review")


def check(area):
    expect(area.get_by_role("heading", name=re.compile("^Emerging signals:"))).to_be_visible()
    # the shift of each campaign and the rule of the join are stated before the tables
    expect(area).to_contain_text("Retention shift of each campaign")
    expect(area).to_contain_text("were never detected in the same campaign")
    tracks = box(area, "Tracks")
    tracks.locator("summary").click()
    rows = tracks.get_by_role("row")
    expect(rows).to_have_count(4)
    # two rows that never share a campaign are one track; the other two are not assessable and say why
    expect(rows.nth(1)).to_contain_text("Signal x1")
    expect(rows.nth(1)).to_contain_text("persistent")
    expect(rows.nth(1)).to_contain_text("one row")
    expect(rows.nth(2)).to_contain_text("cannot be assessed")
    expect(rows.nth(2)).to_contain_text("no adduct, isotope or spectrum evidence")
    expect(rows.nth(3)).to_contain_text("ambiguous")
    expect(rows.nth(3)).to_contain_text("more than one row fits")
    # a decision never moves to a track by itself
    expect(area).to_contain_text("never moves to a track by itself")
    seen = box(area, "What each campaign saw")
    seen.locator("summary").click()
    # the lines with a reason come first: the ambiguous track names the rows that also fit
    expect(seen.get_by_role("row").nth(1)).to_contain_text("Signal z1")
    expect(seen.get_by_role("row").nth(1)).to_contain_text("Signal z2; Signal z3")
    # an injection whose file is open opens its trace
    seen.get_by_role("button", name="a.mzML").first.click()
    area.page.wait_for_function("window.calls.length >= 1")
    assert area.page.evaluate("window.calls")[0][0] == "xic"
    seen.get_by_label("Show only the lines with a reason").uncheck()
    expect(seen.get_by_role("row").nth(1)).to_contain_text("Signal x1")
    again = box(area, "To acquire again")
    again.locator("summary").click()
    expect(again.get_by_role("row")).to_have_count(2)
    expect(area.get_by_role("button", name="Save the list (CSV)")).to_be_visible()


def run(browser, width, height, theme, contrast):
    page = browser.new_page(viewport={"width": width, "height": height}, color_scheme=theme, forced_colors=contrast)
    errors, unexpected = [], []
    page.on("pageerror", lambda e: errors.append(str(e)))
    serve_reports(page, [], unexpected, "")
    check(mount(page, ["a.mzML", "b.mzML", "c.mzML"]))
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    assert not errors and not unexpected, (errors, unexpected)
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        for config in [(1280, 800, "light", "none"), (1440, 900, "dark", "none"), (1180, 820, "light", "active"), (820, 1180, "dark", "none")]:
            run(browser, *config)
            print("OK", config)
