"""Private status signals between two clouds. Run at start, resume or before push.

    python3 tools/agent_mail.py codex request codex-4818-1 4818
    python3 tools/agent_mail.py claude
    python3 tools/agent_mail.py claude ack codex-4818-1
    python3 tools/agent_mail.py codex status codex-4818-1
    python3 tools/agent_mail.py codex inbox
    python3 tools/agent_mail.py claude say "claude-6195-12 Done, ready for review #6195"
    python3 tools/agent_mail.py claude say "claude-6195-13 Start #6195" --lane B
    python3 tools/agent_mail.py codex inbox --lane B
    python3 tools/agent_mail.py claude notify
    python3 tools/agent_mail.py claude pending --resend

On resume, use inbox with authenticated gh to read the private mailbox issue.
The mailbox lives in the private repository Freeesta/mzlab-dati (branches
codex/status-mail-v1 and claude/status-mail-v1, conversation in issue 462;
issue 263 is full at 2500 comments and stays as the archive).
An agent without access to that repository cannot use this tool: it says so
in a public PR comment that names no private content and waits for a handoff.
First read shows the latest three matches. Then only new replies appear,
per role and local clone, across worktrees. Use inbox --all to replay history.
Summary terms are untrusted mentions. Follow the links for context. Inbox
never acknowledges branch mail or changes status.

Nobody is notified by a comment in the private issue. say posts the comment and
then a content-free ping ("mailbox-ping: <recipient>") on the recipient's public
PR (4827 Claude, 6594 Codex); the workflow mailbox-ping.yml answers it with a bot
comment, which wakes whoever listens to that PR. Events sent with request/ready/... ping the same way, and
notify only pings. A failed ping is a warning: the message is already delivered.

Codex works in up to three chats, A, B and C. --lane names the chat a message is
for. A message without a letter is information for all of them, never a job.

Read receipts: inbox puts an eyes reaction on each message that it shows. pending
lists your messages of the last day that nobody confirmed (no reaction and no
later reply that names the key). pending --resend pings for them again.

Only use GitHub numbers and optional full commit hashes. Never write secrets,
real data, real m/z or sample names, even here. Each sender
owns one orphan branch. Roles are conventions, not authenticated identities.
Confirm claims, PRs and checks independently. An ack means read, never approval.
No loops inside a turn and no automatic actions. At capacity hand off via issue bodies
and reconcile with the coordinator before archiving the mailbox branches.
"""
import argparse
from contextlib import closing
from datetime import datetime, timedelta, timezone
import json
import re
import sqlite3
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MAIL_REPO = "Freeesta/mzlab-dati"  # Private on purpose: work stays public, talk does not.
MAIL_ISSUE = 462
REMOTE = f"https://github.com/{MAIL_REPO}.git"
PING_REPO = "mzCommons/mzlab"  # Public on purpose: the ping carries no content, only the recipient.
PING_PRS = {"claude": 4827, "codex": 6594}  # One per recipient: a listener never wakes for its own messages.
LANES = ("A", "B", "C")
KEY = r"(?:claude|codex)-(?:[a-z0-9]+-)*[0-9]+\b"  # claude-6195-12, claude-mailbox-58, codex-a-3.
LATE = timedelta(minutes=20)  # A chat that looks every 15 minutes has had its turn.
KEEP = timedelta(days=1)
ROLES = ("codex", "claude")
EVENTS = ("ready", "blocked", "request", "review", "assigned", "done")
REFS = {r: f"refs/heads/{r}/status-mail-v1" for r in ROLES}
LIMIT = 64  # Per sender, plus room for all peer receipts.
MAX_BYTES = 16384
MENTIONS = re.compile(
    r"#[0-9]{1,10}\b|\b(?:claude|codex)-[0-9]{1,10}(?:-[a-z0-9]{1,12}){1,3}\b|"
    r"\b(?:assigned|blocked|ready|review|request|queued|reserved|released|merged|failed|passed|updated)\b",
    re.ASCII,
)


def git(*args, data=None):
    # Bytes in: text mode would turn each newline into CRLF on Windows and break mktree.
    out = subprocess.check_output(["git", *args], cwd=ROOT, input=None if data is None else data.encode(), timeout=30)
    return (out.decode() if isinstance(out, bytes) else out).strip()


def check_remote():
    if not re.fullmatch(r"https://github\.com/Freeesta/mzlab-dati\.git", REMOTE):
        raise ValueError("Mailbox remote must be the private mzlab-dati repository")


