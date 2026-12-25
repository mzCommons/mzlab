# Parallel development

One coordinator owns the task list. Use one branch and isolated checkout per worker. Run these commands on the coordinator machine with authenticated GitHub CLI. They never write to GitHub.

1. Run `python3 tools/pr_queue.py report` to see shared files on all open PRs, including drafts and PRs targeting feature branches. Check readiness separately with `python3 tools/state_pr.py`. A shared file may merge cleanly.
2. Before assigning a worker, run `python3 tools/pr_queue.py claim TASK path/to/file path/to/directory --hours 4`. Use a unique task ID and literal repository paths including generated outputs. An overlap with an open PR or live claim stops the assignment. Choose another task or wait. Keep a single owner for shared registries, snapshots and indexes.
3. Give the worker its task ID, allowed paths and targeted tests. Ask it to stop before expanding scope. Before expiry run `python3 tools/pr_queue.py renew TASK --hours 4`. This extends a live reservation atomically. If renewal fails, pause the worker and check the existing lease.
   Keep the claim through review, including for drafts and PRs targeting other branches. Before expiry run `python3 tools/pr_queue.py renew TASK --hold-on-overlap` when an open PR covers any claimed path. Check every reported overlap. The assigned worker may continue review edits within the claim if only its own PR overlaps. For another PR, pause edits until the coordinator resolves ownership.
   Check live leases with `python3 tools/pr_queue.py list`. Release with `python3 tools/pr_queue.py release TASK` after the worker stops and all work is merged into main or discarded. If the lease expires, stop edits. Check for other owners and PRs before assigning work again. An expired claim cannot be renewed.
4. Prioritize green prerequisites, then ready PRs that free the most work. Verify the latest head, checks and review discussions before enabling GitHub auto-merge. Recheck dependent work after merge. Workers never merge.
5. Use `python3 tools/pr_queue.py stats` on demand for the latest 100 PRs and 100 PR workflow runs.

The default SQLite file is in the common Git directory shared by worktrees. Independent clones have separate databases. Keep claims on one coordinator, including for remote workers. Use `--db PATH` before the command to select a persistent local file. Claims are advisory. GitHub reads are snapshots. A later push, an expired lease or a worker outside this process can introduce new overlaps.

## Batch assignment
Put a local JSON object like `{"read":["src/raw"],"export":["src/raw/out"],"labels":["lang"]}` in a file outside the repository. Run `python3 tools/pr_queue.py dispatch /tmp/jobs.json A B` with idle worker IDs. In one transaction it reserves compatible jobs in input order and prints assignments and wait reasons. Here A gets read, B gets labels and export waits. The coordinator starts only the assigned workers. Recover active assignments with `list` after interrupted output. Verify actual worker state separately. The tool spends no model tokens and launches no processes for workers.

## Independent cloud clones

Claude coordinates assignments and is the only agent that merges. Codex, Copilot and others are developers and take one assigned issue at a time.
GitHub Issues is the backlog. The dedicated `agent-claims` branch contains only transient
task IDs, worker names, branch names, paths, expiry and random checkout identifiers.
Never merge, delete, force-push or check out that branch. Keep private data out of it.
A session that may push only to `claude/*` branches writes the second store, `claude/agent-claims`, without any setting: when the push to `agent-claims` is refused, `cloud_claims.py` puts the new claim there. Every session reads both stores, so overlaps are seen across them. A claim is started, renewed and released from a session that may push to the store it lives in.

1. On startup, after compaction and before editing, run `python3 tools/cloud_claims.py list`.
   Match the assignment against the current GitHub issue and check open PRs.
   If a read fails, stop writing. Never infer ownership from a branch prefix.
2. Only the coordinator runs `python3 tools/cloud_claims.py reserve TASK path/to/file --branch claude/topic --owner Claude --hours 4`.
   Include generated files. Check outstanding local claims and other active work first.
   Record the handoff in the issue body. Open PRs of other branches only warn; active reservations of others block. A branch's own PR is ignored. Slots count active tasks, not agents: 36 by default (`MZLAB_CLAIM_SLOTS` changes it), the same limit for every owner, the coordinator included. The last 10 are only for Codex, so open PRs can always be refreshed. Overlapping files stay blocked by their paths; the number only bounds work left half done. One owner may hold several tasks and expired leases free their slot.
3. In a separate checkout on the exact assigned branch run
   `python3 tools/cloud_claims.py start TASK --owner Claude` before editing. Substitute the assigned
   owner exactly. Repeat on resume. A competing checkout or stale write must stop and reread the ledger.
   A checkout ID is a coordination marker, never a credential. Do not copy it to another clone.
4. Set `MZLAB_CLOUD=1` for cloud preflight outside Claude Code Remote. Leave `MZLAB_TASK` unset
   unless using the same local SQLite database. Run `python3 tools/pre_pr.py --fast` before pushing.
   Stop on scope changes. Use one PR, report tests and outstanding checks in its body and leave merges
   to the coordinator. Keep checking PR overlaps even after acquiring a lease.
5. The coordinator runs `python3 tools/cloud_claims.py renew TASK --hours 4` before expiry.
   Expiry stops work and keeps paths blocked pending reconciliation. Check branches, SHA, active
   PRs and unsaved work before `python3 tools/cloud_claims.py release TASK`. A replacement checkout
   needs a fresh assignment. Release any local mirror separately.

Visibility and handoff:
- `list --json` gives one row per claim: owner, state, `stale`, `notes`, `handoff_to`. `status --json` gives the totals: slots, used, free, expired, owners.
- `prune` lists claims whose branch merged; `prune --apply` frees them. `release --branch B` frees a branch without its task ID.
- A worker keeps its lease with `renew` (no task ID), from the clone that started the task.
- `note TASK TEXT` leaves a short hint, never a secret.
- `handoff TASK --owner A --to B` offers a claim; `accept TASK --owner B --branch BRANCH` takes it.
  The new owner starts it again from its own clone and still needs a branch it may push to.
- `python3 tools/claims_mcp.py` serves the same view and the worker actions over stdio MCP (no reserve, release or prune).

Shared files (`SHARED` in `tools/pr_queue.py`: `help_snapshot.txt`, `contract_tests.rs`, `cli-agenti.md`, `cli.md`, `docs/manual/cli/reference.md` and `ref-*.md`, the three `tools/tipi/` type lists, `CHANGELOG.md`, `docs/agenti/wasm-caps-log.md` and `crates/mzlab-core/src/lib.rs`) never block a reservation or a check and an open PR on them is not a warning:
almost every CLI PR adds a line to them in a different place, and a PR that waited for the claim of another stood still for an hour (15 Dec). A PR that edits one still lists it in its own reservation.
A real conflict shows at merge time. `python3 tools/fondi_main.py` regenerates the manual pages (`tools/manual_cli.py`); `help_snapshot.txt` and the other shared files are merged by hand (for the snapshot keep both sides' invocations, then `MZLAB_UPDATE_HELP=1 cargo test -p mzlab-cli every_help_and_usage_error_is_unchanged`). If the snapshot and a manual page conflict together, resolve and stage the snapshot, then run the helper again: it resumes the open merge and regenerates the pages.
The helper stops when a generated file is a link, leaves the checkout, has local edits, or is not a plain file on main. Add a file to `SHARED` only if it is an append-style table or fully generated.

Reservations coordinate cooperating agents. They do not authenticate users or replace GitHub protection.
For local-only work use the SQLite protocol above. Never assume that file is shared between clouds.
