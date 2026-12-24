#!/usr/bin/env python3
"""Red checks of the open pull requests: job, failed test, and which other pull requests have the same one.

A chat runs it at the first red alert of its PR; an agent that gets no alerts runs it on every round (--branch codex/).
Read-only, with authenticated gh. "shared" means the same test is red on a PR of another branch: look for its issue before a fix.
Exit codes: 0 nothing red, 1 at least one red, 2 GitHub could not be read.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import re
import subprocess
import sys

REPO = "repos/mzCommons/mzlab"
MAILBOXES = {4827, 6594}  # signal pull requests, never merged
SUMMARY = re.compile(r"^(pytest \(|browser \(|rust-ok$|sito$|sito-wasm$)")  # these jobs only add up others
BAD = {"failure", "timed_out"}
STAMP = re.compile(r"^\ufeff?\d{4}-\d\d-\d\dT[\d:.]+Z ", re.M)
COLOUR = re.compile(r"\x1b\[[0-9;]*m")


class GitHubError(Exception):
    pass


def api(path):
    done = subprocess.run(["gh", "api", path], capture_output=True, encoding="utf-8", errors="replace")
    if done.returncode:
        raise GitHubError(f"{path}: {done.stderr.strip()[:200]}")
    return done.stdout


def pages(path, key=None):
    out, n = [], 1
    while True:
        data = json.loads(api(f"{path}{'&' if '?' in path else '?'}per_page=100&page={n}"))
        rows = data[key] if key else data
        out += rows
        if len(rows) < 100:
            return out
        n += 1


def causes(log):
    """Names of what failed in a job log; the first error line when no test is named."""
    text = COLOUR.sub("", STAMP.sub("", log))
    found = re.findall(r"^FAILED (tests/\S+)", text, re.M)
    found += re.findall(r"^test (\S+) \.\.\. FAILED$", text, re.M)
    for names in re.findall(r"^FAILED: \d+ check\(s\): (.+)$", text, re.M):
        found += [n.strip() for n in names.split(",")]
    found += [m[1] for m in re.findall(r"""^\s*\((['"])(?!result['"])(.+?)\1, (?:'|")FAIL""", text, re.M)] if not found else []
    if not found:
        errors = [e for e in re.findall(r"^##\[error\](.+)$", text, re.M) if not e.startswith("Process completed")]
        found = [errors[0][:200] if errors else "no cause found: open the job log"]
    return list(dict.fromkeys(found))


def reds(checks):
    """The latest run of each check, red, without the jobs that only add up others (kept when nothing else is red)."""
    latest = {}
    for c in sorted(checks, key=lambda c: c["id"]):
        latest[c["name"]] = c
    bad = [c for c in latest.values() if c["conclusion"] in BAD]
    return [c for c in bad if not SUMMARY.match(c["name"])] or bad


def cause_key(cause):
    """A test name as it is; a sentence (a size, a port) without its numbers."""
    return re.sub(r"\d+", "#", cause) if " " in cause else cause


def table(prs):
    """prs: [{number, branch, reds: [{job, url, causes}], running}] -> the same with shared_with on each red."""
    seen = {}
    for p in prs:
        for r in p["reds"]:
            for c in r["causes"]:
                seen.setdefault(cause_key(c), set()).add(p["number"])
    for p in prs:
        for r in p["reds"]:
            r["shared_with"] = {c: sorted(seen[cause_key(c)] - {p["number"]}) for c in r["causes"]}
    return prs


def read(pr):
    checks = pages(f"{REPO}/commits/{pr['head']['sha']}/check-runs", "check_runs")
    rows = []
    for c in reds(checks):
        try:
            why = causes(api(f"{REPO}/actions/jobs/{c['id']}/logs"))
        except GitHubError:
            why = ["log not available: open the job"]
        rows.append({"job": c["name"], "url": c["html_url"], "causes": why})
    return {"number": pr["number"], "branch": pr["head"]["ref"], "head": pr["head"]["sha"], "reds": rows,
            "running": sum(c["status"] != "completed" for c in checks)}


def show(prs):
    lines = []
    for p in prs:
        lines.append(f"#{p['number']} {p['branch']}  {len(p['reds'])} red, {p['running']} still running")
        for r in p["reds"]:
            for c in r["causes"]:
                same = r["shared_with"][c]
                lines.append(f"  {r['job']}: {c}")
                others = ", ".join(f"#{n}" for n in same[:4]) + (f" and {len(same) - 4} more" if len(same) > 4 else "")
                lines.append(f"    shared with {others}: find its issue, do not fix it here" if same else "    only on this PR")
    return "\n".join(lines) or "No red check."


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("numbers", nargs="*", type=int, help="show only these pull requests (the others are still compared)")
    ap.add_argument("--branch", default="", help="show only branches with this prefix, for example codex/")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args(argv)
    try:
        prs = [p for p in pages(f"{REPO}/pulls?state=open") if p["number"] not in MAILBOXES]
        with ThreadPoolExecutor(8) as pool:
            rows = table(list(pool.map(read, prs)))
    except (GitHubError, OSError) as error:
        print(f"GitHub could not be read: {error}", file=sys.stderr)
        return 2
    missing = set(args.numbers) - {p["number"] for p in rows}
    if missing:
        print(f"Not an open pull request: {sorted(missing)}", file=sys.stderr)
        return 2
    rows = [p for p in rows if p["reds"] and p["branch"].startswith(args.branch) and (not args.numbers or p["number"] in args.numbers)]
    print(json.dumps(rows, indent=1) if args.json else show(rows))
    return 1 if rows else 0


if __name__ == "__main__":
    sys.exit(main())
