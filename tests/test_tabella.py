"""Feature table of the series (mzlab/web/tabella.js, pure parsers run by node)."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"
needs_node = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
LOADER = """
const vm=require('vm'),fs=require('fs');
const ctx={module:{exports:{}},console};vm.createContext(ctx);
vm.runInContext(fs.readFileSync(%r,'utf8')+';this.O=module.exports',ctx);
vm.runInContext(fs.readFileSync(%r,'utf8')+';this.T=module.exports',ctx);
const T=ctx.T;
"""


def js(code):
    src = LOADER % (str(WEB / "ordine.js"), str(WEB / "tabella.js")) + code
    return json.loads(subprocess.run(["node", "-e", src], check=True, capture_output=True, encoding="utf-8").stdout)


@needs_node
def test_parse_list():
    txt = "# comment\n321.4567; 6,02\n250.0\t4.01\n\n412.1 8.5\n321.4567, 7\nabc; 3\n100;\n"
    r = js(f"console.log(JSON.stringify(T.parseList({json.dumps(txt)})))")
    assert r["rows"] == [{"mz": 321.4567, "rt": 6.02}, {"mz": 250.0, "rt": 4.01}, {"mz": 412.1, "rt": 8.5}, {"mz": 321.4567, "rt": 7}]
    assert r["bad"] == [7, 8]



@needs_node
def test_parse_list_csv_line_without_space():
    r = js("console.log(JSON.stringify(T.parseList('212.5000,3.25\\n250.5,4\\n212,6\\n')))")
    assert r["rows"] == [{"mz": 212.5, "rt": 3.25}, {"mz": 250.5, "rt": 4}]
    assert r["bad"] == [3]                                                       # «212,6» stays ambiguous (one number with a decimal comma)

MZMINE = ("row ID,row m/z,row retention time,run_A.mzML Peak area,run_B.mzML Peak area,run_A.mzML Peak height,other.mzML Peak area\n"
          "1,321.4567,6.02,1000,2000,50,7\n2,250.0000,4.01,,300,10,8\n")


@needs_node
def test_parse_mzmine_table_matches_columns_to_open_files():
    r = js(f"console.log(JSON.stringify(T.parseTable({json.dumps(MZMINE)}, ['run_A.mzML','run_B.mzML','run_C.mzML'])))")
    assert r["columns"] == ["run_A.mzML", "run_B.mzML"]                      # the height column and the unknown file are ignored
    assert r["features"][0] == {"key": "1", "id": "1", "mz": 321.4567, "rt": 6.02, "areas": {"run_A.mzML": 1000, "run_B.mzML": 2000}}
    assert r["features"][1]["areas"] == {"run_A.mzML": 0, "run_B.mzML": 300}   # an empty cell is 0 (not detected)


@needs_node
def test_parse_table_mzmine3_headers_and_errors():
    t3 = "id\tmz\trt\tdatafile:run_A.mzML:area\n7\t100.5\t1.5\t42\n"
    r = js(f"console.log(JSON.stringify(T.parseTable({json.dumps(t3)}, ['run_A.mzML'])))")
    assert r["features"][0]["areas"] == {"run_A.mzML": 42} and r["features"][0]["id"] == "7"
    assert js("console.log(JSON.stringify(T.parseTable('a,b\\n1,2', ['x'])))")["error"] == "columns"
    assert js("console.log(JSON.stringify(T.toMatrix([{areas:{a:1,b:2}},{areas:{b:5}}],['b','a'])))") == [[2, 1], [5, 0]]


@needs_node
@pytest.mark.parametrize("files", [
    ["A.raw", "A.mzML"], ["A.raw", "a.raw"], ["A.raw#1", "A.raw#2"],
    [" A.raw", "A.raw"], ["left/A.raw", "right/A.raw"],
])
def test_exact_columns_survive_both_imports(files):
    rows = js(ENV + f"""
const names = {json.dumps(files)};
ctx.open = names.slice().reverse();
const csv = 'mz,rt,' + names.join(',') + '\\n100,2,11,22';
T.fromText(csv);
const first = T.matrix();
ctx.UNTUI.state.table = {{samples:names, features:[{{key:1,areas:{{[names[0]]:11,[names[1]]:22}}}}]}};
T.fromMzFinder();
console.log(JSON.stringify([first,T.matrix()]));
""")
    assert rows == [[[22, 11]], [[22, 11]]]


ENV = """
ctx.window=ctx;
ctx.SAMPLES={files:()=>ctx.open.map(file=>({file}))};
ctx.document={dispatchEvent(){}};
ctx.CustomEvent=class {};
ctx.UNTUI={state:{}};
ctx.I18N={t:(key,p)=>key+' '+(p?.list||'')};
"""


@needs_node
@pytest.mark.parametrize("files, columns", [
    (["A.raw", "A.mzML"], ["A"]), (["A.raw"], ["A", "A.mzML"]),
    (["A.raw", "A.raw"], ["A.raw"]), (["A.raw"], ["A.raw", "A.raw"]),
    (["A.raw#1", "A.raw#2"], ["A.raw"]),
])
def test_collision_leaves_previous_table_in_place(files, columns):
    result = js(ENV + f"""
ctx.open = ['safe.raw'];
T.fromText('mz,rt,safe\\n100,2,19');
ctx.open = {json.dumps(files)};
const names = {json.dumps(columns)};
ctx.UNTUI.state.table = {{samples:names,features:[]}};
const errors = [];
for (const load of [()=>T.fromText('mz,rt,'+names.join(',')+'\\n100,2,11,22'), T.fromMzFinder]) {{
  try {{ load(); }} catch (e) {{ errors.push(e.message); }}
}}
console.log(JSON.stringify([errors,T.matrix()]));
""")
    assert result[1] == [[19]]
    assert len(result[0]) == 2
    for message in result[0]:
        assert message.startswith("err.file.ambiguousTable")
        assert all(name in message for name in files + columns)


@needs_node
def test_a_table_that_mzlab_wrote_is_read_back():
    # the provenance line comes first, a header in quotes keeps its commas and quotes, the ' of the formula guard goes
    csv = '# mzLab 1.0.0 · table=features\nid,mz,rt,datafile:-20C:area,"datafile:a, ""b"":area"\n\'=1,300.5,5,10,\n'
    r = js(f"console.log(JSON.stringify(T.parseTable({json.dumps(csv)}, ['-20C.mzML', 'a, \"b\".mzML'])))")
    assert r["columns"] == ["-20C.mzML", 'a, "b".mzML']
    assert r["features"] == [{"key": "=1", "id": "=1", "mz": 300.5, "rt": 5, "areas": {"-20C.mzML": 10, 'a, "b".mzML': 0}}]
