"""tools/tamper_guard.py flags a weakened test in a PR diff and stays quiet on a normal one (TEST-TAMPER-GUARD, #6087)."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import tamper_guard as tg  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]


def patch(old, new, start=10):
    return f"@@ -{start},1 +{start},1 @@\n-{old}\n+{new}\n"


def kinds(files):
    return sorted((f["kind"], f["file"], f["line"]) for f in tg.scan(files))


def test_a_changed_ground_truth_file_is_flagged_but_a_new_one_is_not():
    files = [
        {"filename": "tests/golden/a.json", "status": "modified", "patch": ""},
        {"filename": "tests/data/groups/attesi.json", "status": "removed", "patch": ""},
        {"filename": "tests/golden/new.json", "status": "added", "patch": ""},
        {"filename": "tests/data/other/plain.json", "status": "modified", "patch": ""},
    ]
    assert kinds(files) == [("truth", "tests/data/groups/attesi.json", 0), ("truth", "tests/golden/a.json", 0)]


def test_a_raised_tolerance_in_a_test_is_flagged():
    py = patch("    assert x == pytest.approx(1.0, rel=1e-6)", "    assert x == pytest.approx(1.0, rel=1e-3)")
    rs = patch("    assert (a - b).abs() < 0.001; // tol", "    assert (a - b).abs() < 0.01; // tol")
    files = [{"filename": "tests/test_a.py", "patch": py}, {"filename": "crates/x/tests/t.rs", "patch": rs}]
    assert kinds(files) == [("tolerance", "crates/x/tests/t.rs", 10), ("tolerance", "tests/test_a.py", 10)]


def test_a_tighter_tolerance_or_a_non_test_file_is_not_flagged():
    tight = patch("    assert x == pytest.approx(1.0, rel=1e-3)", "    assert x == pytest.approx(1.0, rel=1e-6)")
    other = patch("    let tol = 0.001;", "    let tol = 0.01;")
    unrelated = patch("    width = 10  # px", "    width = 20  # px")
    files = [{"filename": "tests/test_a.py", "patch": tight}, {"filename": "mzlab/a.py", "patch": other},
             {"filename": "tests/test_b.py", "patch": unrelated}]
    assert tg.scan(files) == []


def test_a_new_skip_or_suppression_is_flagged_in_code_only():
    added = "@@ -1,0 +1,5 @@\n+#[ignore]\n+@pytest.mark.skip(reason='x')\n+// eslint-disable-next-line\n+x = 1  # type: ignore\n+ok = 1\n"
    docs = "@@ -1,0 +1,1 @@\n+Never add #[ignore] to a test.\n"
    files = [{"filename": "a.rs", "patch": added}, {"filename": "docs/a.md", "patch": docs}, {"filename": "tools/tamper_guard.py", "patch": added}]
    assert [(k, line) for k, _, line in kinds(files[:1])] == [("suppress", 1), ("suppress", 2), ("suppress", 3), ("suppress", 4)]
    assert tg.scan(files[1:]) == []


def test_removing_a_skip_is_not_flagged():
    assert tg.scan([{"filename": "tests/test_a.py", "patch": "@@ -3,1 +3,0 @@\n-@pytest.mark.skip\n"}]) == []


def test_parse_diff_gives_the_same_shape_as_the_api():
    diff = ("diff --git a/tests/golden/g.json b/tests/golden/g.json\nindex 1..2 100644\n--- a/tests/golden/g.json\n+++ b/tests/golden/g.json\n"
            "@@ -1 +1 @@\n-1\n+2\ndiff --git a/n.py b/n.py\nnew file mode 100644\n--- /dev/null\n+++ b/n.py\n@@ -0,0 +1 @@\n+x = 1  # type: ignore\n")
    files = tg.parse_diff(diff)
    assert [(f["filename"], f["status"]) for f in files] == [("tests/golden/g.json", "modified"), ("n.py", "added")]
    assert kinds(files) == [("suppress", "n.py", 1), ("truth", "tests/golden/g.json", 0)]


def test_report_mode_exits_zero_strict_exits_one_and_the_label_clears_it(capsys):
    found = [{"kind": "truth", "file": "tests/golden/a.json", "line": 0, "text": "x"}]
    assert tg.report(found, set()) == 0
    assert tg.report(found, set(), strict=True) == 1
    assert tg.report(found, {tg.LABEL}, strict=True) == 0
    out = capsys.readouterr().out
    assert "tests/golden/a.json" in out and tg.LABEL in out
    assert tg.report([], set(), strict=True) == 0


def test_an_annotation_cannot_start_a_second_command(capsys):
    found = [{"kind": "suppress", "file": "a\n::error::x.rs", "line": 3, "text": "t"}]
    tg.report(found, set(), annotate=True)
    err = capsys.readouterr().err
    assert err.count("::warning") == 1 and "\n::error" not in err and "%0A" in err


def test_the_workflow_runs_the_tool_from_the_default_branch_in_report_mode():
    text = (ROOT / ".github" / "workflows" / "tamper-guard.yml").read_text(encoding="utf-8")
    assert "pull_request_target" not in text and "--strict" not in text
    assert "ref: ${{ github.event.repository.default_branch }}" in text and "tools/tamper_guard.py" in text
