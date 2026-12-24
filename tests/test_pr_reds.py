"""tools/pr_reds.py: causes read from job logs, summary jobs left out, reds shared between pull requests."""
import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import pr_reds  # noqa: E402

T = "2026-01-02T03:04:05.6789012Z "


def check(i, name, conclusion="failure", status="completed"):
    return {"id": i, "name": name, "conclusion": conclusion, "status": status, "html_url": f"https://example.org/{i}"}


@pytest.mark.parametrize("lines, expected", [
    (["FAILED tests/test_a.py::test_one - AssertionError: 5", "FAILED tests/test_a.py::test_one - AssertionError: 5"], ["tests/test_a.py::test_one"]),
    (["test cmd::good ... ok", "test cmd::bad ... FAILED"], ["cmd::bad"]),
    (["FAILED: 2 check(s): e2e_one, e2e_two", "##[error]2 check(s) failed"], ["e2e_one", "e2e_two"]),
    (["   (\"a maker's sample\", 'FAIL wait')", "   ('result', \"FAIL a maker's sample\")"], ["a maker's sample"]),
    (["##[error]Process completed with exit code 1.", "\x1b[31m##[error]the module is 12 bytes"], ["the module is 12 bytes"]),
    (["nothing here"], ["no cause found: open the job log"]),
])
def test_causes_of_each_kind_of_log(lines, expected):
    assert pr_reds.causes("\n".join(T + x for x in lines)) == expected


def test_reds_take_the_latest_run_and_leave_out_the_summaries():
    names = lambda checks: [c["name"] for c in pr_reds.reds(checks)]
    assert names([check(1, "rust-misc-b"), check(2, "rust-ok"), check(3, "javascript", "success")]) == ["rust-misc-b"]
    assert names([check(1, "javascript"), check(2, "javascript", "success")]) == []
    assert names([check(1, "rust-ok")]) == ["rust-ok"]      # nothing else explains it


def test_shared_reds_ignore_numbers_in_sentences_but_not_in_test_names():
    def pr(n, cause):
        return {"number": n, "branch": "claude/x", "running": 0, "reds": [{"job": "j", "url": "", "causes": [cause]}]}
    rows = pr_reds.table([pr(1, "module is 10 bytes"), pr(2, "module is 12 bytes"), pr(3, "test_v1"), pr(4, "test_v2")])
    assert [list(p["reds"][0]["shared_with"].values())[0] for p in rows] == [[2], [1], [], []]


@pytest.fixture
def github(monkeypatch):
    def pull(n, ref):
        return {"number": n, "head": {"ref": ref, "sha": f"sha{n}"}}

    def api(path):
        if "/pulls?" in path:
            return json.dumps([pull(4827, "claude/mail"), pull(1, "claude/a"), pull(2, "codex/b"), pull(3, "claude/c")])
        if "/check-runs" in path:
            n = int(path.split("sha")[1].split("/")[0])
            return json.dumps({"check_runs": [check(n, "pytest-shard", "success" if n == 3 else "failure"), check(n + 10, "later", None, "queued")]})
        return T + "FAILED tests/test_a.py::test_one - x"
    monkeypatch.setattr(pr_reds, "api", api)


def test_command_filters_after_comparing_and_has_exit_codes(github, capsys):
    assert pr_reds.main(["--branch", "codex/", "--json"]) == 1
    rows = json.loads(capsys.readouterr().out)
    assert [r["number"] for r in rows] == [2] and rows[0]["running"] == 1
    assert rows[0]["reds"][0]["shared_with"] == {"tests/test_a.py::test_one": [1]}
    assert pr_reds.main(["3"]) == 0 and "No red check" in capsys.readouterr().out
    assert pr_reds.main(["99"]) == 2 and "99" in capsys.readouterr().err


def test_unreadable_github_is_not_a_green_answer(monkeypatch, capsys):
    def fail(path):
        raise pr_reds.GitHubError("no access")
    monkeypatch.setattr(pr_reds, "api", fail)
    assert pr_reds.main([]) == 2
    out = capsys.readouterr()
    assert out.out == "" and "no access" in out.err
