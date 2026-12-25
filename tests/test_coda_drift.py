"""GitHub backlog checks with offline issue and PR snapshots."""
from pathlib import Path

import pytest

from tools import coda_drift as d
from tools import queue_issues as q

BODY = """text

## Queue
Remove: ROW-ONE, ROW-TWO (done here)
Add: NEW-ROW, OTHER-ROW (needs first: ROW-ONE)

### NEW-ROW
Read docs/agenti/issue-workflow.md.
Goal.

---
_Generated_
"""


def test_parse_reads_remove_add_and_prompts():
    i = d.parse(BODY)
    assert i["remove"] == ["ROW-ONE", "ROW-TWO"]
    assert i["add"] == ["NEW-ROW", "OTHER-ROW"]
    assert i["prompts"] == {"NEW-ROW"}
    assert d.parse("no section") is None


def pr(n, body, merged=True, title="Task"):
    return {"number": n, "title": title, "body": body, "merged_at": "2026-12-10T00:00:00Z" if merged else None,
            "head": {"ref": "claude/x"}}


def issue(n, title, body="", state="OPEN"):
    return {"number": n, "title": title, "body": body, "state": state}


def test_only_open_tasks_are_actionable_and_their_ids_are_exact():
    queue = q.backlog([
        issue(11, "[Queue] Group", "- [ ] `ROW-ONE` [spec] · **blocked** — needs owner decision: check ROW-TWO\r\n- [x] `ROW-TWO` done"),
        issue(12, "[AUDIT] Single", "- [ ] `EXAMPLE` is part of the description"),
        issue(13, "[OLD] Historical", state="closed"),
        issue(14, "[Queue] Done", "- [ ] `OLD-TASK`", state="CLOSED"),
        issue(15, "Not a queue issue", "- [ ] `FAKE-ID`"),
        dict(issue(16, "[NOT-AN-ISSUE] PR"), pull_request={}),
    ])
    assert queue.active == {"ROW-ONE": 11, "AUDIT": 12}
    assert queue.waiting == {"ROW-ONE"}
    assert queue.known == {"ROW-ONE", "ROW-TWO", "AUDIT", "OLD", "OLD-TASK"}
    assert d.linked(d.parse("Refs #11"), queue) == set()
    assert d.linked(d.parse("Queue IDs: `ROW-ONE`, AUDIT\nRefs #11"), queue) == {"ROW-ONE", "AUDIT"}
    assert d.linked(d.parse("Closes #12"), queue) == {"AUDIT"}
    assert d.findings([pr(5, "Queue IDs: OLD, ROW-TWO")], queue) == []
    assert d.findings([pr(6, "", title="ROW-ONE-EXTRA")], queue) == []
    assert d.findings([pr(7, "", title="ROW-ONE")], queue)
    assert "inactive" in d.findings([pr(8, "Queue IDs: OLD", False)], queue)[0]
    assert "unknown" in d.findings([pr(9, "Queue IDs: NEW-ID", False)], queue)[0]
    assert d.findings([pr(9, "Queue IDs: NEW-ID\nCloses #15", False)], queue) == []      # the PR names an issue (here a plain one): the ID is a label
    assert d.findings([pr(9, "Queue IDs: NEW-ID\nRefs #13")], queue) == []        # a closed issue counts too
    assert "unknown" in d.findings([pr(9, "Queue IDs: NEW-ID\nRefs #999", False)], queue)[0]      # no such issue
    assert "unknown" in d.findings([pr(9, "Queue IDs: NEW-ID\nRefs #16", False)], queue)[0]       # #16 is a pull request
    for example in ("<!--\nRefs #13\n-->", "```\nRefs #13\n```", "~~~\nCloses #13\n~~~", "<!-- Refs #13 -->"):      # an example is no link
        assert "unknown" in d.findings([pr(9, "Queue IDs: NEW-ID\n" + example, False)], queue)[0], example
    assert d.findings([pr(9, "Queue IDs: NEW-ID\n```\nx\n```\nRefs #13")], queue) == []      # a real link after an example still counts
    assert "closure" in d.findings([pr(10, "Closes #11", False)], queue)[0]


