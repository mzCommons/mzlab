"""The tables of the blank and quality reports and the run chart. The payload is the engine's own answer to an invented request
(tests/data/flow_reports, kept fresh by crates/mzlab-feat/tests/flow_report_tables.rs)."""
# covers: flow/lazy/flow-report-tables.js, flow/lazy/flow-button-reports.js, flow/lazy/flow-evidence.js
import json
import re
from e2e_flow_button_reports import ROOT, serve_reports, sync_playwright, expect

DATA = ROOT / "tests/data/flow_reports"
REQUEST = json.loads((DATA / "request.json").read_text())
RESULT = json.loads((DATA / "result.json").read_text())
WORKER = """
window.Worker = class {
  postMessage() { setTimeout(() => this.onmessage({ data: { result: window.answer } })); }
  terminate() {}
};
null;  // tests_e2e/lib.py calls a script that ends with a class
"""


def box(area, name):
    return area.locator("details").filter(has=area.page.locator("summary", has_text=re.compile("^" + name)))


def mount(page):
    page.goto("https://example.test/?flow=1")
    page.add_script_tag(content=WORKER)
    page.evaluate("""([answer, doc]) => { window.answer = answer; window.calls = []; QTOOLS.ctx ??= {base: location.href};
      E.files = [{file: "s1.mzML", k: 1}, {file: "w1.mzML", k: 2}, {file: "qc2.mzML", k: 3}]; E.panels = [];
      window.setView = () => {}; window.soloFile = f => calls.push(["qc", f.file]);
      window.openXic = async (_, o) => { calls.push(["xic", o.mz, o.file]); E.panels.push({_a: true}); };
      window.ricGoRt = rt => calls.push(["rt", rt]);
      const host = document.createElement("div"), area = document.createElement("div");
      host.id = "flow-review"; host.append(area); document.body.replaceChildren(host);
      window.mount = () => QTOOLS.guided.mountReports(area, new Set(["blank", "quality"]),
        {group: {record: {prov: {schema: "prov/1"}}}, samples: "{}", doc, prefix: ""}); }""", [RESULT, REQUEST["attrib"]])
    page.evaluate("""async () => { await TPLAZY.load("flow-button.js"); await TPLAZY.load("flow-button-reports.js"); window.mount(); }""")
    return page.locator("#flow-review")


def check_blank(area):
    areas = box(area, "Sample and blank areas")
    areas.locator("summary").click()
    expect(areas.get_by_role("row")).to_have_count(5)
    expect(areas.get_by_role("row").nth(1)).to_contain_text("Solvent2 of 2274 of 435513.1481")
    # no signal in a blank gives a reason, never a zero or a ratio
    expect(areas.get_by_role("row").nth(3)).to_contain_text("0 of 2—4 of 45150—no signal in the blanksinvented list")
    carry = box(area, "Carry-over after a loaded injection")
    carry.locator("summary").click()
    row = carry.get_by_role("row")
    expect(row.nth(1)).to_contain_text("w1.mzMLSolvents1.mzML15—")
    expect(row.nth(3)).to_contain_text("previous area is zero")
    carry.get_by_role("searchbox").fill("signal b")
    expect(row).to_have_count(4)
    # an injection whose file is open opens its trace; the others are words
    assert row.nth(3).get_by_role("button").count() == 0
    carry.get_by_role("button", name="s1.mzML").first.click()
    area.page.wait_for_function("window.calls.length === 2")
    assert area.page.evaluate("window.calls") == [["xic", 400.1, 1], ["rt", 3.1]]


def check_quality(area):
    chart = area.get_by_role("img", name=re.compile("^Run chart: Observed response"))
    expect(chart).to_be_visible()
    assert chart.locator("circle[r='4']").count() == 2 and chart.locator("circle[r='8']").count() == 1
    # the corrected response is a series of its own; the control without a value breaks the line and leaves a cross
    assert chart.locator("rect[width='8']").count() == 2
    expect(chart).to_contain_text("qc3.mzML: control without a value")
    area.get_by_label("Show", exact=True).select_option("ppm")
    expect(area.get_by_role("img", name=re.compile("^Run chart: Mass error"))).to_be_visible()
    controls = box(area, "Controls · 6 · 2 with a reason")
    controls.locator("summary").click()
    expect(controls.get_by_role("row")).to_have_count(3)
    expect(controls.get_by_role("row").nth(1)).to_contain_text("140104403.18-2.10.9RT outside the limits")
    controls.get_by_label("Show only the lines with a reason").uncheck()
    expect(controls.get_by_role("row")).to_have_count(7)
    gaps = box(area, "Intervals between controls")
    gaps.locator("summary").click()
    expect(gaps.get_by_role("row").nth(1)).to_contain_text("step between the controls above the limit")
    expect(gaps.get_by_role("row").nth(1)).to_contain_text("s1.mzMLs2.mzML")
    series = box(area, "Signals by group of controls")
    series.locator("summary").click()
    series.get_by_role("button", name="Signal B").press("Enter")
    heading = area.get_by_role("heading", name=re.compile("^Run chart · Signal B"))
    expect(heading).to_be_focused()
    # no limits were given for this signal: the interval that no control closes is all it reports
    expect(series.get_by_role("row").nth(2)).to_contain_text("—no control after")


def run(browser, width, height, theme, contrast):
    page = browser.new_page(viewport={"width": width, "height": height}, color_scheme=theme, forced_colors=contrast)
    errors, unexpected = [], []
    page.on("pageerror", lambda e: errors.append(str(e)))
    serve_reports(page, [], unexpected, "")
    area = mount(page)
    expect(area.get_by_role("heading", name="Batch quality · Partial evidence")).to_be_visible()
    check_quality(area)
    check_blank(area)
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    assert not errors and not unexpected, (errors, unexpected)
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        for config in [(1280, 800, "light", "none"), (1440, 900, "dark", "none"), (1180, 820, "light", "active"), (820, 1180, "dark", "none")]:
            run(browser, *config)
            print("OK", config)
