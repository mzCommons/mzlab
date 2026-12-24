"""The auto-merge sweep starts pages, test and rust itself: a merge made in the name of GITHUB_TOKEN starts no push run (SWEEP-NO-PUSH-RUNS)."""
from pathlib import Path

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
