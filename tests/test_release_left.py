"""tools/release_left.py: the P1 fixes of main that a release branch does not hold, each needing a written reason."""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import release_left  # noqa: E402


def pull(n, body, merge="0" * 40):
    return {"number": n, "title": f"Change {n}", "body": body, "merge_commit_sha": merge}


def facts(commits, pulls, issues):
    return {"cut": "c" * 40, "commits": commits, "pulls": pulls, "issues": [{"number": n, "title": f"Defect {n}"} for n in issues]}


def test_picked_reverted_and_absent_fixes():
    moved = "a" * 40
    f = facts(["Fix one (#11)\n", f"A pick with another subject\n\n(cherry picked from commit {moved})", "Fix three (#13)", 'Revert "Fix three (#13)"'],
              [pull(11, "Closes #1"), pull(12, "Closes #2", moved), pull(13, "Closes #3"), pull(14, "## Changelog\nFixed: wrong area\n\nCloses #4"), pull(15, "## Changelog\nFixed: a label")],
              [1, 2, 3, 4])
    res = release_left.look(f, "")
    assert [(e["issue"], e["missing_prs"]) for e in res["issues"]] == [(3, [13]), (4, [14])]
    assert res["undecided"] == [3, 4]
    assert res["issues"][1]["kinds"] == ["Fixed"]
    assert res["other_fixes"] == [{"pr": 15, "title": "Change 15"}]


def test_closing_pr_first_then_refs_and_shared_reason():
    f = facts(["Early pick (#5)"], [pull(21, "Closes #5"), pull(22, "Refs #5"), pull(23, "Refs #6, #7")], [5, 6, 7])
    res = release_left.look(f, "- #6, #7: new function, for the next minor\n")
    assert [e["issue"] for e in res["issues"]] == [5, 6, 7]      # PR 22 is not the fix of 5; PR 21 is
    assert res["issues"][0]["missing_prs"] == [21]
    assert res["issues"][0]["branch_commits"] == ["Early pick (#5)"]
    assert res["undecided"] == [5]


def test_exit_code_and_json(tmp_path, capsys):
    recorded = tmp_path / "facts.json"
    recorded.write_text(json.dumps(facts([], [pull(31, "Fixes #8")], [8])), encoding="utf-8")
    decisions = tmp_path / "left.md"
    args = ["--branch", "release/9.3", "--from-json", str(recorded), "--decisions", str(decisions), "--json"]
    assert release_left.main(args) == 1
    assert json.loads(capsys.readouterr().out)["undecided"] == [8]
    decisions.write_text("- #8: the function is not in this version\n", encoding="utf-8")
    assert release_left.main(args) == 0
    out = json.loads(capsys.readouterr().out)
    assert out["branch"] == "release/9.3" and out["issues"][0]["reason"] == "the function is not in this version"
