"""tools/reference_diff.py: the read-only report of changes to references, tolerances and excluded tests (synthetic repos, invented values)."""
import json
import subprocess
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import reference_diff as rd

GOLDEN = "tests/golden/demo.json"
GOLDEN_BODY = """{{
 "peaks": [
  {{
   "mz": 100.5,
   "area": {area}
  }}
 ],
 "label": "demo",
 "note": "a long enough text to be recognised"
}}"""
BASE_FILES = {
    GOLDEN: GOLDEN_BODY.format(area=10.0),
    "tests/test_demo.py": "import pytest\n\ndef test_a():\n    assert close(1, 1, rel=1e-6)\n\ndef test_b():\n    pass\n",
    "tools/skip_ammessi.txt": "# header\ne2e1 | needs private data\n",
    "tools/external_reference.json": json.dumps({"tolerances": {"mz_ppm": 1.0, "rt_min": 0.01}}),
    "docs/readme.md": "text\n",
}


def run(repo, *args):
    env = {"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t",
           "HOME": str(repo), "PATH": "/usr/bin:/bin:/usr/local/bin"}
    subprocess.run(["git", "-C", str(repo), *args], check=True, capture_output=True, env=env)


@pytest.fixture
def repo(tmp_path):
    run(tmp_path, "init", "-q", "-b", "main")
    write(tmp_path, BASE_FILES)
    run(tmp_path, "add", "-A")
    run(tmp_path, "commit", "-qm", "base")
    run(tmp_path, "checkout", "-qb", "work")
    return tmp_path


def write(repo, files):
    for name, body in files.items():
        p = repo / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(body)


def change(repo, files=(), delete=(), move=()):
    write(repo, dict(files))
    for d in delete:
        (repo / d).unlink()
    for a, b in move:
        (repo / b).parent.mkdir(parents=True, exist_ok=True)
        (repo / a).rename(repo / b)
    run(repo, "add", "-A")
    run(repo, "commit", "-qm", "work")


def kinds(repo, **kw):
    return [(f["kind"], f["path"]) for f in rd.report(repo, "main", "HEAD", **kw)]


def test_out_of_scope_change_is_silent(repo):
    change(repo, {"docs/readme.md": "other text\n", "mzlab/web/app.js": "x = 1\n"})
    assert rd.build(repo, "main", "HEAD")["summary"] == {"findings": 0, "sensitive": 0, "by_kind": {}}


def test_a_new_reference_is_listed_but_not_sensitive(repo):
    change(repo, {"tests/golden/new.json": '{"a": 1}'})
    rep = rd.build(repo, "main", "HEAD")
    assert rep["summary"] == {"findings": 1, "sensitive": 0, "by_kind": {"added": 1}}


def test_a_changed_expected_value_shows_before_after_and_relative_change(repo):
    change(repo, {GOLDEN: GOLDEN_BODY.format(area=12.0)})
    f = rd.report(repo, "main", "HEAD")[0]
    assert f["kind"] == "changed_value" and f["count"] == 1
    c = f["changes"][0]
    assert (c["key"], c["before"], c["after"]) == ("peaks[0].area", 10.0, 12.0) and c["rel"] == pytest.approx(0.2)


def test_a_key_added_or_removed_counts_as_a_change(repo):
    change(repo, {GOLDEN: json.dumps({"peaks": [{"mz": 100.5}], "label": "demo", "extra": 1})})
    keys = {c["key"]: c for c in rd.report(repo, "main", "HEAD")[0]["changes"]}
    assert keys["peaks[0].area"]["after"] == "<absent>" and keys["extra"]["before"] == "<absent>"


def test_a_deleted_reference_is_sensitive(repo):
    change(repo, delete=[GOLDEN])
    assert kinds(repo) == [("deleted", GOLDEN)]


def test_a_pure_rename_is_not_sensitive_but_a_rename_with_new_values_is(repo):
    change(repo, move=[(GOLDEN, "tests/golden/renamed.json")])
    rep = rd.build(repo, "main", "HEAD")
    assert rep["summary"]["by_kind"] == {"renamed": 1} and rep["summary"]["sensitive"] == 0
    change(repo, {"tests/golden/renamed.json": GOLDEN_BODY.format(area=11.0)})
    f = [x for x in rd.report(repo, "main", "HEAD") if x["kind"] == "renamed_changed"]
    assert f and f[0]["from"] == GOLDEN and f[0]["changes"][0]["after"] == 11.0


