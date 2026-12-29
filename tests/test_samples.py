"""Sample metadata (mzlab/web/samples.js, pure functions run by node) and their change in an open session (Session.set_meta)."""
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
def test_tsv_roundtrip_in_mzmine_columns():
    rows = [{"filename": "a_t0.mzML", "type": "sample", "time": 0, "conc": None, "cunit": "", "rep": "R1"},
            {"filename": "blank.mzML", "type": "blank", "time": None, "conc": 2.5, "cunit": "µg/L", "rep": ""}]
    tsv = js(f"console.log(JSON.stringify(C.toTsv({json.dumps(rows)},'h')))")
    lines = tsv.rstrip("\n").split("\n")
    assert lines[0] == "filename\tsample_type\ttime\ttime_unit\tconcentration\tconcentration_unit\treplicate\ttime_confirmed"
    assert lines[1].split("\t") == ["a_t0.mzML", "sample", "0", "h", "", "", "R1", ""]
    assert lines[2].split("\t") == ["blank.mzML", "blank", "", "", "2.5", "µg/L", "", ""]
    p = js(f"console.log(JSON.stringify(C.parseTsv({json.dumps(tsv)})))")
    assert p["warnings"] == []
    assert p["rows"][0]["time"] == 0 and p["rows"][0]["type"] == "sample" and p["rows"][0]["rep"] == "R1"
    assert p["rows"][1]["conc"] == 2.5 and p["rows"][1]["cunit"] == "µg/L" and p["rows"][1]["time"] is None


@needs_node
def test_parse_converts_units_and_reports_unknowns():
    tsv = "Filename;Sample_Type;Time;Time_Unit\nx.mzML;QC;1,5;h\ny.mzML;weird;2;min\nz.mzML;sample;1;fortnight\n"
    p = js(f"console.log(JSON.stringify(C.parseTsv({json.dumps(tsv)})))")
    r = p["rows"]
    assert r[0]["type"] == "qc" and r[0]["time"] == 90                     # 1.5 h in minutes
    assert r[1]["type"] is None and r[1]["time"] == 2                       # unknown type: kept as is, with a warning
    assert r[2]["time"] is None
    assert len(p["warnings"]) == 2
    assert js("console.log(JSON.stringify(C.parseTsv('a\\tb\\n1\\t2')))")["rows"] == []        # no filename column
    sep = js("console.log(JSON.stringify(C.parseTsv('sep=;\\r\\nfilename;concentration\\r\\na.mzML;1,5\\r\\n;\\r\\n')))")      # as some spreadsheets write it
    assert [(r["filename"], r["conc"]) for r in sep["rows"]] == [("a.mzML", 1.5)] and not sep["warnings"]


@needs_node
def test_old_export_t0_and_blank_type_still_import_and_dark_time_is_signed():
    # an old export: role «t0» (= a sample at 0 min, even with an empty time) and the dropped column blank_type (ignored, no warning)
    tsv = "filename\tsample_type\ttime\ttime_unit\tblank_type\nx_t0.mzML\tt0\t\tmin\t\nb.mzML\tblank\t\t\tsolvent\nd.mzML\tdark\t-30\tmin\t\nd2.mzML\tdark\t45\tmin\t\n"
    p = js(f"console.log(JSON.stringify(C.parseTsv({json.dumps(tsv)})))")
    r = p["rows"]
    assert p["warnings"] == []
    assert r[0]["type"] == "sample" and r[0]["time"] == 0
    assert r[1]["type"] == "blank" and "sub" not in r[1]
    assert r[2]["type"] == "dark" and r[2]["time"] == -30                  # the dark takes a negative time
    assert r[3]["time"] == 45                                              # a positive one is read as typed here; SAMPLES.apply turns it into -45
    assert js("console.log(JSON.stringify(C.parseTsv('filename\\tsample_type\\ttime\\nx.mzML\\tsample\\t-5')))")["rows"][0]["time"] is None   # a sample takes no sign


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
def test_a_table_saved_by_a_spreadsheet_and_our_guarded_names_match_the_files():
    # Excel quotes a name that holds the separator; mzLab writes ' before a name that starts like a formula
    head = "filename,sample_type,time\n"
    csv = head + "\"a, \"\"b\"\" 1.mzML\",qc,5\n'-20C.mzML,sample,1\n'plain'.mzML,sample,2\n"
    p = js(f"console.log(JSON.stringify(C.parseTsv({json.dumps(csv)})))")
    assert [r["filename"] for r in p["rows"]] == ['a, "b" 1.mzML', "-20C.mzML", "'plain'.mzML"]
    assert [(r["type"], r["time"]) for r in p["rows"]] == [("qc", 5), ("sample", 1), ("sample", 2)] and p["warnings"] == []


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
    """Every way to write a unit the engine knows gives the same concentration; another unit is left out and named, never read as mg/L."""
    from mzlab.project import UNITS_MGL
    keys = js("vm.runInContext('this.K=CONC_MGL',ctx);console.log(JSON.stringify(ctx.K))")
    assert keys == UNITS_MGL, "the page and the engine know the same units"
    seen = [("10 ng/mL", 10, "µg/L"), ("10 ppb", 10, "µg/L"), ("10 ug/L", 10, "µg/L"), ("10 \u03bcg/L", 10, "µg/L"), ("10 \u00b5g L-1", 10, "µg/L"), ("10 MG/L", 10, "mg/L"),
            ("10 ug/mL", 10, "mg/L"), ("10 mcg/mL", 10, "mg/L"), ("10 pg/mL", 10, "ng/L"), ("10 mg/mL", 10, "g/L"), ("10 pg/L", 0.01, "ng/L"), ("0,5 ng/µL", 0.5, "mg/L"),
            ("10 nM", 10, "nM"), ("0,5 \u03bcM", 0.5, "µM"), ("20 nmol/L", 20, "nM"), ("3 mmol/L", 3, "mM")]
    lost = ["10 nm", "10 ppq", "10 mg/kg", "10 xyz"]
    text = "filename;concentration;concentration_unit\n" + "".join(f"f{i}.mzML;{c.replace(' ', ';', 1)}\n" for i, c in enumerate([c for c, *_ in seen] + lost))
    p = js(f"console.log(JSON.stringify(C.parseTsv({json.dumps(text)})))")
    assert [(r["conc"], r["cunit"]) for r in p["rows"][:len(seen)]] == [(v, u) for _, v, u in seen]
    assert all(r["conc"] is None and r["bad"] for r in p["rows"][len(seen):])
    assert p["warnings"] == [f"f{len(seen) + i}.mzML: {c}" for i, c in enumerate(lost)]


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


