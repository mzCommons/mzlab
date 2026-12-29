"""The numbers of a Flow run on the page (flow/lazy/flow-button-wait.js): the percentage and the cards from the events of the engine."""
import json
import os
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
pytestmark = pytest.mark.skipif(not shutil.which("node") and not os.environ.get("GITHUB_ACTIONS"), reason="node not available")
SCRIPT = """
globalThis.window = globalThis;
window.QTOOLS = { guided: {} };
require(process.argv[1]);
const [files, events, ids] = JSON.parse(process.argv[2]);
const steps = Object.entries(ids).map(([id, step]) => ({ id, step }));
const plans = files.map((n, k) => ({ id: "g" + (k + 1), plan: { inputs: Array.from({ length: n }, () => ({ type: "mzml" })), steps } }));
const run = QTOOLS.guided.wait.track(plans, id => id.startsWith("features") ? "find" : id.startsWith("export") ? "export" : "identify");
console.log(JSON.stringify(events.map(ev => {
  run.event({ group: "g1", ...ev });
  return [run.percent(), run.now()?.id || "", run.card("export").state, run.card("identify").counted, run.over(), run.card("find").state];
})));
"""


STEPS = {"est": "features.estimate@1", "det": "features.detect@2", "csv": "export.table_csv@1", "tpd": "tp.dig_lr@1"}


def track(files, events, steps=STEPS):
    done = subprocess.run(["node", "-e", SCRIPT, str(ROOT / "flow/lazy/flow-button-wait.js"), json.dumps([files, events, steps])], capture_output=True, text=True, timeout=60)
    assert done.returncode == 0, done.stderr
    return json.loads(done.stdout)


def ev(step, state, part=0, of=0, **more):
    return {"passo": step, "stato": state, "parte": part, "di": of, **more}


def test_percentage_follows_the_files_and_never_goes_back():
    got = track([2], [
        ev("est", "running", 1, 2), ev("det", "running", 0, 2, frac=0.25), ev("det", "running", 1, 2),
        ev("est", "done"), ev("det", "done"), ev("det", "running", 0, 2), ev("det", "done"), ev("csv", "done"), ev("tpd", "skipped"),
    ])
    assert [g[0] for g in got] == [9, 24, 38, 48, 76, 76, 76, 80, 99]
    assert [g[1] for g in got[:3]] == ["est", "det", "det"], "the longest step at work is the one named"
    assert [g[4] for g in got] == [False] * 8 + [True]


def test_export_ends_after_the_searches():
    got = track([1], [ev("est", "done"), ev("det", "done"), ev("csv", "running", 0, 1), ev("csv", "done"), ev("tpd", "running", 0, 1), ev("tpd", "done")])
    assert [g[2] for g in got] == ["waiting", "waiting", "running", "waiting", "waiting", "done"]
    assert [g[3] for g in got[4:]] == [False, True], "a step without a count says so"


def test_a_card_at_work_does_not_go_back_to_waiting():
    """The engine takes the steps of a file in turn: between two files a step waits, its card does not."""
    got = track([2], [ev("est", "waiting", 0, 2), ev("est", "running", 0, 2), ev("est", "waiting", 1, 2), ev("det", "running", 0, 2), ev("det", "waiting", 1, 2)])
    assert [g[5] for g in got] == ["waiting", "running", "running", "running", "running"]
    assert got[2][0] == 9, "what a step read stays counted"


def test_the_steps_weigh_as_the_time_they_take():
    """Measured on DDA series: the areas of the targets, the links and the kinetics take most of a run, the CSV almost nothing."""
    ends = [ev(step, "done") for step in ("cen", "csv", "tpl", "tpk", "tpq")]
    steps = {"cen": "spectra.centroid@1", "csv": "export.table_csv@1", "tpl": "tp.link@2", "tpk": "quant.kinetics@1", "tpq": "quant.targets@1"}
    assert [g[0] for g in track([13], ends, steps)] == [3, 3, 39, 57, 99]


def test_a_step_that_counts_is_named_before_one_that_waits():
    """A job sent to the engine may wait for files another one reads: the bar names the one that moves."""
    steps = {"tpl": "tp.link@2", "tpq": "quant.targets@1"}
    got = track([13], [ev("tpl", "running", frac=0.4), ev("tpq", "running"), ev("tpq", "running", frac=0.1), ev("tpl", "done")], steps)
    assert [g[1] for g in got] == ["tpl", "tpl", "tpq", "tpq"]


def test_a_large_group_moves_the_percentage_more():
    whole = [ev(step, "done") for step in ("est", "det", "csv", "tpd")]
    assert track([3, 1], whole)[-1][0] == 75
    assert track([1, 3], whole)[-1][0] == 25