def test_a_merged_pr_is_reported_only_when_someone_can_act_on_it():
    queue = q.backlog([issue(11, "[Queue] Group", "- [ ] `ROW-ONE`"), issue(12, "[AUDIT] Single"), issue(15, "Plain issue"), issue(16, "Done", state="CLOSED")])
    assert d.findings([pr(1, "Queue IDs: AUDIT\nRefs #12")], queue) == []                   # partial work, said so
    assert d.findings([pr(1, "Queue IDs: ROW-ONE\nRefs #11")], queue) == []
    assert d.findings([pr(1, "Queue IDs: NEW-ID")], queue) == []                             # nobody edits a merged body
    assert d.findings([pr(1, "Closes #16")], queue) == []
    for n in (12, 15):                                                                      # GitHub did not close it: with or without an ID
        assert d.findings([pr(1, f"Closes #{n}")], queue) == [f"Merged #1 closes #{n}, which is still open: verify and close it"]
    assert d.findings([pr(1, "Closes #12", False)], queue) == []
    assert d.findings([pr(1, "Queue IDs: AUDIT\nRefs #15")], queue) == ["Verify `AUDIT` in #12 after merge #1"]      # the ID and the issue differ


def test_a_closed_group_is_not_a_target_for_closure():
    queue = q.backlog([issue(21, "[Queue] Open", "- [ ] `ROW-A`"), issue(22, "[Queue] Done", "- [ ] `ROW-B`", state="CLOSED")])
    assert d.findings([pr(30, "Closes #22")], queue) == []        # already closed: nothing to verify
    assert "closure" in d.findings([pr(31, "Closes #21")], queue)[0]


def test_warn_on_duplicate_live_ids_empty_groups_and_completed_checklists():
    queue = q.backlog([
        issue(11, "[Queue] Group", "- [ ] `ACTIVE` item"),
        issue(12, "[ACTIVE] Single"),
        issue(13, "[Queue] Malformed", "- [ ] lowercase"),
        issue(14, "[Queue] Done", "- [X] `COMPLETED`"),
    ])
    assert len(queue.warnings) == 3
    assert "Duplicate" in queue.warnings[0]
    assert queue.active == {"ACTIVE": 11}


def test_legacy_queue_sections_match_active_and_historical_issue_ids():
    queue = q.backlog([issue(11, "[ROW-ONE] Task"), issue(12, "[OTHER-ROW] Done", state="CLOSED")])
    out = d.findings([pr(1, BODY)], queue)
    assert any("Verify `ROW-ONE` in #11 after merge #1" in f for f in out)
    assert any("`NEW-ROW`" in f and "prompt in PR" in f for f in out)
    assert len(out) == 2
    assert d.findings([pr(2, BODY, merged=False)], queue) == []
    assert "has no issue" in d.findings([pr(2, BODY, merged=False)], q.Queue())[0]


def test_the_report_is_only_printed(tmp_path, monkeypatch, capsys):
    prs, issues = tmp_path / "prs.json", tmp_path / "issues.json"
    prs.write_text("[]")
    issues.write_text("[]")
    monkeypatch.setattr(d, "gh", lambda *args: pytest.fail(f"wrote or read GitHub: {args}"))
    monkeypatch.setattr("sys.argv", ["coda_drift.py", "--prs-json", str(prs), "--issues-json", str(issues)])
    d.main()
    assert capsys.readouterr().out.strip() == "queue in step"
    wf = (Path(__file__).resolve().parent.parent / ".github" / "workflows" / "coda-drift.yml").read_text(encoding="utf-8")
    assert "issues: read" in wf and "issues: write" not in wf and "GITHUB_STEP_SUMMARY" in wf


def test_task_lists_stop_before_prompt_text_and_paths():
    info = d.parse("Queue IDs: A, `B-1`\n## Queue\nAdd: NEW-JOB: save PNG, SVG and docs/agenti/issue-workflow.md\nRemove: DONE, OTHER (needs ID)")
    assert info["add"] == ["NEW-JOB"]
    assert info["remove"] == ["DONE", "OTHER"]
    assert info["ids"] == ["A", "B-1"]


def test_group_references_need_explicit_ids_and_stale_blockers_are_visible():
    queue = q.backlog([issue(11, "[Queue] Work", "- [ ] `ACTIVE` **blocked** — OLD, ACTIVE")])
    result = d.findings([pr(5, "Refs #11", False)], queue)
    assert any("depends on itself" in line for line in result)
    assert any("prerequisite `OLD`" in line for line in result)
    assert any("without an active ID" in line for line in result)


def test_blockers_are_local_to_their_line():
    queue = q.backlog([
        issue(14, "[ACTIVE] Starter", ""),
        issue(15, "[SINGLE] Waiting", "**Blocked** — ACTIVE\r\n\nMore context."),
        issue(16, "[Queue] Related", "- [ ] `CHILD` Follow-up (blocked by ACTIVE)"),
    ])
    assert queue.dependencies == {"SINGLE": {"ACTIVE"}, "CHILD": {"ACTIVE"}}
    assert not queue.warnings