@needs_node
@pytest.mark.parametrize("header, columns", [("filename,time,Time", "2, 3"), ("filename,sample-type,Sample Type", "2, 3"), ("filename,,time", "2")])
def test_reject_ambiguous_headers_before_accessing_open_files(header, columns):
    text = header + "\na,0,1\n"
    result = js(f"console.log(JSON.stringify(C.importTsv({json.dumps(text)})))")
    assert result["changed"] == 0 and result["rows"] == []
    assert result["headerError"] == columns


@needs_node
@pytest.mark.parametrize("broken", ["b", "b,1,5"])
def test_reject_wrong_width_without_applying_valid_prefix(broken):
    text = "filename,time\na,0\n" + broken
    result = js(f"console.log(JSON.stringify(C.importTsv({json.dumps(text)})))")
    assert result["changed"] == 0 and result["rows"] == []
    assert result["widthError"] == 2


@needs_node
def test_quoted_separator_zero_and_explicit_empty_are_valid():
    text = 'filename,time\n"α, ""one""",0\nb,\n'
    result = js(f"console.log(JSON.stringify(C.parseTsv({json.dumps(text)})))")
    assert [(r["filename"], r["time"]) for r in result["rows"]] == [('α, "one"', 0), ("b", None)]


@needs_node
@pytest.mark.parametrize("alias", ["file", "file_name"])
def test_cli_file_aliases_and_quoted_multiline_records(alias):
    text = f'{alias},replicate,time\na.mzML,"α, ""one""\n#still data\n\nlast",0\nb.mzML,R2,3\n'
    result = js(f"console.log(JSON.stringify(C.parseTsv({json.dumps(text)})))")
    assert result["cols"] == ["filename", "replicate", "time"]
    assert [(r["filename"], r["rep"], r["time"]) for r in result["rows"]] == [
        ("a.mzML", 'α, "one"\n#still data\n\nlast', 0), ("b.mzML", "R2", 3)
    ]


@needs_node
@pytest.mark.parametrize("text, error, position", [
    ("file,filename,time\na,b,0\n", "headerError", "1, 2"),
    ('filename,replicate\na,R1\nb,"unclosed\nc,R3\n', "widthError", 2),
])
def test_preview_rejects_the_whole_table_on_invalid_mapping_or_quoting(text, error, position):
    result = js(f"console.log(JSON.stringify(C.parseTsv({json.dumps(text)})))")
    assert result["rows"] == []
    assert result[error] == position


@needs_node
@pytest.mark.parametrize("key", ["sha256", "sub_sample"])
def test_keyed_cli_table_cannot_fall_back_to_a_file_alias(key):
    text = f"file,{key},time\na.mzML,unknown,1\n"
    result = js(f"console.log(JSON.stringify(C.parseTsv({json.dumps(text)})))")
    assert result["rows"] == [] and result["warnings"] == ["filename"]


@needs_node
@pytest.mark.parametrize("sep", [",", ";", "\t"])
def test_preview_round_trip_preserves_zero_and_missing_times(sep):
    text = f"file{sep}time\nα.mzML{sep}0\nb.mzML{sep}\n"
    result = js(f"const p=C.parseTsv({json.dumps(text)}); console.log(JSON.stringify(C.parseTsv(C.toTsv(p.rows))))")
    assert [(r["filename"], r["time"]) for r in result["rows"]] == [("α.mzML", 0), ("b.mzML", None)]
