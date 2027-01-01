"""The tables and charts of the Flow reports: blanks, quality, and the five that compare samples, and the two that count them. Each payload is the engine's own answer to an invented request
(tests/data/flow_reports, kept fresh by crates/mzlab-feat/tests/flow_report_tables.rs)."""
# covers: flow/lazy/flow-report-tables.js, flow/lazy/flow-report-studies.js, flow/lazy/flow-report-counts.js, flow/lazy/flow-button-reports.js, flow/lazy/flow-evidence.js
import json
import re
from e2e_flow_button_reports import ROOT, serve_reports, sync_playwright, expect

DATA = ROOT / "tests/data/flow_reports"
WORKER = """
window.Worker = class {
  postMessage() { setTimeout(() => this.onmessage({ data: window.broken ? { failed: window.broken } : { result: window.answer, places: window.places } })); }
  terminate() {}
};
null;  // tests_e2e/lib.py calls a script that ends with a class
"""


def box(area, name):
    return area.locator("details").filter(has=area.page.locator("summary", has_text=re.compile("^" + name)))


def mount(page, prefix, files):
    request, result = (json.loads((DATA / f"{prefix}{name}.json").read_text()) for name in ("request", "result"))
    page.goto("https://example.test/?flow=1")
    page.add_script_tag(content=WORKER)
    page.evaluate("""([answer, doc, files, places]) => { window.answer = answer; window.places = places; window.calls = []; QTOOLS.ctx ??= {base: location.href};
      (window.FLOW ??= {}).inData ??= name => name;      // flow-fix.js, loaded before any result is drawn
      E.files = files.map((file, i) => ({file, k: i + 1, vis: true})); E.panels = [];
      window.setView = () => {}; window.reveal = () => {}; window.soloFile = f => calls.push(["qc", f.file]);
      window.openXic = async (_, o) => { calls.push(["xic", o.mz, o.file]); E.panels.push({_a: true}); };
      window.ricGoRt = rt => calls.push(["rt", rt]);
      const host = document.createElement("div"), area = document.createElement("div");
      host.id = "flow-review"; host.append(area); document.body.replaceChildren(host);
      window.mount = () => QTOOLS.guided.mountReports(area, new Set(answer.nodes.map(n => n.id)),
        {group: {record: {prov: {schema: "prov/1"}}}, samples: "{}", doc, prefix: ""}); }""", [result, request["attrib"], files,
      [row for extra in request.get("tables", {}).values() for row in extra["attrib"]["rows"]]])
    page.evaluate("""async () => { await TPLAZY.load("flow-button.js"); await TPLAZY.load("flow-button-reports.js"); window.mount(); }""")
    return page.locator("#flow-review")


def check_narrow_axis(page, area):
    """Retention times within 0.02 min: the three labels of the axis stay three numbers, each at its place."""
    page.evaluate("""() => { const s = answer.nodes.find(n => n.id === "quality").payload.series[0];
        s.points.forEach((p, i) => { p.rt = 14.29 + 0.01 * (i % 3); }); window.mount(); }""")
    area.get_by_label("Show", exact=True).select_option("rt")
    chart = area.get_by_role("img", name=re.compile("^Run chart: RT"))
    labels = [float(v) for v in chart.locator("text[text-anchor='end']").all_text_contents()]
    assert len(set(labels)) == 3 and all(14.28 < v < 14.32 for v in labels), labels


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


def table(area, name):
    found = box(area, name)
    found.locator("summary").click()
    return found.get_by_role("row")


def check_samples(area):
    # the vial at time zero is the before of its pair; the row of a product says so
    effect = table(area, "Effect by signal")
    expect(effect.nth(1)).to_contain_text("Signal Aparent: Signal A3003")
    expect(effect.nth(2)).to_contain_text("Signal Bcandidate product: Signal B2120")
    expect(effect.nth(3)).to_contain_text("Signal C—3021")
    pairs = table(area, "Pairs by signal · 12 · 1 with a reason")
    expect(pairs.nth(1)).to_contain_text("pair 1v1.mzML100v2.mzML60-400.6")
    expect(pairs.nth(6)).to_contain_text("no usable measurement")
    grid = table(area, "Decisions by signal and injection")
    expect(grid.nth(4)).to_contain_text("48 ug/L2026-1yesyes1.25560—abovecomparableinterval above the threshold")
    grid.nth(4).get_by_role("button", name="v2.mzML").click()
    area.page.wait_for_function("window.calls.length === 2")
    assert area.page.evaluate("window.calls") == [["xic", 150.05, 2], ["rt", 3]]


def check_studies(area):
    expect(area).to_contain_text("Groups and batches: every batch holds every group")
    expect(area.get_by_role("img", name=re.compile("^Scores of the samples"))).to_be_visible()
    drivers = table(area, "Signals that make the distances")
    expect(drivers.nth(1)).to_contain_text("Signal Dv6.mzMLnearest sample of the groupv4.mzML")
    expect(table(area, "Signals not used").nth(1)).to_contain_text("Signal Bnot detected in every independent sample")
    rates = table(area, "Rates by campaign")
    expect(rates.nth(2)).to_contain_text("Analyte Awaterhrmsautumncommon limit20ug/L2201")
    expect(table(area, "Samples behind the rates").nth(9)).to_contain_text("yesnono")
    plot = area.get_by_role("img", name=re.compile("^Difference against mean · Analyte A"))
    assert plot.locator("circle").count() == 3 and plot.locator("path[stroke-dasharray]").count() == 3
    members = table(area, "Pairs of aliquots")
    # a discordant pair opens both of its traces
    expect(members.nth(5)).to_contain_text("aliquot 2v3.mzML12v4.mzML44——yes")
    expect(members.nth(5).get_by_role("button")).to_have_count(2)
    strata = box(area, "Agreement by analyte")
    strata.locator("summary").click()
    # no line has a reason: nothing to filter by
    expect(strata.get_by_label("Show only the lines with a reason")).to_have_count(0)
    strata.get_by_role("button", name="Analyte B").press("Enter")
    expect(area.get_by_role("heading", name=re.compile("^Difference against mean · Analyte B"))).to_be_focused()


