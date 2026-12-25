"""The JSON answers of `mzlab-cli` for agents respect their schemas (docs/schemi/<name>-1.json): the documents that the Rust tests `flow_json`, `flow_mzrun`,
`features_lr_tests` and `the_notes_of_a_series` produce on synthetic data (left in a temporary folder by MZLAB_JSON_SAMPLES, one compilation and one run)
are validated, and a document that breaks a rule is refused."""
import json
import os
import subprocess
from pathlib import Path

import pytest
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]
NAMES = ["flowcheck", "flowdry", "flowrun", "error", "verify", "features-report", "features-plan", "features-notes", "estimates"]


def schema(name):
    return json.loads((ROOT / f"docs/schemi/{name}-1.json").read_text())


@pytest.mark.parametrize("name", NAMES)
def test_the_schema_is_valid_json_schema(name):
    s = schema(name)
    Draft202012Validator.check_schema(s)
    assert s["$id"] == f"{name}/1"


@pytest.fixture(scope="module")
def samples(tmp_path_factory):
    folder = tmp_path_factory.mktemp("json_samples")
    r = subprocess.run(
        ["cargo", "test", "-p", "mzlab-cli", "--lib", "--", "flow_json", "flow_mzrun", "features_lr_tests", "the_notes_of_a_series"],
        cwd=ROOT, capture_output=True, text=True, env={**os.environ, "MZLAB_JSON_SAMPLES": str(folder)},
    )
    # stdout last: it names the red test, and the warnings of the compiler on stderr fill the 2000 characters
    assert r.returncode == 0, (r.stderr + r.stdout)[-2000:]
    return folder


@pytest.mark.parametrize("name", NAMES)
def test_a_document_of_the_cli_respects_its_schema(samples, name):
    doc = json.loads((samples / f"{name}.json").read_text())
    errors = sorted(Draft202012Validator(schema(name)).iter_errors(doc), key=lambda e: list(e.path))
    assert not errors, [f"{list(e.path)}: {e.message}" for e in errors]
    assert doc["schema"] == f"{name}/1"


def test_flowrun_lists_the_files_with_their_hashes(samples):
    doc = json.loads((samples / "flowrun.json").read_text())
    files = [o for s in doc["steps"] for o in s["outputs"]]
    assert files and all(len(o["sha256"]) == 64 for o in files)


def test_the_report_and_the_plan_name_the_same_members(samples):
    report = json.loads((samples / "features-report.json").read_text())
    plan = json.loads((samples / "features-plan.json").read_text())
    # the two tests run in folders of their own: the members are the same files by name
    name = lambda m: Path(m).name  # noqa: E731
    assert [name(f["member"]) for f in report["files"]] == [name(m["member"]) for m in plan["members"]]
    assert all(f["centroided"] for f in report["files"]) and all(m["centroid"] for m in plan["members"])


def test_a_report_without_its_files_or_with_an_extra_member_is_refused():
    v = Draft202012Validator(schema("features-report"))
    assert list(v.iter_errors({"schema": "features-report/1"}))
    assert list(v.iter_errors({"schema": "features-report/1", "recipe": "x", "files": [], "merged": [], "choices": [], "extra": 1}))
    assert list(Draft202012Validator(schema("features-plan")).iter_errors({"schema": "features-plan/1", "members": [{"member": "a"}]}))


def test_the_notices_of_the_notes_and_of_the_estimate_are_the_same_items(samples):
    notes = json.loads((samples / "features-notes.json").read_text())
    estimate = json.loads((samples / "estimates.json").read_text())
    # the first file of the series is all profile, so by default it is centroided: its notes and its estimate say the same notice
    assert notes["files"][0]["notices"] == estimate["notices"]
    assert notes["files"][0]["notices"][0]["key"] == "note.features.centroided"


def test_a_notice_without_its_parameters_or_a_second_series_member_is_refused():
    v = Draft202012Validator(schema("features-notes"))
    bad = {"schema": "features-notes/1", "files": [{"file": "a", "axis": "Da", "defect": 0, "floor": 1, "min_height": 2, "profile_scans": 1,
                                                      "ms1_scans": 1, "notices": [{"key": "warn.features.profileUnit"}]}]}
    assert list(v.iter_errors(bad))
    assert list(v.iter_errors({"schema": "features-notes/1", "files": [], "extra": 1}))
