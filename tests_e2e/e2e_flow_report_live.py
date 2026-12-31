"""The Flow reports in the real page, with the real worker and engine and with the files of the examples open (the other report tests draw them in a page of their own, where a name
that the real page does not have still works). The numbers of the table are invented. Run from the repo root: python3 tests_e2e/e2e_flow_report_live.py"""
# covers: flow/lazy/flow-evidence.js, flow/lazy/flow-button-reports.js, flow/lazy/worker-flow-reports.js, flow/lazy/worker-flow-wasm.js, flow/lazy/flow-report-tables.js, mzlab/web/pannelli.js
import hashlib
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from lib import ROOT, Run, stage, wait_for_js, Steps  # noqa: E402
from playwright.sync_api import expect, sync_playwright  # noqa: E402

DEMO = ROOT / "mzlab/web/esempi"
HR, MRM = ["HRMS-0min.mzML", "HRMS-10min.mzML"], ["MRM-Sample-0min.mzML", "MRM-Sample-5min.mzML"]
MOUNT = """async ([data, pick]) => {
  await TPLAZY.whenLoaded();
  await TPLAZY.load("flow-button.js", "flow-button-reports.js");
  document.querySelector("#report-host")?.remove();
  const host = document.createElement("dialog"), area = document.createElement("div");
  host.id = "report-host"; host.dataset.keep = host.dataset.page = "1"; host.append(area);
  document.querySelector("#v-data").before(host);
  host.open = true;
  QTOOLS.guided.mountReports(area, new Set(pick), data);
}"""
PANELS = "E.panels.map(p => ({type: p.type, id: p.id, link: p.link, tr: p.tr, mz: p.traces?.[0]?.mz, cur: p.cur, r0: p.r0, r1: p.r1, k: E.files[p.k]?.file, drawn: (p._a?.sr || []).map(s => E.files[s.k].file)}))"


def table(files, rows):
    """An attribution table of invented signals in these files, as the engine reads it."""
    names = [{"file": f, "file_uid": hashlib.sha256(f"file_uid/1\0{f}\0s{i}".encode()).hexdigest()[:20]} for i, f in enumerate(files, 1)]
    out = [{"id": i, "row_uid": f"ion-{i}", "name": f"Signal {i}", "level": "L3", "evidence": "proof", "adduct": "[M+H]+", **r} for i, r in enumerate(rows, 1)]
    samples = [{"file": f, "sha256": "", "injection_order": i, "kind": ["blank", "sample"][i % 2], "time_unit": "min", "time_confirmed": False, "series": "", "replicate": 1, "istd": False,
                "note": "", "compound": "", "sample_id": f"s{i}", "matrix": "water", "batch": "b1", "reinjection": False, "extra": {"method": "A", "instrument": "test"}} for i, f in enumerate(files, 1)]
    return {"doc": {"schema": "attrib/1", "files": names, "rows": out, "measures": [{"id": r["id"], "cells": [{"state": "detected", "area": 100 + r["id"]} for _ in files]} for r in out]},
            "samples": json.dumps({"schema": "samples/1", "samples": samples}), "group": {"record": {"prov": {"schema": "prov/1", "plan_sha256": "synthetic"}}}, "prefix": ""}


def site(R, p, files):
    pg = R.page(p, service_workers="block")      # the offline copy would answer past the lost network of check_offline
    wait_for_js(pg, "window.AVVIO && AVVIO.stato !== 'pending' && window.qqReady")
    stage(pg, [DEMO / f for f in files])
    wait_for_js(pg, f"new Set(E.files.map(f => f.file.split('#')[0])).size === {len(files)} && OPENNOW.busy() === 0", 60000)
    return pg


def ran(area):
    expect(area.get_by_text("Report run complete", exact=True)).to_be_visible(timeout=60000)


def row(area, name):
    b = area.locator("button[data-row]", has_text=name).first
    if b.get_attribute("aria-expanded") == "false":
        b.click()
    return area.get_by_role("table").filter(has=area.page.locator("caption", has_text=re.compile("^" + re.sub(r"Signal (\d+),", r"ion-\1$", name))))