def check_joined(area):
    # the second method is in the table of the other instrument: its injection has a name and opens at the m/z of that table
    members = table(area, "Pairs of aliquots")
    expect(members.nth(5)).to_contain_text("aliquot 2v3.mzML12v4.mzML44——yes")
    members.nth(5).get_by_role("button", name="v4.mzML").click()
    area.page.wait_for_function("window.calls.length === 2")
    assert area.page.evaluate("window.calls[0]") == ["xic", 300.1031, 4]


def check_counts(area):
    counts = table(area, "Occurrence by analyte")
    # detection and quantification keep their own denominator, and a sample that does not count has its reason
    expect(counts.nth(2)).to_contain_text("Analyte Blevel 153 of 43 of 44452ug/L4a transition is missing: 1")
    expect(counts.nth(3)).to_contain_text("Analyte Clevel 150 of 00 of 0——ug/L5quantity missing or not valid: 5")
    expect(table(area, "Occurrence by site").nth(2)).to_contain_text("Analyte Anorthwaterspringhrms22 of 22 of 290120ug/L2")
    samples = table(area, "Samples behind the counts · 15 · 6 with a reason")
    expect(samples.nth(8)).to_contain_text("Analyte Bv2v2.mzMLnorthwaterspringhrmsyes——ug/La transition is missing")
    samples.nth(8).get_by_role("button", name="v2.mzML").click()
    area.page.wait_for_function("window.calls.length === 2")
    assert area.page.evaluate("window.calls") == [["xic", 300.1, 2], ["rt", 4]]
    pairs = table(area, "Pairs of analytes")
    expect(pairs.nth(1)).to_contain_text("Analyte AAnalyte B32—")
    expect(pairs.nth(2)).to_contain_text("Analyte AAnalyte C05no shared sample that counts")
    expect(table(area, "Pairs by site").nth(2)).to_contain_text("Analyte AAnalyte Bsouthwaterspringhrms221110")
    left = box(area, "Injections left out")
    expect(left).to_have_count(2)
    left.first.locator("summary").click()
    expect(left.first.get_by_role("row")).to_have_count(4)


def check_no_targets(page):
    """Without its analytes a report says what to give, and shows no empty table."""
    page.evaluate("""() => { answer.nodes.forEach(n => { delete n.payload; delete n.summary; }); window.mount(); }""")
    expect(page.get_by_text("Give the analytes to compare (targets)")).to_have_count(2)
    # a report that did not run says why in words, and the others stay
    page.evaluate("""() => { Object.assign(answer.nodes[0], {status: "failed", reason: "engine_error"}); Object.assign(answer.nodes[1], {status: "failed", reason: "error.memoryBudget"}); window.mount(); }""")
    expect(page.get_by_text("The report could not use these inputs")).to_be_visible()
    expect(page.get_by_text("no more memory")).to_be_visible()
    # a request that the browser cannot even write says the same
    page.evaluate("""() => { window.broken = "RangeError: Invalid string length"; window.mount(); }""")
    expect(page.get_by_role("status").filter(has_text="Report unavailable: The browser gave the calculation engine no more memory")).to_be_visible()


def run(browser, width, height, theme, contrast):
    page = browser.new_page(viewport={"width": width, "height": height}, color_scheme=theme, forced_colors=contrast)
    errors, unexpected = [], []
    page.on("pageerror", lambda e: errors.append(str(e)))
    serve_reports(page, [], unexpected, "")
    area = mount(page, "", ["s1.mzML", "w1.mzML", "qc2.mzML"])
    expect(area.get_by_role("heading", name="Batch quality: Partial evidence")).to_be_visible()
    check_quality(area)
    check_blank(area)
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    check_narrow_axis(page, area)
    area = mount(page, "studies_", ["v1.mzML", "v2.mzML", "v3.mzML", "v4.mzML"])
    expect(area.get_by_role("heading", name="Method agreement: Partial evidence")).to_be_visible()
    check_samples(area)
    check_studies(area)
    area = mount(page, "joined_", ["v1.mzML", "v2.mzML", "v3.mzML", "v4.mzML"])
    expect(area.get_by_role("heading", name="Method agreement: Partial evidence")).to_be_visible()
    check_joined(area)
    area = mount(page, "counts_", ["v1.mzML", "v2.mzML", "v3.mzML", "v4.mzML"])
    expect(area.get_by_role("heading", name="Mixtures: Partial evidence")).to_be_visible()
    check_counts(area)
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    check_no_targets(page)
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    assert not errors and not unexpected, (errors, unexpected)
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        for config in [(1280, 800, "light", "none"), (1440, 900, "dark", "none"), (1180, 820, "light", "active"), (820, 1180, "dark", "none")]:
            run(browser, *config)
            print("OK", config)