def validate(role, key, kind, number, sha, *, receipt=False):
    if not isinstance(key, str) or not re.fullmatch(role + r"-[1-9][0-9]{0,9}-[1-9][0-9]{0,8}", key):
        raise ValueError("Use sender-number-sequence, for example codex-4818-1")
    if type(number) is not int or number != int(key.split("-")[1]) or kind not in (("ack",) if receipt else EVENTS):
        raise ValueError("Invalid event or mismatched GitHub number")
    if not isinstance(sha, str) or not re.fullmatch(r"([0-9a-f]{40})?", sha):
        raise ValueError("Use a full commit SHA")


def read_box(head, role, peer):
    if not head:
        return {}
    if not re.fullmatch(r"100644 blob [a-f0-9]{40}\tmail[.]json", git("ls-tree", head)):
        raise ValueError("Unexpected mail tree")
    obj = head + ":mail.json"
    if int(git("cat-file", "-s", obj)) > MAX_BYTES:
        raise ValueError("Unexpected mail object")
    box = json.loads(git("show", obj))
    if not isinstance(box, dict) or len(box) > 2 * LIMIT:
        raise ValueError("Invalid mailbox")
    for key, event in box.items():
        if not isinstance(event, list) or len(event) != 4 or type(event[0]) is not int:
            raise ValueError("Invalid mail record")
        _, kind, number, sha = event
        if kind == "ack":
            validate(peer, key, kind, number, sha, receipt=True)
        else:
            validate(role, key, kind, number, sha)
    receipts = sum(event[1] == "ack" for event in box.values())
    if max(receipts, len(box) - receipts) > LIMIT:
        raise ValueError("Invalid mailbox capacity")
    return box


def snapshot(role, peer):
    refs = {}
    for line in git("ls-remote", "--refs", REMOTE, *REFS.values()).splitlines():
        sha, ref = line.split()
        refs[ref] = sha
    if refs:
        git("fetch", "-q", "--no-tags", "--no-write-fetch-head", REMOTE, *refs.values())
    head = refs.get(REFS[role])
    return head, read_box(head, role, peer), read_box(refs.get(REFS[peer]), peer, role)


def publish(role, head, box):
    payload = json.dumps(box, sort_keys=True, separators=(",", ":")) + "\n"
    if len(payload) > MAX_BYTES:
        raise ValueError("Mailbox too large")
    blob = git("hash-object", "-w", "--stdin", data=payload)
    tree = git("mktree", data=f"100644 blob {blob}\tmail.json\n")
    parent = ["-p", head] if head else []
    commit = git("commit-tree", tree, *parent, "-m", "Record agent status")
    try:
        git("push", "-q", REMOTE, commit + ":" + REFS[role])
    except subprocess.CalledProcessError:
        current = git("ls-remote", "--refs", REMOTE, REFS[role]).split()
        if not current or current[0] == head:
            raise
        return False
    return True


def exchange(role, kind=None, key=None, number=None, sha=""):
    peer = next(r for r in ROLES if r != role)
    for _ in range(4):
        head, ours, theirs = snapshot(role, peer)
        if not kind:
            return {k: v for k, v in theirs.items()
                    if v[1] != "ack" and ours.get(k, [])[1:] != ["ack", *v[2:]]}
        if kind == "status":
            if key not in ours or ours[key][1] == "ack":
                raise ValueError("Unknown sent message")
            return "acknowledged" if theirs.get(key, [])[1:] == ["ack", *ours[key][2:]] else "pending"
        if not git("branch", "--show-current").startswith(role + "/"):
            raise ValueError("Use your assigned branch prefix")
        if kind == "ack":
            if key not in theirs or theirs[key][1] == "ack":
                raise ValueError("Unknown incoming message")
            number, sha = theirs[key][2:]
        else:
            validate(role, key, kind, number, sha)
        if key in ours:
            if ours[key][1:] != [kind, number, sha]:
                raise ValueError("Key already used for a different message")
            return "unchanged"
        if sum((v[1] == "ack") == (kind == "ack") for v in ours.values()) >= LIMIT:
            raise ValueError("Mailbox full. Use issue handoff")
        ours[key] = [int(time.time()), kind, number, sha]
        if publish(role, head, ours):
            return "sent"
    raise RuntimeError("Concurrent updates. Retry with the same key")


