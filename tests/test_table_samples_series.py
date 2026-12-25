"""The samples a feature table is opened with on the page (`PIPEQC.withRoles`): the series the user gave reaches the engine, or two series at the same time would count as replicates. Invented values."""
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RUN = """
const window = globalThis.window = globalThis;
require("vm").runInThisContext(require("fs").readFileSync(process.argv[1], "utf8"));
console.log(window.PIPEQC.withRoles(process.argv[2], JSON.parse(process.argv[3])));
"""


def merged(proposed, given):
    args = ["node", "-e", RUN, str(ROOT / "TP_Mine/js/36_feature_qc.js"), json.dumps({"schema": "samples/1", "samples": proposed}), json.dumps(given)]
    p = subprocess.run(args, capture_output=True, text=True, timeout=60)
    assert p.returncode == 0, p.stderr[-800:]
    return json.loads(p.stdout)["samples"]


def test_series_group_and_levels_of_the_user_reach_the_engine():
    proposed = [{"file": n, "sha256": "00", "kind": "sample", "time_min": 5, "series": "", "group": "", "replicate": k + 1} for k, n in enumerate(("a.mzML", "b.mzML"))]
    given = [{"file": n, "sha256": "11", "kind": "sample", "time_min": 10, "series": s, "group": "g", "replicate": 1, "concentration": 2.5, "concentration_unit": "ppm"} for n, s in (("a.mzML", "A"), ("b.mzML", "B"))]
    got = merged(proposed, given)
    assert [(s["series"], s["group"], s["replicate"], s["time_min"], s["concentration"]) for s in got] == [("A", "g", 1, 10, 2.5), ("B", "g", 1, 10, 2.5)]
    assert [s["sha256"] for s in got] == ["00", "00"], "the file is the one of the table"


def test_a_list_with_only_roles_keeps_what_the_names_say():
    proposed = [{"file": "a.mzML", "sha256": "00", "kind": "sample", "time_min": 5, "series": "A", "group": "", "replicate": 1}]
    got = merged(proposed, [{"kind": "infusion"}])
    assert (got[0]["kind"], got[0]["time_min"], got[0]["series"]) == ("sample", None, "A")
