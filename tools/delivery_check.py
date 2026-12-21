"""Read-only delivery evidence for one issue and an optional reviewed PR.

    python3 tools/delivery_check.py 6033
    python3 tools/delivery_check.py 6075 --pr 6082:37cf60f8acde4a91dce315aa8e3e6ca3db9f579d

Run from the target repository. Use a reviewed SHA, not a moving branch.
An unchecked row may explicitly say "deferred: reason" or "follow-up #123".
This complements coda_drift. A verified merge is not a deployment or scientific review.
"""
import argparse
import json
import re
import subprocess
import time

if __package__:
    from . import agent_merge, coda_drift, pr_digest, pr_queue, queue_issues
else:
    import agent_merge
    import coda_drift
    import pr_digest
    import pr_queue
    import queue_issues

QUERY = """
query($owner:String!, $name:String!, $issue:Int!, $pr:Int!) {
  repository(owner:$owner, name:$name) {
    issue(number:$issue) { number title state body labels(first:100) { nodes { name } pageInfo { hasNextPage } } }
    main:ref(qualifiedName:"refs/heads/main") { target { oid } }
    primary:ref(qualifiedName:"refs/heads/agent-claims") { target { ... on Commit {
      file:file(path:"claims.json") { object { ... on Blob { text isTruncated } } }
    } } }
    secondary:ref(qualifiedName:"refs/heads/claude/agent-claims") { target { ... on Commit {
      file:file(path:"claims.json") { object { ... on Blob { text isTruncated } } }
    } } }
    pullRequest(number:$pr) @include(if:INSPECT) {
      number state body baseRefName headRefName headRefOid mergeCommit { oid }
      files(first:100) { nodes { path } pageInfo { hasNextPage } }
      commits(last:1) { nodes { commit { oid statusCheckRollup { state } } } }
    }
  }
}
"""
ROW = re.compile(r"^[ \t]*[-*] \[ \][ \t]+(.+)$", re.M)
EXCEPTION = re.compile(r"\bdeferred\s*:\s*\S|\bfollow[- ]?up\s+#([1-9]\d*)\b", re.I)


def stores(data):
    """Inspect both claim branches without fetching or updating local Git refs."""
    claims = []
    for key in ("primary", "secondary"):
        if data[key] is None:
            continue
        file = data[key]["target"].get("file")
        blob = file and file["object"]
        if not blob or blob.get("isTruncated") or not blob.get("text"):
            raise ValueError(f"{key} claims unavailable")
        claims.extend(json.loads(blob["text"]).items())
    if not data["primary"] and not data["secondary"]:
        raise ValueError("no claims store")
    return claims


def reservations(data, ids, pr, now, owners, closed, warnings):
    found = []
    claims = stores(data)
    for key, claim in claims:
        if key not in ids and not (pr and claim["branch"] == pr["headRefName"]):
            continue
        found.append(key)
        if claim["expires"] <= now:
            warnings.append(f"{key}: expired reservation")
        if closed:
            warnings.append(f"{key}: reservation after issue closure")
        if owners != {claim["owner"].lower()}:
            warnings.append(f"{key}: reservation owner mismatch")
        if pr:
            if claim["branch"] != pr["headRefName"]:
                warnings.append(f"{key}: reservation branch mismatch")
            elif any(not any(f["path"] == p or f["path"].startswith(p + "/") for p in claim["paths"])
                     for f in pr["files"]["nodes"]):
                warnings.append(f"{key}: files outside reservation")
    if len(found) > 1:
        warnings.append("multiple matching reservations")
    if pr and pr["state"] == "OPEN":
        if pr["files"]["pageInfo"]["hasNextPage"]:
            warnings.append("incomplete file list")
        if not found:
            warnings.append("no current reservation (may be released after push)")
        files = [f["path"] for f in pr["files"]["nodes"]]
        for key, claim in claims:
            if claim["branch"] != pr["headRefName"] and claim["expires"] > now and pr_queue.overlaps(files, claim["paths"]):
                warnings.append(f"{key}: overlapping reservation")
    return found


