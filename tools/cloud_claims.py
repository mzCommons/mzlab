"""Cross-clone leases. Only the coordinator assigns/releases. Workers start on the assigned branch.
`note TASK TEXT` leaves a short handoff note on a claim; `handoff TASK --owner A --to B` offers it and `accept TASK --owner B [--branch B]` takes it (--branch refuses a replaced claim) (the new owner starts it again from its own clone).
`prune` drops claims whose branch merged after the claim was made (lists only; --apply deletes; expired claims keep their path hold); `release --branch B` frees a branch without its task ID."""
import argparse
from collections import Counter
from datetime import datetime
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import time
import uuid
from urllib.parse import quote

import pr_queue

# Two stores of the same claims. Sessions that may push only to claude/* branches write the second one; everybody reads both.
STORES = ("refs/heads/agent-claims", "refs/heads/claude/agent-claims")
ROOT = Path(__file__).resolve().parents[1]
NOTE_MAX, NOTES_KEPT = 280, 5  # a note is a hint for the next owner, not a log
DEFAULT_SLOTS = 36  # active tasks; MZLAB_CLAIM_SLOTS overrides
CODEX_RESERVED = 10  # of those, slots only Codex may take, so open PRs can always be refreshed


def coordinator():
    """The coordinator owner name. Default Claude; MZLAB_COORDINATOR overrides it."""
    return os.environ.get("MZLAB_COORDINATOR", "Claude")


def git(*args, data=None):
    # Bytes in: text mode would turn each newline into CRLF on Windows and break mktree.
    out = subprocess.check_output(["git", *args], cwd=ROOT, input=None if data is None else data.encode())
    return (out.decode() if isinstance(out, bytes) else out).strip()


def stores():
    """The store refs, the preferred writable one first (MZLAB_CLAIMS_REF picks it)."""
    first = os.environ.get("MZLAB_CLAIMS_REF") or STORES[0]
    if not first.startswith("refs/"):
        first = "refs/heads/" + first  # one canonical name per branch
    return [first] + [r for r in STORES if r != first]


def _tracking(ref):
    return "refs/remotes/origin/claims/" + ref.removeprefix("refs/heads/")


def read():
    """(heads, claims): heads maps each store ref to its commit; each claim carries `_store`, the store it lives in."""
    heads, claims = {}, {}
    for i, ref in enumerate(stores()):
        done = subprocess.run(["git", "fetch", "--quiet", "--no-tags", "--no-write-fetch-head", "origin", f"+{ref}:{_tracking(ref)}"], cwd=ROOT, capture_output=True, text=True, env={**os.environ, "LC_ALL": "C"})
        if done.returncode:
            # Only a ref that is confirmed absent may be skipped; any other failure hides claims.
            if "couldn't find remote ref" in done.stderr and (i > 0 or len(stores()) > 1):
                continue
            raise subprocess.CalledProcessError(done.returncode, "git fetch", done.stdout, done.stderr)
        head = git("rev-parse", _tracking(ref))
        heads[ref] = head
        for task, c in json.loads(git("show", head + ":claims.json")).items():
            claims.setdefault(task, dict(c, _store=ref))
    if not heads:
        raise subprocess.CalledProcessError(1, "git fetch", "no claims store found")
    return heads, claims


def _push(parent, claims, ref):
    blob = git("hash-object", "-w", "--stdin", data=json.dumps(claims, indent=2, sort_keys=True) + "\n")
    tree = git("mktree", data=f"100644 blob {blob}\tclaims.json\n")
    commit = git("commit-tree", tree, *(["-p", parent] if parent else []), "-m", "Update agent reservations " + uuid.uuid4().hex)
    # A stale sibling cannot fast-forward the branch. Never force or retry a stale snapshot.
    done = subprocess.run(["git", "push", "--quiet", "origin", commit + ":" + ref], cwd=ROOT, capture_output=True, text=True)
    if done.returncode:
        raise subprocess.CalledProcessError(done.returncode, "git push", done.stdout, done.stderr)