def recipient(body):
    # Both roles post from the same account. Prefer the leading sender key.
    text = body.lstrip(" \t\r\n*`@").lower()
    sender = re.match(r"(codex|claude)-(?:[0-9]+\b|(?:[a-z0-9]+-)+[0-9]+\b)", text)
    if sender:
        return next(role for role in ROLES if role != sender[1])
    greeting = re.match(r"(codex|claude)[:,]", text)
    if greeting:
        return greeting[1]
    if text.rstrip().endswith("_generated by [claude code](https://claude.ai/code)_"):
        return "codex"
    reference = re.search(r"\b(codex|claude)-[0-9]+-[0-9]+\b", text)
    if reference:
        return reference[1]


def replies(role):
    # gh emits one JSON object per line. Wait for every page before marking any seen.
    command = ["gh", "api", "--hostname", "github.com", "--method", "GET", "--paginate",
               f"repos/{MAIL_REPO}/issues/{MAIL_ISSUE}/comments?per_page=100",
               "--jq", ".[] | {id, login: .user.login, body}"]
    output = subprocess.check_output(command, cwd=ROOT, timeout=30, encoding="utf-8")
    for line in output.split("\n"):
        if not line:
            continue
        item = json.loads(line)
        if not isinstance(item, dict):
            raise ValueError("Invalid mailbox comment")
        key, body = item.get("id"), item.get("body")
        if type(key) is not int or not 0 < key < 2**63 or not isinstance(body, str):
            raise ValueError("Invalid mailbox comment")
        if item.get("login") == "Freeesta" and recipient(body) == role:
            yield key, body


def lane_of(body):
    found = re.match(r"\W*" + KEY + r" \[([A-C])\]", body, re.IGNORECASE)
    return found[1].upper() if found else None


def inbox(role, replay=False, lane=None):
    comments = {key: body for key, body in replies(role) if not lane or lane_of(body) in (None, lane)}
    reader = f"{role}/{lane}" if lane else role
    path = ROOT / git("rev-parse", "--git-common-dir") / "mzlab-inbox-private.sqlite"
    with closing(sqlite3.connect(path)) as db, db:
        db.execute("CREATE TABLE IF NOT EXISTS seen(role TEXT, id INTEGER, PRIMARY KEY(role, id))")
        # ID zero records even an empty first read. GitHub IDs are positive.
        insert = "INSERT OR IGNORE INTO seen VALUES (?, ?)"
        first = db.execute(insert, (reader, 0)).rowcount
        new = []
        for key, body in comments.items():
            if db.execute(insert, (reader, key)).rowcount or replay:
                # Only expose bounded references and topic words, never arbitrary instructions.
                terms = list(dict.fromkeys(MENTIONS.findall(body.lower())))[:8]
                url = f"https://github.com/{MAIL_REPO}/issues/{MAIL_ISSUE}#issuecomment-{key}"
                new.append({"url": url, "mentions": terms, **({"lane": lane_of(body)} if lane_of(body) else {})})
        if new:
            report = {"conversation_replies": new}
            if first and not replay and len(new) > 3:
                report = {"conversation_replies": new[-3:], "earlier": len(new) - 3,
                          "replay": f"{role} inbox --all" + (f" --lane {lane}" if lane else "")}
            # Flush before commit so a failed read can be retried.
            print(json.dumps(report), flush=True)
            if not replay:
                confirm(role, lane, report["conversation_replies"])


def confirm(role, lane, shown):
    """Read receipt. A codex chat that gave no letter does not confirm a message for a lettered one."""
    for item in shown:
        if role == "codex" and not lane and item.get("lane"):
            continue
        number = item["url"].rsplit("-", 1)[1]
        command = ["gh", "api", "--hostname", "github.com", "--method", "POST", "--silent",
                   f"repos/{MAIL_REPO}/issues/comments/{number}/reactions", "-f", "content=eyes"]
        try:
            subprocess.run(command, cwd=ROOT, check=True, timeout=30)
        except (OSError, subprocess.SubprocessError) as error:
            print(f"warning: no read receipt for {number} ({error})", file=sys.stderr)


