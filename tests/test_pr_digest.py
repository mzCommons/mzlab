"""Offline checks for the coordinator's read-only summary."""
import json
from datetime import datetime, timezone
from pathlib import Path

import pytest

from tools import pr_digest as d

NOW = datetime(2026, 12, 13, tzinfo=timezone.utc)


def page(nodes, cursor=None):
    return {"nodes": nodes, "pageInfo": {"hasNextPage": bool(cursor), "endCursor": cursor}}


def pr(number=1):
    checks = {"state": "FAILURE", "contexts": page([{"name": "browser", "conclusion": "FAILURE"}] * 2)}
    return dict(number=number, headRefOid="a" * 40, updatedAt="2026-12-12T00:00:00Z",
                isDraft=False, mergeable="MERGEABLE", mergeStateStatus="BLOCKED", autoMergeRequest=None,
                reviewDecision=None, baseRefName="main", labels=page([]), reviewThreads=page([]),
                commits=page([{"commit": {"oid": "a" * 40, "statusCheckRollup": checks}}]),
                files=page([{"path": "common"}]))


def test_pagination_overlap_and_grouping():
    first = pr()
    first["files"] = page([{"path": "a"}], "files")
    second = pr(2)
    second["mergeable"] = "CONFLICTING"

    def fetch(query, cursor, **args):
        if query == d.MORE:
            assert cursor == "files" and args["number"] == 1
            return {"pullRequest": pr()}
        return {"pullRequests": page([first], "next") if not cursor else page([second])}

    text = "\n".join(d.report(d.load(fetch), NOW))
    assert text.count("conflict") == 1
    assert text.count("(2) #1 #2") == 1
    assert "common" in text and "1 | blocked, idle" in text


def test_changed_head_aborts_mixed_snapshot():
    one = pr()
    one["files"] = page([], "more")
    responses = iter([{"pullRequests": page([one])}, {"pullRequest": {"headRefOid": "other"}}])
    with pytest.raises(RuntimeError, match="changed"):
        d.load(lambda *args, **kwargs: next(responses))


def test_review_signals_and_unknown_head():
    one = pr()
    one.update(headRefOid="different", reviewThreads=page([{"isResolved": False}], "more"),
               labels=page([{"name": "state:handoff"}]), isDraft=True)
    ci, flags, failures = d.signals(one, NOW, 25)
    assert ci == "UNKNOWN" and not failures and "idle" not in flags
    assert {"threads=1", "state:handoff", "draft", "partial-review-data"} <= set(flags)


def test_empty_and_untrusted_text():
    assert "0 open PRs" in next(d.report({}, NOW))
    text = d.literal("a\n" + chr(96) + "|@someone")
    assert "\n" not in text and text.count(chr(96)) == 2


def test_missing_checks_and_truncated_checks():
    one = pr()
    head = one["commits"]["nodes"][0]["commit"]
    head["statusCheckRollup"]["contexts"] = page([{"context": "external", "state": "ERROR"}], "more")
    _, flags, failures = d.signals(one, NOW, 24)
    assert "partial-checks" in flags and failures == {"external"}
    head["statusCheckRollup"] = None
    assert d.signals(one, NOW, 24)[0] == "UNKNOWN"


def test_recovery_instructions_and_read_only_schedule():
    root = Path(__file__).resolve().parents[1]
    for name in (".claude/CLAUDE.md", ".github/copilot-instructions.md"):
        assert "AGENTS.md" in (root / name).read_text(encoding="utf-8")
    for name in ("AGENTS.md", "docs/agenti/agent-workflow.md", "tools/pre_pr.py"):
        body = (root / name).read_text(encoding="utf-8")
        assert "tools/pr_digest.py" in body and "[HANDOFF]" in body
    for name in ("rabbit.py", "agent_merge.py", "pr_digest.py"):
        assert (root / "tools" / name).is_file()
    settings = json.loads((root / ".claude/settings.json").read_text(encoding="utf-8"))
    assert any("compact" in entry.get("matcher", "") and "AGENTS.md" in hook["command"]
               for entry in settings["hooks"]["SessionStart"] for hook in entry["hooks"])
    workflow = (root / ".github/workflows/pr-digest.yml").read_text(encoding="utf-8")
    assert "cron:" in workflow and "python3 tools/pr_digest.py" in workflow
    assert "pull-requests: read" in workflow and "issues: read" in workflow and ": write" not in workflow