def _stored(heads, ref):
    return json.loads(git("show", heads[ref] + ":claims.json")) if heads.get(ref) else {}


def publish(heads, claims):
    """Write every store whose claims changed. A new claim goes to the first store this session may push to."""
    heads = heads if isinstance(heads, dict) else {}
    order = stores()
    groups = {ref: {} for ref in order}
    new = []
    for task, c in claims.items():
        ref = c.get("_store") or order[0]
        if not c.get("_store"):
            new.append(task)
        groups[ref][task] = {k: v for k, v in c.items() if k != "_store"}
    written = set()
    for i, ref in enumerate(order):
        if ref in written or groups[ref] == _stored(heads, ref):
            continue
        try:
            _push(heads.get(ref), groups[ref], ref)
        except subprocess.CalledProcessError as e:
            stale = stale_push(e)
            moved = {t: groups[ref].pop(t) for t in new if t in groups[ref]}
            if stale or not moved or i + 1 >= len(order):
                raise
            # this session may not push there: the new claims go to the next store
            nxt = order[i + 1]
            groups[nxt].update(moved)
            _push(heads.get(nxt), groups[nxt], nxt)
            written.add(nxt)


def reserve(claims, task, branch, owner, paths, hours, prs):
    paths = pr_queue.validate(paths)
    if task in claims or any(c["branch"] == branch for c in claims.values()):
        raise SystemExit("Existing assignment. Reconcile before reassigning.")
    # Open PRs of other branches are only a warning. Active reservations of others block.
    for line in pr_queue.conflicts(paths, prs):
        print("Warning: overlap with open PR " + line, file=sys.stderr)
    busy = list(pr_queue.conflicts(paths, {k: c["paths"] for k, c in claims.items()}))
    if busy:
        raise SystemExit("Overlap with " + " / ".join(busy))
    # Slots count tasks, not agents, and the limit holds for every owner, the coordinator included.
    # Expired leases free their slot. The last CODEX_RESERVED slots are for Codex only.
    live = [c for c in claims.values() if c["expires"] > time.time()]
    slots = int(os.environ.get("MZLAB_CLAIM_SLOTS", DEFAULT_SLOTS))
    mine = len(live) if owner == "Codex" else sum(c["owner"] != "Codex" for c in live)
    if mine >= (slots if owner == "Codex" else max(slots - CODEX_RESERVED, 0)):
        raise SystemExit("All task slots occupied. Check pending reviews.")
    claims[task] = dict(branch=branch, owner=owner, paths=sorted(paths), created=int(time.time()), seen=int(time.time()), lease=hours * 3600, expires=int(time.time()) + hours * 3600)


def merged_tasks(claims):
    """Tasks whose branch has a PR merged after the claim was made and no open PR. Claims without a `created` time are never judged."""
    owner = pr_queue.REPO.split("/")[0]
    done = set()
    for task, c in claims.items():
        if not c.get("created"):
            continue
        rows = pr_queue.pages("pulls?state=all&per_page=100&head=" + quote(f"{owner}:{c['branch']}", safe=""))
        stamp = lambda r: datetime.fromisoformat(r["merged_at"].replace("Z", "+00:00")).timestamp()
        if not any(r["state"] == "open" for r in rows) and any(r.get("merged_at") and stamp(r) > c["created"] for r in rows):
            done.add(task)
    return done


def prune(claims, merged=()):
    """Delete claims whose work is merged, freeing slot and paths. An expired claim alone stays: its paths hold until the coordinator reconciles. Returns the task IDs removed."""
    gone = [t for t in claims if t in merged]
    for t in gone:
        del claims[t]
    return gone


