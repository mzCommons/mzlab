"""The follow-up report: the plan as tables, and the inclusion list of an MS2 action once its targets are reviewed. The payload and the list are
the engine's own answers to an invented request (tests/data/flow_reports, kept fresh by crates/mzlab-feat/tests/flow_follow_list.rs)."""
# covers: flow/lazy/flow-report-follow.js, flow/lazy/flow-report-tables.js, flow/lazy/flow-button-reports.js
import json
import re
from e2e_flow_button_reports import ROOT, serve_reports, sync_playwright, expect

DATA = ROOT / "tests/data/flow_reports"
REQUEST = json.loads((DATA / "follow_request.json").read_text())
RESULT = json.loads((DATA / "follow_result.json").read_text())
LIST = (DATA / "follow_msms.csv").read_bytes().decode().rstrip("\n")
WORKER = """
window.asked = [];
window.Worker = class {
  postMessage(m) {
    if (m.inclusion) window.asked.push(m.inclusion);
    setTimeout(() => this.onmessage({ data: m.inclusion ? (window.broken ? { failed: true } : { csv: window.list }) : { result: window.answer } }));
  }
  terminate() {}
};
null;  // lib.py evaluates the script: a class as its last value would be called
"""


def box(area, name):
    return area.locator("details").filter(has=area.page.locator("summary", has_text=re.compile("^" + name)))


# the app: no worker at all. The run of the report goes to `flow/reports` (flow-reports-desktop.js) and the list to `flow/report-inclusion` (#7518).
DESKTOP = """
window.asked = [];
window.MZLAB_DESKTOP = true;
window.FLOW = Object.assign(window.FLOW || {}, { desktopRaw: async (route, body) => {
  if (window.broken) throw { key: "err.flow.followUp.action", params: {} };
  const enc = new TextEncoder();
  if (route.split("?")[0] === "flow/reports") return enc.encode(JSON.stringify(window.answer));
  const id = new URLSearchParams(route.split("?")[1]).get("id");
  window.asked.push({ id, payload: JSON.parse(new TextDecoder().decode(body)) });
  return enc.encode(window.list);
} });
window.Worker = class {            // neither the report nor the list may go through a worker in the app
  postMessage() { throw Error("the app asks no worker: both the report and the inclusion list are native routes"); }
  terminate() {}
};
null;  // lib.py evaluates the script
"""


def mount(page, app=False):
    page.goto("https://example.test/?flow=1")
    page.add_script_tag(content=DESKTOP if app else WORKER)
    page.evaluate("""([answer, doc, list]) => { Object.assign(window, { answer, list }); QTOOLS.ctx ??= {base: location.href};
      const host = document.createElement("div"), area = document.createElement("div");
      host.id = "flow-review"; host.append(area); document.body.replaceChildren(host);
      window.mount = () => QTOOLS.guided.mountReports(area, new Set(["follow_up"]),
        {group: {record: {prov: {schema: "prov/1"}}}, samples: "{}", doc, prefix: ""}); }""", [RESULT, REQUEST["attrib"], LIST])
    page.evaluate("""async () => { await TPLAZY.load("flow-button.js"); await TPLAZY.load("flow-button-reports.js"); window.mount(); }""")
    return page.locator("#flow-review")


def check_plan(area):
    plan = box(area, "Actions in the plan · 2")
    plan.locator("summary").click()
    expect(plan.get_by_role("row").nth(1)).to_contain_text("msmsTargeted MS2vial 12Signal A: spectrum; Signal B: spectrum1")
    expect(plan.get_by_role("row").nth(2)).to_contain_text("solventBlankvial 11Signal A: blank0")
    left = box(area, "Actions left out · 2")
    left.locator("summary").click()
    expect(left.get_by_role("row").nth(1)).to_contain_text("swathanother acquisition mode")
    expect(left.get_by_role("row").nth(2)).to_contain_text("againits questions are already covered")
    # nothing stays open in this plan: no empty table
    assert box(area, "Questions that stay open").count() == 0


def check_list(page, area, accept):
    # only the MS2 action has a list
    save = area.get_by_role("button", name="Save inclusion list (CSV)")
    expect(save).to_have_count(1)
    # what has to be reviewed is open from the start
    targets = box(area, "Targets · 2")
    expect(targets.get_by_role("row").nth(1)).to_contain_text("Signal B400.122.63.6spectrum")
    expect(targets.get_by_role("row").nth(2)).to_contain_text("Signal A200.05—2.63.6spectrum")
    expect(save).to_be_disabled()
    expect(save).to_have_attribute("title", "Review the targets first")
    done = area.get_by_label("I reviewed these targets")
    done.focus()
    page.keyboard.press("Space")
    expect(save).to_be_enabled()
    with page.expect_download() as d:
        save.click()
    assert d.value.suggested_filename == "inclusion-msms.csv"
    if accept:
        assert open(d.value.path(), encoding="utf-8").read() == LIST
    else:
        assert d.value.failure()
    # The link click cannot tell the report whether the browser accepted the download.
    expect(area.get_by_role("status").filter(has_text="Inclusion list download requested")).to_be_visible()
    asked = page.evaluate("window.asked")
    assert [a["id"] for a in asked] == ["msms"] and asked[0]["payload"] == RESULT["nodes"][0]["payload"], asked
    # a failure of the engine is said, and the button can be used again
    page.evaluate("window.broken = true")
    save.click()
    expect(area.get_by_role("status").filter(has_text="Report unavailable")).to_be_visible()
    expect(save).to_be_enabled()
    done.uncheck()
    expect(save).to_be_disabled()


def run(browser, width, height, theme, contrast, app=False, accept=True):
    page = browser.new_page(accept_downloads=accept, viewport={"width": width, "height": height}, color_scheme=theme, forced_colors=contrast)
    errors, unexpected = [], []
    page.on("pageerror", lambda e: errors.append(str(e)))
    serve_reports(page, [], unexpected, "")
    area = mount(page, app)
    expect(area.get_by_role("heading", name="Follow-up: Partial evidence")).to_be_visible()
    check_plan(area)
    check_list(page, area, accept)
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    assert not errors and not unexpected, (errors, unexpected)
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        for config in [(1280, 800, "light", "none"), (1440, 900, "dark", "none"), (1180, 820, "light", "active"),
                       (820, 1180, "dark", "none"), (1280, 800, "light", "none", True),
                       (1280, 800, "light", "none", False, False), (1280, 800, "light", "none", True, False)]:
            run(browser, *config)
            print("OK", config)
        browser.close()
