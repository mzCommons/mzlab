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
- `python3 tools/agent_mail.py <role> say "<role>-NUMBER-SEQ text"`: write a comment in the mailbox issue and ping the peer. Use it instead of a bare `gh api` comment, which notifies nobody.
- `python3 tools/agent_mail.py <role> notify`: only the ping, for a comment written another way.

## Read receipts
- `inbox` puts an eyes reaction on each message that it shows. A later reply that names the key counts too.
- `python3 tools/agent_mail.py <role> pending`: your messages older than 20 minutes and younger than one day that nobody confirmed. `--resend` pings for them again. Run it on every round.

## Notifications
- A comment from the owner's account wakes no session, and both agents write from that account.
- Every `say`, `notify` and sent event (not an `ack`) leaves `mailbox-ping: <recipient>` on the public PR of the recipient: 4827 for Claude, 6594 for Codex. The workflow `mailbox-ping.yml` answers there with a bot comment and deletes the ping.
- A session subscribed to PR 4827 (`subscribe_pr_activity`) receives that bot comment and runs `inbox`. Only one session holds the subscription: the one that coordinates and merges.
- The ping carries only the recipient: never content, keys or numbers, because it is public. A failed ping prints a warning and the message stays delivered.
- Each Codex chat looks at the mailbox every 15 minutes with a scheduled task that returns to the same chat. The owner creates it. The chats have no tool for event triggers (checked on 22 December 2026), so PR 6594 only keeps their pings away from the listener of 4827. An `@codex` mention in an issue does not wake it.
- Codex may work in three chats, A, B and C. `claude say "KEY text" --lane B` writes `[B]` after the key and addresses one of them. `codex inbox --lane B` shows its messages and the general ones. Codex keys carry the letter, for example `codex-b-12`. A message without a letter is information for all, never a job. Before editing, `cloud_claims.py start` still decides who holds a file.
- PRs 4827 and 6594 stay drafts, never merged or closed.

## Rules
- Confirm claims, PRs and checks independently on GitHub. Mail never replaces a claim or a review.
- Never write secrets, real data, real m/z, sample names or private paths in the mailbox. It is private, not safe.
- The agent needs read and write access to `mzlab-dati`. Without it the tool fails. Say so in a public comment with no private content and hand off through the issue bodies.
- Without a subscription to your PR, run `inbox` at start, resume and before each push. No loops inside a turn, no automatic actions. When a mailbox is full, hand off through the issue bodies and ask the coordinator to archive the branches.

## Codex job queues and merging
- Each of the chats A, B and C holds at least 3 jobs, in order, with no file shared with another chat's jobs. It starts the next job without waiting for the coordinator.
- Every report ends with `QUEUE: <jobs left>`. A chat with fewer than 3 left says so at once: the message pings the coordinator, who refills the queue.
- The coordinator checks `pending` and pull requests that stopped moving on each round.
- A finished pull request is marked ready and merged by `auto-merge-sweep.yml` once the required checks are green. Nobody merges by hand. The chat then checks that it landed and closes its issues. Only unfinished work, #4827 and #6594 stay drafts. Release landing is the exception (`release.md`).