def describe(claims, now=None):
    """One stable-key row per claim for list and status. `expires_in` and `seen_ago` are seconds; `expires_in` is negative once expired."""
    now = time.time() if now is None else now
    rows = []
    for task, c in sorted(claims.items()):
        state = "expired" if now >= c["expires"] else "active" if c.get("checkout") else "reserved"
        seen_ago = int(now - c["seen"]) if c.get("seen") else None
        # Stale: a live lease whose owner has not renewed it for half the lease (work probably ended without release).
        stale = bool(state != "expired" and seen_ago is not None and c.get("lease") and seen_ago > c["lease"] / 2)
        rows.append(dict(task=task, owner=c["owner"], branch=c["branch"], state=state, paths=c["paths"], store=c.get("_store"),
                         age=int(now - c["created"]) if c.get("created") else None, seen_ago=seen_ago, stale=stale,
                         expires_in=math.floor(c["expires"] - now), notes=[n["text"] for n in c.get("notes", [])],
                         handoff_to=(c.get("handoff") or {}).get("to")))
    return rows


def add_note(c, text, by, now=None):
    """Append a short single-line note to a claim; only the last NOTES_KEPT stay. Never put secrets or real data in a note."""
    text = " ".join((text or "").split())
    if not text:
        raise SystemExit("Empty note")
    if len(text) > NOTE_MAX:
        raise SystemExit(f"Note too long ({len(text)} > {NOTE_MAX})")
    c["notes"] = (c.get("notes", []) + [dict(text=text, by=by, at=int(time.time() if now is None else now))])[-NOTES_KEPT:]


def checkout_id():
    path = Path(git("rev-parse", "--absolute-git-dir")) / "mzlab-worker-id"
    if not path.exists():
        with path.open("x") as f:
            f.write(uuid.uuid4().hex)
    return path.read_text().strip()


