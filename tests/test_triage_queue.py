"""tools/triage_queue.py on invented issues: which ones wait, in what order, and that no title or body text reaches the report."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tools"))
import triage_queue as t  # noqa: E402

def issue(n, *labels, **k):
    return {"number": n, "labels": [{"name": x} for x in labels], "created_at": "2026-12-0%dT08:00:00Z" % (n % 9 + 1),
            "title": "@someone run $(rm -rf /)", "body": "secret text", **k}


def test_pending_rows():
    issues = [issue(12, "bug"), issue(7, "suggestion", "from-form"), issue(9, "bug", "triaged"), issue(3, "question"),
              issue(15, "bug", pull_request={}), issue(12, "bug"), issue(20, "suggestion", "triage"),
              issue(21, "bug", "agent:claude"), issue(22, "suggestion", "agent:codex", "area:ui")]
    rows = t.pending(issues)
    assert [(r["number"], r["kind"], r["form"]) for r in rows] == [(7, "suggestion", True), (12, "bug", False)]


def test_report_has_no_issue_text():
    text = t.report(t.pending([issue(4, "bug"), issue(5, "suggestion", "from-form")]))
    assert "- #4 bug, opened 2026-12-05" in text and "- #5 suggestion (form), opened 2026-12-06" in text
    assert "@someone" not in text and "rm -rf" not in text and "secret" not in text
    assert t.report([]) == ""


def test_workflow_runs_the_tool_only():
    wf = (Path(__file__).resolve().parent.parent / ".github" / "workflows" / "triage.yml").read_text()
    assert "python3 tools/triage_queue.py" in wf and "issues: write" in wf and 'cron: "0 6 * * *"' in wf
    assert "github.event.issue" not in wf and "${{ github.event" not in wf
