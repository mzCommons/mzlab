# Agent workflow

The coordinator takes only the PRs assigned by the owner. Keep a separate list of PR numbers for each coordinator. An overlap report never transfers ownership. Reserve shared paths before dispatch and retain them through review until work stops and is merged or discarded. Include generated files. For new area guides use a separate index row per guide.

Each worker gets one checkout, one task and its acceptance tests. Report the PR number, exact head, checks and remaining decisions. Read only failed job summaries and the relevant review threads. Fix common causes once. Group related fixes into one push and let incremental review run.

Before marking any PR that changes the page layout ready for review, run the full browser suite with `python3 tools/verifica.py` on the proposed head. Report the head, results and any failures or unverified cases. Changed tests, smoke checks and the cloud preflight alone do not satisfy this rule.

## Merge order

1. Check prerequisites first, then independent green changes. For overlapping branches admit only one at a time. Reconsider the next head after the earlier merge.
2. Run `gh pr view NUMBER --json baseRefName,headRefOid,isDraft,mergeable,reviewDecision` and `gh pr checks NUMBER`. In the cloud `gh pr` is refused: use `gh api repos/mzCommons/mzlab/pulls/NUMBER` and `gh api 'repos/mzCommons/mzlab/commits/SHA/check-runs?per_page=100'`. Read outstanding discussions. Require main as base, a ready PR, a reviewed head and no known failures. Defer pending reviews and investigate failures.
3. For an authorized PR use `gh pr merge NUMBER --auto --squash --match-head-commit SHA` with the reviewed SHA. GitHub waits for mandatory checks. Optional jobs and comment resolution may fall outside branch protection. Verify those separately. A new push requires another review. The head match guards the request, not future changes.
4. Confirm the merge before starting dependent tasks. Never bypass checks. Use GitHub notifications instead of repeated polling.

The workflow `auto-merge-sweep.yml` turns on auto-merge for each open PR that is not a draft and has no conflict, so step 3 is needed only when the sweep has not reached a PR. It merges a PR that is already all green, where GitHub refuses auto-merge (one that changes a workflow file needs a user token), and leaves forks to a person. A PR that must wait for another one stays a draft. Independent PRs can finish in either order.
Nobody polls for conflicts or for a red `main`: the sweep writes one comment on a PR in conflict (once per head) and one on the mailbox PR 4827 when `main` goes from green to red.
**Together with the main of now (`union.yml`, `tools/ci_union.py`).** Two pull requests can be green alone and red together. When every other required check is green, the workflow merges up to 8 ready pull requests with the current `main`, runs the quick checks on the result (size limits, types, quick tests, clippy and compile, the size of the CLI, MCP and assistant catalogs, the caps of the engine and libraries `.wasm`, about 7 min) and writes the commit status `union`. Auto-merge waits for it while `union` is a required check of main.

A red batch is split in halves; the pull request that is red alone gets a red status and one comment. Its owner merges `main` in and fixes it. A red one is tried again when main has moved.
- Trial that writes nothing on GitHub: `gh api -X POST repos/mzCommons/mzlab/actions/workflows/union.yml/dispatches -f ref=main -f 'inputs[prs]=12 34'`.
- To turn it off, take `union` out of the required checks of main (repository rule set): an owner or the coordinator does it. If the workflow itself is broken nothing merges until then.
- GitHub's merge queue is not used: the auto-merge of the sweep is made with GITHUB_TOKEN, and a merge group queued that way is reported to start no run.

For a dependency chain run `python3 tools/agent_merge.py NUMBER:SHA NUMBER:SHA` with full reviewed head SHAs in order. The default is a dry run. Add `--apply` to admit the first unmerged head when eligible. A closed or changed prerequisite stops the queue. The coordinator invokes it again on a merge notification. It never schedules itself, discovers unrelated PRs or bypasses required checks. Keep independent chains separate. A pending optional job does not block GitHub auto-merge; each job that can hide a defect is read by a required one (`ci-selection.md`).

