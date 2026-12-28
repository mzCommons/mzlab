"""The two rules that send a dataset to a readers module agree: `membri` of `LETTORI_FAM` (lettori-famiglie.js, the page) and `famigliaEsterna` (lettore-esterno.js, the
workers of the engine). A member known only to the first is grouped by the page and then refused by the engine (the `.mcf` images of flexImaging were)."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
WEB = ROOT / "mzlab" / "web"
SCRIPT = """
globalThis.window = globalThis;
const { default: families } = await import(process.argv[1]);
const { famigliaEsterna } = await import(process.argv[2]);
// a whole dataset for the members that are only a part of a name, or that need a second file
const WHOLE = { "/acqu": ["plate/0_A1/1/1SRef/fid", "plate/0_A1/1/1SRef/acqus"], "/_func0": ["run.raw/_FUNC001.DAT"], "acqdata/": ["run.d/AcqData/MSScan.bin"], ".d/": ["run.d/data.ms"],
  "/apexacquisition.method": ["run.d/ser", "run.d/lab.m/apexAcquisition.method"] };
const out = {};
for (const [name, family] of Object.entries(families)) for (const m of family.membri) out[name + " " + m] = famigliaEsterna(WHOLE[m] || ["run.d/other.bin", "run.d/" + m]);
console.log(JSON.stringify(out));
"""


@pytest.mark.skipif(not shutil.which("node"), reason="needs node")
def test_the_engine_sends_each_member_to_the_family_of_the_page():
    args = [(WEB / n).as_uri() for n in ("lettori-famiglie.js", "lettore-esterno.js")]
    r = subprocess.run(["node", "--input-type=module", "-e", SCRIPT, *args], capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    assert "bruker storage.mcf_idx" in got
    assert {k: v for k, v in got.items() if k.split(" ")[0] != v} == {}


@pytest.mark.skipif(not shutil.which("node"), reason="needs node")
def test_a_dat_goes_by_the_files_beside_it():
    script = """
globalThis.window = globalThis; globalThis.location = { href: "http://x/" };
const { famigliaEsterna } = await import(process.argv[1]);
const sets = [["a.dat"], ["a.dat", "a.scn", "a.env"], ["A.DAT", "a.exp"], ["r.raw/_FUNC001.DAT", "r.raw/m.exp"]];
console.log(JSON.stringify(sets.map(famigliaEsterna)));
"""
    r = subprocess.run(["node", "--input-type=module", "-e", script, (WEB / "lettore-esterno.js").as_uri()], capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    assert json.loads(r.stdout) == ["thermo", "misc", "misc", "waters"]
