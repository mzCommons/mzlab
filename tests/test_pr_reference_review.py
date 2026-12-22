"""tools/pr_reference_review.py: who counts as an independent reviewer, stale approvals, the posted status and the trusted workflow (#6071)."""
import json
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import pr_reference_review as rr  # noqa: E402
import reference_diff as rd  # noqa: E402

HEAD, OLD = "a" * 40, "b" * 40
WORKFLOW = ROOT / ".github" / "workflows" / "reference-review.yml"


def pr(author="writer", body="", number=7, sha=HEAD, base="main", state="open"):
    return {"number": number, "state": state, "body": body, "user": {"login": author}, "head": {"sha": sha},
            "base": {"ref": base, "repo": {"default_branch": "main"}}}


def rep(sensitive=1, text=True):
    return {"summary": {"sensitive": sensitive}, "requirements": [{"field": "Rationale", "required": True, "met": text}]}


def review(who="second", state="APPROVED", commit=HEAD, kind="User", assoc="MEMBER"):
    return {"user": {"login": who, "type": kind}, "state": state, "commit_id": commit, "author_association": assoc}


def commit(author="writer", committer="web-flow"):
    return {"author": {"login": author}, "committer": {"login": committer}}


def state(reviews, r=None, commits=None):
    return rr.decide(r or rep(), pr(), [commit()] if commits is None else commits, reviews)["state"]


def test_a_change_with_no_sensitive_finding_needs_no_review():
    assert state([], rep(sensitive=0, text=False)) == "not_needed"


def test_an_independent_approval_on_the_current_head_is_met():
    d = rr.decide(rep(), pr(), [commit()], [review()])
    assert d["met"] and d["state"] == "approved" and d["reviewers"] == [{"login": "second", "state": "APPROVED", "commit": HEAD}]


@pytest.mark.parametrize("r", [
    review(who="Writer"),                                 # the PR author, in any letter case
    review(kind="Bot"),
    review(assoc="CONTRIBUTOR"), review(assoc="NONE"),
    review(state="COMMENTED"), review(state="PENDING"),
])
def test_a_review_that_is_not_an_independent_approval_does_not_count(r):
    assert state([r]) == "review_missing"


def test_who_wrote_or_committed_a_commit_is_not_independent():
    assert state([review()], commits=[commit(author="second")]) == "review_missing"
    assert state([review()], commits=[commit(committer="second")]) == "review_missing"
    assert state([review()], commits=[{"author": None, "committer": None}]) == "approved"
    assert state([review()], commits=[commit()] * rr.MAX_COMMITS) == "authors_unknown"


def test_an_approval_of_an_older_head_is_stale_until_given_again():
    assert state([review(commit=OLD)]) == "review_stale"
    assert state([review(commit=OLD), review(state="COMMENTED")]) == "review_stale"
    assert state([review(commit=OLD), review()]) == "approved"


def test_the_last_decision_of_each_reviewer_counts():
    assert state([review(), review(state="DISMISSED")]) == "review_missing"
    assert state([review(), review(who="third", state="CHANGES_REQUESTED", commit=OLD)]) == "changes_requested"
    assert state([review(state="CHANGES_REQUESTED"), review()]) == "approved"


def test_an_approval_does_not_replace_the_missing_text():
    assert state([review()], rep(text=False)) == "text_missing"


def test_the_status_is_red_only_when_enforced_and_always_says_what_is_missing():
    bad = {"met": False, "state": "review_stale", "report": rep(3)}
    good = {"met": True, "state": "approved", "report": rep()}
    assert rr.status([good, bad], True)[0] == "failure"
    s, text = rr.status([good, bad], False)
    assert s == "success" and "Report only" in text and "NOT MET, 3 sensitive" in text
    assert rr.status([good], True)[0] == "success"
    assert all(len(rr.status([{"met": False, "state": k, "report": rep(9999)}], False)[1]) < rr.MAX_DESCRIPTION for k in rr.SAY)


def test_only_open_prs_to_the_default_branch_with_that_head_are_judged(monkeypatch):
    listed = [pr(number=1), pr(number=2, sha=OLD), pr(number=3, base="other")]
    monkeypatch.setattr(rr, "api", lambda path, *f: listed if "/pulls?" in path else pr(number=9, state="closed"))
    assert [p["number"] for p in rr.find_prs("o/n", sha=HEAD)] == [1]
    assert rr.find_prs("o/n", number=9) == []


def git(cwd, *args):
    return subprocess.run(["git", "-C", str(cwd), "-c", "user.name=t", "-c", "user.email=t@example.org", *args],
                          check=True, capture_output=True, text=True).stdout.strip()