When GitHub refuses a green head because it needs an update, wait for the preceding merge. Refresh only that PR with `gh api -X PUT repos/mzCommons/mzlab/pulls/NUMBER/update-branch -f expected_head_sha=SHA`. Read the new head and review again. Record the reason. For an admitted PR, first confirm GitHub requires a refresh to progress. Do not refresh every open branch. Coordinate against retargeting as well. GitHub allows a head condition but provides no atomic base name condition on this request.

## Red checks

The chat that opened a PR owns its reds and starts at the first one. It subscribes to the PR when it opens it (`subscribe_pr_activity`), so a red check wakes it within seconds. An agent without that tool runs `python3 tools/pr_reds.py --branch codex/` on every round.

`tools/pr_reds.py` lists each red job, the failed test and the other open PRs with the same red (`--json` for agents; exit 0 none, 1 some, 2 GitHub not readable). A red only on this PR is fixed there: collect the reds of the whole run, then push once. A red shared with other PRs or with main is fixed once, by one chat, under the issue that names the test. The other PRs wait and take main once after that merge, because a rerun keeps the old base.

## Daily triage and handoff

Open Actions → PR digest → latest successful run → Summary, or run `python3 tools/pr_digest.py --idle-hours 24` locally with authenticated gh. The scheduled report runs at 06:17 UTC and can also be started manually. It reads GitHub metadata only. It never starts an agent, changes a PR or grants merge permission.

Check repeated job names first. Compare failure details and the main branch before making a shared fix. Shared paths are a reason to coordinate, not proof of a conflict. An idle PR may be waiting for review. Activity from a bot can reset the timer. A missing or partial result needs direct inspection. The rollup includes optional checks and cannot replace the merge gate.

Before pausing, save a checkpoint. Record the following in the coordinator's task log or an authorized PR description. Never include private data. If already available, labels `state:handoff`, `state:needs-human` and `risk:high` bring the item to the top of the report.

```text
[HANDOFF]
Issue number and assigned task IDs
PR and exact head SHA
Owner and reserved paths
Completed changes and tests
Failing job or remaining decision
Next safe action
[/HANDOFF]
```

The coordinator confirms the previous worker stopped, compares the current head with the checkpoint and transfers ownership explicitly. A replacement worker must reconcile newer commits before editing. Missing activity alone never transfers ownership.

## Local recovery and reservations

Run `python3 tools/agent_checkpoint.py` for the ten latest local pre-PR records across linked worktrees. Each run replaces the previous record for that branch and worktree. A started record without a result requires investigation. Compare the recorded head, task and dirty flag with the live checkout. Files may change even while the dirty flag stays true. Never treat a local record as merge approval. Keep the handoff above for other clones and machines.

When using local reservations, export MZLAB_TASK with the exact reserved task ID for the worker session. For a custom shared SQLite path also set MZLAB_CLAIMS_DB to that absolute path. The default is mzlab-claims.sqlite in the common Git directory. Before and after pre-PR checks, an assigned task must have an active claim covering its changes. Other active claims block overlapping paths even for unassigned work. Without a task or database, ordinary checks continue. These checks coordinate cooperating workers on one filesystem.

PR changes, submitted or dismissed reviews and completion of the test workflow also refresh the digest using the default branch. Concurrent events may be coalesced. The daily run covers missed updates.

## Recover an assignment

[GitHub Issues](https://github.com/mzCommons/mzlab/issues) is the only live backlog. On resume search open and closed issues by exact ID in title and body. Confirm the ID in the issue title or group checklist. Check the current owner, unchecked items, blockers, linked PRs, main and file claims against the handoff. The issue supplies the specification. Follow `docs/agenti/issue-workflow.md`.

Group tasks in one PR only when scope, owner and verification fit. One `Queue IDs:` line lists the exact IDs in scope. Use `Refs #NUMBER` for groups or partial work. Only a fully delivered single-task issue may use `Closes #NUMBER`. Verify on main after merge and link the PR to completed items. Keep open items unchecked. Close a group manually after checking every item.

Use `python3 tools/coda_drift.py --print` to compare issue and PR evidence. Recheck ambiguous matches directly. If a local check has no result for an hour, the checkpoint reader flags it for investigation. Verify the worker stopped, inspect the worktree and compare the live PR head with the handoff before resuming. Uncommitted files remain local.
