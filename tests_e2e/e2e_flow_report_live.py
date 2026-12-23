"""The Flow reports in the real page, with the real worker and engine and with the files of the examples open (the other report tests draw them in a page of their own, where a name
that the real page does not have still works). The numbers of the table are invented. Run from the repo root: python3 tests_e2e/e2e_flow_report_live.py"""
# covers: flow/lazy/flow-evidence.js, flow/lazy/flow-button-reports.js, flow/lazy/worker-flow-reports.js, flow/lazy/worker-flow-wasm.js, mzlab/web/pannelli.js
import hashlib
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from lib import ROOT, Run, stage, wait_for_js  # noqa: E402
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
    pg = R.page(p)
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
    return area.get_by_role("table").filter(has=area.page.locator("caption", has_text=re.compile("^" + re.sub(r"Signal (\d+) ·", r"ion-\1$", name))))


def check_evidence(pg, area):
    """The parts of a full scan + MS2 file answer to the name of the file, also when the file is not ticked in the list."""
    second = row(area, "Signal 1 ·").get_by_role("row", name=HR[1])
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


def check_transition(pg, area):
    """A row with two masses opens its own channel of the file, and has no spectrum."""
    second = row(area, "Signal 2 ·").get_by_role("row", name=MRM[1])
    expect(second.get_by_role("button", name="Spectrum")).to_have_count(0)
    second.get_by_role("button", name="XIC").click()
    pg.wait_for_function(f"{PANELS}.filter(p => p.type === 'mrm').length === 2 && {PANELS}[1].cur != null")
    q = pg.evaluate(PANELS)[1]
    assert q["tr"] == ["364.1>152.1"] and q["drawn"] == [MRM[1]] and abs(q["cur"] - 2) < 0.05, q
    third = row(area, "Signal 3 ·").get_by_role("row", name=MRM[1])
    third.get_by_role("button", name="XIC").click()
    expect(third).to_contain_text("Not shown")      # no channel has these masses


steps = []


def step(name, fn):
    try:
        fn()
        steps.append((name, "ok"))
    except Exception as e:
        steps.append((name, "FAIL " + str(e)[:1500]))


R = Run(port=8897, wd="/tmp/wd_flow_report_live")
with sync_playwright() as p:
    data = table(HR, [{"mz": 300.1 + 7 * i, "rt": 5.5} for i in range(60)])
    pg = site(R, p, HR)
    area = pg.locator("#report-host")
    pg.evaluate(MOUNT, [data, ["blank"]])
    step("evidence of a row in the real panels", lambda: (ran(area), check_evidence(pg, area)))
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
