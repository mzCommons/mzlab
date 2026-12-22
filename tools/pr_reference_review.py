#!/usr/bin/env python3
"""Does a PR that changes scientific evidence have an independent review on its current head? (SCI-REFERENCE-REVIEW, #6071)

    python3 tools/pr_reference_review.py --repo OWNER/NAME (--sha HEAD_SHA | --pr N) [--json] [--summary FILE]
                                         [--post [--target-url URL]] [--enforce] [--report-only]

Reads the PR through the API and its git objects as text with tools/reference_diff.py: no checkout, no import, nothing
from the PR runs. `--post` writes the commit status `reference-review` on the head it judged, so a new push starts with
no status. Without `--enforce` an unmet review is posted as a success that says so (report mode). No label and no waiver
option exists. Rules and limits: docs/agenti/reference-diff.md. Standard library plus an authenticated gh.

Exit codes: 0 met or not needed, 3 not met, 2 usage, git or API error (nothing is posted). `--report-only` turns 3 into 0."""
import argparse
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reference_diff as rd  # noqa: E402

FORMAT = "reference-review/1"
CONTEXT = "reference-review"
EXIT_UNMET, EXIT_ERROR = 3, 2
TRUSTED = {"OWNER", "MEMBER", "COLLABORATOR"}
MAX_COMMITS = 250  # the API lists no more commits than this for one PR
MAX_DESCRIPTION = 140
MET = {"not_needed", "approved"}
SAY = {
    "not_needed": "no change to references, tolerances, exclusions or the guard",
    "approved": "independent review on this head",
    "text_missing": "the PR text needs Rationale: and Independent reference:",
    "changes_requested": "a reviewer asked for changes",
    "review_stale": "the approval is for an older head: review again",
    "review_missing": "needs an independent review on this head",
    "authors_unknown": "too many commits to know who wrote them: split the PR",
}


class ApiError(Exception):
    pass


def api(path, *fields):
    r = subprocess.run(["gh", "api", path, *fields], capture_output=True, text=True)
    if r.returncode:
        raise ApiError(r.stderr.strip() or f"gh api {path} failed")
    return json.loads(r.stdout)


def pages(path):
    """Every item of a list route, one page at a time: --paginate can stop silently."""
    out, page = [], 1
    while True:
        chunk = api(f"{path}{'&' if '?' in path else '?'}per_page=100&page={page}")
        out += chunk
        if len(chunk) < 100:
            return out
        page += 1


def login(user):
    return ((user or {}).get("login") or "").lower()


def contributors(pr, commits):
    """The PR author and every GitHub account that wrote or committed a commit of the PR."""
    return {x for x in [login(pr["user"])] + [login(c.get(k)) for c in commits for k in ("author", "committer")] if x}


def reviewers(reviews, insiders):
    """{login: (state, commit)}: the last decision of each person who may review; comments do not change a decision."""
    last = {}
    for r in reviews:
        who = login(r.get("user"))
        if (r["user"] or {}).get("type") != "User" or who in insiders or r.get("author_association") not in TRUSTED:
            continue
        if r["state"] in ("APPROVED", "CHANGES_REQUESTED", "DISMISSED"):
            last[who] = (r["state"], r.get("commit_id"))
    return last


def decide(rep, pr, commits, reviews):
    """The verdict for one PR: {state, met, reviewers}. `rep` is the reference-diff/1 report with the PR text checked."""
    last = reviewers(reviews, contributors(pr, commits))
    head = pr["head"]["sha"]
    if not rep["summary"]["sensitive"]:
        state = "not_needed"
    elif len(commits) >= MAX_COMMITS:
        state = "authors_unknown"
    elif not all(r["met"] for r in rep["requirements"]):
        state = "text_missing"
    elif any(s == "CHANGES_REQUESTED" for s, _ in last.values()):
        state = "changes_requested"
    elif any(s == "APPROVED" and c == head for s, c in last.values()):
        state = "approved"
    elif any(s == "APPROVED" for s, _ in last.values()):
        state = "review_stale"
    else:
        state = "review_missing"
    return {"state": state, "met": state in MET,
            "reviewers": [{"login": w, "state": s, "commit": c} for w, (s, c) in sorted(last.items())]}


