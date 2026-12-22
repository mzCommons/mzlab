"""First-view benchmark inputs, missing timings and frame boundaries on synthetic data."""
from pathlib import Path
import runpy
import shutil
import subprocess

import pytest

bench = runpy.run_path(str(Path(__file__).resolve().parents[1] / "tests_e2e/misura_raw_primo.py"))


def test_file_pair_and_folder(tmp_path):
    a, b = tmp_path / "pair.wiff", tmp_path / "pair.wiff.scan"
    a.write_bytes(b"a")
    b.write_bytes(b"bb")
    inputs = bench["inputs"]
    assert inputs([a]) == ("#pick", [str(a)], 1)
    assert inputs([a, b]) == ("#pick", [str(a), str(b)], 3)
    assert inputs([tmp_path]) == ("#pickdir", str(tmp_path), 3)
    with pytest.raises(ValueError):
        inputs([tmp_path, a])


def test_absences_are_not_zero_or_successes():
    runs = [
        {"status": "preview", "tic": 0, "scan": 5, "ready": 30},
        {"status": "indexed_only", "ready": 60},
        {"status": "fail", "scan": 22},
        {"status": "timeout"},
    ]
    s = bench["summary"](runs, 40)
    assert s["n"] == 4 and s["outcomes"]["timeout"] == 1
    assert (s["ready_ms"], s["ready_p95_ms"], s["ready_n"]) == (45, 60, 2)
    assert s["tic_ms"] == 0 and s["scan_ms"] == 5
    assert s["child_n"] == 0 and s["child_ms"] is None


@pytest.mark.skipif(not shutil.which("node"), reason="Node unavailable")
def test_only_rendered_pre_session_plots_count():
    script = """
const assert = require("node:assert/strict");
const window = globalThis, S = {}, E = {}, CONVROWS = {rows: []};
const UPBUSY = 0, OPENNOW = {busy: () => false}, PROGRESSO = OPENNOW, innerWidth = 100;
let now = 0, frame, survey, child;
const performance = {now: () => now}, requestAnimationFrame = f => {frame = f};
const document = {documentElement: {scrollWidth: 105}, addEventListener: (_, f) => f(),
  querySelector: () => document};
const MouseEvent = class {};
const canvas = () => ({isConnected:true, width:50, height:50, clientWidth:50, clientHeight:50,
  getBoundingClientRect: () => ({left:0, top:0, height:50}), dispatchEvent() {}});
const drawn = cv => cv && {type:'spec', cv, _a:{data:[{}]}};
const panel = {cv:canvas(), cur:1, _a:{sr:[{x:[1,2], y:[3,1]}], X: x => x}};
let h = {level:1, n:2, k:0, rt:1};
window.TICPROV = {panel:() => panel, scan:() => h, panels:() => [panel, drawn(survey), drawn(child)].filter(Boolean)};
const watch = """ + bench["WATCH"] + """;
watch({selector:'#pick',cursor:false});
now = 1; frame();
assert.equal(__t.scan, undefined);
survey = canvas();
now = 3; frame();
child = canvas();
now = 5; frame();
S.sess = true; E.panels = [panel,{cv:survey},{cv:child}];
now = 8; frame();
assert.deepEqual([__t.tic,__t.scan,__t.child,__t.ready], [1,3,5,8]);
assert.ok(__t.ticReused && __t.scanReused && __t.childReused && __t.cursorHeld);
assert.equal(__t.earlyOverflow, 5);
watch({selector:'#pick',cursor:false}); frame();
assert.equal(__t.status, "indexed_only");
assert.equal(__t.child, undefined);
S.sess = false; child = null;
watch({selector:'#pick',cursor:true}); frame();
now = 11; h = {...h, k:1, rt:2}; frame();
assert.equal(__t.click, 3);
CONVROWS.rows = [{state:'done'}]; frame();
assert.ok(__t.loadedWithoutSession && !__t.ready);
CONVROWS.rows = [{state:'choose'}]; frame();
assert.equal(__t.status, 'choose');
"""
    subprocess.run(["node", "-e", script], check=True, timeout=10)