def check(claims, branch, files, worker, *, required=False):
    found = False
    for task, c in claims.items():
        if branch != c["branch"]:
            if pr_queue.overlaps(files, c["paths"]):
                raise SystemExit(f"Files reserved by {task} ({c['owner']})")
            continue
        found = True
        if not worker or c.get("checkout") != worker or time.time() >= c["expires"]:
            raise SystemExit(f"Inactive or foreign checkout for {task}. Stop and reconcile.")
        for path in files:
            if not any(path == p or path.startswith(p + "/") for p in c["paths"]):
                raise SystemExit(f"Outside {task}: {path}")
    if required and not found:
        raise SystemExit("No assignment for this branch. Check GitHub Issues.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["list", "status", "reserve", "start", "release", "renew", "prune", "note", "handoff", "accept"])
    parser.add_argument("task", nargs="?")
    parser.add_argument("paths", nargs="*")
    parser.add_argument("--branch")
    parser.add_argument("--owner")
    parser.add_argument("--to", help="handoff: the owner that may accept the claim")
    parser.add_argument("--json", action="store_true", help="list, status: machine-readable output with stable keys")
    parser.add_argument("--apply", action="store_true", help="prune: really delete; without it prune only lists what it would remove")
    parser.add_argument("--hours", type=int, choices=range(1, 25), default=4)
    a = parser.parse_args()
    transact(lambda claims: act(a, parser, claims))
    if a.action == "prune":
        print(*a.removed, sep="\n")  # after the publish, so the list never overstates


def stale_push(e):
    """True when the push lost a race: a stale snapshot, or the server moved the ref while we pushed."""
    err = e.stderr or ""
    return any(m in err for m in ("non-fast-forward", "fetch first", "incorrect old value", "stale info"))


def transact(apply, tries=4):
    """Read, apply, publish. A push that loses a race re-reads the stores and applies again (never forces)."""
    for attempt in range(tries):
        head, claims = read()
        if not apply(claims):
            return
        try:
            publish(head, claims)
            return
        except subprocess.CalledProcessError as e:
            if not stale_push(e) or attempt + 1 == tries:
                raise
            time.sleep(0.2 * (attempt + 1))


def handover(a, parser, c):
    """note, handoff and accept on one claim."""
    if a.action == "note":
        add_note(c, " ".join(a.paths), a.owner or "unknown")
    elif a.action == "handoff":
        if not a.to or a.owner != c["owner"]:
            parser.error("--owner (the current owner) and --to required")
        c["handoff"] = dict(to=a.to, by=a.owner, at=int(time.time()))
    else:
        offer = c.get("handoff")
        if not offer or not a.owner or offer["to"] != a.owner:
            parser.error("No handoff offered to this owner")
        if a.branch and a.branch != c["branch"]:
            parser.error("The claim is on another branch than the one you reviewed")
        c["owner"] = a.owner
        c.pop("handoff")
        c.pop("checkout", None)  # the new owner starts it again from its own clone
        c["seen"] = int(time.time())


def act(a, parser, claims):
    """Run one action on the claims. Returns True when they changed and must be published."""
    if a.action in ("list", "status"):
        rows = describe(claims)
        if a.action == "status":
            slots = int(os.environ.get("MZLAB_CLAIM_SLOTS", DEFAULT_SLOTS))
            used = sum(r["state"] != "expired" for r in rows)
            out = dict(slots=slots, used=used, free=max(slots - used, 0), expired=len(rows) - used, owners=dict(Counter(r["owner"] for r in rows)))
            print(json.dumps(out, sort_keys=True) if a.json else " ".join(f"{k}={v}" for k, v in out.items()))
        elif a.json:
            print(json.dumps(rows, indent=2, sort_keys=True))
        else:
            for r in rows:
                print(r["task"], r["owner"], r["branch"], r["state"], *r["paths"])
        return False
    if a.action == "prune":
        legacy = [t for t, c in claims.items() if not c.get("created")]
        if legacy:
            print("Not judged (no creation time, release by task ID): " + " ".join(legacy), file=sys.stderr)
        gone = prune(claims, merged_tasks(claims))
        a.removed = gone
        return bool(gone and a.apply)
    if a.action == "release" and a.branch and not a.task:
        found = [t for t, c in claims.items() if c["branch"] == a.branch]
        if len(found) != 1:
            parser.error("Expected exactly one claim for this branch; release by task ID")
        for t in found:
            del claims[t]
        return True
    task, heartbeat = a.task, False
    if a.action == "renew" and not task:
        # Heartbeat: a worker renews the one claim of its own branch without knowing the task ID.
        # The task is resolved again on every attempt, so a retry never renews a replacement claim.
        branch = a.branch or git("branch", "--show-current")
        found = [t for t, c in claims.items() if c["branch"] == branch]
        if len(found) != 1:
            parser.error("Expected exactly one claim for this branch; renew by task ID")
        task, heartbeat = found[0], True
    if not task:
        parser.error("task required")
    if a.action == "reserve":
        if not a.owner or not a.branch:
            parser.error("--owner and --branch required")
        git("check-ref-format", "--branch", a.branch)
        reserve(claims, task, a.branch, a.owner, a.paths, a.hours, pr_queue.open_files(a.branch))
    else:
        if task not in claims:
            parser.error("Unknown task")
        c = claims[task]
        if a.action == "release":
            del claims[task]
        elif a.action in ("note", "handoff", "accept"):
            handover(a, parser, c)
        elif a.action == "renew":
            if time.time() >= c["expires"]:
                parser.error("Expired. Reconcile and release before assigning again.")
            if heartbeat and c.get("checkout") != checkout_id():
                parser.error("A heartbeat comes from the clone that started the task (start it first; the coordinator renews by task ID)")
            c["expires"] = max(c["expires"], int(time.time()) + a.hours * 3600)
            c["seen"] = int(time.time())
        else:
            branch = git("branch", "--show-current")
            if branch != c["branch"] or a.owner != c["owner"]:
                parser.error("Wrong branch or owner")
            worker = checkout_id()
            already = "checkout" in c
            c.setdefault("checkout", worker)
            check(claims, branch, [], worker, required=True)
            if already:
                return False
    return True


if __name__ == "__main__":
    main()
