"""The files of a vendor folder that make the run, as the page chooses them (agilent-d.js, waters-raw.js, run by node), against tests/data/folder_identity/members.json: the engine
(`upload/identity.rs`, which names the folder in the site, the app and the CLI) reads the same list in its own tests."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
WEB, DATA = ROOT / "mzlab" / "web", ROOT / "tests" / "data" / "folder_identity" / "members.json"
CODE = """
global.plainName = require(process.argv[1] + "/conversione.js").plainName;
const A = require(process.argv[1] + "/agilent-d.js"), W = require(process.argv[1] + "/waters-raw.js"), out = [];
for (const c of JSON.parse(process.argv[2])) {
  const files = c.listed.map(n => { const p = c.folder + "/" + n, f = new File(["x"], n.split("/").pop()); Object.defineProperty(f, "webkitRelativePath", { value: p }); return f; });
  const w = W.group(files).runs[0], r = w || A.group(files).runs[0], within = f => f.webkitRelativePath.slice(c.folder.length + 1);
  // [the file on the disk, the name it is sent with]
  out.push(w ? w.files.map(x => [within(x.file), x.rel]) : r.flex ? r.flex.map(m => [within(m.blob), m.name.slice(c.folder.length + 1)]) : r.bruker ? A.BrukerD.taken(r).map(k => [within(r.files[k]), k === "hystar" ? r.hystar : A.BrukerD.BRUKER[k]])
    : Object.entries(r.files).map(([k, f]) => [within(f), A.NEED[k] || k.slice(2)]));
}
console.log(JSON.stringify(out));
"""


@pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
def test_the_page_takes_the_files_that_name_the_folder():
    text = DATA.read_text(encoding="utf-8")
    got = json.loads(subprocess.run(["node", "-e", CODE, str(WEB), text], check=True, capture_output=True, encoding="utf-8").stdout)
    for case, taken in zip(json.loads(text), got, strict=True):
        assert sorted(name for _, name in taken) == sorted(case.get("sent", case["run"])), case["folder"]
        assert set(case["run"]) <= {file for file, _ in taken}, case["folder"]
        assert all(file.lower() == name.lower() for file, name in taken), case["folder"]


SESSION = """
import { itemsOf } from "file://%s/lr-sessione.js";
// the engine answers with the identity it is asked for when it knows the file by it ("new" and "old" here)
const rpc = async ({ sample }) => ({ info: JSON.stringify([{ info: { sha256: ["new", "old"].includes(sample.sha256) ? sample.sha256 : "new", time: sample.time ?? null } }]) });
const out = [];
for (const sha256 of ["new", "old", "other", ""]) { const i = (await itemsOf(rpc, { file: "x.mzML", sha256, time: 5 }))[0].info; out.push([i.sha256, i.time]); }
console.log(JSON.stringify(out));
"""


@pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
def test_a_saved_work_keeps_its_samples_when_the_engine_knows_the_file():
    out = subprocess.run(["node", "--input-type=module", "-e", SESSION % WEB.as_posix()], check=True, capture_output=True, encoding="utf-8").stdout
    # another content is another file: what the work says is not about it
    assert json.loads(out) == [["new", 5], ["old", 5], ["new", None], ["new", 5]]