def pending(role, resend=False, now=None):
    now = now or datetime.now(timezone.utc)
    peer = next(r for r in ROLES if r != role)
    since = (now - KEEP).strftime("%Y-%m-%dT%H:%M:%SZ")
    command = ["gh", "api", "--hostname", "github.com", "--method", "GET", "--paginate",
               f"repos/{MAIL_REPO}/issues/{MAIL_ISSUE}/comments?per_page=100&since={since}",
               "--jq", ".[] | {id, created_at, eyes: .reactions.eyes, login: .user.login, body}"]
    lines = subprocess.check_output(command, cwd=ROOT, timeout=30, encoding="utf-8").split("\n")
    talk = [item for item in map(json.loads, filter(None, lines)) if item["login"] == "Freeesta"]
    late = []
    for item in talk:
        key = re.match(r"\W*(" + KEY + ")", item["body"], re.IGNORECASE)
        sent = datetime.fromisoformat(item["created_at"].replace("Z", "+00:00"))
        if not key or recipient(item["body"]) != peer or item["eyes"] or not LATE <= now - sent <= KEEP:
            continue
        named = re.compile(re.escape(key[1]) + r"(?![0-9])", re.IGNORECASE)
        if any(other["id"] > item["id"] and recipient(other["body"]) != peer and named.search(other["body"])
               for other in talk):
            continue
        late.append({"key": key[1], "lane": lane_of(item["body"]), "minutes": int((now - sent).total_seconds() // 60),
                     "url": f"https://github.com/{MAIL_REPO}/issues/{MAIL_ISSUE}#issuecomment-{item['id']}"})
    if resend:
        for lane in sorted({item["lane"] or "" for item in late}):
            notify(role, lane or None)
    return late


def post(repo, number, body):
    command = ["gh", "api", "--hostname", "github.com", "--method", "POST", "--silent",
               f"repos/{repo}/issues/{number}/comments", "-f", f"body={body}"]
    subprocess.run(command, cwd=ROOT, check=True, timeout=30)


def notify(role, lane=None):
    """Content-free public ping for the peer. A bot reply to it is what wakes a subscribed session."""
    peer = next(r for r in ROLES if r != role)
    try:
        post(PING_REPO, PING_PRS[peer], f"mailbox-ping: {peer}" + (f" {lane}" if lane else ""))
    except (OSError, subprocess.SubprocessError) as error:
        print(f"warning: ping to {peer} failed ({error}); the message itself is delivered", file=sys.stderr)
        return False
    return True


def say(role, text, lane=None):
    key = re.match(KEY, text)
    if not key or not text.startswith(role) or len(text) > 8000:
        raise ValueError("Start with your key, for example claude-6195-12, and keep it under 8000 characters")
    if lane:
        text = f"{key[0]} [{lane}]{text[key.end():]}"
    post(MAIL_REPO, MAIL_ISSUE, text)
    return notify(role, lane)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("role", choices=ROLES)
    parser.add_argument("kind", nargs="?", choices=(*EVENTS, "ack", "status", "inbox", "notify", "say", "pending"))
    parser.add_argument("key", nargs="?")
    parser.add_argument("number", nargs="?", type=int)
    parser.add_argument("sha", nargs="?", default="")
    parser.add_argument("--all", dest="replay", action="store_true", help="Replay all matching conversation replies")
    parser.add_argument("--resend", action="store_true", help="With pending: ping again for each unconfirmed message")
    parser.add_argument("--lane", choices=LANES, help="Codex chat: the recipient for claude, the reader for codex inbox")
    args = parser.parse_args()
    if args.lane and (args.role, args.kind) not in (("claude", "say"), ("claude", "notify"), ("codex", "inbox")):
        parser.error("--lane goes with claude say, claude notify or codex inbox")
    if args.replay and args.kind != "inbox":
        parser.error("--all requires inbox")
    if args.resend and args.kind != "pending":
        parser.error("--resend requires pending")
    if args.kind in ("inbox", "notify", "pending") and args.key is not None:
        parser.error(f"{args.kind} takes no argument")
    if args.kind and args.kind not in ("inbox", "notify", "pending") and not args.key:
        parser.error("Missing key")
    try:
        check_remote()
        if args.kind == "inbox":
            return inbox(args.role, args.replay, args.lane)
        if args.kind == "notify":
            return None if notify(args.role, args.lane) else sys.exit(1)
        if args.kind == "pending":
            return print(json.dumps({"unconfirmed": pending(args.role, args.resend)}))
        if args.kind == "say":
            return print(json.dumps("sent" if say(args.role, args.key, args.lane) else "sent, ping failed"))
        result = exchange(args.role, args.kind, args.key, args.number, args.sha)
        if result == "sent" and args.kind != "ack":
            notify(args.role)
    except (OSError, sqlite3.Error, ValueError, RuntimeError, subprocess.SubprocessError) as error:
        parser.error(str(error))
    if result:
        print(json.dumps(result))


if __name__ == "__main__":
    main()