def test_local_checkpoint_and_claims(tmp_path, monkeypatch, capsys):
    import sqlite3
    from tools import agent_checkpoint as c

    monkeypatch.setattr(c, "directory", lambda: tmp_path)
    db = tmp_path / "claims.sqlite"
    c.guard(db, None, ["a"])
    with pytest.raises(SystemExit, match="Missing"):
        c.guard(db, "alpha", ["a"])
    with sqlite3.connect(db) as con:
        con.execute("CREATE TABLE claims(task TEXT, paths TEXT, expires INTEGER, worker TEXT)")
        con.executemany("INSERT INTO claims VALUES(?,?,?,NULL)", [
            ("alpha", '["a"]', 4102444800), ("beta", '["b/c"]', 4102444800), ("old", '["d"]', 0)])
    c.guard(db, "alpha", ["a/file"])
    c.guard(db, None, ["abc", "d"])
    for task, path in [(None, "a"), ("alpha", "b"), ("alpha", "aa"), ("old", "d")]:
        with pytest.raises(SystemExit):
            c.guard(db, task, [path])
    info = dict(branch="test", worktree="here", head="abc")
    c.record(info, "started")
    c.record(info, "failed syntax")
    c.record(dict(info, branch="other"), "passed fast")
    c.recent()
    output = capsys.readouterr().out
    assert "started" not in output and "failed syntax" in output and "passed fast" in output


def test_event_report_uses_default_branch():
    workflow = (Path(__file__).resolve().parents[1] / ".github/workflows/pr-digest.yml").read_text()
    for trigger in ("pull_request:", "pull_request_review:", "workflow_run:"):
        assert trigger in workflow
    assert "ref: ${{ github.event.repository.default_branch }}" in workflow


def test_queue_projection_and_duplicate_assignment():
    from tools import queue_status as q

    def change(n, tasks):
        return {"number": n, "body": "## Queue\nRemove: " + tasks}

    def fetch(query, cursor):
        assert query == q.queue_issues.ISSUES
        if not cursor:
            return {"issues": page([{"number": 44, "title": "[ONE-A] Single", "state": "OPEN"}], "more")}
        assert cursor == "more"
        body = "- [ ] `TWO-B`\n- [ ] `THREE-C` **blocked** — ONE-A\n- [ ] `FOUR-D`\n- [ ] `FIVE-E`\n- [ ] `SIX-F` blocked\n- [ ] `SEVEN-G`"
        return {"issues": page([{"number": 45, "title": "[Queue] Tasks", "state": "OPEN", "body": body}])}

    tasks = q.queue(fetch)
    opened = [change(1, "TWO-B, FOUR-D"), {"number": 2, "body": "Queue IDs: TWO-B, SEVEN-G\nRefs #45"}]
    merged = [change(3, "ONE-A, SEVEN-G")]
    assert list(q.view(tasks, opened, merged)) == [
        ("ONE-A", "verify completion", [3]), ("TWO-B", "overlap", [1, 2]),
        ("THREE-C", "review dependency", [3]), ("FOUR-D", "in PR", [1]),
        ("FIVE-E", "unlinked", []), ("SIX-F", "waiting", []), ("SEVEN-G", "overlap", [2, 3])]
    assert "(issue #45) overlap #1 #2" in "\n".join(q.summary(tasks, opened, merged))


def test_stale_check_only_suggests_investigation():
    from tools.agent_checkpoint import recovery
    assert not recovery({"status": "started"}, 1, 3600)
    assert "Verify worker" in recovery({"status": "started"}, 1, 3601)
    assert not recovery({"status": "passed fast"}, 1, 7200)


def test_scope_includes_committed_staged_and_untracked_paths(monkeypatch, tmp_path):
    monkeypatch.delenv("MZLAB_CLOUD", raising=False)
    monkeypatch.delenv("CLAUDE_CODE_REMOTE", raising=False)
    from tools import agent_checkpoint as c

    def fake_git(*args):
        if args[0] == "diff":
            if "--cached" in args:
                return "staged\0"
            return "committed\0" if args[-1] == "head" else "local\0"
        return {"rev-parse": "head", "merge-base": "base", "ls-files": "new\0"}.get(args[0], "")

    seen = []
    monkeypatch.setattr(c, "directory", lambda: tmp_path)
    monkeypatch.setenv("MZLAB_TASK", "my-task")
    monkeypatch.setattr(c, "git", fake_git)
    monkeypatch.setattr(c, "guard", lambda db, task, files: seen.extend(files))
    c.snapshot()
    assert seen == ["committed", "local", "new", "staged"]


def test_dirty_edit_changes_checkpoint(tmp_path, monkeypatch):
    from tools import agent_checkpoint as c
    monkeypatch.setattr(c, "ROOT", tmp_path)
    monkeypatch.setattr(c.subprocess, "check_output", lambda *a, **k: b"patch")
    file = tmp_path / "new"
    file.write_text("before")
    old = c.fingerprint("new\0")
    file.write_text("after")
    assert old != c.fingerprint("new\0")


def test_single_word_id_and_merge_between_reads():
    from tools import queue_status as q

    issue = {"number": 17, "body": "## Queue\nRemove: AUDIT, APP-JOBS"}
    tasks = q.queue_issues.Queue(active={"AUDIT": 33, "APP-JOBS": 34})
    assert list(q.view(tasks, [issue], []))[0] == ("AUDIT", "in PR", [17])
    assert list(q.view(tasks, [issue], [issue])) == [
        ("AUDIT", "verify completion", [17]), ("APP-JOBS", "verify completion", [17])]
