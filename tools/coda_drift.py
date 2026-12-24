#!/usr/bin/env python3
"""Compare recent PRs with GitHub queue issues. Only the Queue drift report issue is maintained.

Use --print for a read-only check, or --prs-json FILE --issues-json FILE for offline snapshots.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
from datetime import datetime, timedelta, timezone
from pathlib import Path

if __package__:
    from . import pr_digest, queue_issues
else:
    import pr_digest
    import queue_issues

TASK = queue_issues.ID_RE.pattern
TOKEN = re.compile(r"(?<![\w-])" + TASK + r"(?![\w-])")
IDS = re.compile(r"^[ \t]*(?:[-*][ \t]+)?Queue IDs:[ \t]*(.*)$", re.I | re.M)
REF = re.compile(r"^[ \t]*(?:[-*][ \t]+)?(Refs?|Closes?|Fix(?:es)?|Resolves?)\s+#(\d+)\b", re.I | re.M)
TITLE = "Queue drift"
LITERAL = re.compile(r"<!--.*?-->|^[ \t]*(```|~~~).*?^[ \t]*\1[^\n]*$", re.S | re.M)      # HTML comments and fenced blocks: examples, not references


def task_list(line):
    """Only the leading comma-separated list. Ignore examples, file paths and prose after it."""
    for part in line.split(","):
        match = re.match(r"[ \t]*`?(" + TASK + r")`?(?=[\s:;.(]|$)", part)
        if not match or match[1] == "NONE":
            break
        yield match[1]
        if part[match.end():].strip():
            break


def parse(body: str) -> dict | None:
    """Explicit Queue IDs, issue references and legacy Queue sections."""
    refs = [(verb.lower(), int(n)) for verb, n in REF.findall(LITERAL.sub("", body))]
    ids = [task for line in IDS.findall(body) for task in task_list(line)]
    section = re.search(r"^##\s*Queue\s*$(.*?)(?=^##\s|^---\s*$|\Z)", body, re.S | re.M | re.I)
    if not section and not ids and not refs:
        return None
    sec = section.group(1) if section else ""
    remove, add = [], []
    for line in sec.splitlines():
        m = re.match(r"\s*(?:[-*]\s*)?(Remove|Add)\b[^:\n]*:(.*)$", line, re.I)
        if m:
            target = remove if m.group(1).lower() == "remove" else add
            target.extend(task_list(m.group(2)))
    prompts = set()
    for m in re.finditer(r"^###\s+`?(" + TASK + r")`?\s*$(.*?)(?=^###\s|\Z)", sec, re.S | re.M):
        if "Read docs/agenti/issue-workflow.md" in m.group(2):
            prompts.add(m.group(1))
    return {"ids": ids, "refs": refs, "remove": remove, "add": add, "prompts": prompts}


def linked(info, queue):
    tasks = set(info["ids"] + info["remove"])
    for _, n in info["refs"]:
        if n in queue.singles:
            tasks.add(queue.singles[n])
    return tasks


def findings(prs, queue):
    out = list(queue.warnings)
    for pr in prs:
        n, merged = pr["number"], bool(pr.get("merged_at"))
        info = parse(pr.get("body") or "")
        tasks = linked(info, queue) if info else set()
        if info:
            tracked = any(number in queue.numbers for _, number in info["refs"])      # `Refs #N` names an issue: the ID is only a label for it
            for task in set(info["ids"]) - queue.known:
                if not tracked and not merged:      # the body of a merged PR is history: nobody can act on it
                    out.append(f"#{n}: unknown queue ID `{task}`, verify the issue or ID")
            for verb, number in info["refs"]:
                if merged and not verb.startswith("ref") and number in queue.opened - queue.groups:
                    out.append(f"Merged #{n} closes #{number}, which is still open: verify and close it")
                if number in queue.groups:
                    if not verb.startswith("ref"):
                        out.append(f"#{n} targets group #{number} for closure, verify every item")
                    elif not merged and not any(queue.active.get(task) == number for task in tasks):
                        out.append(f"Open #{n} references group #{number} without an active ID, check Queue IDs")
            for task in set(info["add"]) - queue.known:
                if merged:
                    where = "prompt in PR" if task in info["prompts"] else "check for a brief"
                    out.append(f"Check follow-up `{task}` promised by #{n} ({where})")
                elif task not in info["prompts"]:
                    out.append(f"Open #{n}: `Add: {task}` has no issue or prompt block")
        linked_to = {number for _, number in info["refs"]} if info else set()
        for task in tasks:
            if merged and queue.active.get(task) in linked_to:
                continue      # `Refs` says that part of the issue is left, `Closes` is reported above
            if merged and task in queue.active:
                out.append(f"Verify `{task}` in #{queue.active[task]} after merge #{n}")
            elif not merged and task in queue.known and task not in queue.active:
                out.append(f"Open #{n} names inactive `{task}`, check scope")
        if merged:
            text = pr.get("title", "") + " " + pr.get("head", {}).get("ref", "").upper().replace("_", "-")
            for task in set(TOKEN.findall(text)) & queue.active.keys() - tasks:
                out.append(f"#{n} names `{task}` in #{queue.active[task]} without an explicit queue link, verify")
    return sorted(set(out))


def gh(*args: str) -> str:
    return subprocess.run(["gh", "api", *args], capture_output=True, text=True, check=True).stdout


def recent_prs(days: int) -> list[dict]:
    since = (datetime.now(timezone.utc) - timedelta(days=days)).strftime("%Y-%m-%dT%H:%M:%SZ")
    prs = {}
    for state in ("open", "closed"):
        page = 1
        while True:
            batch = json.loads(gh(f"repos/{{owner}}/{{repo}}/pulls?state={state}&base=main"
                                  f"&sort=updated&direction=desc&per_page=100&page={page}"))
            for pr in batch:
                if state == "open" or (pr.get("merged_at") or "") >= since:
                    prs[pr["number"]] = pr
            if len(batch) < 100 or (state == "closed" and batch[-1]["updated_at"] < since):
                break
            page += 1
    return list(prs.values())


def sync_issue(report, issues):
    cur = next((i for i in issues if i["title"] == TITLE and i["state"].upper() == "OPEN"), None)
    if cur:
        if report == cur.get("body"):
            return
        field = f"body={report}" if report else "state=closed"
        gh("-X", "PATCH", f"repos/{{owner}}/{{repo}}/issues/{cur['number']}", "-f", field)
    elif report:
        gh("-X", "POST", "repos/{owner}/{repo}/issues", "-f", f"title={TITLE}", "-f", f"body={report}")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--days", type=int, default=3)
    ap.add_argument("--print", action="store_true", help="print the findings, touch no issue")
    ap.add_argument("--prs-json", type=Path)
    ap.add_argument("--issues-json", type=Path)
    a = ap.parse_args()
    prs = json.loads(a.prs_json.read_text()) if a.prs_json else recent_prs(a.days)
    issues = json.loads(a.issues_json.read_text()) if a.issues_json else queue_issues.load(pr_digest.github)
    found = findings(prs, queue_issues.backlog(issues))
    report = ("Verify these changes in GitHub Issues against main. Check off individual tasks only after review.\n\n"
              + "\n".join(f"- {f}" for f in found)) if found else ""
    if a.print or a.prs_json or a.issues_json:
        print(report or "queue in step")
    else:
        sync_issue(report, issues)


if __name__ == "__main__":
    main()
