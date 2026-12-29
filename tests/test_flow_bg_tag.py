"""`FLOW.bgTag`: the verdict of the background ions in the feature table is asked again with the MS2 of the rows when there is one, and stays as it was when there is none (#9299)."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

TAG = Path(__file__).resolve().parent.parent / "flow" / "lazy" / "flow-bg-tag.js"
JS = r"""
const [file, mode] = process.argv.slice(1);
const asked = [], states = [];
const pool = { table: async (kind, p) => { asked.push(p.spectra); return JSON.stringify({ rows: mode === "nomatch" ? [] : [{ id: 1, bg_level: p.spectra ? "with-ms2" : "mass" }] }); } };
globalThis.window = { MZLAB_DESKTOP: true, ATTRIBUTIO_CORE: { pool: async () => pool } };
globalThis.FLOW = {};
console.warn = () => {};
require(file);
const spectra = mode === "none" ? () => Promise.reject(new Error("no MS2")) : async () => "BEGIN IONS";
const bg = FLOW.bgTag({ samples: "", sha: "x" }, spectra);
bg.listen(() => states.push(bg.entry(1) && bg.entry(1).bg_level));
setTimeout(() => process.stdout.write(JSON.stringify({ asked, states, state: bg.state() })), 50);
"""


@pytest.mark.parametrize("mode, asked, states", [
    ("ms2", ["", "BEGIN IONS"], ["mass", "with-ms2"]),
    ("none", [""], ["mass"]),
    ("nomatch", [""], [None]),
])
def test_the_tag_reads_the_spectra_only_where_a_row_matched(mode, asked, states):
    node = shutil.which("node")
    if not node:
        pytest.skip("node is not installed")
    out = subprocess.run([node, "-e", JS, str(TAG), mode], capture_output=True, text=True, check=True).stdout
    assert json.loads(out) == {"asked": asked, "states": states, "state": "ready"}
