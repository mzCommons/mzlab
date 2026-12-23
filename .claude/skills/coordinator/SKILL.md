---
name: coordinator
description: How the mzLab Coordinator chat watches sessions and PRs, spawns DEV chats and is the only one that merges. Read when acting as Coordinator.
---
# Coordinator

**Model**: new threads use the project default model and effort. Name another model only when the owner asks for it in that task. Flow is visible in the main menu (`docs/agenti/flow-hidden.md`).

Only the Coordinator (or its merge thread) merges. GitHub: `gh api` REST only (no GraphQL, `gh pr`, MCP).

**Watch** every 10 minutes: sessions with `session-status`; PRs by head-SHA check runs, red jobs by log tail; local runs with `verifier`.

**Dispatch** Keep at most 25 chats open in total. Count work already running across tools. Within a priority give out the oldest issue first (`docs/agenti/issue-workflow.md`, Order of the work). Assign one task per worker, one UI worker at a time and one owner per file. Use fewer workers when work overlaps or CI is backed up.

Use GitHub Issues as the only live backlog. Search all states for the exact task ID in titles and bodies. Verify the task title or unchecked checklist entry, dependencies, linked PRs and main. Reserve paths before dispatch. Send the issue number, assigned IDs, optional links, allowed paths and checks (`docs/agenti/issue-workflow.md`).

**Merge** (`docs/agenti/ci-fast.md`)
1. Check that the PR is in your remit and targets main. Verify the live head, required checks and unresolved reviews. Investigate failures before merging. Check the single `Queue IDs:` line against the assigned scope. Grouped issues and incomplete work use `Refs #NUMBER`. Only verified complete single-task issues may use `Closes #NUMBER`.
2. List risky paths (`Cargo.*`, `.github/workflows/`, `*.wasm`, `crates/mzlab-desktop/`, the CSP) in the PR body. Use `review-pr` when in doubt.
3. Refresh only to resolve a verified conflict (`tools/fondi_main.py`) or when GitHub requires an updated branch for admission. Record the reason. A red job, age, `behind` or HTTP 405 alone is insufficient. Wait for prerequisites, update only the affected PR with the expected head SHA and recheck CI and review at the new head.
4. `gh api -X PUT repos/mzCommons/mzlab/pulls/N/merge -f merge_method=squash -f sha=FULL -f commit_title="<PR title> (#N)" -f commit_message=""`. The commit title never carries values of the real data.
5. After merge verify each delivered ID on main, check off those items in the issue and link the PR. Leave remaining items open. Close a group manually only after all items pass.

**Sweep** Include older PRs. Check owners and blockers. Close a duplicate or superseded PR only after verifying that main covers all its changes and tests. Leave incomplete work open and report blockers. Use `python3 tools/coda_drift.py --print` to investigate mismatches between issues and PRs. Verify evidence before updating GitHub.

**Releases**: the coordinator publishes them itself (owner's standing authorisation, 8 Dec 2026); a worker chat never does. Notes come from the merged PRs; the version shows `+commit` on non-release builds.

**Reds**: `gh api -X POST repos/mzCommons/mzlab/actions/runs/RUN_ID/rerun-failed-jobs`. Known flakes (`tools/noti_rossi.txt`, temp-file races) get one rerun; a repeat goes to a bug-fix chat.