def test_a_text_reference_lists_the_changed_lines(repo):
    change(repo, {"tests/golden/table.txt": "a 1\nb 2\n"})
    run(repo, "branch", "-f", "main", "HEAD")
    change(repo, {"tests/golden/table.txt": "a 1\nb 3\n"})
    f = rd.report(repo, "main", "HEAD")[0]
    assert (f["changes"][0]["before"], f["changes"][0]["after"]) == ("b 2", "b 3")


def test_a_relaxed_tolerance_is_sensitive_a_tightened_one_is_not(repo):
    change(repo, {"tests/test_demo.py": BASE_FILES["tests/test_demo.py"].replace("1e-6", "1e-3")})
    f = [x for x in rd.report(repo, "main", "HEAD") if x["kind"] == "relaxed_tolerance"]
    assert f and f[0]["name"] == "approx.rel" and f[0]["before"] == [1e-6] and f[0]["after"] == [1e-3]
    run(repo, "checkout", "-q", "main")
    run(repo, "checkout", "-qB", "work2")
    change(repo, {"tests/test_demo.py": BASE_FILES["tests/test_demo.py"].replace("1e-6", "1e-9")})
    rep = rd.build(repo, "main", "HEAD")
    assert rep["summary"]["by_kind"] == {"tightened_tolerance": 1} and rep["summary"]["sensitive"] == 0


def test_a_relaxed_tolerance_in_the_reference_json_is_found(repo):
    change(repo, {"tools/external_reference.json": json.dumps({"tolerances": {"mz_ppm": 5.0, "rt_min": 0.01}})})
    assert ("relaxed_tolerance", "tools/external_reference.json") in kinds(repo)


def test_a_computed_threshold_is_listed_and_the_limit_is_stated(repo):
    change(repo, {"tests/test_demo.py": "TOL = 3 * sigma\n" + BASE_FILES["tests/test_demo.py"]})
    rep = rd.build(repo, "main", "HEAD")
    f = [x for x in rep["findings"] if x["kind"] == "computed_threshold"]
    assert f and f[0]["expression"] == "3 * sigma" and "not evaluated" in f[0]["note"]
    assert any("computed" in line for line in rep["limitations"])


def test_a_new_literal_tolerance_in_a_new_file_is_not_a_relaxation(repo):
    change(repo, {"tests/test_new.py": "TOL = 1e-3\nSTEPS = 5\n"})
    assert kinds(repo) == []


def test_a_new_skip_or_xfail_is_a_new_exclusion(repo):
    body = BASE_FILES["tests/test_demo.py"].replace("def test_b", "@pytest.mark.skip(reason='x')\ndef test_b")
    change(repo, {"tests/test_demo.py": body})
    assert ("new_exclusion", "tests/test_demo.py") in kinds(repo)
    change(repo, {"tests/test_demo.py": body + "\n@pytest.mark.xfail\ndef test_c():\n    pass\n"})
    assert sum(k == "new_exclusion" for k, _ in kinds(repo)) == 2


def test_a_skip_line_that_only_moved_is_not_new(repo):
    base = BASE_FILES["tests/test_demo.py"] + "\n@pytest.mark.skip\ndef test_c():\n    pass\n"
    change(repo, {"tests/test_demo.py": base})
    run(repo, "branch", "-f", "main", "HEAD")
    change(repo, {"tests/test_demo.py": "@pytest.mark.skip\ndef test_c():\n    pass\n\n" + BASE_FILES["tests/test_demo.py"]})
    assert "new_exclusion" not in [k for k, _ in kinds(repo)]


def test_a_comment_that_mentions_skip_is_not_an_exclusion(repo):
    change(repo, {"tests/test_demo.py": BASE_FILES["tests/test_demo.py"] + "# do not xfail this\n"})
    assert kinds(repo) == []


def test_a_new_allowed_skip_is_an_exclusion_and_a_guard_change(repo):
    change(repo, {"tools/skip_ammessi.txt": BASE_FILES["tools/skip_ammessi.txt"] + "e2e99 | needs a license\n"})
    assert {("new_exclusion", "tools/skip_ammessi.txt"), ("guard_changed", "tools/skip_ammessi.txt")} <= set(kinds(repo))


