"""Read the GitHub backlog. Closed issues and checked items are historical IDs only."""
from __future__ import annotations

import re
from dataclasses import dataclass, field

ID_RE = re.compile(r"[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*")

ISSUES = """
query($owner:String!, $name:String!, $cursor:String) {
  repository(owner:$owner, name:$name) {
    issues(first:100, after:$cursor, orderBy:{field:CREATED_AT,direction:ASC}) {
      pageInfo { endCursor hasNextPage }
      nodes { number title body state }
    }
  }
}
"""
SINGLE = re.compile(r"^\[(" + ID_RE.pattern + r")\](?:\s|$)")
GROUP = re.compile(r"^\[Queue\](?:\s|$)", re.I)
ROW = re.compile(r"^[ \t]*[-*] \[([ xX])\][ \t]+`(" + ID_RE.pattern + r")`(?=\s|$)(.*)$", re.M)
BLOCKED = re.compile(r"\b(?:blocked|needs owner decision|needs first)\b", re.I)


def load(fetch):
    issues = []
    cursor = None
    while True:
        page = fetch(ISSUES, cursor=cursor)["issues"]
        issues.extend(page["nodes"])
        if not page["pageInfo"]["hasNextPage"]:
            return issues
        cursor = page["pageInfo"]["endCursor"]


@dataclass
class Queue:
    active: dict[str, int] = field(default_factory=dict)
    known: set[str] = field(default_factory=set)
    singles: dict[int, str] = field(default_factory=dict)
    numbers: set[int] = field(default_factory=set)      # every issue, open or closed, of any title
    opened: set[int] = field(default_factory=set)      # the open ones
    groups: set[int] = field(default_factory=set)
    waiting: set[str] = field(default_factory=set)
    dependencies: dict[str, set[str]] = field(default_factory=dict)
    warnings: list[str] = field(default_factory=list)


def backlog(issues):
    queue = Queue()
    for issue in issues:
        if "pull_request" in issue:
            continue
        n, title = issue["number"], issue["title"]
        queue.numbers.add(n)
        body = issue.get("body") or ""
        opened = issue["state"].upper() == "OPEN"
        if opened:
            queue.opened.add(n)
        if GROUP.match(title):
            if opened:      # a closed group has nothing left to verify: a PR that closes it is not drift
                queue.groups.add(n)
            rows = ROW.findall(body)
            if opened and not rows:
                queue.warnings.append(f"Group #{n} has no recognizable task checklist")
            elif opened and all(check != " " for check, _, _ in rows):
                queue.warnings.append(f"Group #{n} has all items checked, verify completion")
        elif match := SINGLE.match(title):
            task = match.group(1)
            queue.singles[n] = task
            rows = [(" ", task, title + "\n" + body)]
        else:
            continue
        for check, task, note in rows:
            queue.known.add(task)
            if not opened or check != " ":
                continue
            if task in queue.active:
                queue.warnings.append(f"Duplicate active `{task}` in #{queue.active[task]} and #{n}")
            else:
                queue.active[task] = n
            if blocked := BLOCKED.search(note):
                queue.waiting.add(task)
                detail = note[blocked.end():].split("\n", 1)[0].strip("* —:-() \r")
                detail = detail.removeprefix("by ")
                deps = [dep.strip(" \t\r`") for dep in detail.split(",")]
                if all(ID_RE.fullmatch(dep) for dep in deps):
                    queue.dependencies[task] = set(deps)
    for task, deps in queue.dependencies.items():
        if task in deps:
            queue.warnings.append(f"`{task}` depends on itself in #{queue.active[task]}")
        for dep in sorted(deps - queue.active.keys()):
            queue.warnings.append(f"Check `{task}` in #{queue.active[task]}, prerequisite `{dep}` is not active")
    return queue