def fetch_report(url, merge_base, head, body):
    """The report between two commits, read from a bare repository that holds only them (blobs come on demand)."""
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        subprocess.run(["git", "init", "-q", "--bare", tmp], check=True, capture_output=True)
        rd.git(tmp, "remote", "add", "origin", url)
        rd.git(tmp, "fetch", "-q", "--depth", "1", "--no-tags", "--filter=blob:none", "origin", merge_base, head)
        return rd.build(tmp, merge_base, head, body, merge_base=merge_base)


def judge(repo, pr):
    n, head = pr["number"], pr["head"]["sha"]
    merge_base = api(f"repos/{repo}/compare/{pr['base']['ref']}...{head}?per_page=1")["merge_base_commit"]["sha"]
    rep = fetch_report(f"https://github.com/{repo}", merge_base, head, pr.get("body") or "")
    verdict = decide(rep, pr, pages(f"repos/{repo}/pulls/{n}/commits"), pages(f"repos/{repo}/pulls/{n}/reviews"))
    return {"pr": n, "head": head, **verdict, "report": rep}


def find_prs(repo, sha=None, number=None):
    """The open PRs to the default branch with this head (or this number)."""
    prs = [api(f"repos/{repo}/pulls/{number}")] if number else pages(f"repos/{repo}/pulls?state=open")
    return [p for p in prs if p["state"] == "open" and (number or p["head"]["sha"] == sha)
            and p["base"]["ref"] == p["base"]["repo"]["default_branch"]]


def status(results, enforce):
    """(state, description) of the commit status: PRs that share a head share it, and one unmet PR decides."""
    r = next((x for x in results if not x["met"]), results[0])
    count = r["report"]["summary"]["sensitive"]
    if r["met"]:
        return "success", SAY[r["state"]][:MAX_DESCRIPTION]
    text = f"NOT MET, {count} sensitive: {SAY[r['state']]}"
    return ("failure", text[:MAX_DESCRIPTION]) if enforce else ("success", f"Report only. {text}"[:MAX_DESCRIPTION])


def markdown(results):
    """The step summary. The report quotes PR content, so it sits in a fence longer than any backtick run in it."""
    out = []
    for r in results:
        body = rd.text(r["report"])
        fence = "`" * max(3, 1 + max(map(len, re.findall("`+", body)), default=0))
        out += [f"## PR #{r['pr']}: {'met' if r['met'] else 'NOT MET'}", "", f"{r['state']}: {SAY[r['state']]}. Head {r['head']}.", "",
                f"{fence}text", body, fence, ""]
    return "\n".join(out)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--repo", required=True)
    which = ap.add_mutually_exclusive_group(required=True)
    which.add_argument("--sha", help="judge the open PRs whose current head is this commit")
    which.add_argument("--pr", type=int)
    ap.add_argument("--json", action="store_true", help="the verdicts as one JSON object (format reference-review/1)")
    ap.add_argument("--summary", help="append the full report to this Markdown file")
    ap.add_argument("--post", action="store_true", help=f"write the commit status `{CONTEXT}`")
    ap.add_argument("--target-url", default="", help="link of the status")
    ap.add_argument("--enforce", action="store_true", help="post an unmet review as a failure")
    ap.add_argument("--report-only", action="store_true", help="exit 0 even when the review is not met")
    a = ap.parse_args(argv)
    try:
        results = [judge(a.repo, p) for p in find_prs(a.repo, a.sha, a.pr)]
        if a.summary and results:
            with open(a.summary, "a", encoding="utf-8") as f:
                f.write(markdown(results) + "\n")
        if a.post and results:
            state, text = status(results, a.enforce)
            api(f"repos/{a.repo}/statuses/{results[0]['head']}", "-f", f"state={state}", "-f", f"context={CONTEXT}",
                "-f", f"description={text}", *(["-f", f"target_url={a.target_url}"] if a.target_url else []))
    except (ApiError, rd.GitError, OSError, subprocess.CalledProcessError) as e:
        print(f"pr_reference_review: {e}", file=sys.stderr)
        return EXIT_ERROR
    if a.json:
        print(json.dumps({"format": FORMAT, "repo": a.repo, "results": results}, indent=1))
    else:  # one line per PR with no PR content: a workflow log runs `::command::` lines
        print("\n".join(f"#{r['pr']} {r['head'][:10]} {r['state']}: {SAY[r['state']]}" for r in results) or "no open PR has this head")
    return 0 if a.report_only or all(r["met"] for r in results) else EXIT_UNMET


if __name__ == "__main__":
    sys.exit(main())
