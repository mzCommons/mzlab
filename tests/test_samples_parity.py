"""The sample table of one case (tests/data/samples_parity/case.json) from the CLI: `sample table` and `sample check` give the experiments, times, replicate
sets and findings of the case whatever the order of the files. The site (tests_e2e/e2e_samples_parity.py) and the app
(crates/mzlab-desktop/tests/parity_samples_table.rs) are held to the same file."""
import json
import subprocess
import sys
from pathlib import Path

import pytest
from cargo_util import build, cli_argv

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests_e2e"))
import samples_parity_case as case  # noqa: E402


@pytest.fixture(scope="module")
def files(tmp_path_factory):
    build("-p", "mzlab-cli")
    return case.write(tmp_path_factory.mktemp("samples_parity"))


def cli(*args):
    r = subprocess.run(cli_argv("sample", *args), cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.stdout.startswith("{"), (r.returncode, r.stderr[-2000:])
    return r.returncode, json.loads(r.stdout)


@pytest.mark.parametrize("step", [1, -1, 3])
def test_the_table_and_the_findings_do_not_depend_on_the_order(files, tmp_path, step):
    paths = [f["path"] for f in case.CASE["files"]]
    order = paths[::step] if step < 0 else [paths[(i * step) % len(paths)] for i in range(len(paths))]
    assert sorted(order) == sorted(paths)
    code, table = cli("table", *[str(files[k]) for k in order], "--json")
    assert code == 0
    entries = table["samples"]
    assert case.facts(entries, files) == case.CASE["samples"]
    assert case.replicate_sets(case.facts(entries, files)) == case.replicate_sets(case.CASE["samples"])
    case.check_numbers(entries, files)
    assert all(sorted(e) == case.CASE["keys"] for e in entries)
    # a name proposes a time, the user confirms it: after that the findings are those of the site
    assert all(not e["time_confirmed"] for e in entries)
    for e in entries:
        e["time_confirmed"] = e["time_min"] is not None
    saved = tmp_path / "samples.json"
    saved.write_text(json.dumps(table), encoding="utf-8")
    code, answer = cli("check", str(saved), "--json")
    assert code == 1, answer["status"]
    assert case.findings(answer["check"]["warnings"], answer["samples"]["samples"], files) == case.CASE["checks"]