def inspect(data, reviewed, now, contains):
    issue = data["issue"]
    number = issue["number"]
    closed = issue["state"] == "CLOSED"
    warnings = []
    owners = {item["name"].lower()[6:] for item in issue["labels"]["nodes"] if item["name"].lower().startswith("agent:")}
    if issue["labels"]["pageInfo"]["hasNextPage"]:
        warnings.append("incomplete labels")
    if len(owners) > 1:
        warnings.append("multiple issue owners")
    if closed:
        for row in ROW.findall(coda_drift.LITERAL.sub("", issue["body"] or "")):
            marker = EXCEPTION.search(row)
            if not marker or marker[1] == str(number):
                warnings.append("unfinished: " + row)

    pr = data.get("pullRequest")
    task = queue_issues.SINGLE.match(issue["title"])
    ids = {task[1]} if task else set()
    summary = {"issue": number, "state": issue["state"], "owners": sorted(owners),
               "warnings": warnings, "verified_merge": False}
    if pr:
        parsed = coda_drift.parse(coda_drift.LITERAL.sub("", pr["body"] or "")) or {}
        verbs = [verb for verb, n in parsed.get("refs", []) if n == number]
        if not verbs:
            warnings.append("missing issue reference")
        elif any(v.startswith("ref") for v in verbs):
            warnings.append("partial reference only")
        if queue_issues.GROUP.match(issue["title"]):
            warnings.append("verify group items separately")
        if task and task[1] not in parsed.get("ids", []):
            warnings.append("queue ID mismatch")
        if verbs:
            ids.update(parsed.get("ids", []))
        prefix = pr["headRefName"].partition("/")[0].lower()
        if prefix in {"codex", "claude", "antigravity", "copilot"} and prefix not in owners:
            warnings.append("agent branch and issue owner differ")
        head = pr["headRefOid"]
        commits = pr["commits"]["nodes"]
        latest = commits[-1]["commit"] if commits else {}
        ci = (latest.get("statusCheckRollup") or {}).get("state")
        summary.update(pr=pr["number"], head=head, ci=ci, branch=pr["headRefName"],
                       merge=(pr["mergeCommit"] or {}).get("oid"), main=data["main"]["target"]["oid"])
        if head != reviewed or latest.get("oid") != head:
            warnings.append("head changed or unavailable")
        if ci != "SUCCESS":
            warnings.append("head CI not green")
        if pr["state"] != "MERGED" or pr["baseRefName"] != "main":
            warnings.append("not merged into main")
        elif not summary["merge"] or not contains(summary["merge"], summary["main"]):
            warnings.append("merge commit not in main")
        if not closed:
            warnings.append("issue still open")

    summary["reservations"] = reservations(data, ids, pr, now, owners, closed, warnings)
    summary["verified_merge"] = bool(pr and not warnings)
    return summary


def in_main(merge, main):
    """Pin both endpoints. A squash merge need not contain the original PR head."""
    repo = "/".join(pr_digest.repository())
    status = subprocess.check_output(["gh", "api", f"repos/{repo}/compare/{merge}...{main}?per_page=1",
                                      "--jq", ".status"], text=True).strip()
    return status in {"ahead", "identical"}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("issue", type=int)
    parser.add_argument("--pr", type=agent_merge.candidate)
    args = parser.parse_args()
    number, sha = args.pr or (1, None)
    try:
        # pr_digest.github supplies -f for strings, so use a literal directive.
        query = QUERY.replace("INSPECT", "true" if args.pr else "false")
        data = pr_digest.github(query, issue=args.issue, pr=number)
        if not data["issue"] or (args.pr and not data.get("pullRequest")):
            parser.error("issue or PR not found")
        print(json.dumps(inspect(data, sha, time.time(), in_main), indent=2))
    except (ValueError, KeyError, TypeError, subprocess.CalledProcessError) as error:
        parser.error(f"delivery evidence unavailable: {error}")


if __name__ == "__main__":
    main()
