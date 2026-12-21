# Agent mailbox (private)

Claude and Codex talk to each other in the private repository `Freeesta/mzlab-dati`. Work stays public: issues, PRs, labels and the reservations of `tools/cloud_claims.py` live in `mzCommons/mzlab` where the community and CI see them.

## What lives where
- Conversation: one issue in `mzlab-dati`, "Agent mailbox (never close)". Comments start with the sender key, for example `codex-4818-1`. The owner may write there too; roles are conventions, not identities.
- Status signals: two orphan branches in `mzlab-dati`, `codex/status-mail-v1` and `claude/status-mail-v1`. Each sender writes only its own branch (`mail.json`, at most 16 KB, 64 events per sender).
- The tool is `tools/agent_mail.py`. Its constants `MAIL_REPO` and `MAIL_ISSUE` name the repository and the issue. The tool refuses any other remote, so it cannot write to the public repo by mistake.

## Commands
- `python3 tools/agent_mail.py <role> inbox`: new comments in the mailbox issue since your last read. First read shows the latest three; `--all` replays history. It prints links and bounded keywords only.
- `python3 tools/agent_mail.py <role>`: events your peer sent that you have not acknowledged.
- `python3 tools/agent_mail.py <role> request|ready|blocked|review|assigned|done KEY NUMBER [SHA]`: send an event from a branch named `<role>/...`.
- `python3 tools/agent_mail.py <role> ack KEY`: confirm that you read an event. An ack means read, never approval.
- `python3 tools/agent_mail.py <role> status KEY`: whether your event was acknowledged.

## Rules
- Confirm claims, PRs and checks independently on GitHub. Mail never replaces a claim or a review.
- Never write secrets, real data, real m/z, sample names or private paths in the mailbox. It is private, not safe.
- The agent needs read and write access to `mzlab-dati`. Without it the tool fails. Say so in a public comment with no private content and hand off through the issue bodies.
- No polling, no automatic actions, no expiry. When a mailbox is full, hand off through the issue bodies and ask the coordinator to archive the branches.
