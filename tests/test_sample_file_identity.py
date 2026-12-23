"""Sample edits must identify one file before changing any roles."""
import shutil
import subprocess
from pathlib import Path

import pytest

pytestmark = pytest.mark.skipif(not shutil.which("node"), reason="requires Node")
WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"
SETUP = """
const assert = require("node:assert/strict");
const read = file => require("fs").readFileSync(file + ".js", "utf8");
const load = code => require("vm").runInThisContext(code);
const alert = {};
const element = () => ({style:{}, append(...x){ this.kids = x; }, appendChild(){}, setAttribute(){}, remove(){}});
global.document = {dispatchEvent(){}, getElementById: () => null, createElement: element, body: element()};
global.I18N = {t: (key, p) => p?.list || key};
global.window = {avvisoAuto: box => { alert.textContent = box.kids[0].textContent; }};
global.CustomEvent = class {};
global.E = {files: []};
let writes = 0;
global.fetch = async () => { writes++; };
load(read("ordine"));
load(read("samples-doc"));
const samples = require("./samples.js");
"""


def run(code):
    subprocess.run(["node", "-e", SETUP + code], cwd=WEB, check=True)


def test_literal_first_and_atomic_on_ambiguity():
    run(r"""
    const open = names => E.files = names.map(file => ({file, type:"sample"}));
    const table = text => samples.importTsv("filename\tsample_type\n" + text);
    for (const pair of [["A.raw","A.mzML"], ["A.raw","a.raw"], [" A.raw","A.raw"], ["A.raw#1","A.raw#2"]]) {
      for (const names of [pair, [...pair].reverse()]) {
        open(names);
        assert.equal(table(names[0] + "\tblank").changed, 1);
        assert.deepEqual(E.files.map(f => f.type), ["blank","sample"]);
        open(["other.raw", ...names]);
        const before = writes;
        const result = table("other.raw\tblank\nA\tblank");
        assert.equal(result.changed, 0);
        for (const name of names) assert.ok(result.ambiguous.includes(name));
        assert.ok(E.files.every(f => f.type === "sample"));
        assert.equal(writes, before);
      }
    }
    open(["one.raw","two.mzML"]);
    assert.equal(table("one\tblank\ntwo.mzML\tqc").changed, 2);
    assert.deepEqual(E.files.map(f => f.role), ["blank","qc"]);
    open(["ok.raw","same.raw","same.raw"]);
    assert.equal(samples.apply([{file:"ok.raw",role:"blank"},{file:"same.raw",role:"qc"}]), 0);
    assert.match(alert.textContent, /same\.raw/);
    assert.ok(E.files.every(f => f.type === "sample"));
    """)


@pytest.mark.parametrize("mode", ["restore", "part", "back"])
def test_saved_roles_follow_content(mode):
    run(f'const mode = "{mode}";' + r"""
    load(read("session-away").replaceAll("export function", "function"));
    const name = "injection.raw", a = "a".repeat(64), b = "b".repeat(64);
    function reopen(saved, hashes) {
      alert.textContent = "";
      const list = saved.map(([sha256,kind]) => ({file:name,kind,sha256}));
      const files = hashes.map(sha256 => ({file:name,type:"sample",sha256}));
      global.NB = {session:list, ui:{files:list.map(({file}) => ({file})),panels:[]}};
      E.files = mode === "back" ? [] : files;
      if (mode === "restore") samples.restore(list);
      else {
        part();
        if (mode === "back") { E.files = files; back(); }
      }
      return files.map(f => f.role);
    }
    assert.deepEqual(reopen([[a,"blank"]],[b]), [undefined]);
    assert.ok(alert.textContent.includes(name));
    for (const [saved, current] of [[a,""],[undefined,b],[a,a]]) {
      assert.deepEqual(reopen([[saved,"blank"]],[current]), ["blank"]);
      assert.equal(alert.textContent,"");
    }
    const saved = [[a,"blank"],[b,"qc"]];
    assert.deepEqual(reopen(saved,[b,a]), ["qc","blank"]);
    assert.deepEqual(reopen(saved,[a,b]), ["blank","qc"]);
    assert.deepEqual(reopen(saved,["",""]), [undefined,undefined]);
    assert.ok(alert.textContent.includes(name));
    assert.equal(writes,0);
    """)


def test_the_container_name_reaches_the_first_part_of_a_file():
    """The load table knows a file by its name, the session by its parts: a file open in two parts is no doubt and never stops the edits of the others."""
    run(r"""
    E.files = ["a.raw#MS1","a.raw#MRM","b.mzML"].map(file => ({file, type:"sample"}));
    assert.equal(samples.apply([{file:"a.raw",role:"blank"},{file:"b.mzML",role:"qc"}]), 2);
    assert.deepEqual(E.files.map(f => f.role), ["blank",undefined,"qc"]);
    assert.equal(alert.textContent, undefined);
    """)


def test_a_saved_role_finds_its_file_under_another_name():
    """Two files with one name open as x and x_2: reopened in the other order they swap names (samples/relink.rs has the same rule)."""
    run(r"""
    const a = "a".repeat(64), b = "b".repeat(64), c = "c".repeat(64), sent = [];
    global.fetch = async (url, o) => { sent.push(...JSON.parse(o.body).files); };
    const saved = () => [{file:"x.mzML",sha256:a,kind:"blank"},{file:"x_2.mzML",sha256:b,kind:"std",concentration:2,concentration_unit:"mg/L"}];
    const open = list => E.files = list.map(([file,sha256]) => ({file,sha256,type:"sample"}));
    const roles = () => E.files.map(f => f.role);
    open([["x.mzML",b],["x_2.mzML",a]]);
    assert.equal(samples.restore(saved()).size, 2);
    assert.deepEqual(E.files.map(f => [f.role,f.type,f.conc]), [["std","standard",2],["blank","blank",null]]);
    assert.deepEqual(sent.map(e => [e.file,e.type]), [["x.mzML","standard"],["x_2.mzML","blank"]]);
    assert.equal(alert.textContent, undefined);
    // a third file took the name: its role waits for the right content and the notice comes once
    const list = saved();
    open([["x.mzML",c],["x_2.mzML",b]]);
    assert.deepEqual([...samples.restore(list)], [list[1]]);
    assert.deepEqual(roles(), [undefined,"std"]);
    assert.equal(alert.textContent, "x.mzML");
    alert.textContent = "";
    E.files.push({file:"x_3.mzML",sha256:a,type:"sample"});
    assert.deepEqual([...samples.restore([list[0]])], [list[0]]);
    assert.deepEqual(roles(), [undefined,"std","blank"]);
    assert.equal(alert.textContent, "");
    // two copies of one content: the same name first; the parts of a file share its hash
    open([["y.mzML",a],["x.mzML",a]]); samples.restore(saved()); assert.deepEqual(roles(), [undefined,"blank"]);
    open([["x.mzML#MRM",a],["x.mzML#MS1",a]]);
    samples.restore([{file:"x.mzML#MS1",sha256:a,kind:"blank"}]); assert.deepEqual(roles(), [undefined,"blank"]);
    """)
