"""A work reopened with its files already in the engine (the app): what a stopped switch was opening comes back (shell.js restoreRows)."""
# covers: mzlab/web/shell.js
import subprocess
from pathlib import Path

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"


def test_files_still_coming_open_however_many_they_are():
    subprocess.run(["node", "-e", r"""
const assert = require("node:assert/strict"), src = require("fs").readFileSync("shell.js", "utf8");
const body = src.slice(src.indexOf("function restoreRows("), src.indexOf("function showStart("));
const names = (p, n) => Array.from({length: n}, (_, i) => p + i);
function reopen(ui, named) {
  const ST = {files: []}, added = [], env = {
    ST, NB: {ui}, nbNamed: new Set(named), GORD: {data: 0}, OPENNOW: {isOpen: f => f === "open", add: f => added.push(f)},
    mergeFiles: files => { ST.files = files.map(name => ({name, kind: "data", use: true})); }, pullOpen() {}, renderMethods() {}, syncGroupBy() {},
    FILETAB: {flush() {}}, AWAY: null };
  new Function(...Object.keys(env), body + "return restoreRows;")(...Object.values(env))({files: ["open", "other", ...names("s", 60)]});
  return {added, unticked: ST.files.filter(f => !f.use).map(f => f.name)};
}
// stopped during a switch: the notebook still calls them set aside, and also lists them as coming
let got = reopen({aside: names("s", 60), coming: names("s", 60)}, ["other", ...names("s", 60)]);
assert.deepEqual([got.added, got.unticked], [names("s", 60), ["other"]]);
// without that list a file the notebook names stays unticked, and a large folder it does not name does too
got = reopen({}, ["other", ...names("s", 60)]);
assert.deepEqual([got.added.length, got.unticked.length], [0, 61]);
got = reopen({}, ["other"]);
assert.deepEqual([got.added.length, got.unticked.length], [0, 61]);
"""], cwd=WEB, check=True)
