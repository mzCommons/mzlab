"""Sample metadata (mzlab/web/samples.js, pure functions run by node) and their change in an open session (Session.set_meta).
The table as a file is read by the engine: crates/mzlab-core/src/samples/table_tests.rs."""
import json
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tools"))
import dati_sintetici as ds  # noqa: E402

from mzlab.api import dispatch  # noqa: E402
from mzlab.app import App  # noqa: E402

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"
needs_node = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")

LOADER = """
const vm=require('vm'),fs=require('fs');
const ctx={module:{exports:{}},console};vm.createContext(ctx);
vm.runInContext(fs.readFileSync(%r,'utf8')+';this.O=module.exports',ctx);
vm.runInContext(fs.readFileSync(%r,'utf8')+';this.C=module.exports',ctx);
const C=ctx.C;
"""


def js(code):
    src = LOADER % (str(WEB / "ordine.js"), str(WEB / "samples.js")) + code
    out = subprocess.run(["node", "-e", src], check=True, capture_output=True, encoding="utf-8").stdout
    return json.loads(out)


@needs_node
def test_replicate_groups():
    fs = [{"file": "a", "time": 0}, {"file": "b", "time": 0}, {"file": "c", "time": 30}, {"file": "d", "time": None},
          {"file": "e", "time": None}, {"file": "f", "time": 30, "rep": "X"}, {"file": "g", "time": 0, "rep": "X"}]
    g = js(f"console.log(JSON.stringify(C.groups({json.dumps(fs)},f=>'sample').map(x=>x.files.map(f=>f.file))))")
    assert g == [["a", "b"], ["c"], ["d"], ["e"], ["f", "g"]]                 # a file without time or concentration is alone; a typed group wins
    assert js("console.log(JSON.stringify(C.groups([{file:'a',time:0},{file:'b',time:0}],f=>f.file==='a'?'blank':'sample').length))") == 2   # the type separates


@needs_node
def test_time_fraction_and_names():
    assert js("console.log(JSON.stringify([C.timeFrac(30,[0,30,60]),C.timeFrac(0,[0,30,60]),C.timeFrac(5,[5]),C.timeFrac(null,[1,2])]))") == [0.5, 0, 0.5, None]
    assert js("console.log(JSON.stringify([C.baseName('D:\\\\x\\\\Run_1.mzML'),C.baseName('Run_1.MZML#MS2')]))") == ["run_1", "run_1"]


@pytest.fixture()
def app(tmp_path):
    for i, t in enumerate((0, 30)):
        ds.full_scan(tmp_path / f"S_t{t}.mzML", t, np.random.default_rng(i))
    a = App(tmp_path)
    a.open_session({"samples": [{"file": "S_t0.mzML"}, {"file": "S_t30.mzML", "rep": "G"}]})
    return a


def test_set_meta_changes_the_open_files(app):
    inf = {x["file"]: x for x in app.session.info()}
    assert inf["S_t0.mzML"]["time"] == 0 and inf["S_t0.mzML"]["rep"] is None and inf["S_t30.mzML"]["rep"] == "G"
    r = app.set_meta(
        {"files": [{"file": "S_t0.mzML", "type": "blank", "time": "", "conc": 5, "cunit": "mg/L", "rep": " B "}, {"file": "nofile.mzML", "type": "blank"}]})
    assert r == {"changed": 1}
    it = app.session.items[0]
    assert (it.type, it.time, it.conc, it.cunit, it.rep) == ("blank", None, 5.0, "mg/L", "B")
    app.set_meta({"files": [{"file": "S_t0.mzML", "type": "qc", "rep": ""}]})          # qc / dark are roles of the page: the server keeps the base type
    assert app.session.items[0].type == "blank" and app.session.items[0].rep is None
    assert app.session.items[1].time == 30 and app.session.items[1].rep == "G"


def test_meta_route(app):
    import io
    body = json.dumps({"files": [{"file": "S_t30.mzML", "time": 45}]}).encode()
    code, _, out, _ = dispatch(app, "POST", "/api/meta", {}, io.BytesIO(body), len(body))
    assert code == 200 and json.loads(out) == {"changed": 1} and app.session.items[1].time == 45.0


def test_set_meta_without_session_is_an_error(tmp_path):
    from mzlab.i18n import UserError
    with pytest.raises(UserError):
        App(tmp_path).set_meta({"files": []})


