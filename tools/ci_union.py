"""Tests the pull requests that are ready to merge together with the `main` of now (.github/workflows/union.yml): two of them can be green alone and red together.

    ci_union.py pick [--prs 12,34]    # the batch: heads merged one after the other on main, as a patch in $RUNNER_TEMP/union.patch; outputs base, prs, count, more
    ci_union.py apply PATCH           # in a checkout of `base`: the union as one commit on top
    ci_union.py finish GREEN|RED      # writes the commit status `union` (env BASE, PRS, RUN_URL); auto-merge does the rest

Ready: open, not a draft, no conflict, every other required check of main green. A red batch is split: its pull requests carry the note `split N` in the status and
the next batch takes N of them, until the one that breaks is alone and gets a red status. That one is tried again, alone, when nothing else waits and main has moved.
Without `union` among the required checks of main the workflow does nothing, except a trial by hand on given numbers (`--dry`: it writes nothing on GitHub). Only the jobs of the workflow that hold no write token run the code of the pull requests."""
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

CONTEXT = "union"
MAX = 8                       # pull requests in one round
MAILBOX = {4827, 6594}        # the agent mailbox: never merged
MERGE_WAIT = 90               # s, auto-merge after the last required check
QUERY = """query($o:String!,$r:String!){repository(owner:$o,name:$r){pullRequests(first:100,states:OPEN,baseRefName:"main",orderBy:{field:CREATED_AT,direction:ASC}){nodes{
number isDraft mergeable headRefOid autoMergeRequest{enabledAt} commits(last:1){nodes{commit{statusCheckRollup{contexts(first:100){nodes{
__typename ... on CheckRun{name status conclusion startedAt} ... on StatusContext{context state description createdAt}}}}}}}}}}}"""


def sh(*cmd: str, check: bool = True) -> str:
    return subprocess.run(cmd, check=check, stdout=subprocess.PIPE, encoding="utf-8").stdout.strip()


def repo() -> str:
    return os.environ["GITHUB_REPOSITORY"]


def required() -> set[str]:
    """The required checks of main."""
    rules = json.loads(sh("gh", "api", f"repos/{repo()}/rules/branches/main"))
    return {c["context"] for r in rules if r["type"] == "required_status_checks" for c in r["parameters"]["required_status_checks"]}


def open_prs() -> list[dict]:
    o, r = repo().split("/")
    d = json.loads(sh("gh", "api", "graphql", "-f", f"query={QUERY}", "-f", f"o={o}", "-f", f"r={r}"))
    return d["data"]["repository"]["pullRequests"]["nodes"]


def ready(nodes: list[dict], names: set[str]) -> list[dict]:
    """The pull requests that wait only for `union`, with the last answer they got from it."""
    out = []
    for p in nodes:
        if p["isDraft"] or p["mergeable"] == "CONFLICTING" or p["number"] in MAILBOX:
            continue
        roll = p["commits"]["nodes"][0]["commit"]["statusCheckRollup"] or {"contexts": {"nodes": []}}
        last: dict[str, tuple[str, str]] = {}          # name -> (time, result): a check that ran again counts once, with its newest run
        own: dict = {}
        for c in roll["contexts"]["nodes"]:
            if c["__typename"] == "StatusContext":
                if c["context"] == CONTEXT:
                    own = c
                name, when, result = c["context"], c["createdAt"], c["state"]
            else:
                name, when, result = c["name"], c["startedAt"] or "", c["conclusion"] or c["status"]
            if name not in last or when >= last[name][0]:
                last[name] = (when, result)
        if names and all(last.get(n, ("", ""))[1] in ("SUCCESS", "SKIPPED", "NEUTRAL") for n in names):
            out.append({"n": p["number"], "sha": p["headRefOid"], "state": own.get("state", ""), "note": own.get("description") or "", "when": own.get("createdAt", ""),
                        "auto": bool(p["autoMergeRequest"])})
    return out


def choose(prs: list[dict], main: str) -> list[dict]:
    fresh = [p for p in prs if p["state"] != "FAILURE"]
    if fresh:
        splits = [int(m.group(1)) for p in fresh if (m := re.match(r"split (\d+)", p["note"]))]
        return fresh[:max(1, min([MAX, *splits]))]
    red = [p for p in prs if f"main {main[:8]}" not in p["note"]]          # the same main gives the same answer
    return sorted(red, key=lambda p: p["when"])[:1]


def merge(prs: list[dict]) -> list[dict]:
    """Merges the heads on the current commit; a head in conflict with an earlier one stays out and waits for the next round."""
    taken = []
    for p in prs:
        done = subprocess.run(["git", "merge", "--no-ff", "--no-edit", "-q", p["sha"]], capture_output=True, text=True)
        if done.returncode == 0:
            taken.append(p)
            continue
        files = sh("git", "diff", "--name-only", "--diff-filter=U").split()
        subprocess.run(["git", "reset", "-q", "--hard"], check=True)
        why = f"conflict with this batch in {', '.join(files)}" if files else f"git could not merge it: {(done.stderr or done.stdout).strip()[-300:]}"
        print(f"#{p['n']}: {why}; left for the next round")
    return taken