@pytest.fixture
def origin(tmp_path, monkeypatch):
    """A synthetic repository whose head edits a golden file and the reviewed tool itself: (path, base, head)."""
    monkeypatch.setenv("GIT_ALLOW_PROTOCOL", "file")          # git refuses to fetch a missing blob over file:// by default
    repo = tmp_path / "origin"
    (repo / "tests/golden").mkdir(parents=True)
    (repo / "tools").mkdir()
    git(tmp_path, "init", "-q", "-b", "main", str(repo))
    git(repo, "config", "uploadpack.allowAnySHA1InWant", "true")
    git(repo, "config", "uploadpack.allowFilter", "true")
    (repo / "tests/golden/a.json").write_text('{"area": 10.0}\n')
    git(repo, "add", "-A")
    git(repo, "commit", "-qm", "base")
    base = git(repo, "rev-parse", "HEAD")
    (repo / "tests/golden/a.json").write_text('{"area": 12.0, "note": "```\\n::error::x"}\n')
    (repo / "tools/pr_reference_review.py").write_text(f"open({str(tmp_path / 'ran')!r}, 'w')\n")
    git(repo, "add", "-A")
    git(repo, "commit", "-qm", "head")
    return repo, base, git(repo, "rev-parse", "HEAD")


def test_the_report_comes_from_two_fetched_commits_and_runs_nothing(origin, tmp_path):
    repo, base, head = origin
    r = rr.fetch_report(f"file://{repo}", base, head, "")
    assert r["summary"]["by_kind"] == {"changed_value": 1, "guard_changed": 1}
    assert not (tmp_path / "ran").exists()


def test_a_blob_that_cannot_be_fetched_is_an_error_not_a_quiet_pass(origin, tmp_path):
    repo, _, head = origin
    partial = tmp_path / "partial"
    git(tmp_path, "init", "-q", "--bare", str(partial))
    git(partial, "remote", "add", "origin", f"file://{repo}")
    git(partial, "fetch", "-q", "--depth", "1", "--filter=blob:none", "origin", head)
    repo.rename(tmp_path / "gone")                               # the server stops answering before the blob is read
    with pytest.raises(rd.GitError):
        rd.read_blob(partial, head, "tests/golden/a.json")
    assert rd.read_blob(partial, head, "tests/golden/absent.json") is None


def test_cli_posts_on_the_judged_head_and_keeps_pr_content_out_of_the_log(origin, tmp_path, monkeypatch, capsys):
    repo, base, head = origin
    body = "Rationale: the window is now wider\nIndependent reference: hand calculation in notes\n"
    posted = []

    def api(path, *fields):
        if "/statuses/" in path:
            posted.append((path, fields))
            return {}
        if "/compare/" in path:
            return {"merge_base_commit": {"sha": base}}
        return [commit()] if "/commits" in path else [review(commit=base)] if "/reviews" in path else [pr(sha=head, body=body)]

    fetch = rr.fetch_report
    monkeypatch.setattr(rr, "api", api)
    monkeypatch.setattr(rr, "fetch_report", lambda url, *a: fetch(f"file://{repo}", *a))
    out = tmp_path / "summary.md"
    args = ["--repo", "o/n", "--sha", head, "--post", "--summary", str(out)]
    assert rr.main(args + ["--enforce"]) == rr.EXIT_UNMET
    assert posted[0][0] == f"repos/o/n/statuses/{head}" and "state=failure" in posted[0][1]
    log = capsys.readouterr().out
    assert "review_stale" in log and "::error::" not in log
    assert "\n````text\n" in out.read_text()
    assert rr.main(args + ["--report-only"]) == 0 and "state=success" in posted[1][1]
    capsys.readouterr()
    assert rr.main(["--repo", "o/n", "--sha", head, "--json"]) == rr.EXIT_UNMET and len(posted) == 2
    d = json.loads(capsys.readouterr().out)
    assert d["format"] == "reference-review/1" and list(d["results"][0]) == ["pr", "head", "state", "met", "reviewers", "report"]


def test_an_api_error_posts_nothing_and_exits_2(monkeypatch, capsys):
    def api(path, *fields):
        raise rr.ApiError("boom")
    monkeypatch.setattr(rr, "api", api)
    assert rr.main(["--repo", "o/n", "--sha", HEAD, "--post"]) == rr.EXIT_ERROR
    assert "boom" in capsys.readouterr().err


def test_there_is_no_waiver_and_the_check_guards_itself():
    src = Path(rr.__file__).read_text(encoding="utf-8")
    assert "--label" not in src and "--waive" not in src and "labels" not in src
    for path in ("tools/pr_reference_review.py", "tests/test_pr_reference_review.py", ".github/workflows/reference-review.yml"):
        assert rd.match(path, rd.GUARD)


def test_the_workflow_is_trusted():
    text = WORKFLOW.read_text(encoding="utf-8")
    on = text.split("\non:\n")[1].split("\npermissions:")[0]
    assert on.split()[0] == "workflow_run:" and "pull_request" not in on
    assert "ref: ${{ github.event.repository.default_branch }}" in text and "persist-credentials: false" in text
    perms = text.split("\npermissions:\n")[1].split("\n\n")[0]
    assert [p for p in perms.splitlines() if "write" in p] == ["  statuses: write"]
    names = {f.read_text(encoding="utf-8").split("\n", 1)[0].removeprefix("name: ") for f in WORKFLOW.parent.glob("*.yml")}
    assert {"PR digest", "PR issue link"} <= names            # renaming one would silence this check