def check_evidence(pg, area):
    """The parts of a full scan + MS2 file answer to the name of the file, also when the file is not ticked in the list."""
    second = row(area, "Signal 1,").get_by_role("row", name=HR[1])
    assert pg.evaluate("E.files.filter(f => f.vis).every(f => f.file.startsWith('HRMS-0min'))")
    second.get_by_role("button", name="XIC").click()
    pg.wait_for_function(f"{PANELS}.some(p => p.type === 'xic' && Math.abs(p.cur - 5.5) < 0.01 && p.drawn.length)")
    xic = [q for q in pg.evaluate(PANELS) if q["type"] == "xic"]
    assert [q["drawn"] for q in xic] == [[HR[1] + "#MS1"]] and abs(xic[0]["mz"] - 300.1) < 1e-4 and abs(xic[0]["cur"] - 5.5) < 0.01, xic
    # the scan at the RT of the row, not the highest point of the trace; a second click adds no panel
    for _ in range(2):
        second.get_by_role("button", name="Spectrum").click()
        pg.wait_for_function(f"{PANELS}.some(p => p.type === 'spec' && p.link === {xic[0]['id']} && p.r0 != null)")
        pg.wait_for_function("document.querySelector('#report-host [role=status]') !== null")
    after = pg.evaluate(PANELS)
    spec = [q for q in after if q["type"] == "spec" and q["link"] == xic[0]["id"]]
    assert len(spec) == 1 and spec[0]["k"] == HR[1] + "#MS1" and spec[0]["r0"] - 0.02 <= 5.5 <= spec[0]["r1"] + 0.02, spec
    assert len([q for q in after if q["type"] == "xic"]) == 1, after
    second.get_by_role("button", name="QC trace").click()
    pg.wait_for_function(f"{PANELS}.some(p => p.type === 'chrom' && Math.abs(p.cur - 5.5) < 0.01 && p.drawn.join() === '{HR[1]}#MS1')")


def check_sorting(pg, area):
    """A new order and a filter keep the open row in view and the focus where it was."""
    row(area, "Signal 2,")
    sort = area.get_by_role("button", name="Reverse order")
    sort.focus()
    pg.keyboard.press("Enter")
    expect(sort).to_be_focused()
    expect(area.locator("button[data-row='ion-2']")).to_have_attribute("aria-expanded", "true")
    assert area.locator("button[data-row]").first.get_attribute("data-row") != "ion-60"
    area.get_by_role("searchbox").last.fill("signal")
    expect(area.locator("button[data-row='ion-2']")).to_have_attribute("aria-expanded", "true")
    sort.click()
    expect(area.locator("button[data-row]").first).to_have_attribute("data-row", "ion-1")


def check_cancel(pg, area):
    """A stopped run ends its worker and leaves the last report as it was, and the next run ends well."""
    before = area.locator("section").count()
    # in one go: a small table can end before a second click arrives
    area.evaluate("""a => { const b = n => [...a.querySelectorAll('button')].find(x => x.textContent === n); b('Run selected reports').click(); b('Cancel').click(); }""")
    expect(area).to_contain_text("Report run cancelled")
    expect(area.get_by_role("button", name="Run selected reports")).to_be_focused()
    for _ in range(200):
        if not [w for w in pg.workers if "worker-flow-reports" in w.url]:
            break
        pg.evaluate("new Promise(requestAnimationFrame)")
    else:
        raise AssertionError("the worker of the stopped run is still there")
    assert area.locator("section").count() == before
    area.get_by_role("button", name="Run selected reports").click()
    ran(area)


def check_reason(pg, area, data):
    """A table that the engine refuses says why, in words."""
    bad = json.loads(json.dumps(data))
    samples = json.loads(bad["samples"])
    samples["samples"].append(samples["samples"][0])
    pg.evaluate(MOUNT, [{**bad, "samples": json.dumps(samples)}, ["blank"]])
    expect(area).to_contain_text(f"Report unavailable: Duplicate file name “{HR[0]}”")