def output(**kw: object) -> None:
    for k, v in kw.items():
        print(f"{k}={v}")
        if out := os.environ.get("GITHUB_OUTPUT"):
            with open(out, "a", encoding="utf-8") as f:
                f.write(f"{k}={v}\n")


def pick(only: list[int]) -> None:
    base = sh("git", "rev-parse", "HEAD")
    nodes = open_prs()
    if only:
        waiting = batch = [{"n": p["number"], "sha": p["headRefOid"]} for p in nodes if p["number"] in only]
    else:
        names = required()
        if CONTEXT not in names:          # auto-merge would not wait for the answer
            print(f"`{CONTEXT}` is not a required check of main: nothing to do")
        waiting = ready(nodes, names - {CONTEXT}) if CONTEXT in names else []
        batch = choose(waiting, base)
    print("ready:", " ".join(f"#{p['n']}" for p in waiting) or "none")
    if batch:
        # the history without its files, then the heads with theirs: GitHub can refuse a file of a new head when git asks for it alone, in the middle of a merge
        sh("git", "fetch", "-q", "--unshallow", "--filter=blob:none", "origin", base)
        sh("git", "fetch", "-q", "--no-filter", "origin", *[p["sha"] for p in batch])
        batch = merge(batch)
        patch = Path(os.environ["RUNNER_TEMP"]) / "union.patch"
        with patch.open("wb") as f:
            subprocess.run(["git", "diff", "--binary", "--full-index", base, "HEAD"], check=True, stdout=f)
    output(base=base, prs=json.dumps([{"n": p["n"], "sha": p["sha"]} for p in batch]), count=len(batch), more=str(len(waiting) > len(batch)).lower())


def apply(patch: Path) -> None:
    if patch.stat().st_size:
        sh("git", "apply", "--index", "--whitespace=nowarn", str(patch))
    sh("git", "commit", "-q", "--no-verify", "--allow-empty", "-m", "union of the ready pull requests")


def status(p: dict, state: str, text: str) -> None:
    sh("gh", "api", f"repos/{repo()}/statuses/{p['sha']}", "-f", f"state={state}", "-f", f"context={CONTEXT}", "-f", f"description={text[:140]}",
       "-f", f"target_url={os.environ['RUN_URL']}")


def head() -> str:
    return sh("gh", "api", f"repos/{repo()}/commits/main", "--jq", ".sha")


def merged(p: dict) -> str:
    """The commit of the pull request on main, empty if GitHub does not merge it in time."""
    end = time.monotonic() + MERGE_WAIT
    while True:
        d = json.loads(sh("gh", "api", f"repos/{repo()}/pulls/{p['n']}"))
        if d["merged"]:
            return d["merge_commit_sha"]
        if d["state"] != "open" or d["head"]["sha"] != p["sha"] or time.monotonic() > end:
            return ""
        time.sleep(5)


def green(prs: list[dict], base: str) -> None:
    """One at a time, and only while main is the tested one plus the pull requests of this batch."""
    expected = base
    for p in prs:
        if (now := head()) != expected:
            print(f"main moved to {now[:8]} during the round: the rest is tested again")
            return
        subprocess.run(["gh", "pr", "merge", str(p["n"]), "--auto", "--squash", "--repo", repo()], check=False)
        status(p, "success", f"green with main {base[:8]} and " + (" ".join(f"#{q['n']}" for q in prs if q is not p) or "nothing else"))
        expected = merged(p)
        if not expected:
            status(p, "pending", "green, but GitHub did not merge it: it is tested again")
            print(f"#{p['n']} was not merged: the rest is tested again")
            return
        print(f"#{p['n']} merged as {expected[:8]}")


def red(prs: list[dict], base: str) -> None:
    if len(prs) > 1:
        for p in prs:
            status(p, "pending", f"split {len(prs) // 2}: red with main {base[:8]} and " + " ".join(f"#{q['n']}" for q in prs if q is not p))
        return
    p = prs[0]
    first = "failure" not in sh("gh", "api", f"repos/{repo()}/commits/{p['sha']}/statuses?per_page=100", "--jq", f'.[]|select(.context=="{CONTEXT}")|.state').split()
    status(p, "failure", f"red with main {base[:8]}, alone in the round: merge main in and fix it")
    if first:          # a commit status wakes nobody, a comment does
        sh("gh", "api", f"repos/{repo()}/issues/{p['n']}/comments", "-f",
           f"body=The quick checks are red on this pull request merged with the `main` of now ({base[:8]}), so it is not merged. Its own checks ran on an older `main`. "
           f"If `main` itself is not red, merge it into this branch and fix the red.\n\nLog: {os.environ['RUN_URL']}")


def main(argv: list[str]) -> int:
    dry = "--dry" in argv
    argv = [a for a in argv if a != "--dry"]
    if argv[0] == "pick":
        pick([int(n) for n in re.findall(r"\d+", argv[2])] if len(argv) > 2 else [])
    elif argv[0] == "apply":
        apply(Path(argv[1]))
    else:
        prs, base = json.loads(os.environ["PRS"]), os.environ["BASE"]
        print(f"{argv[1]}: main {base[:8]} with " + " ".join(f"#{p['n']}" for p in prs))
        if not dry:
            (green if argv[1] == "GREEN" else red)(prs, base)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
