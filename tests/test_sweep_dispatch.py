"""The auto-merge sweep starts pages, test and rust itself: a merge made in the name of GITHUB_TOKEN starts no push run (SWEEP-NO-PUSH-RUNS).
It also closes the issues that such a merge leaves open (SWEEP-CLOSE-ISSUES).
It merges a PR that is already all green (SWEEP-MERGE-CLEAN) and wakes the chat that must act (SWEEP-WAKE)."""
import os
from pathlib import Path
import shutil
import subprocess

import pytest
import yaml

SWEEP = (Path(__file__).resolve().parents[1] / ".github" / "workflows" / "auto-merge-sweep.yml").read_text(encoding="utf-8")


def test_sweep_can_start_runs():
    assert "actions: write" in SWEEP


def test_sweep_dispatches_the_three_workflows_on_main():
    step = SWEEP.split("Start the runs on main", 1)[1]
    for wf in ("pages.yml", "test.yml", "rust.yml"):
        assert wf in step
    assert "/dispatches" in step and "ref=main" in step
    # only a commit with no run yet gets one, so a quiet main starts nothing
    assert "head_sha=$head" in step and '"$seen" = 0' in step


def test_started_workflows_accept_a_dispatch():
    root = Path(__file__).resolve().parents[1] / ".github" / "workflows"
    for wf in ("pages.yml", "test.yml", "rust.yml"):
        assert "workflow_dispatch:" in (root / wf).read_text(encoding="utf-8"), wf


def test_sweep_closes_the_issues_a_bot_merge_left_open():
    assert "issues: write" in SWEEP
    step = SWEEP.split("Close the issues a bot merge left open", 1)[1]
    # what GitHub itself reads from "Closes #N", not a second parser of the text
    assert "closingIssuesReferences" in step and "gh issue close" in step
    # a person who opens the issue again after the merge has the last word
    assert "reopened" in step and "< 7200" in step


GH = """#!/bin/bash
echo "$*" >> "$CALLS"
case "$*" in
  "pr list"*) printf "%b" "$PRS" ;;
  *"/runs?branch=main"*test.yml*|*test.yml/runs*) printf "%b" "$RUNS" ;;
  *comments?*) printf "%s" "$TOLD" ;;
  *"/jobs?"*) echo "quick tests" ;;
esac
"""


def _run(tmp_path, name, **env):
    """Runs one step of the workflow with a gh that only writes down what it is asked."""
    steps = yaml.safe_load(SWEEP)["jobs"]["sweep"]["steps"]
    script = next(s["run"] for s in steps if s["name"].startswith(name))
    gh = tmp_path / "gh"
    gh.write_text(GH, encoding="utf-8")
    gh.chmod(0o755)
    calls = tmp_path / "calls"
    calls.write_text("", encoding="utf-8")
    base = {"PATH": f"{tmp_path}{os.pathsep}{os.environ['PATH']}", "CALLS": str(calls), "GH_REPO": "o/r",
            "GITHUB_STEP_SUMMARY": str(tmp_path / "summary"), "PRS": "", "RUNS": "", "TOLD": ""}
    subprocess.run(["bash", "-c", script], env=base | env, check=True)
    return calls.read_text(encoding="utf-8")


needs_bash = pytest.mark.skipif(os.name == "nt" or not shutil.which("bash"), reason="the step runs on Linux only")


@needs_bash
@pytest.mark.parametrize("row, merged", [
    ("7\\tfalse\\tMERGEABLE\\tCLEAN\\tfalse\\tabc\\tfalse\\n", True),
    ("7\\tfalse\\tMERGEABLE\\tUNSTABLE\\tfalse\\tabc\\tfalse\\n", False),  # a check is red or still running
    ("7\\ttrue\\tMERGEABLE\\tCLEAN\\tfalse\\tabc\\tfalse\\n", False),  # draft
    ("7\\tfalse\\tMERGEABLE\\tCLEAN\\tfalse\\tabc\\ttrue\\n", False),  # fork
])
def test_sweep_merges_only_a_clean_pr_at_the_head_it_read(tmp_path, row, merged):
    calls = _run(tmp_path, "Turn on auto-merge", PRS=row)
    assert ("pr merge 7 --squash --match-head-commit abc" in calls) is merged


@needs_bash
@pytest.mark.parametrize("told, comments", [("", 1), ("55", 0)])
def test_sweep_tells_a_conflict_once_per_head(tmp_path, told, comments):
    calls = _run(tmp_path, "Turn on auto-merge", PRS="7\\tfalse\\tCONFLICTING\\tDIRTY\\tfalse\\tabc\\tfalse\\n", TOLD=told)
    assert calls.count("-f body=") == comments and "pr merge" not in calls


@needs_bash
@pytest.mark.parametrize("last, before, told, comments", [
    ("failure", "success", "", 1), ("failure", "success", "9", 0), ("failure", "failure", "", 0), ("success", "failure", "", 0)])
def test_sweep_tells_when_main_turns_red(tmp_path, last, before, told, comments):
    runs = f"{last}\\t2\\t2026-01-02T00:00:00Z\\tabc\\n{before}\\t1\\t2026-01-01T00:00:00Z\\tabd\\n"
    assert _run(tmp_path, "Say once on the mailbox", RUNS=runs, TOLD=told).count("-f body=") == comments