def test_a_removed_test_is_reported(repo):
    change(repo, {"tests/test_demo.py": "def test_a():\n    assert close(1, 1, rel=1e-6)\n"})
    f = [x for x in rd.report(repo, "main", "HEAD") if x["kind"] == "removed_test"]
    assert f and f[0]["count"] == 1
    change(repo, delete=["tests/test_demo.py"])
    assert ("removed_test", "tests/test_demo.py") in kinds(repo)


def test_a_change_to_the_guard_is_reported(repo):
    change(repo, {"tools/reference_diff.py": "# weakened\n", ".github/workflows/ref.yml": "name: x\n"})
    assert {("guard_changed", "tools/reference_diff.py"), ("guard_changed", ".github/workflows/ref.yml")} <= set(kinds(repo))


def test_extra_scope_adds_a_reference(repo):
    change(repo, {"data/expected.csv": "1\n"})
    run(repo, "branch", "-f", "main", "HEAD")
    change(repo, {"data/expected.csv": "2\n"})
    assert kinds(repo) == []
    assert kinds(repo, extra_scope=("data/*",)) == [("changed_value", "data/expected.csv")]


def test_a_binary_reference_is_reported_without_values(repo):
    (repo / "tests/golden").mkdir(parents=True, exist_ok=True)
    (repo / "tests/golden/blob.bin").write_bytes(b"\xff\xfe\x00")
    run(repo, "add", "-A")
    run(repo, "commit", "-qm", "bin")
    run(repo, "branch", "-f", "main", "HEAD")
    (repo / "tests/golden/blob.bin").write_bytes(b"\xff\xfe\x01")
    run(repo, "commit", "-qam", "bin2")
    f = rd.report(repo, "main", "HEAD")[0]
    assert f["kind"] == "changed_value" and f["changes"] == [] and "not text" in f["note"]


def test_the_pr_text_needs_a_rationale_and_an_independent_reference(repo):
    change(repo, {GOLDEN: GOLDEN_BODY.format(area=12.0)})
    miss = rd.build(repo, "main", "HEAD", body="Rationale: the integration window changed\n")
    assert {r["field"]: r["met"] for r in miss["requirements"]} == {"Rationale": True, "Independent reference": False}
    ok = rd.build(repo, "main", "HEAD", body="Rationale: the window is now wider\nIndependent reference: hand calculation in notes\n")
    assert all(r["met"] for r in ok["requirements"])
    short = rd.build(repo, "main", "HEAD", body="Rationale: x\nIndependent reference: y\n")
    assert not any(r["met"] for r in short["requirements"])


def test_no_requirement_when_nothing_is_sensitive(repo):
    change(repo, {"docs/readme.md": "new\n"})
    assert all(not r["required"] for r in rd.build(repo, "main", "HEAD", body="")["requirements"])


def test_the_tool_has_no_label_or_waiver_option():
    with pytest.raises(SystemExit):
        rd.main(["--waive"])
    src = Path(rd.__file__).read_text()
    assert "--label" not in src and "--waive" not in src and "--exempt" not in src


def test_cli_json_keys_exit_codes_and_streams(repo, capsys):
    change(repo, {GOLDEN: GOLDEN_BODY.format(area=12.0)})
    assert rd.main(["main", "HEAD", "--repo", str(repo), "--json"]) == rd.EXIT_FOUND
    out, err = capsys.readouterr()
    rep = json.loads(out)
    assert err == "" and list(rep) == ["format", "base", "head", "scope", "summary", "findings", "requirements", "limitations"]
    assert rep["format"] == "reference-diff/1" and rep["requirements"] is None
    assert rd.main(["main", "HEAD", "--repo", str(repo), "--report-only"]) == 0
    assert "changed_value" in capsys.readouterr().out
    assert rd.main(["nosuchrev", "HEAD", "--repo", str(repo)]) == rd.EXIT_ERROR
    out, err = capsys.readouterr()
    assert out == "" and "reference_diff:" in err


def test_the_tool_does_not_run_code_from_the_head(repo):
    marker = repo / "ran.txt"
    change(repo, {"tools/golden.py": f"open({str(marker)!r}, 'w').write('x')\n"})
    rd.build(repo, "main", "HEAD")
    assert not marker.exists()