def check_saved(pg, area, data):
    """The saved file shows the same reports without a worker, also with no run on the page, and still opens the evidence."""
    with pg.expect_download() as got:
        area.get_by_role("button", name="Full report JSON").click()
    file = Path(R.wd) / "again.json"
    got.value.save_as(file)
    text = area.locator("section").all_inner_texts()
    workers = []
    pg.on("worker", lambda w: workers.append(w.url))
    pg.evaluate(MOUNT, [None, []])
    pick = area.get_by_label("Open a saved report (JSON)")
    pick.set_input_files({"name": "other.json", "mimeType": "application/json", "buffer": b'{"schema":"attrib/1"}'})
    expect(area).to_contain_text("Not a saved report")
    # Finish an older valid read after the latest choice. Its empty table must not replace the evidence.
    pick.evaluate("""input => {
        const transfer = new DataTransfer();
        const slow = new File([], "slow.json");
        slow.text = () => new Promise(resolve => {
            window.finishOlder = () => resolve(JSON.stringify({
                schema:"flow-reports/1", inputs:{rows:[],files:[]}, nodes:[]
            }));
        });
        transfer.items.add(slow);
        input.files = transfer.files;
        window.olderRead = input.onchange();
    }""")
    pick.set_input_files(file)
    expect(area).to_contain_text("Saved report: again.json")
    pg.evaluate("async () => { finishOlder(); await olderRead; }")
    expect(area).to_contain_text("Saved report: again.json")
    expect(area.locator("summary", has_text="Sample and blank areas")).to_be_visible()
    assert area.locator("section").all_inner_texts() == text
    assert area.get_by_role("button", name="Run manifest").count() == 0 and not [u for u in workers if "flow-reports" in u]
    expect(row(area, "Signal 1,").get_by_role("button", name="XIC")).to_have_count(2)


def check_offline(pg, area, data):
    """The first use with no network says so, and Try again works when the network is back."""
    pg.context.route("**/lazy/flow-evidence.js*", lambda r: r.abort())
    pg.evaluate(MOUNT, [data, ["blank"]])
    ran(area)
    expect(area.get_by_role("alert")).to_contain_text("Check the network")
    area.locator("button[data-row]").first.click()
    expect(area.get_by_role("alert")).to_have_count(2)
    pg.context.unroute("**/lazy/flow-evidence.js*")
    # Safari keeps the failure of a preload for its address until the page is reloaded: the retry needs another address
    pg.context.route("**/lazy/flow-evidence.js", lambda r: r.abort())
    for left in (1, 0):
        area.get_by_role("button", name="Try again").first.click()
        expect(area.get_by_role("alert")).to_have_count(left)
    expect(area.locator("summary", has_text="Sample and blank areas")).to_be_visible()
    pg.context.unroute("**/lazy/flow-evidence.js")


def check_transition(pg, area):
    """A row with two masses opens its own channel of the file, and has no spectrum."""
    second = row(area, "Signal 2,").get_by_role("row", name=MRM[1])
    expect(second.get_by_role("button", name="Spectrum")).to_have_count(0)
    second.get_by_role("button", name="XIC").click()
    pg.wait_for_function(f"{PANELS}.filter(p => p.type === 'mrm').length === 2 && {PANELS}[1].cur != null")
    q = pg.evaluate(PANELS)[1]
    assert q["tr"] == ["364.1>152.1"] and q["drawn"] == [MRM[1]] and abs(q["cur"] - 2) < 0.05, q
    third = row(area, "Signal 3,").get_by_role("row", name=MRM[1])
    third.get_by_role("button", name="XIC").click()
    expect(third).to_contain_text("Not shown")      # no channel has these masses


step = steps = Steps()

R = Run(port=8897, wd="/tmp/wd_flow_report_live")
with sync_playwright() as p:
    data = table(HR, [{"mz": 300.1 + 7 * i, "rt": 5.5} for i in range(60)])
    pg = site(R, p, HR)
    area = pg.locator("#report-host")
    step("no network at the first use", lambda: check_offline(pg, area, data))
    step("evidence of a row in the real panels", lambda: check_evidence(pg, area))
    step("the open row after a new order", lambda: check_sorting(pg, area))
    step("cancel with the real worker", lambda: check_cancel(pg, area))
    step("a saved report without its run", lambda: check_saved(pg, area, data))
    step("the reason of a refused table", lambda: check_reason(pg, area, data))
    pg.close()
    unit = table(MRM, [{"mz": 364.1, "q3": 194.1, "rt": 2}, {"mz": 364.1, "q3": 152.1, "rt": 2}, {"mz": 364.1, "q3": 99.9, "rt": 2}])
    pg = site(R, p, MRM)
    area = pg.locator("#report-host")
    pg.evaluate(MOUNT, [unit, ["blank"]])
    step("evidence of a transition", lambda: (ran(area), check_transition(pg, area)))
R.close()
thrown = [e for e in R.errs if e[0] == "pageerror"]
step("no script error", lambda: (_ for _ in ()).throw(AssertionError(thrown)) if thrown else None)
print("\nSTEPS", *steps, sep="\n  ")
sys.exit(any(s[1] != "ok" for s in steps))
