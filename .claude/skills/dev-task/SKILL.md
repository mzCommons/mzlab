---
name: dev-task
description: How an mzLab DEV chat starts and finishes one task, from reading AGENTS.md to the ready-for-review PR and the one-line report. Read at the start of every DEV chat.
---
# One DEV chat, one task, one PR

**Start**
1. Read `AGENTS.md` and `docs/agenti/issue-workflow.md`. On start or resume, search GitHub Issues by exact ID in the title and body across all states. Confirm the assigned checklist items, acceptance criteria, blockers, linked PRs and reserved paths. Read what the issue links. Find the docs with `git grep -in -e '<word>' -- docs/agenti/INDICE.md 'docs/agenti/index/*.md'`, then read only that area file (offset/limit).
2. Find code with `python3 tools/indice.py` (writes `docs/agenti/mappa.md`), then `grep -n '<name>' docs/agenti/mappa.md`, or ask the `finder` agent. Respect the never-read list of `AGENTS.md`.
3. For a fresh assignment use `git fetch origin && git switch -c claude/<topic> origin/main` in the assigned checkout. On resume verify the existing branch and head against the handoff. Never work on or push to `main`.

**Work**
- Parity: every function exists in the site (`.wasm` + OPFS) and in the app (native + CLI) with a byte-for-byte parity test, or the PR body states the real technical limit.
- CLI for agents: every function has a CLI route (`--json` with stable keys, distinct exit codes, data on stdout and progress on stderr, `--dry-run` or check where sensible, listed in the agent catalogs; `docs/agenti/cli-agenti.md`).
- English only, no real data (use `tools/dati_sintetici.py`), user-facing text through `lang/` keys, generated files regenerated with their tool, never skip a test.

**Finish**
1. `python3 tools/pre_pr.py` (`--full` forces the browser tests). Changed e2e only: `python3 tools/verifica.py --changed`.
2. Record why a refresh is needed. Use `python3 tools/fondi_main.py` for a verified conflict. Otherwise refresh only if the coordinator confirms GitHub requires an updated branch. Never rebase or force-push.
3. Add one `Queue IDs: TASK-A, TASK-B` line for the assigned work and link its GitHub issue. Use `Refs #NUMBER` for every group and partial delivery. List remaining checks. Use `Closes #NUMBER` only for a fully delivered single-task issue. Send follow-ups to the coordinator for issue reconciliation.
4. Push `claude/<topic>`, open the PR ready for review (not draft) via `gh api` (`POST repos/mzCommons/mzlab/pulls`), filling `.github/pull_request_template.md`. Subscribe to it at once (`subscribe_pr_activity`). Never merge it yourself; after opening it follow the `steward` skill.
5. Report in one line: PR number, head SHA, CI status, what remains.
