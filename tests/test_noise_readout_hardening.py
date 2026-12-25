"""Noise readout hardening (INT-NOISE-HARDEN, #5171): the real `noiseZone` (picchi.js) and the menu entry of noise-info.js run in Node with stubs.
A follower of a window whose region is its own sample's draws no region; the share entry acts on the selected window only."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

WEB = Path(__file__).resolve().parent.parent / "mzlab/web"
NODE = shutil.which("node")
pytestmark = pytest.mark.skipif(NODE is None, reason="node not available")

HARNESS = r"""
const vm = require("vm"), fs = require("fs");
const web = process.argv[1];
const pic = fs.readFileSync(web + "/picchi.js", "utf8");
const m = /const noiseZone = [^\n]*\n/.exec(pic);
if (!m) throw new Error("noiseZone not found");
let entry = null;
const ctx = { window: {}, I18N: { t: (k) => k }, AZIONI: { register: (e) => { entry = e; } }, ecss: () => "", nearMsg: () => {}, console };
vm.createContext(ctx);
vm.runInContext(m[0].replace("const noiseZone", "var noiseZone") + "\n" + fs.readFileSync(web + "/noise-info.js", "utf8").replace(/^const /gm, "var "), ctx);
const cases = JSON.parse(process.argv[2]), out = {};
const z = vm.runInContext("noiseZone", ctx);
for (const [name, c] of Object.entries(cases)) {
  out[name] = c.kind === "zone" ? z(c.p, c.it) : entry.rows({ p: c.p, x: c.x }).map((r) => r.name);
}
console.log(JSON.stringify(out));
"""


def run(cases):
    r = subprocess.run([NODE, "-e", HARNESS, str(WEB), json.dumps(cases)], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    return json.loads(r.stdout)


def test_follower_of_a_file_scoped_region_draws_none():
    src = {"id": "a", "ion": "i", "a": 1, "b": 2, "nz": {"z": [3, 4], "scope": "file"}}
    fol = {"fol": True, "srcId": "a", "ion": "i"}
    shared = {"id": "b", "ion": "i", "a": 1, "b": 2}
    p = {"noise": {"i": [5, 6]}, "ints": [src, shared]}
    got = run({
        "fol_file": {"kind": "zone", "p": p, "it": fol},
        "fol_trace": {"kind": "zone", "p": p, "it": {"fol": True, "srcId": "b", "ion": "i"}},
        "own": {"kind": "zone", "p": p, "it": src},
    })
    assert got["fol_file"] is None
    assert got["fol_trace"] == [5, 6]


def test_share_entry_acts_on_the_selected_window_only():
    own = {"id": "a", "a": 1, "b": 3, "nz": {"z": [3, 4], "scope": "file"}}
    plain = {"id": "b", "a": 1, "b": 3}
    name = "int.menu.noiseTrace"

    def at(isel, ints):
        return {"kind": "menu", "p": {"isel": isel, "ints": ints}, "x": 2}

    got = run({
        "sel_with": at("a", [own, plain]),
        "sel_without": at("b", [own, plain]),
        "none_selected": at(None, [plain, own]),
    })
    assert got["sel_with"] == [name]
    assert got["sel_without"] == []
    assert got["none_selected"] == [name]