def test_finder_ops_are_in_route_finder():
    """Every `samples` op mzFinder's roles page calls is linked into the `table` .wasm (`samples::route_finder`)."""
    from pathlib import Path
    import re
    root = Path(__file__).resolve().parents[1]
    ops = set(re.findall(r'call\("([a-z_0-9]+)"', (root / "TP_Mine/files/finder-ruoli.js").read_text(encoding="utf-8")))
    src = (root / "crates/mzlab-core/src/samples/mod.rs").read_text(encoding="utf-8")
    body = src[src.index("pub fn route_finder"):]
    body = body[:body.index("\n}\n")]
    linked = set(re.findall(r'"([a-z_0-9]+)"', body.split("_ =>")[0]))
    assert ops and ops <= linked, sorted(ops - linked)


@needs_node
def test_a_saved_entry_written_twice_is_not_a_lost_role():
    """A work saved while a file came back holds its entry twice: the notice «saved role not used» is for another content under the name, not for the copy."""
    one = '{file: "a.mzML", kind: "std", sha256: "aa"}'
    got = js('const open = [{file: "a.mzML", sha256: "aa"}, {file: "b.mzML", sha256: "bb"}];'
             f'const m = ctx.matchSavedSamples(open, [{one}, {one}, {{file: "b.mzML", kind: "qc", sha256: "cc"}}]);'
             'console.log(JSON.stringify([m.pairs.size, m.refused.map(e => e.file)]))')
    assert got == [1, ["b.mzML"]]


@needs_node
def test_concentration_units_of_a_table_are_never_guessed():
    """Every way to write a unit the engine knows gives the same concentration; another unit has no factor, so it is never read as mg/L."""
    from mzlab.project import UNITS_MGL
    keys = js("vm.runInContext('this.K=CONC_MGL',ctx);console.log(JSON.stringify(ctx.K))")
    assert keys == UNITS_MGL, "the page and the engine know the same units"
    seen = [("ng/mL", "µg/L"), ("ppb", "µg/L"), ("ug/L", "µg/L"), ("\u03bcg/L", "µg/L"), ("\u00b5g L-1", "µg/L"), ("MG/L", "mg/L"), ("ug/mL", "mg/L"), ("mcg/mL", "mg/L"),
            ("pg/mL", "ng/L"), ("mg/mL", "g/L"), ("nM", "nM"), ("\u03bcM", "µM"), ("nmol/L", "nM"), ("mmol/L", "mM")]
    got = js(f"const u={json.dumps([u for u, _ in seen])}; console.log(JSON.stringify(u.map(x => vm.runInContext('concRead(10,' + JSON.stringify(x) + ')', ctx))))")
    assert [(r["conc"], r["cunit"]) for r in got] == [(10, u) for _, u in seen]
    lost = ["nm", "ppq", "mg/kg", "xyz"]
    none = js(f"console.log(JSON.stringify({json.dumps(lost)}.map(u => vm.runInContext('concFactor(' + JSON.stringify(u) + ') ?? molarFactor(' + JSON.stringify(u) + ')', ctx) ?? null)))")
    assert none == [None] * len(lost)


@needs_node
def test_replicates_stay_in_their_experiment():
    result = js("""
    ctx.window = {};
    const files = ['A|1', 'B', 'A|1', '', null].map((series, i) =>
      ({file: 'f'+i, time: 2, cx: series == null ? {} : {series}, ugrp: String(i)}));
    const groups = xs => C.groups(xs, ()=>'sample').map(g => g.files.map(f=>f.file));
    const auto = groups(files), saved = JSON.parse(JSON.stringify(files)).reverse();
    saved.forEach(f => f.ugrp = 'same');
    const named = files.map(f => ({...f, rep:'R1'}));
    named[2].time = 3;
    if (C.repLabel(C.repOf(named[0])) !== 'A|1 · R1' || C.shownRep(named[0]) !== 'R1'
        || C.shownRep(files[0]) !== 'A|1 · sample 2 ' || C.shownRep({file:'x'}) !== '') throw Error('label');
    const keys = [files[0], {...files[0], rep:'sample|2|'}, {file:'x'}, {rep:'#x'},
                  {cx:{series:'A'}, rep:'1|R1'}, named[0]].map(C.repOf);
    console.log(JSON.stringify([auto, groups(saved), groups(named), new Set(keys).size]));
    """)
    expected = [["f0", "f2"], ["f1"], ["f3", "f4"]]
    assert result == [expected, [["f4", "f3"], ["f2", "f0"], ["f1"]], expected, 6]
