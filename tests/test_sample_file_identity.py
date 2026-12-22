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
global.document = {dispatchEvent(){}, getElementById: () => alert};
global.I18N = {t: (key, p) => p?.list || key};
global.window = {};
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
