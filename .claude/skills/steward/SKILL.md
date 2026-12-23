---
name: steward
description: mzLab rules for taking your own PR to green CI (reds, conflicts, reviews) and reporting to the Coordinator. Read when events arrive on an open PR opened by this chat.
---
# Taking an mzLab PR to green

The Coordinator merges the PR, never the chat that wrote it. The chat takes it to green and says so once.

0. **Alert**: right after opening the PR call `subscribe_pr_activity` for it, and again on resume. Each red check then wakes the chat within seconds. Without that tool run `python3 tools/pr_reds.py NUMBER` on every round.
1. **Red CI**: act on the first red, do not wait for the end of the run. `python3 tools/pr_reds.py NUMBER` names the failed test and the other PRs with the same one.
   - Only on this PR: read the job's log tail, reproduce, prepare the fix. Before the push look at the other checks of the same run, because each push restarts them all: one `python3 tools/pre_pr.py`, one push with every fix.
   - Shared with other PRs, on main, a known flake (`tools/noti_rossi.txt`, temp-file races) or outside the PR's area: do not fix it here. Search the open issues for the test name. If one exists, wait for its PR. If none does, send the Coordinator one line (job, test, why not yours): one chat fixes it for all.
2. **Conflict with main**: only then `python3 tools/fondi_main.py` (merge, never rebase or force-push); generated files are regenerated with their tool, never by hand. A clean PR is not updated with main.
3. **Reviews**: fix small, local requests; big ones (API, formats, several files) go to the Coordinator with your proposal.
4. **Communication**: no GitHub comments, except to ask another agent for a handoff (`AGENTS.md`); everything goes to the Coordinator: the thread reply in a project, else `send_message` to the session named in the prompt. At green CI send ONE message: `PR #n · 40-char SHA · CI green · what remains`. A real blocker is one line with two options, then you continue with something else.
5. **Never**: merge, enable auto-merge unless the prompt says so, push to main, skip or quarantine a test, empty commits, ask the owner.
6. **After the merge**: the next PR starts from a new branch from `origin/main`. If the context exceeds 200k tokens, send the hand-over block (at most 15 lines) and stop.
